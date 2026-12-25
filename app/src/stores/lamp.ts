// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// The lamp as one window sees it: the connection, its identity (INFO), the
// colors it can show (GAMUT) and its state (STATE). The lamp owns its
// state, so the window only shows the last STATE message and sends commands.

import { defineStore } from 'pinia';
import { computed, watch } from 'vue';
import type { Command } from '@/bindings/Command';
import type { LampChoice } from '@/bindings/LampChoice';
import { deviceSend, lampChoose, lampGet } from '@/ipc/commands';
import { on, useBackendValue } from '@/ipc/events';
import { DEFAULT_GAMUT } from '@/utils/color';
import { useErrorStore } from './errors';

export const useLampStore = defineStore('lamp', () => {
  const errors = useErrorStore();

  const { value: lamp, ready } = useBackendValue('lamp-changed', lampGet, {
    connection: { presence: 'searching', debug_build: false, generation: null },
    info: null,
    gamut: null,
    state: null,
  });

  const connection = computed(() => lamp.value.connection);
  const connected = computed(() => connection.value.presence === 'connected');
  /** Null until the lamp answers. The app drives a `current` one only. */
  const generation = computed(() => connection.value.generation);
  const info = computed(() => lamp.value.info);
  /** Null without a version 3 lamp, the one the controls drive. */
  const state = computed(() => lamp.value.state);
  /**
   * The triangle of the colors the lamp shows, as the last lamp told it,
   * which the editor of the colors offers.
   */
  const gamut = computed(() => lamp.value.gamut ?? DEFAULT_GAMUT);

  watch(connected, (now) => {
    if (now) {
      errors.clear();
    }
  });
  void on('device-message', ({ message }) => {
    if (message.kind === 'error') {
      errors.report({ kind: 'rejected', command: message.command, error: message.error });
    } else if (
      message.kind === 'self_test_result'
      && errors.last?.kind === 'rejected'
      && errors.last.error === 'busy'
    ) {
      // The lamp was busy with this test.
      errors.clear();
    }
  });
  void on('device-protocol-error', (detail) => errors.report({ kind: 'unreadable', detail }));

  return {
    ready,
    connection,
    connected,
    generation,
    info,
    state,
    gamut,
    send: (command: Command) => errors.attempt(deviceSend(command)),
    choose: (choice: LampChoice) => errors.attempt(lampChoose(choice)),
  };
});
