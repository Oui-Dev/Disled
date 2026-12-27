// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! Disled desktop app: a tray icon with a popup for daily use, a main window for the
//! rest, the USB worker behind both, the control of the lamp, the plugins and the updates.

// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod calls;
mod colors;
mod commands;
mod control;
mod device;
mod error;
mod firmware;
mod i18n;
mod lamp;
mod logs;
mod net;
mod plugins;
mod published;
mod settings;
mod tray;
mod updates;
mod windows;

use serde::Serialize;
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_autostart::ManagerExt;

use control::ControlState;
use firmware::{FirmwareState, FirmwareStatus};
use i18n::Locale;
use lamp::{Lamp, LastDiagnostics};
use plugins::Plugins;
use plugins::view::PluginView;
use published::Published;
use settings::Settings;
use tray::TrayState;
use updates::{PendingUpdate, UpdateStatus};

/// Argument of the login item. Started with it at login, the app stays in
/// the tray.
const AUTOSTART_ARG: &str = "--autostart";

const EVENT_SETTINGS: &str = "settings-changed";
const EVENT_COLORS: &str = "colors-changed";
const EVENT_LOCALE: &str = "locale-changed";

/// Shares a value with the rest of the app, and with the windows through `event`.
fn publish<T>(app: &AppHandle, event: &'static str, value: T)
where
    T: Clone + PartialEq + Serialize + Send + Sync + 'static,
{
    app.manage(Published::new(app, event, value));
}

/// Loads the settings and the palette, and saves them once, corrected. At
/// the very first launch of an installed app, it turns on start at login,
/// but never under `tauri dev`, which would register the debug executable.
fn init_settings(app: &AppHandle) -> Settings {
    let (mut settings, palette) = settings::load(app);
    if !settings.autostart_initialized && !cfg!(debug_assertions) {
        // Tried again at the next launch when the system refuses it.
        settings.autostart_initialized = app
            .autolaunch()
            .enable()
            .inspect_err(|e| log::warn!("turn on start at login: {e}"))
            .is_ok();
    }
    let locale = Locale::of(settings.language);
    publish(app, EVENT_SETTINGS, settings);
    publish(app, EVENT_COLORS, palette.clone());
    publish(app, EVENT_LOCALE, locale);
    if let Err(error) =
        settings::save_palette(app, palette).and_then(|()| settings::save(app, settings))
    {
        log::warn!("save the settings: {error:#}");
    }
    settings
}

fn main() {
    logs::record_panics();
    let started_at_login = std::env::args().any(|arg| arg == AUTOSTART_ARG);
    let app = tauri::Builder::default()
        // First, so that a second launch only shows the popup of the running
        // app.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windows::show_popup(app);
        }))
        // Before the others, whose failures it records.
        .plugin(logs::plugin())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args([AUTOSTART_ARG])
                .build(),
        )
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // From Rust only: no window has its permission.
        .plugin(tauri_plugin_opener::init())
        .manage(TrayState::default())
        .manage(LastDiagnostics::default())
        .manage(windows::PopupState::default())
        .manage(PendingUpdate::default())
        .manage(FirmwareState::default())
        .setup(move |app| {
            // The shortcut of the developer tools, in debug builds only,
            // which a capability file would grant to every build.
            #[cfg(debug_assertions)]
            app.add_capability(
                tauri::ipc::CapabilityBuilder::new("devtools")
                    .window("*")
                    .permission("core:webview:allow-internal-toggle-devtools"),
            )?;

            let handle = app.handle().clone();
            log::info!(
                "Disled {} on {} {}",
                handle.package_info().version,
                std::env::consts::OS,
                std::env::consts::ARCH
            );
            let settings = init_settings(&handle);
            publish(&handle, updates::EVENT_STATUS, UpdateStatus::default());
            publish(&handle, firmware::EVENT_STATUS, FirmwareStatus::default());
            publish(&handle, lamp::EVENT_LAMP, Lamp::default());
            let mode = settings::load_mode(&handle);
            let control = ControlState::new(settings.calls, calls::available(), mode);
            publish(&handle, control::EVENT_CONTROL, control.status());
            app.manage(control);
            let (device, worker) = device::new();
            app.manage(device);
            publish(&handle, plugins::EVENT_PLUGINS, Vec::<PluginView>::new());
            plugins::start(&handle)?;
            handle.set_theme(settings.color_mode.theme());
            tray::create(&handle)?;
            windows::create_popup(&handle)?;
            let owner = handle.clone();
            worker.spawn(move |event| lamp::on_event(&owner, event));
            tauri::async_runtime::spawn(lamp::follow(handle.clone()));
            // A new version most often follows an update, whose restart keeps
            // the arguments, `--autostart` included. It checks again at once
            // and shows the popup, so that a lamp update shows next.
            let new_version = settings::first_launch_of_version(&handle);
            updates::spawn_automatic_checks(handle.clone(), new_version);
            if !started_at_login || new_version {
                windows::show_popup(&handle);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::lamp::lamp_get,
            commands::lamp::device_send,
            commands::lamp::lamp_choose,
            commands::control::control_get,
            commands::control::control_set_mode,
            commands::plugins::plugins_list,
            commands::plugins::plugin_approve,
            commands::plugins::plugin_set_enabled,
            commands::plugins::plugin_restart,
            commands::plugins::plugin_set_color,
            commands::plugins::plugin_remove,
            commands::plugins::plugins_import,
            commands::plugins::plugins_catalog,
            commands::plugins::plugin_install,
            commands::colors::colors_get,
            commands::colors::colors_save_custom,
            commands::colors::colors_rename_original,
            commands::colors::colors_set_cycle,
            commands::colors::colors_delete,
            commands::colors::colors_share_code,
            commands::colors::colors_read_code,
            commands::colors::colors_import,
            commands::colors::colors_preview,
            commands::windows::save_csv,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::settings::locale_get,
            commands::settings::autostart_get,
            commands::settings::autostart_set,
            commands::updates::update_status,
            commands::updates::update_check,
            commands::updates::update_install,
            commands::updates::firmware_status,
            commands::updates::firmware_check,
            commands::updates::firmware_install,
            commands::updates::firmware_cancel,
            commands::updates::firmware_dismiss,
            commands::windows::open_window,
            commands::windows::popup_resize,
            commands::windows::popup_hide,
            commands::windows::open_link,
            commands::windows::quit,
            commands::report::report
        ])
        .build(tauri::generate_context!())
        .expect("error while building the Disled app");

    // No Dock icon, since the app lives in the menu bar. Given before the
    // event loop, the policy is the one the launch applies. Set in the setup,
    // it changed after the launch had activated the app, and the change
    // deactivated it, which hid the popup the launch had just shown.
    #[cfg(target_os = "macos")]
    let app = {
        let mut app = app;
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        app
    };

    let mut restarting = false;
    app.run(move |app, event| match event {
        // A tray app keeps running with no window open; Quit calls exit(0),
        // which comes with an exit code.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::ExitRequested {
            code: Some(code), ..
        } => restarting = code == tauri::RESTART_EXIT_CODE,
        // Every way out but the installer of an update on Windows (updates.rs).
        RunEvent::Exit => {
            windows::hide_all(app);
            control::release(app, restarting);
            // The plugins may take seconds to stop: a launch meanwhile starts a new app.
            tauri_plugin_single_instance::destroy(app);
            app.state::<Plugins>().shutdown();
        }
        // Opening the app again from the Finder, Spotlight or the Launchpad
        // starts no second process on macOS: the running app hears it here.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => windows::show_popup(app),
        _ => {}
    });
}

/// Guards on what the windows copy of the backend: the names of the
/// commands and the events, and some limits and codes. TypeScript cannot
/// import them, so these tests read the files of the windows.
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use disled_protocol::{
        AUTO_BIAS_MAX, AUTO_BIAS_MIN, Command, TOUCH_SENSITIVITY_MAX, TOUCH_SENSITIVITY_MIN,
    };

    use super::*;

    #[test]
    fn the_windows_invoke_the_commands_of_the_backend() {
        // The first list of the file is that of main(), above these tests.
        let main = include_str!("main.rs");
        let (_, list) = main.split_once("generate_handler![").expect("the handlers");
        let (list, _) = list.split_once(']').expect("the end of the handlers");
        let handled: BTreeSet<&str> = list
            .split(',')
            .filter_map(|path| path.trim().rsplit("::").next())
            .filter(|name| !name.is_empty())
            .collect();
        let commands = include_str!("../../src/ipc/commands.ts");
        let invoked: BTreeSet<&str> = commands
            .split("invoke('")
            .skip(1)
            .filter_map(|call| call.split_once('\'').map(|(name, _)| name))
            .collect();
        assert_eq!(invoked, handled);
    }

    #[test]
    fn the_windows_listen_to_the_events_of_the_backend() {
        let events = include_str!("../../src/ipc/events.ts");
        let listened: BTreeSet<&str> = events
            .lines()
            .filter_map(|line| line.trim().strip_prefix('\'')?.split_once("':"))
            .map(|(name, _)| name)
            .collect();
        let sent = BTreeSet::from([
            lamp::EVENT_LAMP,
            lamp::EVENT_MESSAGE,
            lamp::EVENT_PROTOCOL_ERROR,
            EVENT_SETTINGS,
            EVENT_COLORS,
            EVENT_LOCALE,
            control::EVENT_CONTROL,
            plugins::EVENT_PLUGINS,
            updates::EVENT_STATUS,
            firmware::EVENT_STATUS,
            windows::EVENT_PAGE,
        ]);
        assert_eq!(listened, sent);
    }

    #[test]
    fn the_windows_keep_the_limits_and_codes_of_the_backend() {
        let lamp = include_str!("../../src/utils/lamp.ts");
        for kept in [
            format!("AUTO_BIAS_MIN = {AUTO_BIAS_MIN}"),
            format!("AUTO_BIAS_MAX = {AUTO_BIAS_MAX}"),
            format!("TOUCH_SENSITIVITY_MIN = {TOUCH_SENSITIVITY_MIN}"),
            format!("TOUCH_SENSITIVITY_MAX = {TOUCH_SENSITIVITY_MAX}"),
            format!("CUSTOM_MAX = {}", colors::CUSTOM_MAX),
            format!("PREVIEW_SLOT = {}", colors::PREVIEW_SLOT),
            format!("CMD_SELF_TEST = {:#04x}", Command::SelfTest.code()),
        ] {
            assert!(
                lamp.contains(&format!("export const {kept};")),
                "lamp.ts lacks {kept}"
            );
        }
        let colors = tray::BUILT_IN_COLORS.map(|(key, [r, g, b])| {
            format!("  {{ key: '{key}', swatch: '#{r:02x}{g:02x}{b:02x}' }},\n")
        });
        let colors = colors.concat();
        assert!(lamp.contains(&colors), "lamp.ts lacks {colors}");
    }
}
