// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The settings, applied to the app and to the lamp.

use serde_json::{Map, Value};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::colors::Palette;
use crate::control::{self, Input};
use crate::device::DeviceHandle;
use crate::error::Error;
use crate::i18n::Locale;
use crate::plugins::Plugins;
use crate::published::Published;
use crate::settings::{self, Language, Settings};

#[tauri::command]
pub fn settings_get(settings: State<'_, Published<Settings>>) -> Settings {
    settings.get()
}

/// Changes the settings that `patch` holds, a partial `Settings`.
#[tauri::command]
pub fn settings_set(app: AppHandle, patch: Map<String, Value>) -> Result<(), Error> {
    let mut settings = app.state::<Published<Settings>>().get().with(patch)?;
    settings.fit(&app.state::<Published<Palette>>().get());
    Ok(apply_settings(&app, settings)?)
}

/// Without a lamp, the settings reach it at its next connection.
pub fn apply_settings(app: &AppHandle, settings: Settings) -> anyhow::Result<()> {
    let before = app.state::<Published<Settings>>().get();
    settings::save(app, settings)?;
    if settings.color_mode != before.color_mode {
        app.set_theme(settings.color_mode.theme());
    }
    if settings.language != before.language {
        apply_language(app, settings.language);
    }
    let device = app.state::<DeviceHandle>();
    for command in settings.commands_since(&before) {
        device.send(command);
    }
    if settings.calls != before.calls {
        control::input(app, Input::CallSettings(settings.calls));
    }
    Ok(())
}

fn apply_language(app: &AppHandle, language: Language) {
    let locale = Locale::of(language);
    if app
        .state::<Published<Locale>>()
        .change(|shown| *shown = locale)
    {
        app.state::<Plugins>()
            .send(move |host, _| host.locale = locale);
    }
}

/// The language of the app now, for a window that starts.
#[tauri::command]
pub fn locale_get(locale: State<'_, Published<Locale>>) -> Locale {
    locale.get()
}

#[tauri::command]
pub fn autostart_get(app: AppHandle) -> bool {
    app.autolaunch()
        .is_enabled()
        .inspect_err(|e| log::warn!("read start at login: {e}"))
        .unwrap_or(false)
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, enabled: bool) -> Result<bool, Error> {
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result?;
    Ok(launcher.is_enabled().unwrap_or(enabled))
}
