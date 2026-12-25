// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// The Tauri commands of the backend (src-tauri/src/commands/), typed. Failed
// commands reject with the backend's error message.

import { invoke } from '@tauri-apps/api/core';
import type { Command } from '@/bindings/Command';
import type { ControlStatus } from '@/bindings/ControlStatus';
import type { FirmwareStatus } from '@/bindings/FirmwareStatus';
import type { Lamp } from '@/bindings/Lamp';
import type { LampChoice } from '@/bindings/LampChoice';
import type { Link } from '@/bindings/Link';
import type { Locale } from '@/bindings/Locale';
import type { Page } from '@/bindings/Page';
import type { Palette } from '@/bindings/Palette';
import type { PluginSummary } from '@/bindings/PluginSummary';
import type { PluginView } from '@/bindings/PluginView';
import type { Settings } from '@/bindings/Settings';
import type { UpdateStatus } from '@/bindings/UpdateStatus';
import type { Xy } from '@/bindings/Xy';

export function lampGet(): Promise<Lamp> {
  return invoke('lamp_get');
}

/** Queues a command for the lamp; replies arrive as `device-message` events. */
export function deviceSend(command: Command): Promise<void> {
  return invoke('device_send', { command });
}

/** What the user chose for the lamp. A color slot also leaves the integration. */
export function lampChoose(choice: LampChoice): Promise<void> {
  return invoke('lamp_choose', { choice });
}

/** What the windows show of the control, for a window that starts. */
export function controlGet(): Promise<ControlStatus> {
  return invoke('control_get');
}

/** The source the lamp follows: an integration, or null for the user. */
export function controlSetMode(mode: string | null): Promise<void> {
  return invoke('control_set_mode', { mode });
}

/** The plugins, read again from their folder. */
export function pluginsList(): Promise<PluginView[]> {
  return invoke('plugins_list');
}

/** "Enable" in the question, for the fingerprint it showed. False when the files changed since. */
export function pluginApprove(id: string, fingerprint: string): Promise<boolean> {
  return invoke('plugin_approve', { id, fingerprint });
}

/** Turning a plugin on needs the approval of its files as they are. */
export function pluginSetEnabled(id: string, enabled: boolean): Promise<void> {
  return invoke('plugin_set_enabled', { id, enabled });
}

export function pluginRestart(id: string): Promise<void> {
  return invoke('plugin_restart', { id });
}

/** The color of a state of a plugin, a slot of the palette, or null for the color of the plugin. */
export function pluginSetColor(id: string, state: string, slot: number | null): Promise<void> {
  return invoke('plugin_set_color', { id, state, slot });
}

export function pluginRemove(id: string): Promise<void> {
  return invoke('plugin_remove', { id });
}

/** Imports the plugin of a zip file; rejects with the reason of a refusal. */
export function pluginsImport(path: string): Promise<PluginView> {
  return invoke('plugins_import', { path });
}

/** The catalog of plugins, read from the network; rejects with a CatalogError. */
export function pluginsCatalog(): Promise<PluginSummary[]> {
  return invoke('plugins_catalog');
}

/** Installs a plugin of the catalog; rejects with a CatalogError. */
export function pluginInstall(id: string): Promise<PluginView> {
  return invoke('plugin_install', { id });
}

export function colorsGet(): Promise<Palette> {
  return invoke('colors_get');
}

/** Saves a custom color, with no slot for a new one, and resolves to its slot. */
export function colorsSaveCustom(slot: number | null, name: string, xy: Xy): Promise<number> {
  return invoke('colors_save_custom', { slot, name, xy });
}

/** Names a built-in color, null for its default name. */
export function colorsRenameOriginal(slot: number, name: string | null): Promise<void> {
  return invoke('colors_rename_original', { slot, name });
}

export function colorsSetCycle(slots: number[]): Promise<void> {
  return invoke('colors_set_cycle', { slots });
}

/** Deletes a custom color, even in use: the backend applies the fallbacks. */
export function colorsDelete(slot: number): Promise<void> {
  return invoke('colors_delete', { slot });
}

export function colorsShareCode(): Promise<string> {
  return invoke('colors_share_code');
}

/** The colors of a pasted text, null when it holds no readable code. */
export function colorsReadCode(text: string): Promise<Palette | null> {
  return invoke('colors_read_code', { text });
}

export function colorsImport(text: string): Promise<void> {
  return invoke('colors_import', { text });
}

/** Shows a color on the lamp while the editor changes it; null ends the preview. */
export function colorsPreview(xy: Xy | null): Promise<void> {
  return invoke('colors_preview', { xy });
}

/** Writes a recording to a `.csv` file chosen in a save dialog. */
export function saveCsv(path: string, contents: string): Promise<void> {
  return invoke('save_csv', { path, contents });
}

export function settingsGet(): Promise<Settings> {
  return invoke('settings_get');
}

/** Saves settings; the backend applies what changed to the app and to the lamp. */
export function settingsSet(patch: Partial<Settings>): Promise<void> {
  return invoke('settings_set', { patch });
}

/** The language of the app now: the setting, or the system's. */
export function localeGet(): Promise<Locale> {
  return invoke('locale_get');
}

export function autostartGet(): Promise<boolean> {
  return invoke('autostart_get');
}

/** Turns start at login on or off; resolves to the state now in force. */
export function autostartSet(enabled: boolean): Promise<boolean> {
  return invoke('autostart_set', { enabled });
}

export function updateStatus(): Promise<UpdateStatus> {
  return invoke('update_status');
}

/** `update-status` events bring the result. */
export function updateCheck(): Promise<void> {
  return invoke('update_check');
}

/** `update-status` events tell the progress and a failure. On success the app restarts. */
export function updateInstall(): Promise<void> {
  return invoke('update_install');
}

export function firmwareStatus(): Promise<FirmwareStatus> {
  return invoke('firmware_status');
}

/** `firmware-status` events bring the result. */
export function firmwareCheck(): Promise<void> {
  return invoke('firmware_check');
}

/** Starts the update to a version of the list, "X.Y.Z"; `firmware-status` events follow it. */
export function firmwareInstall(version: string): Promise<void> {
  return invoke('firmware_install', { version });
}

/** Stops an update that waits for the bootloader. */
export function firmwareCancel(): Promise<void> {
  return invoke('firmware_cancel');
}

/** Forgets the result of the last lamp update. */
export function firmwareDismiss(): Promise<void> {
  return invoke('firmware_dismiss');
}

export function openWindow(page: Page): Promise<void> {
  return invoke('open_window', { page });
}

/**
 * Fits the popup to this height (CSS pixels), against the tray icon;
 * resolves with the height it got, shorter on a small screen.
 */
export function popupResize(height: number): Promise<number> {
  return invoke('popup_resize', { height });
}

export function popupHide(): Promise<void> {
  return invoke('popup_hide');
}

/** Opens a page in the browser, or a folder in the file manager. */
export function openLink(link: Link): Promise<void> {
  return invoke('open_link', { link });
}

export function quit(): Promise<void> {
  return invoke('quit');
}

/** The text to paste in an issue. */
export function report(): Promise<string> {
  return invoke('report');
}
