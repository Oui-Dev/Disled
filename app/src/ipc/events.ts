// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// The events the backend sends, to every window or to one, and their payloads.

import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { type ShallowRef, shallowRef } from 'vue';
import type { ControlStatus } from '@/bindings/ControlStatus';
import type { FirmwareStatus } from '@/bindings/FirmwareStatus';
import type { Frame } from '@/bindings/Frame';
import type { Lamp } from '@/bindings/Lamp';
import type { Locale } from '@/bindings/Locale';
import type { Page } from '@/bindings/Page';
import type { Palette } from '@/bindings/Palette';
import type { PluginView } from '@/bindings/PluginView';
import type { Settings } from '@/bindings/Settings';
import type { UpdateStatus } from '@/bindings/UpdateStatus';

interface Events {
  /** The lamp, its connection and its state (lamp.rs). */
  'lamp-changed': Lamp;
  /** Any other message of the lamp, such as its telemetry. */
  'device-message': Frame;
  /** A report from a version 3 lamp that the backend could not decode. */
  'device-protocol-error': string;
  /** Any window changed the settings. */
  'settings-changed': Settings;
  /** Any window changed the colors. */
  'colors-changed': Palette;
  /** The language of the app changed, through a setting or the system's. */
  'locale-changed': Locale;
  /** The source the lamp follows, the call, the integrations on offer (control.rs). */
  'control-changed': ControlStatus;
  'plugins-changed': PluginView[];
  'update-status': UpdateStatus;
  'firmware-status': FirmwareStatus;
  /** The page to show, for a main window already open. */
  'window-page': Page;
}

/**
 * Calls `handler` with the payload of each `event` sent to every window or to
 * this one. A listener of any target would also get those sent to another
 * window, as the telemetry for the main one.
 */
export function on<E extends keyof Events>(
  event: E,
  handler: (payload: Events[E]) => void,
): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen<Events[E]>(event, ({ payload }) => handler(payload));
}

interface BackendValue<T> {
  value: ShallowRef<T>;
  ready: Promise<void>;
}

/**
 * The copy of a backend value that a store keeps: `initial` until the first
 * answer, `ready`. Every change comes with the event, so once one is heard,
 * the answer of `read`, which may be older, is dropped.
 */
export function useBackendValue<E extends keyof Events>(
  event: E,
  read: () => Promise<Events[E]>,
): BackendValue<Events[E] | null>;
export function useBackendValue<E extends keyof Events>(
  event: E,
  read: () => Promise<Events[E]>,
  initial: Events[E],
): BackendValue<Events[E]>;
export function useBackendValue<E extends keyof Events>(
  event: E,
  read: () => Promise<Events[E]>,
  initial: Events[E] | null = null,
): BackendValue<Events[E] | null> {
  const value = shallowRef(initial) as ShallowRef<Events[E] | null>;
  async function start(): Promise<void> {
    let heard = false;
    await on(event, (payload) => {
      heard = true;
      value.value = payload;
    });
    const current = await read();
    if (!heard) {
      value.value = current;
    }
  }
  return { value, ready: start() };
}
