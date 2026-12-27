// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The host of the plugins: what it keeps of each plugin, and the rules of
//! their approvals, their states and their programs. A change leaves what
//! the app must do in an outbox, so the rules run without the app, as in
//! the tests. Its fields are open to the glue and the views of the module.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::ensure;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::async_runtime::JoinHandle;
use tokio::sync::{mpsc, watch};

use super::catalog::Offer;
use super::manifest::{self, Manifest, Note, Reason, Refusal, State};
use super::process::{self, Event, Feed, Notification, Program, ProgramStatus, Spec, Timing};
use super::states::{DEFAULT_KEY, Keys};
use super::view::{PluginSummary, PluginView};
use super::{http, scan};
use crate::colors::{LampColor, Palette};
use crate::control::{Input, Integration, IntegrationState};
use crate::i18n::Locale;
use crate::updates;

/// What the app keeps of a plugin.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Entry {
    /// The fingerprint that the user approved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) approved: Option<String>,
    #[serde(default)]
    pub(super) enabled: bool,
    /// The fingerprint of the files that the signed catalog gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) reviewed: Option<String>,
    /// The slot that the user picked for each state.
    #[serde(default)]
    pub(super) colors: BTreeMap<String, u8>,
    /// The digest of the installation note that the user followed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) linked: Option<String>,
}

/// Reads the key `integrations` of the settings field by field: a damaged
/// entry leaves alone.
fn entries(saved: &Value) -> BTreeMap<String, Entry> {
    saved
        .get("plugins")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(id, _)| manifest::valid_id(id))
        .filter_map(|(id, entry)| Some((id.clone(), serde_json::from_value(entry.clone()).ok()?)))
        .collect()
}

/// A plugin as the host knows it.
pub(super) struct Plugin {
    pub(super) manifest: Result<Arc<Manifest>, Reason>,
    pub(super) fingerprint: Option<String>,
    /// The digest of its installation note.
    pub(super) note: Option<String>,
    keys: Keys,
    /// The state on show, and since when.
    shown: Option<(String, u64)>,
    /// When the last event came.
    pub(super) heard: Option<u64>,
    pub(super) program: Option<ProgramStatus>,
}

impl Plugin {
    fn read(folder: &Path, cache: &mut scan::Cache) -> Self {
        let read = manifest::read(folder)
            .and_then(|manifest| Ok((scan::fingerprint(folder, cache)?, Arc::new(manifest))));
        let (manifest, fingerprint) = match read {
            Ok((fingerprint, manifest)) => (Ok(manifest), Some(fingerprint)),
            Err(reason) => (Err(reason), None),
        };
        let note = manifest.as_ref().ok().and_then(|read| read.note.as_ref());
        Self {
            note: note.map(Note::digest),
            manifest,
            fingerprint,
            keys: Keys::default(),
            shown: None,
            heard: None,
            program: None,
        }
    }
}

/// What a change leaves to do, in this order.
#[derive(Default)]
pub struct Outbox {
    pub(super) control: Vec<Input>,
    pub(super) save: Option<Value>,
    pub(super) views: Option<Vec<PluginView>>,
    pub(super) answer: Option<Box<dyn FnOnce() + Send>>,
}

#[derive(Debug, Clone)]
pub struct Folders {
    pub plugins: PathBuf,
    pub data: PathBuf,
    pub logs: PathBuf,
}

impl Folders {
    pub fn log(&self, id: &str) -> PathBuf {
        self.logs.join(format!("{id}.log"))
    }
}

pub struct Host {
    pub(super) folders: Folders,
    pub(super) palette: Palette,
    pub locale: Locale,
    pub(super) entries: BTreeMap<String, Entry>,
    pub(super) plugins: BTreeMap<String, Plugin>,
    pub(super) offers: Vec<Offer>,
    cache: scan::Cache,
    /// Their files are being replaced or deleted: nothing reads or runs them.
    held: HashSet<String>,
    /// Those that are stopping too: a plugin never runs two.
    programs: HashMap<String, Program>,
    hooks: http::Hooks,
    server: Option<JoinHandle<()>>,
    pub(super) port_taken: watch::Sender<bool>,
    events: mpsc::Sender<http::Event>,
    program_events: process::Events,
    feed: Feed,
}

impl Host {
    pub(super) fn new(
        folders: Folders,
        saved: &Value,
        events: mpsc::Sender<http::Event>,
        program_events: process::Events,
        feed: Feed,
    ) -> Self {
        Self {
            folders,
            palette: Palette::default(),
            locale: Locale::default(),
            entries: entries(saved),
            plugins: BTreeMap::new(),
            offers: Vec::new(),
            cache: scan::Cache::default(),
            held: HashSet::new(),
            programs: HashMap::new(),
            hooks: Arc::default(),
            server: None,
            port_taken: watch::Sender::default(),
            events,
            program_events,
            feed,
        }
    }

    pub(super) fn entry(&mut self, id: &str) -> &mut Entry {
        self.entries.entry(id.to_owned()).or_default()
    }

    pub(super) fn language(&self) -> &'static str {
        match self.locale {
            Locale::Fr => "fr",
            Locale::En => "en",
        }
    }

    /// A plugin the user approved as it is now.
    pub(super) fn approved(&self, id: &str) -> bool {
        let files = self
            .plugins
            .get(id)
            .and_then(|plugin| plugin.fingerprint.as_ref());
        let entry = self.entries.get(id);
        files.is_some() && entry.and_then(|entry| entry.approved.as_ref()) == files
    }

    pub(super) fn active(&self, id: &str) -> bool {
        self.approved(id)
            && self.entries[id].enabled
            && !self.manifest(id).is_some_and(Manifest::is_foreign)
    }

    pub(super) fn manifest(&self, id: &str) -> Option<&Manifest> {
        self.plugins
            .get(id)
            .and_then(|plugin| plugin.manifest.as_deref().ok())
    }

    /// The color of a state: the one the user picked while it exists, the
    /// one of the plugin otherwise.
    pub(super) fn color(&self, id: &str, state: &str) -> Option<LampColor> {
        let default = self.manifest(id)?.state(state)?.color;
        let picked = self
            .entries
            .get(id)
            .and_then(|entry| entry.colors.get(state))
            .copied()
            .filter(|slot| self.palette.defines(*slot));
        Some(picked.map_or(default, LampColor::Slot))
    }

    /// Reads the folder again: new plugins, changed ones, gone ones. The
    /// programs of the files that changed or left stop, and those of the
    /// active plugins start, but for those that failed.
    pub fn rescan(&mut self) {
        let _ = std::fs::create_dir_all(&self.folders.plugins);
        let mut known = std::mem::take(&mut self.plugins);
        let folders = std::fs::read_dir(&self.folders.plugins).into_iter();
        for folder in folders.flatten().flatten() {
            let id = folder.file_name().to_string_lossy().into_owned();
            // Imports under way start with a dot.
            if id.starts_with('.') || self.held.contains(&id) || !folder.path().is_dir() {
                continue;
            }
            let mut plugin = Plugin::read(&folder.path(), &mut self.cache);
            if let Some(former) = known.remove(&id) {
                if former.fingerprint.is_some() && former.fingerprint == plugin.fingerprint {
                    plugin = former;
                } else {
                    self.stop(&id);
                }
            }
            self.plugins.insert(id, plugin);
        }
        for (id, plugin) in known {
            if self.held.contains(&id) {
                self.plugins.insert(id, plugin);
            } else {
                self.stop(&id);
            }
        }
        let ids: Vec<String> = self.plugins.keys().cloned().collect();
        for id in ids {
            let failed = matches!(
                self.plugins[&id].program,
                Some(ProgramStatus::Failed { .. })
            );
            if !failed {
                self.start(&id);
            }
        }
    }

    /// Does nothing before the end of a former program, which calls it again.
    fn start(&mut self, id: &str) {
        if !self.active(id) || self.held.contains(id) || self.programs.contains_key(id) {
            return;
        }
        let Some(manifest) = self.manifest(id) else {
            return;
        };
        let Some(command) = manifest.command() else {
            return;
        };
        let spec = Spec {
            id: id.to_owned(),
            command: command.to_vec(),
            folder: self.folders.plugins.join(id),
            data: self.folders.data.join(id),
            language: self.language().into(),
            log: self.folders.log(id),
        };
        let feed = manifest.capabilities().lamp.then(|| self.feed.clone());
        let events = self.program_events.clone();
        let program = Program::start(spec, Timing::default(), feed, events);
        self.programs.insert(id.to_owned(), program);
    }

    fn stop(&mut self, id: &str) {
        if let Some(program) = self.programs.get_mut(id) {
            program.stop();
        }
    }

    /// Stops the program, and forgets what the plugin said.
    fn halt(&mut self, id: &str) {
        self.stop(id);
        if let Some(plugin) = self.plugins.get_mut(id) {
            plugin.program = None;
            plugin.keys.reset();
            plugin.shown = None;
            plugin.heard = None;
        }
    }

    /// The files of a plugin are about to change: nothing reads or runs them
    /// until `release`. Returns the end of its program, to wait for.
    pub(super) fn hold(&mut self, id: &str) -> Option<impl Future<Output = ()> + Send + use<>> {
        self.held.insert(id.to_owned());
        self.halt(id);
        self.programs.get(id).map(Program::ended)
    }

    pub(super) fn release(&mut self, id: &str) {
        self.held.remove(id);
        self.cache.forget(&self.folders.plugins.join(id));
        self.rescan();
    }

    /// New files are in place. `reviewed` is their fingerprint when the signed
    /// catalog gave them: a plugin that is on stays on if they ask for no more.
    pub(super) fn replace(&mut self, id: &str, reviewed: Option<String>, outbox: &mut Outbox) {
        let former = self.plugins.get(id).filter(|_| self.active(id));
        let former = former.and_then(|plugin| plugin.manifest.clone().ok());
        self.release(id);
        self.entry(id).reviewed.clone_from(&reviewed);
        self.save(outbox);
        if let Some(files) = reviewed
            && let Some(former) = former
            && let Some(manifest) = self.manifest(id)
            && manifest.asks_no_more_than(&former)
        {
            self.approve(id, &files, outbox);
        }
    }

    /// Holds every plugin, for good. Returns the ends of their programs.
    pub(super) fn close(&mut self) -> Vec<impl Future<Output = ()> + Send + use<>> {
        let ids: Vec<String> = self.plugins.keys().cloned().collect();
        for id in ids {
            self.hold(&id);
        }
        self.programs.values().map(Program::ended).collect()
    }

    /// Whatever became of its files, the hooks pasted for a plugin still call.
    /// An app that ends holds every plugin, which leaves the port to the next.
    fn serves(&self) -> bool {
        self.plugins.iter().any(|(id, plugin)| {
            let entry = self.entries.get(id);
            !self.held.contains(id)
                && entry.is_some_and(|entry| entry.approved.is_some())
                && match &plugin.manifest {
                    Ok(manifest) => manifest.events.is_some(),
                    Err(reason) => reason.is_outdated(),
                }
        })
    }

    pub(super) fn serve(&mut self) {
        let hooks: HashMap<String, http::Hook> = self
            .plugins
            .iter()
            .filter(|(id, _)| self.approved(id))
            .filter_map(|(id, plugin)| {
                let manifest = plugin.manifest.as_ref().ok()?;
                manifest.events.as_ref()?;
                let hook = http::Hook {
                    manifest: Arc::clone(manifest),
                    enabled: self.active(id),
                };
                Some((id.clone(), hook))
            })
            .collect();
        *self.hooks.write() = hooks;
        let wanted = self.serves();
        if wanted && self.server.is_none() {
            let router = http::router(Arc::clone(&self.hooks), self.events.clone());
            let server = http::serve(router, self.port_taken.clone());
            self.server = Some(tauri::async_runtime::spawn(server));
        } else if !wanted && let Some(server) = self.server.take() {
            server.abort();
            self.port_taken.send_replace(false);
        }
    }

    pub(super) fn save(&self, outbox: &mut Outbox) {
        outbox.save = Some(serde_json::json!({ "plugins": self.entries }));
    }

    /// All of them each time, before what else the change asks of the control.
    pub(super) fn offer(&self, outbox: &mut Outbox) {
        let integrations = self
            .plugins
            .iter()
            .filter(|(id, plugin)| self.followable(id, plugin))
            .map(|(id, plugin)| {
                let PluginSummary { id, name, icon, .. } = self.summary(id, plugin);
                Integration {
                    state: self.integration_state(&id, plugin),
                    problem: self.status(&id, plugin).problem(),
                    id,
                    name,
                    icon,
                }
            })
            .collect();
        outbox.control.insert(0, Input::Integrations(integrations));
    }

    /// An active plugin with states, or one that was on and needs an update.
    fn followable(&self, id: &str, plugin: &Plugin) -> bool {
        match &plugin.manifest {
            Ok(manifest) => self.active(id) && manifest.capabilities().color,
            Err(reason) => {
                let entry = self.entries.get(id);
                reason.is_outdated()
                    && entry.is_some_and(|entry| entry.approved.is_some() && entry.enabled)
            }
        }
    }

    fn integration_state(&self, id: &str, plugin: &Plugin) -> Option<IntegrationState> {
        let (state, since) = plugin.shown.as_ref()?;
        let manifest = plugin.manifest.as_ref().ok()?;
        Some(IntegrationState {
            label: manifest
                .state(state)?
                .label
                .get(self.language())
                .to_string(),
            color: self.color(id, state)?,
            since: *since,
        })
    }

    /// Updates the state on show of a plugin, after its keys changed.
    fn refresh(&mut self, id: &str) {
        let Some(plugin) = self.plugins.get_mut(id) else {
            return;
        };
        let Ok(manifest) = plugin.manifest.as_ref() else {
            return;
        };
        let current = plugin.keys.current(manifest).map(str::to_owned);
        let same = plugin.shown.as_ref().map(|(state, _)| state) == current.as_ref();
        if !same {
            plugin.shown = current.map(|state| (state, updates::now()));
        }
    }

    /// The approval of the files as they are now, for the fingerprint that
    /// the question showed; false when they changed since.
    pub fn approve(&mut self, id: &str, fingerprint: &str, outbox: &mut Outbox) -> bool {
        self.rescan();
        let files = self
            .plugins
            .get(id)
            .and_then(|plugin| plugin.fingerprint.as_deref());
        if files != Some(fingerprint) {
            return false;
        }
        let entry = self.entry(id);
        let first = entry.approved.replace(fingerprint.to_owned()).is_none();
        entry.enabled = true;
        self.save(outbox);
        self.start(id);
        let colors = |manifest: &Manifest| manifest.capabilities().color;
        if first && self.manifest(id).is_some_and(colors) {
            outbox.control.push(Input::Follow(Some(id.to_owned())));
        }
        true
    }

    /// Turns a plugin on or off. On wants the approval of its files as they
    /// are. Off forgets its states.
    pub fn set_enabled(
        &mut self,
        id: &str,
        enabled: bool,
        outbox: &mut Outbox,
    ) -> anyhow::Result<()> {
        self.rescan();
        ensure!(self.plugins.contains_key(id), "no plugin {id}");
        ensure!(!enabled || self.approved(id), "{id} needs an approval");
        self.entry(id).enabled = enabled;
        self.save(outbox);
        if !enabled {
            self.halt(id);
        }
        self.start(id);
        Ok(())
    }

    pub fn restart(&mut self, id: &str) -> anyhow::Result<()> {
        ensure!(self.active(id), "{id} is not on");
        self.halt(id);
        self.start(id);
        Ok(())
    }

    /// The color of a state of a plugin, built in or in the palette, or the
    /// one of the plugin again, for no `slot`.
    pub fn set_color(
        &mut self,
        id: &str,
        state: &str,
        slot: Option<u8>,
        outbox: &mut Outbox,
    ) -> anyhow::Result<()> {
        ensure!(
            slot.is_none_or(|slot| self.palette.defines(slot)),
            "no such color"
        );
        let known = self
            .manifest(id)
            .and_then(|manifest| manifest.state(state))
            .is_some();
        ensure!(known, "no state {state} of {id}");
        let colors = &mut self.entry(id).colors;
        match slot {
            Some(slot) => colors.insert(state.to_owned(), slot),
            None => colors.remove(state),
        };
        self.save(outbox);
        Ok(())
    }

    /// A state forgets a color that left: another one may take its slot.
    pub fn set_palette(&mut self, palette: Palette, outbox: &mut Outbox) {
        let mut left = false;
        for entry in self.entries.values_mut() {
            let before = entry.colors.len();
            entry.colors.retain(|_, slot| palette.defines(*slot));
            left |= entry.colors.len() != before;
        }
        self.palette = palette;
        if left {
            self.save(outbox);
        }
    }

    /// Forgets a plugin, and holds its id until its folder is deleted.
    pub(super) fn remove(
        &mut self,
        id: &str,
        outbox: &mut Outbox,
    ) -> anyhow::Result<Option<impl Future<Output = ()> + Send + use<>>> {
        // A folder the scan found, unreadable ones too: a plain name, never
        // a path, since the scan takes the names of the folder's entries.
        ensure!(self.plugins.contains_key(id), "no plugin {id}");
        let ended = self.hold(id);
        self.plugins.remove(id);
        self.entries.remove(id);
        self.save(outbox);
        outbox.control.push(Input::Forget(id.to_owned()));
        Ok(ended)
    }

    /// An event of the local server, which checked it.
    pub(super) fn on_event(&mut self, id: &str, note: Notification, outbox: &mut Outbox) {
        if self.active(id) {
            let _ = self.on_note(id, note, outbox);
        }
    }

    pub(super) fn on_program(&mut self, id: &str, event: Event, outbox: &mut Outbox) {
        match event {
            Event::Ended => {
                self.programs.remove(id);
                // Turned on or started again while it was stopping.
                if self
                    .plugins
                    .get(id)
                    .is_some_and(|plugin| plugin.program.is_none())
                {
                    self.start(id);
                }
            }
            // What a program says once it was asked to stop counts no more.
            _ if self.programs.get(id).is_none_or(Program::stopping) => {}
            Event::Note(note) => {
                if let Err(reason) = self.on_note(id, note, outbox)
                    && let Some(program) = self.programs.get(id)
                {
                    program.refuse(&reason.to_string());
                }
            }
            Event::Status(status) => self.on_status(id, status),
        }
    }

    fn on_note(
        &mut self,
        id: &str,
        note: Notification,
        outbox: &mut Outbox,
    ) -> Result<(), Refusal> {
        let Some(plugin) = self.plugins.get_mut(id) else {
            return Ok(());
        };
        let Ok(manifest) = &plugin.manifest else {
            return Ok(());
        };
        manifest.allows(&note)?;
        let alert = match note {
            Notification::State { state, key, alert } => {
                let key = key.as_deref().unwrap_or(DEFAULT_KEY);
                let ttl = manifest.state(&state).and_then(State::ttl);
                plugin.keys.set(key, &state, ttl, Instant::now()) && alert
            }
            Notification::Clear { key } => {
                plugin.keys.clear(key.as_deref());
                false
            }
            Notification::Alert => true,
        };
        plugin.heard = Some(updates::now());
        let note = plugin.note.clone();
        if note.is_some() && self.entry(id).linked != note {
            self.entry(id).linked = note;
            self.save(outbox);
        }
        self.refresh(id);
        if alert {
            outbox.control.push(Input::Alert {
                plugin: id.to_owned(),
            });
        }
        Ok(())
    }

    /// How a program fares. One that stopped loses its states.
    fn on_status(&mut self, id: &str, status: ProgramStatus) {
        if let Some(plugin) = self.plugins.get_mut(id) {
            if status != ProgramStatus::Running {
                plugin.keys.reset();
            }
            plugin.program = Some(status);
        }
        self.refresh(id);
    }

    pub(super) fn next_expiry(&self) -> Option<Instant> {
        self.plugins
            .values()
            .filter_map(|plugin| plugin.keys.next_expiry())
            .min()
    }

    /// The keys whose time ran out leave, and their plugins show what is
    /// left.
    pub(super) fn expire(&mut self, now: Instant) {
        let ids: Vec<String> = self.plugins.keys().cloned().collect();
        for id in ids {
            let expired = self
                .plugins
                .get_mut(&id)
                .is_some_and(|plugin| plugin.keys.expire(now));
            if expired {
                self.refresh(&id);
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::plugins::scan::tests::write;
    use serde_json::json;

    pub(in crate::plugins) fn folders(folder: &Path) -> Folders {
        Folders {
            plugins: folder.join("plugins"),
            data: folder.join("data"),
            logs: folder.join("logs"),
        }
    }

    pub(in crate::plugins) fn host(folder: &Path) -> Host {
        crate::plugins::new(folders(folder), &Value::Null).1
    }

    /// A plugin with a state, events and a program that is nowhere.
    pub(in crate::plugins) fn manifest(id: &str, version: &str) -> Value {
        json!({
            "api": 3, "id": id, "name": id, "version": version, "author": "test",
            "description": "A test plugin.", "capabilities": ["alert"],
            "states": [{ "id": "work", "label": "Work", "color": "red" }],
            "events": { "from": "Test" },
            "run": { "default": ["bin/run"] }
        })
    }

    pub(in crate::plugins) fn add(host: &Host, manifest: &Value) {
        let id = manifest["id"].as_str().expect("id");
        let folder = host.folders.plugins.join(id);
        write(&folder.join(manifest::FILE), &manifest.to_string());
    }

    fn fingerprint(host: &Host) -> String {
        let files = &host.plugins["timer"].fingerprint;
        files.clone().expect("fingerprint")
    }

    fn approve(host: &mut Host) {
        host.rescan();
        let files = fingerprint(host);
        assert!(host.approve("timer", &files, &mut Outbox::default()));
    }

    /// A host with the plugin `timer`, approved.
    fn with_timer(folder: &Path) -> Host {
        let mut host = host(folder);
        add(&host, &manifest("timer", "1.0.0"));
        approve(&mut host);
        host
    }

    #[test]
    fn the_saved_key_reads_field_by_field() {
        let entries = entries(&json!({
            "schema": 1,
            "plugins": {
                "claude-code": { "approved": "9f2c", "enabled": true, "colors": { "working": 2 }, "installed": true },
                "broken": { "enabled": "yes" },
                "../evil": { "enabled": true }
            }
        }));
        assert_eq!(entries.len(), 1);
        let entry = &entries["claude-code"];
        assert_eq!(entry.approved.as_deref(), Some("9f2c"));
        assert_eq!(entry.colors.get("working"), Some(&2));
    }

    #[test]
    fn an_approval_is_for_the_files_that_the_question_showed() {
        let folder = tempfile::tempdir().expect("folder");
        let mut host = host(folder.path());
        let mut outbox = Outbox::default();
        add(&host, &manifest("timer", "1.0.0"));
        write(&host.folders.plugins.join("broken/plugin.json"), "{}");
        host.rescan();
        let shown = fingerprint(&host);
        // A file changes while the question is open.
        write(&host.folders.plugins.join("timer/index.js"), "changed");
        assert!(!host.approve("timer", &shown, &mut outbox));
        assert!(host.set_enabled("timer", true, &mut outbox).is_err());
        assert!(!host.active("timer") && !host.active("broken"));
        assert!(!host.serves() && host.programs.is_empty());
        approve(&mut host);
        assert!(host.active("timer") && host.serves());
        // Made for app 3.1: the hooks that its user pasted still call.
        let mut former = manifest("timer", "1.0.0");
        former["api"] = json!(2);
        add(&host, &former);
        host.rescan();
        assert!(!host.active("timer") && host.serves());
    }

    #[test]
    fn a_changed_file_turns_the_plugin_off_until_it_is_undone() {
        let folder = tempfile::tempdir().expect("folder");
        let mut host = with_timer(folder.path());
        let added = host.folders.plugins.join("timer/index.js");
        write(&added, "added");
        host.rescan();
        assert!(!host.active("timer") && host.programs["timer"].stopping());
        std::fs::remove_file(&added).expect("undo");
        host.rescan();
        assert!(host.active("timer"));
    }

    #[test]
    fn an_update_of_the_catalog_that_asks_for_nothing_more_stays_on() {
        for (field, value, on, stays) in [
            ("name", json!("Timer"), true, true),
            ("run", json!({ "default": ["bin/other"] }), true, false),
            ("capabilities", json!(["alert", "lamp"]), true, false),
            // Turned off by the user: the update leaves it off.
            ("name", json!("Timer"), false, false),
        ] {
            let folder = tempfile::tempdir().expect("folder");
            let mut host = with_timer(folder.path());
            host.set_enabled("timer", on, &mut Outbox::default())
                .expect("switch");
            let timer = host.folders.plugins.join("timer");
            // Until the user approves, the next one waits too.
            for version in ["1.1.0", "1.2.0"] {
                let _ = host.hold("timer");
                let mut update = manifest("timer", version);
                update[field] = value.clone();
                add(&host, &update);
                let files = scan::fingerprint(&timer, &mut scan::Cache::default());
                let files = files.expect("fingerprint");
                let mut outbox = Outbox::default();
                host.replace("timer", Some(files), &mut outbox);
                let view = host.view("timer", &host.plugins["timer"]);
                assert_eq!(view.enabled, stays, "{field} {version}");
                assert!(view.reviewed);
                assert_eq!(outbox.control, [], "the mode stays");
            }
            // Changed since: not the files that the catalog reviewed.
            write(&timer.join("index.js"), "changed");
            host.rescan();
            assert!(!host.view("timer", &host.plugins["timer"]).reviewed);
        }
    }

    #[test]
    fn a_plugin_never_runs_two_programs_nor_one_while_its_files_change() {
        let folder = tempfile::tempdir().expect("folder");
        let mut host = with_timer(folder.path());
        let mut outbox = Outbox::default();
        let runs = |host: &Host| {
            let program = host.programs.get("timer");
            program.is_some_and(|program| !program.stopping())
        };
        assert!(runs(&host));
        host.set_enabled("timer", false, &mut outbox).expect("off");
        host.set_enabled("timer", true, &mut outbox).expect("on");
        assert!(!runs(&host), "the former one is still stopping");
        host.on_program("timer", Event::Ended, &mut outbox);
        assert!(runs(&host));
        host.set_enabled("timer", false, &mut outbox).expect("off");
        host.on_program("timer", Event::Ended, &mut outbox);
        assert!(!host.active("timer") && !runs(&host));
        host.set_enabled("timer", true, &mut outbox).expect("on");

        assert!(host.hold("timer").is_some());
        host.on_program("timer", Event::Ended, &mut outbox);
        host.rescan();
        assert!(!runs(&host));
        host.release("timer");
        assert!(runs(&host));
        host.close();
        assert!(!runs(&host), "the app ends");
    }

    #[test]
    fn a_program_does_only_what_its_manifest_allows() {
        let folder = tempfile::tempdir().expect("folder");
        let mut host = host(folder.path());
        let mut outbox = Outbox::default();
        let mut quiet = manifest("timer", "1.0.0");
        quiet["capabilities"] = json!([]);
        add(&host, &quiet);
        approve(&mut host);
        let state = |state: &str| Notification::State {
            state: state.into(),
            key: None,
            alert: false,
        };
        for refused in [state("asleep"), Notification::Alert] {
            host.on_program("timer", Event::Note(refused), &mut outbox);
        }
        assert_eq!(host.plugins["timer"].heard, None);
        assert_eq!(outbox.control, []);

        // What the lamp hears of it.
        let offered = |host: &Host| {
            let mut outbox = Outbox::default();
            host.offer(&mut outbox);
            let Some(Input::Integrations(all)) = outbox.control.pop() else {
                panic!("no list");
            };
            let color = |one: Integration| one.state.map(|state| state.color);
            all.into_iter().map(color).collect::<Vec<_>>()
        };
        host.on_program("timer", Event::Note(state("work")), &mut outbox);
        assert_eq!(offered(&host), [Some(LampColor::Slot(2))]);
        // A program that stopped has no state any more.
        let stopped = ProgramStatus::Stopped { error: None };
        host.on_program("timer", Event::Status(stopped), &mut outbox);
        assert_eq!(offered(&host), [None]);
        host.set_enabled("timer", false, &mut outbox).expect("off");
        assert_eq!(offered(&host), []);
    }

    #[test]
    fn a_state_alerts_only_when_its_key_changes() {
        let folder = tempfile::tempdir().expect("folder");
        let mut host = with_timer(folder.path());
        let state = || Notification::State {
            state: "work".into(),
            key: None,
            alert: true,
        };
        let mut outbox = Outbox::default();
        for note in [state(), state(), Notification::Alert] {
            host.on_event("timer", note, &mut outbox);
        }
        let alert = || Input::Alert {
            plugin: "timer".into(),
        };
        assert_eq!(outbox.control, [alert(), alert()]);
    }

    #[test]
    fn a_color_picked_for_a_state_replaces_that_of_the_plugin() {
        let folder = tempfile::tempdir().expect("folder");
        let mut host = with_timer(folder.path());
        let mut outbox = Outbox::default();
        let palette = Palette::from_value(&json!({
            "custom": [{ "slot": 4, "name": "Focus", "xy": { "x": 12452, "y": 11796 } }]
        }));
        host.set_palette(palette.clone(), &mut outbox);
        let (focus, red) = (Some(LampColor::Slot(4)), Some(LampColor::Slot(2)));
        for (slot, color) in [(Some(4), focus), (None, red), (Some(4), focus)] {
            host.set_color("timer", "work", slot, &mut outbox)
                .expect("color");
            assert_eq!(host.color("timer", "work"), color);
        }
        // A new color in the slot of a deleted one is not the one picked.
        host.set_palette(Palette::default(), &mut outbox);
        host.set_palette(palette, &mut outbox);
        assert_eq!(host.color("timer", "work"), red);
    }

    #[test]
    fn a_state_ends_with_its_time_to_live() {
        let folder = tempfile::tempdir().expect("folder");
        let mut host = host(folder.path());
        let mut manifest = manifest("timer", "1.0.0");
        manifest["states"][0]["ttl"] = json!(60);
        add(&host, &manifest);
        approve(&mut host);
        let work = Notification::State {
            state: "work".into(),
            key: None,
            alert: false,
        };
        host.on_event("timer", work, &mut Outbox::default());
        // The windows read the folder again each time they take the focus.
        host.rescan();
        assert!(host.plugins["timer"].shown.is_some());
        let end = host.next_expiry().expect("the end of the state");
        host.expire(end);
        assert_eq!(host.plugins["timer"].shown, None);
    }
}
