// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The plugins: the folder `plugins` of the config folder of the app, where
//! each folder is a plugin, named by its id. A plugin comes disabled; the
//! user approves it in a question that lists what it can do, and approves it
//! again after any change of its files. The host reads the plugins, keeps
//! their settings and their states, runs their programs, serves their events
//! on the local server, and tells the control which integrations the lamp
//! can follow, their states and their alerts. The programs of the plugins
//! with the `lamp` capability get the state of the lamp and its presses.
//!
//! One task owns the host, and does the jobs of the app one after the other.

pub mod catalog;
pub mod host;
pub mod http;
pub mod lamp;
pub mod manifest;
pub mod process;
pub mod scan;
pub mod states;
pub mod view;

use std::fs;
use std::future::pending;
use std::io::{Read, Seek};
use std::time::Duration;

use anyhow::Context;
use tauri::async_runtime::{block_on, spawn};
use tauri::{AppHandle, Manager};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio::time::{Instant, sleep_until, timeout};

use crate::colors::Palette;
use crate::control::{self, ControlStatus};
use crate::i18n::Locale;
use crate::lamp::Lamp;
use crate::published::Published;
use crate::settings;
use host::{Folders, Host, Outbox};
use manifest::Reason;
use process::Feed;
use view::PluginView;

pub(crate) const EVENT_PLUGINS: &str = "plugins-changed";
/// Past this, the senders of events get a refusal, and the programs wait.
const QUEUE: usize = 256;
/// Longer than the grace of a program and the end of its tree.
const SHUTDOWN: Duration = Duration::from_secs(3);

type Job = Box<dyn FnOnce(&mut Host, &mut Outbox) + Send>;

pub struct Plugins {
    pub folders: Folders,
    jobs: mpsc::UnboundedSender<Job>,
    feed: Feed,
    /// The files of the plugins change one import or removal at a time.
    files: Mutex<()>,
}

impl Plugins {
    pub fn send(&self, job: impl FnOnce(&mut Host, &mut Outbox) + Send + 'static) {
        let _ = self.jobs.send(Box::new(job));
    }

    /// The answer of a job, once what the job left to do is done.
    pub async fn ask<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Host, &mut Outbox) -> T + Send + 'static,
    ) -> T {
        let (sender, answer) = oneshot::channel();
        self.send(move |host, outbox| {
            let value = job(host, outbox);
            outbox.answer = Some(Box::new(move || {
                let _ = sender.send(value);
            }));
        });
        answer.await.expect("the task lives as long as the app")
    }

    /// Imports a plugin in place of the one of the same id, whose program
    /// stops first. `reviewed` when the signed catalog gives the zip.
    pub async fn import(
        &self,
        zip: impl Read + Seek,
        reviewed: bool,
    ) -> Result<PluginView, Reason> {
        let _turn = self.files.lock().await;
        let unpacked = scan::unpack(zip, &self.folders.plugins)?;
        let reviewed = reviewed.then(|| unpacked.fingerprint()).transpose()?;
        let id = unpacked.id().to_owned();
        let held = id.clone();
        if let Some(ended) = self.ask(move |host, _| host.hold(&held)).await {
            ended.await;
        }
        let installed = unpacked.install();
        self.ask(move |host, outbox| {
            if let Err(reason) = installed {
                host.release(&id);
                return Err(reason);
            }
            host.replace(&id, reviewed, outbox);
            let plugin = host.plugins.get(&id).ok_or(Reason::Io)?;
            Ok(host.view(&id, plugin))
        })
        .await
    }

    /// Removes a plugin with its data and all that the app kept of it.
    pub async fn remove(&self, id: String) -> anyhow::Result<()> {
        let _turn = self.files.lock().await;
        let removed = id.clone();
        let ended = self.ask(move |host, outbox| host.remove(&removed, outbox));
        if let Some(ended) = ended.await? {
            ended.await;
        }
        let deleted = fs::remove_dir_all(self.folders.plugins.join(&id));
        if deleted.is_ok() {
            let _ = fs::remove_dir_all(self.folders.data.join(&id));
        }
        self.ask(move |host, _| host.release(&id)).await;
        deleted.context("delete the folder of the plugin")
    }

    /// A short press on the lid, for the programs that read the lamp.
    pub fn pressed(&self) {
        self.feed.press(lamp::TOUCH_LINE);
    }

    /// Waits on a thread of its own: the installer of an update calls it from
    /// a task, and a thread of the runtime may not wait on it.
    pub fn shutdown(&self) {
        std::thread::scope(|scope| {
            scope.spawn(|| {
                block_on(async {
                    let _ = timeout(SHUTDOWN, async {
                        for ended in self.ask(|host, _| host.close()).await {
                            ended.await;
                        }
                    })
                    .await;
                });
            });
        });
    }
}

struct Queues {
    jobs: mpsc::UnboundedReceiver<Job>,
    events: mpsc::Receiver<http::Event>,
    programs: mpsc::Receiver<(String, process::Event)>,
}

/// `saved` is the key `integrations` of the settings.
fn new(folders: Folders, saved: &serde_json::Value) -> (Plugins, Host, Queues) {
    let (sender, jobs) = mpsc::unbounded_channel();
    let (heard, events) = mpsc::channel(QUEUE);
    let (said, programs) = mpsc::channel(QUEUE);
    let feed = Feed::new(lamp::line(&lamp::Lamp::default()));
    let host = Host::new(folders.clone(), saved, heard, said, feed.clone());
    let plugins = Plugins {
        folders,
        jobs: sender,
        feed,
        files: Mutex::default(),
    };
    let queues = Queues {
        jobs,
        events,
        programs,
    };
    (plugins, host, queues)
}

pub fn start(app: &AppHandle) -> tauri::Result<()> {
    let paths = app.path();
    let local = paths.app_local_data_dir()?;
    // The secrets that apps up to 3.1 kept, which nothing reads.
    let _ = fs::remove_file(local.join("plugin-tokens.json"));
    let folders = Folders {
        plugins: paths.app_config_dir()?.join("plugins"),
        data: local.join("plugin-data"),
        logs: paths.app_log_dir()?.join("plugins"),
    };
    let (plugins, mut host, queues) = new(folders, &settings::load_integrations(app));
    host.palette = app.state::<Published<Palette>>().get();
    host.locale = app.state::<Published<Locale>>().get();
    plugins.send(|host, _| host.rescan());
    app.manage(plugins);
    let owner = app.clone();
    spawn(run(host, queues, move |outbox| carry_out(&owner, outbox)));
    Ok(())
}

async fn until(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => pending().await,
    }
}

/// `carry_out` does what each change leaves to do, and must not wait.
async fn run(mut host: Host, mut queues: Queues, carry_out: impl Fn(Outbox)) {
    let mut port = host.port_taken.subscribe();
    // The windows follow at the pace of the lamp: no program can flood them.
    let mut drawn = Instant::now();
    let mut redraw = None;
    loop {
        let mut outbox = Outbox::default();
        tokio::select! {
            Some(job) = queues.jobs.recv() => job(&mut host, &mut outbox),
            Some((id, note)) = queues.events.recv() => host.on_event(&id, note, &mut outbox),
            Some((id, event)) = queues.programs.recv() => {
                host.on_program(&id, event, &mut outbox);
            }
            () = until(host.next_expiry().map(Instant::from_std)) => {
                host.expire(std::time::Instant::now());
            }
            Ok(()) = port.changed() => {}
            () = until(redraw) => outbox.views = Some(host.views()),
        }
        if outbox.views.is_some() {
            drawn = Instant::now();
            redraw = None;
        } else {
            redraw.get_or_insert(drawn + control::INTEGRATION_SPACING);
            host.serve();
            host.offer(&mut outbox);
        }
        carry_out(outbox);
    }
}

fn carry_out(app: &AppHandle, outbox: Outbox) {
    for input in outbox.control {
        control::input(app, input);
    }
    if let Some(value) = outbox.save
        && let Err(error) = settings::save_integrations(app, value)
    {
        log::warn!("save the plugins: {error:#}");
    }
    if let Some(views) = outbox.views {
        app.state::<Published<Vec<PluginView>>>()
            .change(|known| *known = views);
    }
    if let Some(answer) = outbox.answer {
        answer();
    }
}

/// The programs that read the lamp get its state, but for a preview.
pub fn lamp_changed(app: &AppHandle) {
    let lamp = lamp::view(
        app.state::<Published<Lamp>>().get().state.as_ref(),
        &app.state::<Published<Palette>>().get(),
        app.state::<Published<Locale>>().get(),
        &app.state::<Published<ControlStatus>>().get(),
    );
    if let Some(lamp) = lamp {
        app.state::<Plugins>().feed.state(lamp::line(&lamp));
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Arc;

    use serde_json::{Value, json};
    use tempfile::TempDir;

    use super::host::tests::{folders, manifest};
    use super::*;

    /// The task over an empty folder, and the settings that it saved last.
    fn running(folder: &TempDir) -> (Plugins, Arc<parking_lot::Mutex<Value>>) {
        let (plugins, host, queues) = new(folders(folder.path()), &Value::Null);
        let saved = Arc::<parking_lot::Mutex<Value>>::default();
        let log = Arc::clone(&saved);
        spawn(run(host, queues, move |outbox| {
            if let Some(value) = outbox.save {
                *log.lock() = value;
            }
            if let Some(answer) = outbox.answer {
                answer();
            }
        }));
        (plugins, saved)
    }

    #[tokio::test]
    async fn a_plugin_comes_from_a_zip_file_and_leaves_with_its_data() {
        let folder = tempfile::tempdir().expect("folder");
        let (plugins, saved) = running(&folder);
        plugins.ask(|host, _| host.rescan()).await;
        let zip = |version: &str| {
            let mut manifest = manifest("timer", version);
            // Events would open the port of the app.
            manifest["events"] = Value::Null;
            Cursor::new(scan::tests::zip(&[("plugin.json", &manifest.to_string())]))
        };
        let first = plugins.import(zip("1.0.0"), true).await.expect("import");
        assert_eq!(first.status, view::PluginStatus::New);
        let files = first.fingerprint.expect("files");
        let approved = plugins.ask(move |host, outbox| host.approve("timer", &files, outbox));
        assert!(approved.await);
        let update = plugins.import(zip("1.1.0"), true).await.expect("import");
        assert!(update.enabled && update.summary.version == "1.1.0");
        // A zip file that the user picked asks again.
        let picked = plugins.import(zip("1.2.0"), false).await.expect("import");
        assert!(!picked.enabled && !picked.reviewed);

        let data = plugins.folders.data.join("timer");
        fs::create_dir_all(&data).expect("data");
        plugins.remove("timer".into()).await.expect("removed");
        assert!(!plugins.folders.plugins.join("timer").exists() && !data.exists());
        assert_eq!(*saved.lock(), json!({ "plugins": {} }));
    }

    /// As when the installer of an update quits the app.
    #[tokio::test]
    async fn a_task_can_stop_the_programs() {
        let folder = tempfile::tempdir().expect("folder");
        running(&folder).0.shutdown();
    }
}
