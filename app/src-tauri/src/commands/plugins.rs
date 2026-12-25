// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The plugins, their catalog and their approvals.

use std::fs::File;

use tauri::{AppHandle, State};

use crate::error::Error;
use crate::plugins::Plugins;
use crate::plugins::catalog::{self, CatalogError};
use crate::plugins::manifest::Reason;
use crate::plugins::view::{PluginSummary, PluginView};

/// The plugins, read again from their folder.
#[tauri::command]
pub async fn plugins_list(plugins: State<'_, Plugins>) -> Result<Vec<PluginView>, Error> {
    let views = plugins.ask(|host, _| {
        host.rescan();
        host.views()
    });
    Ok(views.await)
}

/// "Enable" in the question, for the fingerprint it showed.
/// False when the files changed since: the question must be asked again.
#[tauri::command]
pub async fn plugin_approve(
    plugins: State<'_, Plugins>,
    id: String,
    fingerprint: String,
) -> Result<bool, Error> {
    let approved = plugins.ask(move |host, outbox| host.approve(&id, &fingerprint, outbox));
    Ok(approved.await)
}

#[tauri::command]
pub async fn plugin_set_enabled(
    plugins: State<'_, Plugins>,
    id: String,
    enabled: bool,
) -> Result<(), Error> {
    let set = plugins.ask(move |host, outbox| host.set_enabled(&id, enabled, outbox));
    Ok(set.await?)
}

#[tauri::command]
pub async fn plugin_restart(plugins: State<'_, Plugins>, id: String) -> Result<(), Error> {
    Ok(plugins.ask(move |host, _| host.restart(&id)).await?)
}

/// The color of a state of a plugin, or the one of the plugin again, for
/// no `slot`.
#[tauri::command]
pub async fn plugin_set_color(
    plugins: State<'_, Plugins>,
    id: String,
    state: String,
    slot: Option<u8>,
) -> Result<(), Error> {
    let set = plugins.ask(move |host, outbox| host.set_color(&id, &state, slot, outbox));
    Ok(set.await?)
}

#[tauri::command]
pub async fn plugin_remove(plugins: State<'_, Plugins>, id: String) -> Result<(), Error> {
    Ok(plugins.remove(id).await?)
}

/// Imports the plugin of a zip file that the user picked; its approval
/// follows. A refusal gives its reason.
#[tauri::command]
pub async fn plugins_import(
    plugins: State<'_, Plugins>,
    path: String,
) -> Result<PluginView, Reason> {
    let zip = File::open(path).map_err(|_| Reason::Io)?;
    plugins.import(zip, false).await
}

#[tauri::command]
pub async fn plugins_catalog(app: AppHandle) -> Result<Vec<PluginSummary>, CatalogError> {
    catalog::read(&app).await
}

/// Installs a plugin of the catalog, in place of the plugin of that id. Its
/// approval follows, but for an update that asks for nothing more.
#[tauri::command]
pub async fn plugin_install(app: AppHandle, id: String) -> Result<PluginView, CatalogError> {
    catalog::install(&app, id).await
}
