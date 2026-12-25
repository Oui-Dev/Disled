// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! App updates: the signed `latest.json` of the latest release, checked at start-up
//! and then daily with the lamp firmware. The popup offers the update, installed only
//! when the user asks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use anyhow::{Context, ensure};
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Manager, async_runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::control;
use crate::firmware::{self, FirmwareStatus};
use crate::net::{CONNECT_TIMEOUT, READ_TIMEOUT};
use crate::plugins::{Plugins, catalog};
use crate::published::Published;
use crate::settings::Settings;

pub(crate) const EVENT_STATUS: &str = "update-status";

/// The first automatic check waits for the network, which may still be
/// coming up after a login.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(30);
/// The automatic checks look at the wall clock every hour, because a plain
/// 24 h sleep would not count the hours the computer spends asleep.
const TICK: Duration = Duration::from_secs(3600);
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 3600);

/// How the checks fare, of the app and of the lamp firmware alike.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Check {
    /// A check is running.
    pub checking: bool,
    /// Why the last check failed, or an install of the app; cleared by the next success.
    pub error: Option<String>,
    /// Last successful check, seconds since 1970-01-01 UTC.
    pub checked_at: Option<u64>,
}

impl Check {
    pub fn end<T>(&mut self, result: anyhow::Result<T>) -> Option<T> {
        self.checking = false;
        match result {
            Ok(found) => {
                self.error = None;
                self.checked_at = Some(now());
                Some(found)
            }
            Err(error) => {
                self.error = Some(format!("{error:#}"));
                None
            }
        }
    }

    /// Tells whether no check has succeeded yet or the last one is a day old.
    fn due(&self) -> bool {
        self.checked_at
            .is_none_or(|at| now().saturating_sub(at) >= CHECK_INTERVAL.as_secs())
    }
}

pub async fn run_check<S, T>(
    app: &AppHandle,
    look: impl Future<Output = anyhow::Result<T>>,
    end: impl FnOnce(&mut S, anyhow::Result<T>),
) where
    S: AsMut<Check> + Clone + PartialEq + Serialize + Send + Sync + 'static,
{
    let status = app.state::<Published<S>>();
    // One at a time: a click during the automatic check gets its result,
    // through the events.
    if status.change(|status| status.as_mut().checking = true) {
        let result = look
            .await
            .inspect_err(|e| log::warn!("look for an update: {e:#}"));
        status.change(|status| end(status, result));
    }
}

/// What the windows show about the updates of the app.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct UpdateStatus {
    #[serde(flatten)]
    pub check: Check,
    /// Version found by the last check, newer than this app.
    pub available: Option<String>,
    /// Download progress of the update being installed, percent.
    pub progress: Option<u8>,
}

impl AsMut<Check> for UpdateStatus {
    fn as_mut(&mut self) -> &mut Check {
        &mut self.check
    }
}

impl UpdateStatus {
    fn checked(&mut self, result: anyhow::Result<Option<String>>) {
        if let Some(version) = self.check.end(result) {
            self.available = version;
        } else if self.available.is_some() {
            // An update already on offer can still be installed.
            self.check.error = None;
        }
    }

    pub fn installing(&self) -> bool {
        self.progress.is_some()
    }
}

#[derive(Default)]
pub struct PendingUpdate {
    /// The update found by the last check, kept for the install.
    found: Mutex<Option<Update>>,
    /// The app closed what it had open, for the installer on Windows.
    closed: AtomicBool,
}

/// Seconds since 1970-01-01 UTC.
pub fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |since| since.as_secs())
}

/// Asks GitHub for a newer version; the `update-status` events bring the
/// result.
pub async fn check(app: &AppHandle) {
    run_check(app, look(app), UpdateStatus::checked).await;
}

async fn look(app: &AppHandle) -> anyhow::Result<Option<String>> {
    let owner = app.clone();
    let update = app
        .updater_builder()
        // The update found keeps these timeouts for its download.
        .configure_client(|client| {
            client
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(READ_TIMEOUT)
        })
        // On Windows, the installer ends the app without its exit events.
        .on_before_exit(move || {
            control::release(&owner, true);
            owner.state::<Plugins>().shutdown();
            owner.cleanup_before_exit();
            let pending = owner.state::<PendingUpdate>();
            pending.closed.store(true, Ordering::Relaxed);
        })
        .build()?
        .check()
        .await?;
    let version = update.as_ref().map(|update| update.version.clone());
    *app.state::<PendingUpdate>().found.lock() = update;
    Ok(version)
}

/// Downloads and installs the update found by the last check, then
/// restarts the app. On Windows the installer closes the app and starts it
/// again itself.
pub async fn install(app: &AppHandle) -> anyhow::Result<()> {
    let pending = app.state::<PendingUpdate>();
    let update = pending
        .found
        .lock()
        .clone()
        .context("no update to install")?;
    // The restart would leave the lamp without a firmware.
    ensure!(!firmware::running(app), "a lamp update is running");
    let status = app.state::<Published<UpdateStatus>>();
    let started = status.change(|s| {
        if !s.installing() {
            s.progress = Some(0);
            s.check.error = None;
        }
    });
    ensure!(started, "this update is already being installed");
    log::info!("app update to {}", update.version);
    let mut received: u64 = 0;
    let result = update
        .download_and_install(
            |chunk, total| {
                received += chunk as u64;
                if let Some(total) = total.filter(|&total| total > 0) {
                    let percent = (received * 100 / total).min(100) as u8;
                    status.change(|s| s.progress = Some(percent));
                }
            },
            || {},
        )
        .await;
    match result {
        Ok(()) => app.restart(),
        Err(error) => {
            let error = anyhow::Error::from(error);
            log::warn!("app update: {error:#}");
            // Windows refused the installer, but the app has already closed its plugins.
            if pending.closed.load(Ordering::Relaxed) {
                app.restart();
            }
            status.change(|s| {
                s.progress = None;
                s.check.error = Some(format!("{error:#}"));
            });
            Ok(())
        }
    }
}

/// Checks the app, the lamp and the plugins at start-up, then once a day while
/// the setting allows it. The first check waits for the network, unless
/// `at_once`. Debug builds skip them, because `tauri dev` would offer to
/// install the released app.
pub fn spawn_automatic_checks(app: AppHandle, at_once: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    async_runtime::spawn(async move {
        if !at_once {
            tokio::time::sleep(FIRST_CHECK_DELAY).await;
        }
        let mut plugins = Check::default();
        loop {
            if app.state::<Published<Settings>>().get().check_updates {
                if app.state::<Published<UpdateStatus>>().get().check.due() {
                    check(&app).await;
                }
                if app.state::<Published<FirmwareStatus>>().get().check.due() {
                    firmware::check(&app).await;
                }
                if plugins.due() {
                    let checked = catalog::check(&app).await;
                    plugins.end(checked.inspect_err(|e| log::warn!("{e:#}")));
                }
            }
            // An interval would catch up the ticks of a night asleep, all at once.
            tokio::time::sleep(TICK).await;
        }
    });
}
