// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! Lamp firmware updates: the firmware on offer, looked for with the app updates, then
//! on request the download and signature check of one of them, the wait for the ROM
//! bootloader that BOOT and RESET start, the erase and the flash with wchisp, and the
//! check of the new version.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use disled_flash::firmware::{self as files, file_name, signature_name};
use disled_flash::wchisp::{self, Probe, Stage, Wchisp};
use parking_lot::Mutex;
use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::lamp::Lamp;
use crate::net::{MAX_SIGNATURE, fetch, get_at_most};
use crate::published::Published;
use crate::updates::{Check, UpdateStatus, run_check};

pub(crate) const EVENT_STATUS: &str = "firmware-status";

/// The published releases only, since GitHub hides the drafts from
/// anonymous callers.
const RELEASES_URL: &str = "https://api.github.com/repos/Oui-Dev/Disled/releases?per_page=100";
/// The next pages come from the answers, and must stay on the API.
const API: &str = "https://api.github.com/";
/// At 100 releases a page, the releases of every component for years. The
/// newest come first, so a longer list loses only old ones.
const MAX_PAGES: usize = 20;
const TAG_PREFIX: &str = "fw-v";
/// Where GitHub shows a release, followed by its version.
const RELEASE_PAGE: &str = "https://github.com/Oui-Dev/Disled/releases/tag/fw-v";

/// The firmware line this app drives: 3.x speaks protocol 3, the major of
/// the firmware being that of its protocol.
const LINE: u64 = disled_protocol::PROTOCOL_MAJOR as u64;

const LAMP_TIMEOUT: Duration = Duration::from_secs(60);
/// Far more than a release build of the firmware, in Intel HEX.
const MAX_HEX: usize = 1024 * 1024;

/// A firmware the app can install.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Release {
    version: Version,
    source: Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    /// The release build attached to a GitHub release, and its signature.
    GitHub { hex: String, signature: String },
    /// An unsigned local file, in development builds only.
    Local(PathBuf),
}

/// What matters here in an answer of the GitHub releases API.
#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// What GitHub publishes for this app: every signed 3.x, newest first,
/// never a pre-release.
fn offer(releases: &[GitHubRelease]) -> Vec<Release> {
    let mut offered: Vec<Release> = releases
        .iter()
        .filter_map(signed)
        .filter(|release| release.version.major == LINE)
        .collect();
    offered.sort_by(|a, b| b.version.cmp(&a.version));
    offered.dedup_by(|a, b| a.version == b.version);
    offered
}

/// A published firmware release whose release build is signed.
fn signed(release: &GitHubRelease) -> Option<Release> {
    if release.draft || release.prerelease {
        return None;
    }
    let version = Version::parse(release.tag_name.strip_prefix(TAG_PREFIX)?).ok()?;
    if !version.pre.is_empty() {
        return None;
    }
    let url = |name: String| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.clone())
    };
    let source = Source::GitHub {
        hex: url(file_name(&version))?,
        signature: url(signature_name(&version))?,
    };
    Some(Release { version, source })
}

/// The next page in the `Link` header of a GitHub answer, such as
/// `<https://api.github.com/repositories/1/releases?per_page=100&page=2>; rel="next"`.
fn next_page(link: &str) -> Option<String> {
    link.split(',').find_map(|part| {
        let (url, params) = part.split_once(';')?;
        let next = params
            .split(';')
            .any(|param| param.trim() == r#"rel="next""#);
        let url = url.trim().strip_prefix('<')?.strip_suffix('>')?;
        (next && url.starts_with(API)).then(|| url.to_owned())
    })
}

fn parse(version: &str) -> anyhow::Result<Version> {
    Version::parse(version).with_context(|| format!("{version} is not a firmware version"))
}

/// The release page of a firmware version on GitHub, built only from a
/// valid version, so that no window can open an address of its choice.
pub fn release_page(version: &str) -> anyhow::Result<String> {
    let version = parse(version)?;
    Ok(format!("{RELEASE_PAGE}{version}"))
}

/// Where a lamp update stands, as the windows show it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Flash {
    #[default]
    Idle,
    Downloading,
    /// Waiting for the ROM bootloader. The CH32V203 starts it only from a
    /// reset with BOOT held, so the user holds BOOT and presses RESET.
    WaitingForBootloader,
    /// On Windows, the bootloader needs the WinUSB driver, installed once
    /// with Zadig.
    DriverMissing,
    /// On Linux, the user may not open the bootloader, for lack of the udev
    /// rule.
    NoPermission,
    /// Several WCH bootloaders, so which one is the lamp is unknown.
    SeveralBootloaders,
    /// A WCH bootloader that is not a Disled lamp.
    OtherChip {
        chip: String,
    },
    /// Erasing the whole flash, then writing and checking the firmware.
    Flashing {
        stage: Stage,
    },
    /// Flashed, the lamp restarts.
    WaitingForLamp,
    Done {
        version: String,
    },
}

/// Why a lamp update stopped, which the windows word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Failure {
    NoRestart,
    OtherVersion { version: String },
    FlasherMissing,
    Other { detail: String },
}

/// What the windows show about firmware updates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FirmwareStatus {
    #[serde(flatten)]
    pub check: Check,
    /// The signed firmware 3.x, newest first. The update buttons install
    /// the first.
    pub versions: Vec<String>,
    /// The version the update installs, from its start until `dismiss`.
    pub target: Option<String>,
    /// The version the lamp ran before it, if one was connected.
    pub from: Option<String>,
    /// The step the update is at, or stopped at.
    pub flash: Flash,
    pub failure: Option<Failure>,
}

impl AsMut<Check> for FirmwareStatus {
    fn as_mut(&mut self) -> &mut Check {
        &mut self.check
    }
}

impl FirmwareStatus {
    /// An update is running.
    fn running(&self) -> bool {
        self.failure.is_none() && !matches!(self.flash, Flash::Idle | Flash::Done { .. })
    }

    /// The end of the app would now leave the lamp without a firmware.
    fn flashing(&self) -> bool {
        self.running() && matches!(self.flash, Flash::Flashing { .. })
    }

    /// Changes nothing while an update runs.
    fn begin(&mut self, version: &Version, from: Option<String>) {
        if !self.running() {
            self.target = Some(version.to_string());
            // After a failure the lamp is often gone, but what it ran is known.
            self.from = from.or(self.from.take());
            self.flash = Flash::Downloading;
            self.failure = None;
        }
    }

    fn end(&mut self, version: &Version, result: Result<(), Stop>) {
        match result {
            Ok(()) => {
                self.flash = Flash::Done {
                    version: version.to_string(),
                }
            }
            Err(Stop::Failed(failure)) => self.failure = Some(failure),
            Err(Stop::Cancelled) => self.forget(),
        }
    }

    fn forget(&mut self) {
        self.target = None;
        self.from = None;
        self.flash = Flash::Idle;
        self.failure = None;
    }
}

#[derive(Default)]
pub struct FirmwareState {
    /// The firmware found by the last check, kept for the install.
    releases: Mutex<Vec<Release>>,
    /// The user cancelled; honored while the update waits for the
    /// bootloader.
    cancel: AtomicBool,
}

fn change(app: &AppHandle, edit: impl FnOnce(&mut FirmwareStatus)) -> bool {
    app.state::<Published<FirmwareStatus>>().change(edit)
}

fn show(app: &AppHandle, flash: Flash) {
    let step = format!("{flash:?}");
    if change(app, |s| s.flash = flash) {
        log::info!("lamp update: {step}");
    }
}

/// In development builds, `DISLED_FIRMWARE_HEX=path/disled-fw-X.Y.Z.hex`
/// stands alone for the newest release, unsigned, to try an update with a
/// local build. Release builds ignore it.
fn local_release() -> Option<Release> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let path = PathBuf::from(std::env::var_os("DISLED_FIRMWARE_HEX")?);
    let version = files::version_of(path.file_name()?.to_str()?)?;
    Some(Release {
        version,
        source: Source::Local(path),
    })
}

/// wchisp next to the app executable, where the installers put it. Debug
/// builds fall back to the one on the PATH (`cargo install wchisp`).
fn flasher() -> Result<Wchisp, Stop> {
    let bundled = std::env::current_exe()
        .context("find the folder of the app")?
        .with_file_name(wchisp::PROGRAM);
    if bundled.is_file() {
        Ok(Wchisp::new(bundled))
    } else if cfg!(debug_assertions) {
        Ok(Wchisp::new(wchisp::PROGRAM))
    } else {
        Err(Stop::Failed(Failure::FlasherMissing))
    }
}

/// The releases on GitHub, from every page: the API mixes the releases of
/// every component, so that the oldest firmware 3.x leave the first page
/// one day.
async fn github_releases(app: &AppHandle) -> anyhow::Result<Vec<GitHubRelease>> {
    let mut releases = Vec::new();
    let mut url = RELEASES_URL.to_owned();
    for _ in 0..MAX_PAGES {
        let response = fetch(app, &url).await?;
        let next = response
            .headers()
            .get(reqwest::header::LINK)
            .and_then(|link| link.to_str().ok())
            .and_then(next_page);
        let body = response.bytes().await?;
        let page: Vec<GitHubRelease> =
            serde_json::from_slice(&body).context("unexpected answer from GitHub")?;
        releases.extend(page);
        match next {
            Some(next) => url = next,
            None => break,
        }
    }
    Ok(releases)
}

/// Looks for the firmware on offer on GitHub; the `firmware-status` events
/// bring the result.
pub async fn check(app: &AppHandle) {
    run_check(app, look(app), |status: &mut FirmwareStatus, result| {
        if let Some(versions) = status.check.end(result) {
            status.versions = versions;
        }
    })
    .await;
}

async fn look(app: &AppHandle) -> anyhow::Result<Vec<String>> {
    let releases = match local_release() {
        Some(release) => vec![release],
        None => offer(&github_releases(app).await?),
    };
    let versions = releases
        .iter()
        .map(|release| release.version.to_string())
        .collect();
    *app.state::<FirmwareState>().releases.lock() = releases;
    Ok(versions)
}

/// Downloads the release build, checks it and writes it to a file for
/// wchisp. A local test build is only opened, so that a wrong path stops the
/// update before the flash erases the lamp.
async fn download(app: &AppHandle, release: &Release) -> anyhow::Result<PathBuf> {
    let (hex, signature) = match &release.source {
        Source::Local(path) => {
            std::fs::File::open(path).with_context(|| path.display().to_string())?;
            return Ok(path.clone());
        }
        Source::GitHub { hex, signature } => (hex, signature),
    };
    let data = get_at_most(app, hex, MAX_HEX).await?;
    let signature = String::from_utf8(get_at_most(app, signature, MAX_SIGNATURE).await?)
        .context("the firmware signature is unreadable")?;
    files::verify(&data, &signature, &release.version).map_err(anyhow::Error::msg)?;
    let folder = app.path().app_cache_dir()?.join("firmware");
    std::fs::create_dir_all(&folder)?;
    let file = folder.join(file_name(&release.version));
    std::fs::write(&file, &data)?;
    Ok(file)
}

/// Why an update ended early.
#[derive(Debug)]
enum Stop {
    Cancelled,
    Failed(Failure),
}

impl From<anyhow::Error> for Stop {
    fn from(error: anyhow::Error) -> Self {
        format!("{error:#}").into()
    }
}

/// The errors of `disled-flash`.
impl From<String> for Stop {
    fn from(detail: String) -> Self {
        Stop::Failed(Failure::Other { detail })
    }
}

/// Updates the lamp with a version of the list, on its own thread.
pub fn install(app: &AppHandle, version: &str) -> anyhow::Result<()> {
    let state = app.state::<FirmwareState>();
    let wanted = parse(version)?;
    let release = state
        .releases
        .lock()
        .iter()
        .find(|release| release.version == wanted)
        .cloned()
        .with_context(|| format!("firmware {wanted} is not on offer: check for updates first"))?;
    // The restart of the app would cut the flash.
    ensure!(
        !app.state::<Published<UpdateStatus>>().get().installing(),
        "an update of the app is being installed"
    );
    let info = app.state::<Published<Lamp>>().get().info;
    let from = info.map(|info| info.firmware_version);
    // A second click goes to the update already running.
    if !change(app, |s| s.begin(&wanted, from)) {
        return Ok(());
    }
    state.cancel.store(false, Ordering::SeqCst);
    log::info!("lamp update to {wanted}");
    let owner = app.clone();
    let spawned = thread::Builder::new()
        .name("disled-firmware".into())
        .spawn(move || {
            let result = update(&owner, &release);
            match &result {
                Ok(()) => log::info!("lamp update done"),
                Err(stop) => log::warn!("lamp update: {stop:?}"),
            }
            change(&owner, |s| s.end(&release.version, result));
        });
    if let Err(error) = spawned {
        change(app, FirmwareStatus::forget);
        return Err(error.into());
    }
    Ok(())
}

/// An update is running.
pub fn running(app: &AppHandle) -> bool {
    app.state::<Published<FirmwareStatus>>().get().running()
}

pub fn flashing(app: &AppHandle) -> bool {
    app.state::<Published<FirmwareStatus>>().get().flashing()
}

/// Stops an update that waits for the bootloader.
pub fn cancel(app: &AppHandle) {
    app.state::<FirmwareState>()
        .cancel
        .store(true, Ordering::SeqCst);
}

pub fn dismiss(app: &AppHandle) {
    change(app, |s| {
        if !s.running() {
            s.forget();
        }
    });
}

/// The update itself; returns once the lamp runs the new firmware.
fn update(app: &AppHandle, release: &Release) -> Result<(), Stop> {
    let flasher = flasher()?;
    let file = tauri::async_runtime::block_on(download(app, release))?;

    wait_for_bootloader(app, &flasher)?;
    flasher.flash(&file, |stage| show(app, Flash::Flashing { stage }))?;

    show(app, Flash::WaitingForLamp);
    let lamp = app.state::<Published<Lamp>>();
    let since = Instant::now();
    loop {
        if let Some(info) = lamp.get().info {
            let [major, minor, patch] = info.firmware.map(u64::from);
            return if Version::new(major, minor, patch) == release.version {
                Ok(())
            } else {
                Err(Stop::Failed(Failure::OtherVersion {
                    version: info.firmware_version,
                }))
            };
        }
        if since.elapsed() > LAMP_TIMEOUT {
            return Err(Stop::Failed(Failure::NoRestart));
        }
        thread::sleep(Duration::from_millis(250));
    }
}

/// Waits until the lamp's bootloader can be flashed, showing what holds it
/// up, unless the user cancels.
fn wait_for_bootloader(app: &AppHandle, flasher: &Wchisp) -> Result<(), Stop> {
    let state = app.state::<FirmwareState>();
    show(app, Flash::WaitingForBootloader);
    let chip = flasher.wait_for_bootloader(
        || state.cancel.load(Ordering::SeqCst),
        |probe| show(app, flash_of(probe)),
    )?;
    chip.map(|_| ()).ok_or(Stop::Cancelled)
}

/// For a probe that did not find the bootloader of the lamp.
fn flash_of(probe: &Probe) -> Flash {
    match probe {
        Probe::Nothing => Flash::WaitingForBootloader,
        Probe::Ready(chip) => Flash::OtherChip { chip: chip.clone() },
        Probe::Several => Flash::SeveralBootloaders,
        Probe::DriverMissing => Flash::DriverMissing,
        Probe::NoPermission => Flash::NoPermission,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn release(tag: &str, files: &[&str]) -> GitHubRelease {
        let url = |name| format!("https://example.com/{tag}/{name}");
        let assets: Vec<_> = files
            .iter()
            .map(|name| json!({ "name": name, "browser_download_url": url(name) }))
            .collect();
        let answer =
            json!({ "tag_name": tag, "draft": false, "prerelease": false, "assets": assets });
        serde_json::from_value(answer).expect("a release")
    }

    fn signed(version: &str) -> GitHubRelease {
        let hex = format!("disled-fw-{version}.hex");
        release(&format!("fw-v{version}"), &[&hex, &format!("{hex}.sig")])
    }

    #[test]
    fn every_signed_3x_newest_first() {
        let releases = [
            release("app-v3.0.0", &["Disled_3.0.0_x64-setup.exe", "latest.json"]),
            signed("3.0.0"),
            signed("2.2.1"),
            signed("3.10.0"),
            signed("3.9.0"),
            signed("3.2.0-rc.1"),
            GitHubRelease {
                prerelease: true,
                ..signed("3.3.0")
            },
            GitHubRelease {
                draft: true,
                ..signed("3.4.0")
            },
            release("fw-v3.5.0", &["disled-fw-3.5.0.hex", "SHA256SUMS"]),
            // A firmware this app cannot drive.
            signed("4.0.0"),
        ];
        let offered = offer(&releases);
        let versions: Vec<String> = offered.iter().map(|r| r.version.to_string()).collect();
        assert_eq!(versions, ["3.10.0", "3.9.0", "3.0.0"]);
        assert_eq!(
            offered[0].source,
            Source::GitHub {
                hex: "https://example.com/fw-v3.10.0/disled-fw-3.10.0.hex".into(),
                signature: "https://example.com/fw-v3.10.0/disled-fw-3.10.0.hex.sig".into(),
            }
        );
    }

    #[test]
    fn the_next_page_stays_on_the_api() {
        let previous = r#"<https://api.github.com/releases?page=1>; rel="prev""#;
        let next = r#"<https://api.github.com/releases?page=3>; rel="next""#;
        assert_eq!(
            next_page(&format!("{previous}, {next}")).as_deref(),
            Some("https://api.github.com/releases?page=3")
        );
        assert_eq!(next_page(previous), None);
        let elsewhere = r#"<https://example.com/releases?page=3>; rel="next""#;
        assert_eq!(next_page(elsewhere), None);
    }

    #[test]
    fn one_update_runs_at_a_time_and_only_its_flash_holds_the_app() {
        let version = Version::new(3, 1, 0);
        let mut status = FirmwareStatus::default();
        assert!(!status.running());
        status.begin(&version, None);
        let stage = Stage::Erasing;
        for (flash, flashing) in [
            (Flash::Downloading, false),
            (Flash::WaitingForBootloader, false),
            (Flash::WaitingForLamp, false),
            (Flash::Flashing { stage }, true),
        ] {
            status.flash = flash;
            assert!(status.running());
            assert_eq!(status.flashing(), flashing, "{:?}", status.flash);
            let before = status.clone();
            status.begin(&Version::new(3, 0, 0), None);
            assert_eq!(status, before, "a second click");
        }
        let failed = Stop::Failed(Failure::NoRestart);
        for result in [Ok(()), Err(Stop::Cancelled), Err(failed)] {
            let mut ended = status.clone();
            ended.end(&version, result);
            assert!(!ended.running() && !ended.flashing(), "{ended:?}");
            ended.begin(&version, None);
            assert!(ended.running(), "another try: {ended:?}");
        }
    }

    #[test]
    fn release_pages_take_only_a_version() {
        assert_eq!(
            release_page("2.1.0").expect("a page"),
            "https://github.com/Oui-Dev/Disled/releases/tag/fw-v2.1.0"
        );
        for address in ["2.1.0/../../../evil", "https://example.com", "", "2.1"] {
            assert!(release_page(address).is_err(), "{address}");
        }
    }
}
