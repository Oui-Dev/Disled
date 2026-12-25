// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// App updates. The backend checks GitHub at start-up and then once a day,
// and installs the update on request.

import { defineStore } from 'pinia';
import { updateCheck, updateInstall, updateStatus } from '@/ipc/commands';
import { useBackendValue } from '@/ipc/events';
import { useErrorStore } from './errors';

export const useUpdatesStore = defineStore('updates', () => {
  const errors = useErrorStore();

  const { value: status, ready } = useBackendValue('update-status', updateStatus, {
    checking: false,
    available: null,
    progress: null,
    error: null,
    checked_at: null,
  });

  return {
    ready,
    status,
    // The status events bring the result, in order with the other changes.
    check: updateCheck,
    /** Downloads and installs the update; the app restarts once it is done. */
    install: () => errors.attempt(updateInstall()),
  };
});
