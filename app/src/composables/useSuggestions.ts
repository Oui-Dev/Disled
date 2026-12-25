// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useColorsStore } from '@/stores/colors';
import { useLampStore } from '@/stores/lamp';
import { cssOf, sameXy, xyOf } from '@/utils/color';

const POINTS = [
  { key: 'yellow', hue: 50, vividness: 96 },
  { key: 'cyan', hue: 185, vividness: 86 },
  { key: 'blue', hue: 209, vividness: 78 },
  { key: 'violet', hue: 273, vividness: 55 },
  { key: 'magenta', hue: 308, vividness: 79 },
  { key: 'pink', hue: 323, vividness: 52 },
  { key: 'coolWhite', hue: 199, vividness: 5 },
] as const;

export function useSuggestions() {
  const { t } = useI18n();
  const lamp = useLampStore();
  const colors = useColorsStore();

  const suggestions = computed(() =>
    POINTS.map(({ key, hue, vividness }) => {
      const xy = xyOf(lamp.gamut, hue, vividness);
      return { value: key, label: t(`colors.suggestion.${key}`), color: cssOf(xy), xy };
    }),
  );

  /** The first one whose name and shade no color of the user has. */
  const free = computed(
    () =>
      suggestions.value.find(
        ({ label, xy }) =>
          !colors.custom.some((color) => color.name === label || sameXy(color.xy, xy)),
      ) ?? suggestions.value[0],
  );

  return { suggestions, free };
}
