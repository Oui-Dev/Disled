// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The lamp: what it shows, and what the windows ask of it.

use disled_protocol::Command;
use tauri::{AppHandle, Manager, State};

use crate::control::{self, Input, LampChoice};
use crate::device::DeviceHandle;
use crate::lamp::Lamp;
use crate::published::Published;

#[tauri::command]
pub fn lamp_get(lamp: State<'_, Published<Lamp>>) -> Lamp {
    lamp.get()
}

/// Queues a command for the lamp. Replies arrive as `device-message` events.
/// What the user chooses for the lamp goes through `lamp_choose`.
#[tauri::command]
pub fn device_send(app: AppHandle, command: Command) {
    if command == Command::SelfTest {
        // The lamp refuses the commands of the control during the test.
        control::input(&app, Input::SelfTest(true));
    }
    app.state::<DeviceHandle>().send(command);
}

/// A color takes the lamp from an integration or a call, the power does not.
#[tauri::command]
pub fn lamp_choose(app: AppHandle, choice: LampChoice) {
    control::input(&app, Input::Choose(choice));
}
