// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { refAutoReset, useThrottleFn } from '@vueuse/core';
import { computed } from 'vue';
import { useSettingsStore } from '@/stores/settings';
import { MOVE_UPDATE_MS } from '@/utils/lamp';

/** How long a slider shows the value of the hand after its last move, ms. */
const HELD_MS = 1000;

/** A setting on a slider. It first shows the value of the hand, or the thumb would jump back. */
export function useSettingSlider(setting: 'auto_bias' | 'manual_level' | 'touch_sensitivity') {
  const settings = useSettingsStore();
  const held = refAutoReset<number | null>(null, HELD_MS);
  const save = useThrottleFn(
    (value: number) => settings.update({ [setting]: value }),
    MOVE_UPDATE_MS,
    true,
  );
  return computed({
    get: () => held.value ?? settings.settings[setting],
    set: (value: number) => {
      held.value = value;
      void save(value);
    },
  });
}
