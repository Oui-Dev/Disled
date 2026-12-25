// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { expect, it, vi } from 'vitest';
import { type EffectScope, effectScope, nextTick, ref } from 'vue';
import type { Xy } from '@/bindings/Xy';
import { MOVE_UPDATE_MS } from '@/utils/lamp';
import { useColorDraft } from './useColorDraft';

const SAVED = { x: 26500, y: 14800 };
const VIOLET = { x: 13800, y: 9200 };
const CYAN = { x: 11256, y: 18967 };

const previews: (Xy | null)[] = [];
const focused = ref(true);
vi.mock('@/ipc/commands', () => ({ colorsPreview: (xy: Xy | null) => previews.push(xy) }));
vi.mock('@/stores/lamp', () => ({ useLampStore: () => ({ state: {} }) }));
vi.mock('@/stores/settings', () => ({
  useSettingsStore: () => ({ settings: { color_preview: true } }),
}));
vi.mock('@vueuse/core', async (original) => ({
  ...(await original<typeof import('@vueuse/core')>()),
  useWindowFocus: () => focused,
}));

const saved = ref(SAVED);
let scope: EffectScope;
let draft: ReturnType<typeof useColorDraft>;

it.each<[string, () => void]>([
  ['a cancel', () => draft.cancel()],
  ['a save or an import', () => (saved.value = CYAN)],
  ['the end of the page', () => scope.stop()],
  [
    'a loss of the focus, even once it is back',
    () => {
      focused.value = false;
      focused.value = true;
    },
  ],
])('the lamp leaves the preview for good after %s', async (_what, end) => {
  vi.useFakeTimers();
  previews.length = 0;
  saved.value = SAVED;
  scope = effectScope();
  scope.run(() => {
    draft = useColorDraft(() => saved.value);
  });
  draft.xy.value = VIOLET;
  // Still on its way to the lamp at the end.
  draft.xy.value = CYAN;
  end();
  await nextTick();
  vi.advanceTimersByTime(MOVE_UPDATE_MS);
  expect(previews).toEqual([VIOLET, null]);
});
