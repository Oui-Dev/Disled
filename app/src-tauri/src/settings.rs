// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The settings kept on this computer, in one store file. The lamp keeps nothing, so
//! the app sends what it needs at every connection (lamp.rs). A file of another
//! version reads too: a missing field takes its default, an unknown one drops.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use disled_protocol::{
    AUTO_BIAS_MAX, AUTO_BIAS_MIN, BrightnessMode, Command, SLOT_RED, SetState,
    TOUCH_SENSITIVITY_MAX, TOUCH_SENSITIVITY_MIN,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager, Theme, Wry};
use tauri_plugin_store::{Store, StoreExt};

use crate::colors::Palette;
use crate::published::Published;

const STORE_FILE: &str = "settings.json";
const KEY: &str = "settings";
const COLORS_KEY: &str = "colors";
/// The integration to follow, null in manual mode.
const MODE_KEY: &str = "mode";
/// The plugins, which a damaged value resets alone.
const INTEGRATIONS_KEY: &str = "integrations";
/// The version of the app that ran last, kept next to the settings.
const VERSION_KEY: &str = "version";
/// The store writes its file once the changes stop for this long, and at
/// exit, since a slider changes the settings several times a second.
const SAVE_DELAY: Duration = Duration::from_millis(500);
/// The touch sensitivity moves by this much, percent.
pub const TOUCH_SENSITIVITY_STEP: i8 = 5;

/// Light or dark windows, or as the system.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ColorMode {
    /// The theme to force on the windows; `None` follows the system.
    pub fn theme(self) -> Option<Theme> {
        match self {
            ColorMode::System => None,
            ColorMode::Light => Some(Theme::Light),
            ColorMode::Dark => Some(Theme::Dark),
        }
    }
}

/// The language of the app, or the system's (`i18n::Locale::of`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    System,
    En,
    Fr,
}

/// The color the lamp takes while the microphone is in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct CallSettings {
    /// Follow the microphone at all.
    pub mic: bool,
    /// A slot that holds a color; red, "Do not disturb", by default.
    pub color: u8,
}

impl Default for CallSettings {
    fn default() -> Self {
        Self {
            mic: false,
            color: SLOT_RED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct Settings {
    pub brightness_mode: BrightnessMode,
    /// Percent, 1 to 100.
    pub manual_level: u8,
    /// Automatic brightness bias, percent.
    pub auto_bias: i8,
    /// Start at login was turned on once, at the first launch.
    pub autostart_initialized: bool,
    /// The user closed the page of the first launch.
    pub welcomed: bool,
    /// Look for a new version of the app and of the lamp firmware at
    /// start-up and once a day.
    pub check_updates: bool,
    pub color_mode: ColorMode,
    pub language: Language,
    /// Touch sensitivity correction, percent, a multiple of 5.
    pub touch_sensitivity: i8,
    /// Show a color on the lamp while the editor changes it.
    pub color_preview: bool,
    pub calls: CallSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            brightness_mode: BrightnessMode::Auto,
            manual_level: 50,
            auto_bias: 0,
            autostart_initialized: false,
            welcomed: false,
            check_updates: true,
            color_mode: ColorMode::System,
            language: Language::System,
            touch_sensitivity: 0,
            color_preview: true,
            calls: CallSettings::default(),
        }
    }
}

/// The nearest multiple of the step, within the limits.
fn touch_sensitivity(percent: i8) -> i8 {
    let step = f64::from(TOUCH_SENSITIVITY_STEP);
    let rounded = (f64::from(percent) / step).round() * step;
    rounded.clamp(
        f64::from(TOUCH_SENSITIVITY_MIN),
        f64::from(TOUCH_SENSITIVITY_MAX),
    ) as i8
}

impl Settings {
    /// Reads saved settings; a field that cannot be read keeps its default.
    pub fn from_value(saved: &Value) -> Self {
        let mut settings = saved.as_object().into_iter().flatten().fold(
            Self::default(),
            |settings, (key, value)| {
                settings
                    .with(Map::from_iter([(key.clone(), value.clone())]))
                    .unwrap_or(settings)
            },
        );
        // Saved before the page of the first launch existed: the user knows Disled.
        if saved.get("autostart_initialized").is_some() && saved.get("welcomed").is_none() {
            settings.welcomed = true;
        }
        settings
    }

    /// Applies a patch, keeping every value in its range. The call color
    /// still has to name a color of the palette (`fit`).
    pub fn with(self, patch: Map<String, Value>) -> serde_json::Result<Self> {
        let mut all = serde_json::to_value(self)?;
        if let Value::Object(fields) = &mut all {
            fields.extend(patch);
        }
        let mut settings = Self::deserialize(all)?;
        settings.manual_level = settings.manual_level.clamp(1, 100);
        settings.auto_bias = settings.auto_bias.clamp(AUTO_BIAS_MIN, AUTO_BIAS_MAX);
        settings.touch_sensitivity = touch_sensitivity(settings.touch_sensitivity);
        Ok(settings)
    }

    /// What the lamp takes of the settings.
    pub fn commands(&self) -> [Command; 3] {
        [
            Command::SetState(SetState {
                brightness_mode: Some(self.brightness_mode),
                manual_level: Some(self.manual_level),
                ..SetState::default()
            }),
            Command::SetAutoBias {
                bias: self.auto_bias,
            },
            Command::SetTouchSensitivity {
                percent: self.touch_sensitivity,
            },
        ]
    }

    pub fn commands_since(&self, before: &Self) -> Vec<Command> {
        let pairs = self.commands().into_iter().zip(before.commands());
        pairs
            .filter(|(now, was)| now != was)
            .map(|(now, _)| now)
            .collect()
    }

    /// Brings the call color back to its default when the palette does not
    /// hold it, as after the deletion of a custom color.
    pub fn fit(&mut self, palette: &Palette) {
        if !palette.defines(self.calls.color) {
            self.calls.color = CallSettings::default().color;
        }
    }
}

/// Reads the saved settings and palette, each part that cannot be read
/// taking its default.
pub fn load(app: &AppHandle) -> (Settings, Palette) {
    let store = store(app)
        .inspect(|store| recover(app, store))
        .inspect_err(|e| log::warn!("open the settings: {e}"))
        .ok();
    let read = |key: &str| {
        store
            .as_ref()
            .and_then(|store| store.get(key))
            .unwrap_or(Value::Null)
    };
    read_all(&read(KEY), &read(COLORS_KEY))
}

/// The settings and the palette of two saved keys.
fn read_all(settings: &Value, colors: &Value) -> (Settings, Palette) {
    let palette = Palette::from_value(colors);
    let mut settings = Settings::from_value(settings);
    settings.fit(&palette);
    (settings, palette)
}

/// The store opens empty when its file does not read, as after a power cut during a save.
fn recover(app: &AppHandle, store: &Store<Wry>) {
    let Ok(path) = tauri_plugin_store::resolve_store_path(app, STORE_FILE) else {
        return;
    };
    recover_file(&path, || Ok(store.reload()?));
}

/// Copies the file at `path` when it reads, and puts the last copy back when it does not.
fn recover_file(path: &Path, read: impl Fn() -> anyhow::Result<()>) {
    if !path.exists() {
        return;
    }
    let copy = path.with_extension("json.bak");
    let kept = match read() {
        Ok(()) => fs::copy(path, &copy).map(drop).context("copy the settings"),
        Err(error) => {
            log::error!("read the settings: {error:#}");
            fs::copy(&copy, path)
                .context("no copy of the settings")
                .and_then(|_| read())
        }
    };
    if let Err(error) = kept {
        log::warn!("{error:#}");
    }
}

/// The store of the settings. Its options hold from the first call, which
/// opens it.
fn store(app: &AppHandle) -> tauri_plugin_store::Result<Arc<Store<Wry>>> {
    app.store_builder(STORE_FILE).auto_save(SAVE_DELAY).build()
}

/// Updates the shared copy and the store, which writes them to its file a
/// moment later.
pub fn save(app: &AppHandle, settings: Settings) -> anyhow::Result<()> {
    app.state::<Published<Settings>>()
        .change(|shared| *shared = settings);
    keep(app, KEY, serde_json::to_value(settings)?)
}

/// Updates the shared palette and the store, as `save` does.
pub fn save_palette(app: &AppHandle, palette: Palette) -> anyhow::Result<()> {
    let value = serde_json::to_value(&palette)?;
    app.state::<Published<Palette>>()
        .change(|shared| *shared = palette);
    keep(app, COLORS_KEY, value)
}

pub fn load_mode(app: &AppHandle) -> Option<String> {
    let store = store(app).ok()?;
    let mode = store.get(MODE_KEY).or_else(|| {
        // An app before this key kept it with the plugins, whose next save drops it.
        let mode = store.get(INTEGRATIONS_KEY)?.get(MODE_KEY)?.clone();
        store.set(MODE_KEY, mode.clone());
        Some(mode)
    })?;
    mode.as_str().map(str::to_owned)
}

pub fn save_mode(app: &AppHandle, mode: Option<String>) -> anyhow::Result<()> {
    keep(app, MODE_KEY, mode.into())
}

/// The saved key as it is, which the plugins read field by field.
pub fn load_integrations(app: &AppHandle) -> Value {
    store(app)
        .ok()
        .and_then(|store| store.get(INTEGRATIONS_KEY))
        .unwrap_or(Value::Null)
}

pub fn save_integrations(app: &AppHandle, value: Value) -> anyhow::Result<()> {
    keep(app, INTEGRATIONS_KEY, value)
}

/// An equal value leaves the file alone, as at a start that changes nothing.
fn keep(app: &AppHandle, key: &str, value: Value) -> anyhow::Result<()> {
    let store = store(app)?;
    if store.get(key).as_ref() != Some(&value) {
        store.set(key, value);
    }
    Ok(())
}

/// Tells whether this version of the app runs for the first time, as after
/// an update, and remembers it. Never under `tauri dev`, whose version would
/// pass for an update of the installed app.
pub fn first_launch_of_version(app: &AppHandle) -> bool {
    if cfg!(debug_assertions) {
        return false;
    }
    let Ok(store) = store(app) else {
        return false;
    };
    let version = app.package_info().version.to_string();
    if store.get(VERSION_KEY).as_ref().and_then(|v| v.as_str()) == Some(version.as_str()) {
        return false;
    }
    store.set(VERSION_KEY, version);
    if let Err(error) = store.save() {
        log::warn!("write the settings: {error}");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;

    #[test]
    fn every_value_stays_in_its_range() {
        for (field, saved, kept) in [
            ("manual_level", 0, 1),
            ("auto_bias", -90, -50),
            ("touch_sensitivity", 7, 5),
            ("touch_sensitivity", -8, -10),
            ("touch_sensitivity", 90, 50),
        ] {
            let settings = Settings::from_value(&json!({ field: saved }));
            assert_eq!(json!(settings)[field], kept, "{field} {saved}");
        }
    }

    #[test]
    fn a_file_of_another_version_keeps_what_reads() {
        let (settings, palette) = read_all(
            &json!({
                "brightness_mode": "manual",
                "manual_level": "forty",
                "auto_bias": -10,
                "autostart_initialized": true,
                "check_updates": false,
                "color_mode": "dark",
                "language": "fr",
                "calls": { "color": 1 },
                "unknown": 1
            }),
            &Value::Null,
        );
        let expected = Settings {
            brightness_mode: BrightnessMode::Manual,
            auto_bias: -10,
            autostart_initialized: true,
            welcomed: true,
            check_updates: false,
            color_mode: ColorMode::Dark,
            language: Language::Fr,
            calls: CallSettings {
                mic: false,
                color: 1,
            },
            ..Settings::default()
        };
        assert_eq!(settings, expected);
        assert_eq!(palette, Palette::default());
        let damaged = json!("not an object");
        assert_eq!(Settings::from_value(&damaged), Settings::default());
    }

    #[test]
    fn the_last_file_that_read_comes_back() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join(STORE_FILE);
        let saved = r#"{"settings":{}}"#;
        let held = Cell::new(Value::Null);
        for file in [saved, r#"{"sett"#, ""] {
            fs::write(&path, file).expect("written");
            recover_file(&path, || {
                held.set(serde_json::from_slice(&fs::read(&path)?)?);
                Ok(())
            });
            assert_eq!(fs::read_to_string(&path).expect("the file"), saved);
            assert_eq!(held.take(), json!({ "settings": {} }), "{file:?}");
        }
    }

    #[test]
    fn a_call_color_that_left_the_palette_goes_back_to_red() {
        let file = json!({ "calls": { "mic": true, "color": 6 } });
        let (settings, _) = read_all(&file, &Value::Null);
        assert!(settings.calls.mic);
        assert_eq!(settings.calls.color, SLOT_RED);
        let colors =
            json!({ "custom": [{ "slot": 6, "name": "Focus", "xy": { "x": 12452, "y": 11796 } }] });
        assert_eq!(read_all(&file, &colors).0.calls.color, 6);
    }

    #[test]
    fn a_changed_lamp_setting_sends_its_command_alone() {
        let before = Settings::default();
        let level = SetState {
            brightness_mode: Some(before.brightness_mode),
            manual_level: Some(30),
            ..SetState::default()
        };
        for (after, command) in [
            (
                Settings {
                    manual_level: 30,
                    ..before
                },
                Command::SetState(level),
            ),
            (
                Settings {
                    auto_bias: -20,
                    ..before
                },
                Command::SetAutoBias { bias: -20 },
            ),
            (
                Settings {
                    touch_sensitivity: 15,
                    ..before
                },
                Command::SetTouchSensitivity { percent: 15 },
            ),
        ] {
            assert_eq!(after.commands_since(&before), [command]);
            assert_eq!(after.commands_since(&after), []);
        }
    }
}
