// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// Lamp firmware updates. The backend looks for the firmware on offer along
// with the app updates, and runs the update that the user asks for.

import { defineStore } from 'pinia';
import { computed } from 'vue';
import {
  firmwareCancel,
  firmwareCheck,
  firmwareDismiss,
  firmwareInstall,
  firmwareStatus,
} from '@/ipc/commands';
import { useBackendValue } from '@/ipc/events';
import { updateView } from '@/utils/flash';
import { compare } from '@/utils/version';
import { useErrorStore } from './errors';
import { useLampStore } from './lamp';

export const useFirmwareStore = defineStore('firmware', () => {
  const errors = useErrorStore();
  const lamp = useLampStore();

  const { value: status, ready } = useBackendValue('firmware-status', firmwareStatus, {
    checking: false,
    versions: [],
    error: null,
    checked_at: null,
    target: null,
    from: null,
    flash: { step: 'idle' },
    failure: null,
  });

  /** The newest firmware 3.x, when the lamp runs an older one, whatever its generation. */
  const updateForLamp = computed(() => {
    const newest = status.value.versions[0];
    const { info } = lamp;
    return newest && info && compare(newest, info.firmware) > 0 ? newest : null;
  });

  const view = computed(() => updateView(status.value, lamp.info?.firmware));
  const running = computed(
    () => view.value !== null && view.value.screen !== 'close' && view.value.screen !== 'failed',
  );
  const lampAway = computed(() => running.value && !lamp.connected);

  /** Looks for the firmware on offer, unless it is known. */
  async function look(): Promise<void> {
    await ready;
    if (!status.value.versions.length && !status.value.checking) {
      await firmwareCheck();
    }
  }

  return {
    ready,
    status,
    updateForLamp,
    view,
    running,
    lampAway,
    look,
    // The status events bring the result, in order with the other changes.
    check: firmwareCheck,
    install: (version: string) => errors.attempt(firmwareInstall(version)),
    cancel: () => errors.attempt(firmwareCancel()),
    dismiss: () => errors.attempt(firmwareDismiss()),
  };
});
