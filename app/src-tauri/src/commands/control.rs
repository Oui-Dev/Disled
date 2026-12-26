// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The source the lamp follows, the calls and the integrations on offer.

use tauri::{AppHandle, State};

use crate::control::{self, ControlStatus, Input};
use crate::published::Published;

/// What the windows show of the control, for a window that starts.
#[tauri::command]
pub fn control_get(control: State<'_, Published<ControlStatus>>) -> ControlStatus {
    control.get()
}

/// The source the lamp follows: an integration, or none for the user.
#[tauri::command]
pub fn control_set_mode(app: AppHandle, mode: Option<String>) {
    control::input(&app, Input::Follow(mode));
}
