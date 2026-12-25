// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// Settings saved on this computer by the backend, which applies them to the lamp at
// every connection and to the app. Every window keeps a copy, refreshed by
// `settings-changed`.

import { defineStore } from 'pinia';
import { ref, type ShallowRef } from 'vue';
import type { Settings } from '@/bindings/Settings';
import { autostartGet, autostartSet, localeGet, settingsGet, settingsSet } from '@/ipc/commands';
import { useBackendValue } from '@/ipc/events';
import { useErrorStore } from './errors';

export const useSettingsStore = defineStore('settings', () => {
  const errors = useErrorStore();

  const saved = useBackendValue('settings-changed', settingsGet);
  const language = useBackendValue('locale-changed', localeGet, 'en');
  const autostart = ref(false);

  const ready = Promise.all([
    saved.ready,
    language.ready,
    autostartGet().then((enabled) => {
      autostart.value = enabled;
    }),
  ]);

  /** `settings-changed` brings the result. */
  async function update(patch: Partial<Settings>): Promise<void> {
    await errors.attempt(settingsSet(patch));
  }

  async function setAutostart(enabled: boolean): Promise<void> {
    autostart.value = await errors.attempt(autostartSet(enabled));
  }

  return {
    /** Never null in a component, since the window mounts after `ready`. */
    settings: saved.value as ShallowRef<Settings>,
    /** The language in force: the setting, or the system's when it says so. */
    locale: language.value,
    autostart,
    ready,
    update,
    setAutostart,
  };
});
