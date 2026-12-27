// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The lamp as the rest of the app knows it, and what the app does of each
//! event of the USB worker (device.rs).
//!
//! The replies to the commands that the backend sends on its own, such as
//! the connection sequence, the heartbeat and those of the control, stay in
//! the backend: a window would show their refusal, during a self-test for
//! instance, as an error of the user.

use disled_protocol::{Command, Diagnostics, Frame, Gamut, Info, Message, State};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

use crate::colors::Palette;
use crate::control::{self, ControlStatus, Input};
use crate::device::{Connection, DeviceHandle, Event, Generation};
use crate::firmware::FirmwareStatus;
use crate::i18n::Locale;
use crate::plugins::{self, Plugins};
use crate::published::Published;
use crate::settings::Settings;
use crate::tray;
use crate::windows;

pub(crate) const EVENT_LAMP: &str = "lamp-changed";
pub(crate) const EVENT_MESSAGE: &str = "device-message";
pub(crate) const EVENT_PROTOCOL_ERROR: &str = "device-protocol-error";

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Lamp {
    pub connection: Connection,
    /// The INFO message of the connected lamp, once it answered.
    pub info: Option<Info>,
    /// The last one known: it outlives the connection, for the editor.
    pub gamut: Option<Gamut>,
    /// The last STATE of a version 3 lamp, which the app drives.
    pub state: Option<State>,
}

pub type LastDiagnostics = watch::Sender<Option<Diagnostics>>;

/// What the app does of an event of the USB worker, on its thread.
pub fn on_event(app: &AppHandle, event: Event) {
    match event {
        Event::Connection(connection) => {
            let presence = connection.presence;
            let changed = app.state::<Published<Lamp>>().change(|lamp| {
                *lamp = Lamp {
                    connection,
                    gamut: lamp.gamut,
                    ..Lamp::default()
                };
            });
            if changed {
                log::info!("lamp: {presence:?}");
                control::input(app, Input::Disconnected);
            }
        }
        Event::Message { frame, automatic } => on_message(app, frame, automatic),
        Event::Unreadable(detail) => {
            let _ = app.emit(EVENT_PROTOCOL_ERROR, detail);
        }
    }
}

fn on_message(app: &AppHandle, frame: Frame, automatic: bool) {
    let lamp = app.state::<Published<Lamp>>();
    match &frame.message {
        Message::Info(info) => return on_info(app, info),
        Message::Gamut(gamut) => {
            lamp.change(|lamp| lamp.gamut = Some(*gamut));
            return;
        }
        Message::State(state) => {
            // The control first, up to date for whoever hears of the lamp.
            control::input(app, Input::State(state.clone()));
            lamp.change(|lamp| lamp.state = Some(state.clone()));
            return;
        }
        Message::Touch { .. } => app.state::<Plugins>().pressed(),
        Message::Diagnostics(diagnostics) => {
            app.state::<LastDiagnostics>()
                .send_replace(Some(diagnostics.clone()));
        }
        Message::AlertDone { .. } => control::input(app, Input::AlertDone),
        Message::SelfTestResult(_) => control::input(app, Input::SelfTest(false)),
        Message::Error { command, .. } if *command == Command::SelfTest.code() => {
            control::input(app, Input::SelfTest(false));
        }
        Message::Error { command, error } => control::input(
            app,
            Input::Refused {
                command: *command,
                error: *error,
            },
        ),
        _ => {}
    }
    if shown(&frame.message, automatic) {
        // Up to 50 samples a second, which only the main window follows.
        let _ = if let Message::Telemetry(_) = frame.message {
            app.emit_to(windows::MAIN, EVENT_MESSAGE, frame)
        } else {
            app.emit(EVENT_MESSAGE, frame)
        };
    }
}

/// A version 3 lamp gets the state of the app after its first INFO.
fn on_info(app: &AppHandle, info: &Info) {
    let lamp = app.state::<Published<Lamp>>();
    let first = lamp.get().info.is_none();
    let generation = Generation::of(info);
    lamp.change(|lamp| {
        lamp.connection.generation = Some(generation);
        lamp.info = Some(info.clone());
    });
    if !first {
        return;
    }
    log::info!(
        "lamp firmware {}, protocol {}.{}",
        info.firmware_version,
        info.protocol[0],
        info.protocol[1]
    );
    if generation == Generation::Current {
        send_settings(app);
        control::input(app, Input::Connected);
    }
}

pub fn send_settings(app: &AppHandle) {
    let settings = app.state::<Published<Settings>>().get();
    let palette = app.state::<Published<Palette>>().get();
    let device = app.state::<DeviceHandle>();
    for command in connection_commands(&settings, &palette) {
        device.send_automatic(command);
    }
}

/// What the lamp forgets at each power cycle, in the order of the protocol. The
/// control then sends the touch mode and the color.
fn connection_commands(settings: &Settings, palette: &Palette) -> Vec<Command> {
    let [brightness, bias, touch] = settings.commands();
    let mut commands = vec![Command::GetGamut, Command::GetState, bias, touch];
    commands.extend(palette.commands());
    commands.push(brightness);
    commands
}

/// Whether a message of the lamp goes to the windows. The acknowledgments,
/// refusals and alert ends that answer a command of the backend stay with
/// it.
fn shown(message: &Message, automatic: bool) -> bool {
    !automatic
        || !matches!(
            message,
            Message::Ack { .. } | Message::Error { .. } | Message::AlertDone { .. }
        )
}

/// Keeps the tray and what the plugins read of the lamp in line with it.
pub async fn follow(app: AppHandle) {
    let mut lamp = app.state::<Published<Lamp>>().subscribe();
    let mut palette = app.state::<Published<Palette>>().subscribe();
    let mut locale = app.state::<Published<Locale>>().subscribe();
    let mut control = app.state::<Published<ControlStatus>>().subscribe();
    let mut firmware = app.state::<Published<FirmwareStatus>>().subscribe();
    loop {
        let owner = app.clone();
        let _ = app.run_on_main_thread(move || tray::update(&owner));
        plugins::lamp_changed(&app);
        let changed = tokio::select! {
            changed = lamp.changed() => changed,
            changed = palette.changed() => changed,
            changed = locale.changed() => changed,
            changed = control.changed() => changed,
            changed = firmware.changed() => changed,
        };
        if changed.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use disled_protocol::{BrightnessMode, ProtocolError, SLOT_COUNT, SetState, Xy};
    use serde_json::json;

    use super::*;

    #[test]
    fn a_version_3_lamp_gets_the_whole_state_of_the_app() {
        let settings = Settings {
            brightness_mode: BrightnessMode::Manual,
            manual_level: 30,
            auto_bias: -20,
            touch_sensitivity: 15,
            ..Settings::default()
        };
        let palette = Palette::from_value(&json!({
            "custom": [{ "slot": 4, "name": "Musique", "xy": { "x": 16384, "y": 7864 } }],
            "cycle": [0, 4, 1]
        }));
        let mut expected = vec![
            Command::GetGamut,
            Command::GetState,
            Command::SetAutoBias { bias: -20 },
            Command::SetTouchSensitivity { percent: 15 },
            Command::SetColor {
                slot: 4,
                xy: Xy { x: 16384, y: 7864 },
            },
            Command::SetTouchCycle {
                slots: vec![0, 4, 1],
            },
        ];
        expected.extend((5..SLOT_COUNT).map(|slot| Command::SetColor { slot, xy: Xy::NONE }));
        expected.push(Command::SetState(SetState {
            brightness_mode: Some(BrightnessMode::Manual),
            manual_level: Some(30),
            ..SetState::default()
        }));
        assert_eq!(connection_commands(&settings, &palette), expected);
    }

    #[test]
    fn the_replies_to_the_app_stay_out_of_the_windows() {
        let command = Command::GetState.code();
        let refused = Message::Error {
            command,
            error: ProtocolError::Busy,
        };
        for reply in [refused, Message::Ack { command }] {
            assert!(!shown(&reply, true), "{reply:?}");
            assert!(shown(&reply, false), "{reply:?}");
        }
    }
}
