// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The plugins as the windows show them.

use serde::Serialize;

use super::host::{Host, Plugin};
use super::http;
use super::manifest::{Capabilities, Icon, Manifest, Reason};
use super::process::{self, ProgramStatus};
use crate::colors::LampColor;
use crate::control::Problem;

/// How a plugin stands: the first of these that holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PluginStatus {
    Unreadable {
        reason: Reason,
    },
    OtherSystem,
    /// The user never approved it.
    New,
    /// Its files are not those that the user approved.
    Modified,
    Off,
    NotFound {
        program: String,
    },
    /// Its program crashed, and starts again after a pause.
    Stopped {
        error: Option<String>,
    },
    /// Its program stays stopped until the user starts it again.
    Failed {
        error: Option<String>,
    },
    PortTaken {
        port: u16,
    },
    /// Its last event, in seconds since 1970-01-01 UTC.
    Heard {
        at: u64,
    },
    /// On, before its first event from another program.
    Waiting,
    /// On, before its program says anything.
    Running,
}

impl PluginStatus {
    pub(super) fn problem(self) -> Option<Problem> {
        match self {
            Self::Unreadable { reason } if reason.is_outdated() => Some(Problem::Outdated),
            Self::NotFound { program } => Some(Problem::NotFound { program }),
            Self::Stopped { .. } => Some(Problem::Stopped),
            Self::Failed { .. } => Some(Problem::Failed),
            Self::PortTaken { port } => Some(Problem::PortTaken { port }),
            _ => None,
        }
    }
}

/// What the manifest of a plugin says of it, installed or in the catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PluginSummary {
    pub id: String,
    /// Its id when its name cannot be read. The texts below can be empty.
    pub name: String,
    pub icon: Icon,
    pub version: String,
    pub author: String,
    pub description: String,
    pub capabilities: Capabilities,
    /// Who sends its events, such as "Claude Code".
    pub from: Option<String>,
    /// The program that its command needs on this system, such as `node`.
    pub needs: Option<String>,
}

impl PluginSummary {
    pub(super) fn of(manifest: &Manifest, language: &str) -> Self {
        // A program named rather than given by path, which the user installs.
        let needs = manifest
            .command()
            .and_then(|command| command.first())
            .filter(|program| !process::is_path(program));
        Self {
            id: manifest.id.to_string(),
            name: manifest.name.to_string(),
            icon: manifest.icon,
            version: manifest.version.to_string(),
            author: manifest.author.to_string(),
            description: manifest.description.get(language).to_string(),
            capabilities: manifest.capabilities(),
            from: manifest
                .events
                .as_ref()
                .map(|events| events.from.get(language).to_string()),
            needs: needs.cloned(),
        }
    }
}

/// A state of a plugin, with its color.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StateView {
    pub id: String,
    pub label: String,
    /// The color it shows: the one the user picked, or that of the plugin.
    pub color: LampColor,
    /// The color that the plugin gives it, which the user can pick back.
    pub default: LampColor,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct NoteView {
    pub paragraphs: Vec<String>,
    pub file: Option<String>,
    pub block: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PluginView {
    #[serde(flatten)]
    pub summary: PluginSummary,
    pub status: PluginStatus,
    /// Approved as it is, and turned on.
    pub enabled: bool,
    /// Its files are those of a version that the catalog reviewed.
    pub reviewed: bool,
    /// The version that would replace it, at the last reading of the catalog.
    pub update: Option<String>,
    /// The command of its program, as the approval shows it.
    pub command: Option<String>,
    pub states: Vec<StateView>,
    pub note: Option<NoteView>,
    /// The user did what its note asks for, since an event came.
    pub linked: bool,
    /// Its fingerprint now, which the approval sends back.
    pub fingerprint: Option<String>,
}

/// A command as the approval shows it: its arguments with spaces between
/// them, in straight quotes when they hold one.
fn shown_command(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| {
            if argument.contains(' ') {
                format!("\"{argument}\"")
            } else {
                argument.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Host {
    pub fn views(&self) -> Vec<PluginView> {
        self.plugins
            .iter()
            .map(|(id, plugin)| self.view(id, plugin))
            .collect()
    }

    pub(super) fn view(&self, id: &str, plugin: &Plugin) -> PluginView {
        let language = self.language();
        let entry = self.entries.get(id);
        let manifest = plugin.manifest.as_deref().ok();
        let states = manifest.map_or(&[][..], |manifest| &manifest.states);
        let reviewed = entry.and_then(|entry| entry.reviewed.as_ref());
        PluginView {
            summary: self.summary(id, plugin),
            status: self.status(id, plugin),
            enabled: self.active(id),
            reviewed: reviewed.is_some() && reviewed == plugin.fingerprint.as_ref(),
            update: self
                .offers
                .iter()
                .find(|offer| *offer.manifest.id == *id && offer.updates(plugin))
                .map(|offer| offer.manifest.version.to_string()),
            command: manifest.and_then(Manifest::command).map(shown_command),
            states: states
                .iter()
                .map(|state| StateView {
                    id: state.id.to_string(),
                    label: state.label.get(language).to_string(),
                    color: self.color(id, &state.id).unwrap_or(state.color),
                    default: state.color,
                })
                .collect(),
            note: manifest
                .and_then(|manifest| manifest.note.as_ref())
                .map(|note| NoteView {
                    paragraphs: note.text.as_ref().map_or_else(Vec::new, |text| {
                        let paragraphs = text.get(language).iter();
                        paragraphs.map(|text| text.to_string()).collect()
                    }),
                    file: note.file.as_ref().map(|file| file.to_string()),
                    block: note.block.as_ref().map(|block| block.0.clone()),
                }),
            linked: plugin.note.is_some() && entry.is_some_and(|entry| entry.linked == plugin.note),
            fingerprint: plugin.fingerprint.clone(),
        }
    }

    pub(super) fn summary(&self, id: &str, plugin: &Plugin) -> PluginSummary {
        let name = match &plugin.manifest {
            Ok(manifest) => return PluginSummary::of(manifest, self.language()),
            Err(Reason::Earlier { name } | Reason::Later { name }) => name.as_deref(),
            Err(_) => None,
        };
        PluginSummary {
            id: id.to_owned(),
            name: name.unwrap_or(id).to_owned(),
            ..PluginSummary::default()
        }
    }

    pub(super) fn status(&self, id: &str, plugin: &Plugin) -> PluginStatus {
        let manifest = match &plugin.manifest {
            Ok(manifest) => manifest,
            Err(reason) => {
                let reason = reason.clone();
                return PluginStatus::Unreadable { reason };
            }
        };
        if manifest.is_foreign() {
            return PluginStatus::OtherSystem;
        }
        let entry = self.entries.get(id);
        if entry.is_none_or(|entry| entry.approved.is_none()) {
            return PluginStatus::New;
        }
        if !self.approved(id) {
            return PluginStatus::Modified;
        }
        if !self.active(id) {
            return PluginStatus::Off;
        }
        match plugin.program.clone() {
            Some(ProgramStatus::NotFound { program }) => {
                return PluginStatus::NotFound { program };
            }
            Some(ProgramStatus::Stopped { error }) => return PluginStatus::Stopped { error },
            Some(ProgramStatus::Failed { error }) => return PluginStatus::Failed { error },
            Some(ProgramStatus::Running) | None => {}
        }
        if manifest.events.is_some() && *self.port_taken.borrow() {
            return PluginStatus::PortTaken { port: http::PORT };
        }
        match plugin.heard {
            Some(at) => PluginStatus::Heard { at },
            None if manifest.events.is_some() => PluginStatus::Waiting,
            None => PluginStatus::Running,
        }
    }
}
