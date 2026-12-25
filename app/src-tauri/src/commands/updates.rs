// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The updates of the app and of the lamp firmware.

use tauri::{AppHandle, State};

use crate::error::Error;
use crate::firmware::{self, FirmwareStatus};
use crate::published::Published;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub fn update_status(updates: State<'_, Published<UpdateStatus>>) -> UpdateStatus {
    updates.get()
}

#[tauri::command]
pub async fn update_check(app: AppHandle) {
    updates::check(&app).await;
}

/// Returns only on failure, since on success the app restarts.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), Error> {
    Ok(updates::install(&app).await?)
}

#[tauri::command]
pub fn firmware_status(firmware: State<'_, Published<FirmwareStatus>>) -> FirmwareStatus {
    firmware.get()
}

#[tauri::command]
pub async fn firmware_check(app: AppHandle) {
    firmware::check(&app).await;
}

/// Starts the update to a version of the list. `firmware-status` events follow.
#[tauri::command]
pub fn firmware_install(app: AppHandle, version: String) -> Result<(), Error> {
    Ok(firmware::install(&app, &version)?)
}

#[tauri::command]
pub fn firmware_cancel(app: AppHandle) {
    firmware::cancel(&app);
}

#[tauri::command]
pub fn firmware_dismiss(app: AppHandle) {
    firmware::dismiss(&app);
}
