// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The report to paste in an issue. Nothing in it names the user: no serial
//! number, no name of a color, no plugin.

use std::env::consts::{ARCH, OS};
use std::time::Duration;

use disled_protocol::{Command, Diagnostics};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::control::ControlStatus;
use crate::device::DeviceHandle;
use crate::lamp::{Lamp, LastDiagnostics};
use crate::published::Published;
use crate::settings::Settings;

const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);

/// In English like the issues. The user fills in the version of the system.
#[tauri::command]
pub async fn report(app: AppHandle) -> String {
    let diagnostics = diagnostics(&app).await;
    text(
        &app.package_info().version.to_string(),
        &app.state::<Published<Lamp>>().get(),
        diagnostics.as_ref(),
        &app.state::<Published<Settings>>().get(),
        &app.state::<Published<ControlStatus>>().get(),
    )
}

async fn diagnostics(app: &AppHandle) -> Option<Diagnostics> {
    // Only a lamp that the app drives answers.
    app.state::<Published<Lamp>>().get().state?;
    let mut answers = app.state::<LastDiagnostics>().subscribe();
    app.state::<DeviceHandle>()
        .send_automatic(Command::GetDiagnostics);
    let answer = tokio::time::timeout(ANSWER_TIMEOUT, answers.changed()).await;
    answer.ok()?.ok()?;
    let diagnostics = answers.borrow();
    diagnostics.clone()
}

fn text(
    version: &str,
    lamp: &Lamp,
    diagnostics: Option<&Diagnostics>,
    settings: &Settings,
    control: &ControlStatus,
) -> String {
    let on = |on: bool| if on { "on" } else { "off" };
    let mut lines = vec![format!("Disled {version} on {OS} {ARCH}")];
    match &lamp.info {
        Some(info) => {
            let [major, minor] = info.protocol;
            lines.push(format!(
                "Lamp: firmware {}, board {}, protocol {major}.{minor}",
                info.firmware_version, info.board_revision
            ));
            lines.push(format!("Last restart: {}", json(&info.reset_cause)));
        }
        None => lines.push(format!("Lamp: {}", json(&lamp.connection.presence))),
    }
    if let Some(diagnostics) = diagnostics {
        lines.push(format!("Counters: {}", json(diagnostics)));
    }
    lines.push(format!("Settings: {}", json(settings)));
    lines.push(format!("Calls: {}", on(settings.calls.mic)));
    lines.push(format!("Plugin mode: {}", on(control.mode.is_some())));
    lines.push("System version:".into());
    lines.join("\n")
}

fn json(value: &impl Serialize) -> String {
    let json = serde_json::to_string(value).unwrap_or_default();
    json.trim_matches('"').to_owned()
}
