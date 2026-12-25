// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { useThrottleFn, useWindowFocus } from '@vueuse/core';
import { computed, onScopeDispose, shallowRef, watch } from 'vue';
import type { Xy } from '@/bindings/Xy';
import { colorsPreview } from '@/ipc/commands';
import { useLampStore } from '@/stores/lamp';
import { useSettingsStore } from '@/stores/settings';
import { sameXy } from '@/utils/color';
import { MOVE_UPDATE_MS } from '@/utils/lamp';

/**
 * The unsaved shade of a color, tried on the lamp. A preview that ended waits
 * for the next move: the user may have chosen a color in the popup meanwhile.
 */
export function useColorDraft(saved: () => Xy) {
  const lamp = useLampStore();
  const settings = useSettingsStore();
  const focused = useWindowFocus();

  const draft = shallowRef<Xy | null>(null);
  const changed = computed(() => draft.value !== null);
  const xy = computed({
    get: () => draft.value ?? saved(),
    set: (next) => {
      draft.value = sameXy(next, saved()) ? null : next;
      start();
    },
  });

  const allowed = computed(
    () => changed.value && settings.settings.color_preview && lamp.state !== null && focused.value,
  );
  let previewing = false;
  // Reads what to show when it runs, so that a late call never follows the end.
  const show = useThrottleFn(
    () => {
      if (previewing && draft.value) {
        void colorsPreview(draft.value);
      }
    },
    MOVE_UPDATE_MS,
    true,
  );

  function start(): void {
    if (allowed.value) {
      previewing = true;
      void show();
    }
  }

  function end(): void {
    if (previewing) {
      previewing = false;
      void colorsPreview(null);
    }
  }

  function cancel(): void {
    draft.value = null;
  }

  watch(allowed, (still) => still || end(), { flush: 'sync' });
  watch(() => settings.settings.color_preview, start);
  // Saved, or replaced by an import.
  watch([() => saved().x, () => saved().y], cancel);
  onScopeDispose(end);

  return { xy, changed, cancel };
}
