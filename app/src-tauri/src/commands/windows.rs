// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The windows, what they open and what they save.

use std::path::Path;

use anyhow::{anyhow, ensure};
use serde::Deserialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::error::Error;
use crate::plugins::{self, Plugins};
use crate::windows::Page;
use crate::{firmware, windows};

const DOCS: &str = "https://github.com/Oui-Dev/Disled/blob/main/docs";

/// Async on purpose, because a synchronous command that creates a window
/// deadlocks WebView2 on Windows, leaving a blank window and a frozen app.
#[tauri::command]
pub async fn open_window(app: AppHandle, page: Page) {
    windows::open(&app, page);
}

/// The popup measures its content and asks for that height; it gets the
/// height that fits the screen.
#[tauri::command]
pub fn popup_resize(app: AppHandle, height: f64) -> f64 {
    windows::resize_popup(&app, height)
}

/// Escape pressed in the popup.
#[tauri::command]
pub fn popup_hide(app: AppHandle) {
    windows::hide_popup(&app);
}

/// What the windows may open outside the app. The addresses stay here.
#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Link {
    /// The tool that installs the WinUSB driver of the lamp's bootloader.
    Zadig,
    /// Flashing by hand, when the app cannot.
    FlashingGuide,
    /// The release of a firmware version on GitHub.
    ReleaseNotes {
        version: String,
    },
    UserGuide,
    Troubleshooting,
    Issues,
    PluginSource {
        id: String,
    },
    PluginsFolder,
    PluginLog {
        id: String,
    },
}

#[tauri::command]
pub fn open_link(app: AppHandle, link: Link) -> Result<(), Error> {
    Ok(open(&app, link)?)
}

fn open(app: &AppHandle, link: Link) -> anyhow::Result<()> {
    let url = match link {
        Link::Zadig => "https://zadig.akeo.ie/".to_owned(),
        Link::FlashingGuide => format!("{DOCS}/flashing.md"),
        Link::ReleaseNotes { version } => firmware::release_page(&version)?,
        Link::UserGuide => format!("{DOCS}/user-guide.md"),
        Link::Troubleshooting => format!("{DOCS}/user-guide.md#troubleshooting"),
        Link::Issues => "https://github.com/Oui-Dev/Disled/issues".to_owned(),
        Link::PluginSource { id } => {
            ensure!(plugins::manifest::valid_id(&id), "no such plugin");
            plugins::catalog::source_url(&id)
        }
        Link::PluginsFolder => {
            return open_folder(app, &app.state::<Plugins>().folders.plugins);
        }
        Link::PluginLog { id } => {
            ensure!(plugins::manifest::valid_id(&id), "no such plugin");
            let log = app.state::<Plugins>().folders.log(&id);
            ensure!(log.is_file(), "no log yet");
            return Ok(app
                .opener()
                .open_path(log.to_string_lossy(), None::<&str>)?);
        }
    };
    Ok(app.opener().open_url(url, None::<&str>)?)
}

fn open_folder(app: &AppHandle, folder: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(folder)?;
    let folder = folder.to_string_lossy();
    Ok(app.opener().open_path(folder, None::<&str>)?)
}

/// Writes a recording chosen by the user in a save dialog. Async, so that
/// a long recording does not hold up the event loop, and every window with it.
#[tauri::command]
pub async fn save_csv(path: String, contents: String) -> Result<(), Error> {
    if !path.to_ascii_lowercase().ends_with(".csv") {
        return Err(anyhow!("recordings are saved as .csv files").into());
    }
    Ok(std::fs::write(&path, contents)?)
}

/// Async, as `open_window`: during a flash, it opens the page Lamp instead.
#[tauri::command]
pub async fn quit(app: AppHandle) {
    windows::quit(&app);
}
