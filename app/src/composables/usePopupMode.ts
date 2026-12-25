// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { useLocalStorage } from '@vueuse/core';
import { computed, ref, watch } from 'vue';
import { useControlStore } from '@/stores/control';

/**
 * Who chooses the color. Going to the integrations follows the last one, which
 * the backend forgets, or the only one. Otherwise their list shows, `browsing`.
 */
export function usePopupMode() {
  const control = useControlStore();
  const last = useLocalStorage('last-integration', '');
  const browsing = ref(false);

  watch(
    () => control.status.mode,
    (id) => {
      if (id) {
        last.value = id;
      }
    },
    { immediate: true },
  );

  const mode = computed<'manual' | 'integration'>({
    get: () => (control.status.mode || browsing.value ? 'integration' : 'manual'),
    set: (next) => {
      browsing.value = next === 'integration';
      if (next === 'manual') {
        void control.setMode(null);
        return;
      }
      const { integrations } = control.status;
      const source =
        integrations.find(({ id }) => id === last.value)
        ?? (integrations.length === 1 ? integrations[0] : undefined);
      if (source) {
        void control.setMode(source.id);
      }
    },
  });

  return { mode, browsing };
}
