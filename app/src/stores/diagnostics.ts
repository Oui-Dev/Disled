// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// Lamp diagnostics (GET_DIAGNOSTICS), asked every REFRESH_MS while the
// page Lamp shows, and the self-test (SELF_TEST).

import { useIntervalFn } from '@vueuse/core';
import { defineStore } from 'pinia';
import { ref, watch } from 'vue';
import type { Diagnostics } from '@/bindings/Diagnostics';
import type { SelfTestResult } from '@/bindings/SelfTestResult';
import { deviceSend } from '@/ipc/commands';
import { on } from '@/ipc/events';
import { CMD_SELF_TEST } from '@/utils/lamp';
import { useLampStore } from './lamp';

/** How often the diagnostics are asked, ms. */
const REFRESH_MS = 2000;

export const useDiagnosticsStore = defineStore('diagnostics', () => {
  const lamp = useLampStore();

  const diagnostics = ref<Diagnostics | null>(null);
  const selfTestRunning = ref(false);
  const selfTestResult = ref<SelfTestResult | null>(null);
  /** Set by the page that shows them. */
  const shown = ref(false);

  const listening = on('device-message', ({ message }) => {
    switch (message.kind) {
      case 'diagnostics':
        diagnostics.value = message;
        break;
      case 'self_test_result':
        selfTestRunning.value = false;
        // Cut short by the sleep of the computer, a test says nothing.
        selfTestResult.value = message.completed ? message : null;
        break;
      case 'error':
        if (message.command === CMD_SELF_TEST) {
          selfTestRunning.value = false;
        }
        break;
    }
  });

  const polling = useIntervalFn(
    async () => {
      // Once the replies have a listener.
      await listening;
      await deviceSend({ kind: 'get_diagnostics' });
    },
    REFRESH_MS,
    { immediate: false, immediateCallback: true },
  );
  watch(
    () => shown.value && lamp.state !== null,
    (active) => (active ? polling.resume() : polling.pause()),
  );

  watch(
    () => lamp.connected,
    (connected) => {
      if (!connected) {
        diagnostics.value = null;
        selfTestRunning.value = false;
        selfTestResult.value = null;
      }
    },
  );

  async function startSelfTest(): Promise<void> {
    if (selfTestRunning.value) {
      return;
    }
    selfTestRunning.value = true;
    selfTestResult.value = null;
    await lamp.send({ kind: 'self_test' });
  }

  return { diagnostics, shown, selfTestRunning, selfTestResult, startSelfTest };
});
