// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The lamp as the plugins with the `lamp` capability read it: whether the
//! app drives a lamp, lit or not, its color as the user sees it, its
//! brightness, what made its latest change and the integration it follows.
//! Their programs get it on their input, one JSON-RPC 2.0 notification per
//! line: `lamp` at their start and at every change, and `touch` at every
//! short press on the lid, even one that changes nothing.

use disled_protocol::{BrightnessMode, ChangeSource, State, Xy};
use serde::Serialize;

use crate::colors::{PREVIEW_SLOT, Palette};
use crate::control::ControlStatus;
use crate::i18n::Locale;
use crate::tray;

/// A short press on the lid.
pub const TOUCH_LINE: &str = r#"{"jsonrpc":"2.0","method":"touch","params":{"press":"short"}}"#;

/// The color of the lamp: its slot, its name and its chromaticity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Color {
    /// The palette slot: 0 to 3 for the built-in colors, then the custom
    /// ones, and `PLUGIN_SLOT` for a color of a plugin itself.
    pub slot: u8,
    /// The name the user sees, none for a slot without one.
    pub name: Option<String>,
    /// The CIE 1931 chromaticity of its light, to 4 decimals.
    pub x: f64,
    pub y: f64,
}

impl Color {
    fn of(slot: u8, xy: Xy, name: Option<String>) -> Self {
        let decimals = |coordinate: f64| (coordinate * 10_000.0).round() / 10_000.0;
        let (x, y) = xy.coordinates();
        Color {
            slot,
            name,
            x: decimals(x),
            y: decimals(y),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Brightness {
    /// `auto` or `manual`.
    pub mode: BrightnessMode,
    /// The level in use, percent, which follows the light in auto mode.
    pub level: u8,
}

/// What made the latest change of the lamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A press on the lid.
    Touch,
    /// The app: the user in a window, a plugin, a call.
    App,
    /// The automatic brightness, after the light of the room.
    Light,
    /// The lamp itself: its start, the USB link, the app gone silent.
    Lamp,
}

impl From<ChangeSource> for Source {
    fn from(source: ChangeSource) -> Self {
        match source {
            ChangeSource::Touch => Source::Touch,
            ChangeSource::Host => Source::App,
            ChangeSource::AutoBrightness => Source::Light,
            ChangeSource::Boot | ChangeSource::Usb | ChangeSource::HostSilence => Source::Lamp,
        }
    }
}

/// The `params` of a `lamp` notification. Without a lamp that the app
/// drives, only `connected` and `follows`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Lamp {
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness: Option<Brightness>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// The id of the integration the lamp follows, none in manual mode.
    pub follows: Option<String>,
}

/// The lamp of `state`. None while the editor previews a color: the plugins
/// keep the state that the lamp gets back.
pub fn view(
    state: Option<&State>,
    palette: &Palette,
    locale: Locale,
    control: &ControlStatus,
) -> Option<Lamp> {
    let follows = control.mode.clone();
    let Some(state) = state else {
        return Some(Lamp {
            follows,
            ..Lamp::default()
        });
    };
    if state.color == PREVIEW_SLOT {
        return None;
    }
    let label = control.state.as_ref().map(|state| state.label.as_str());
    let name = tray::name_of(state.color, palette, locale, label);
    Some(Lamp {
        connected: true,
        on: Some(state.on),
        color: Some(Color::of(state.color, state.xy, name)),
        brightness: Some(Brightness {
            mode: state.brightness_mode,
            level: state.applied_level,
        }),
        source: Some(state.source.into()),
        follows,
    })
}

#[derive(Serialize)]
struct Notification<'a> {
    jsonrpc: &'static str,
    method: &'static str,
    params: &'a Lamp,
}

/// The `lamp` notification of `lamp`, on one line.
pub fn line(lamp: &Lamp) -> String {
    serde_json::to_string(&Notification {
        jsonrpc: "2.0",
        method: "lamp",
        params: lamp,
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use disled_protocol::{TouchMode, UsbLink};
    use serde_json::{Value, json};

    #[test]
    fn a_program_reads_the_lamp_as_the_docs_say() {
        let mut state = State {
            state_seq: 7,
            on: true,
            color: 0,
            brightness_mode: BrightnessMode::Auto,
            manual_level: 50,
            applied_level: 40,
            link: UsbLink::Configured,
            source: ChangeSource::AutoBrightness,
            touch_mode: TouchMode::Normal,
            xy: Xy { x: 9748, y: 46140 },
        };
        let palette = Palette::from_value(&json!({ "names": ["Libre"] }));
        let control = ControlStatus {
            mode: Some("hello".into()),
            ..ControlStatus::default()
        };
        let read = |state: Option<&State>| {
            let lamp = view(state, &palette, Locale::En, &control)?;
            serde_json::from_str::<Value>(&line(&lamp)).ok()
        };
        let lit = json!({
            "jsonrpc": "2.0",
            "method": "lamp",
            "params": {
                "connected": true,
                "on": true,
                "color": { "slot": 0, "name": "Libre", "x": 0.1487, "y": 0.704 },
                "brightness": { "mode": "auto", "level": 40 },
                "source": "light",
                "follows": "hello"
            }
        });
        assert_eq!(read(Some(&state)), Some(lit));
        let absent = json!({ "connected": false, "follows": "hello" });
        assert_eq!(read(None).expect("a lamp")["params"], absent);
        state.color = PREVIEW_SLOT;
        assert_eq!(read(Some(&state)), None);
        let sources = [Source::Touch, Source::App, Source::Light, Source::Lamp];
        assert_eq!(json!(sources), json!(["touch", "app", "light", "lamp"]));
    }
}
