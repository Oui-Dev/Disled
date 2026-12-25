// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { useMutationObserver, useResizeObserver } from '@vueuse/core';
import type { Ref } from 'vue';
import { popupResize } from '@/ipc/commands';

/** Keeps the popup as tall as its parts. If it could always scroll, a scrollbar would flash. */
export function usePopupAutoSize(...parts: Readonly<Ref<HTMLElement | null>>[]): void {
  const { style } = document.documentElement;
  style.overflowY = 'hidden';
  let asked = 0;

  async function fit(): Promise<void> {
    const height = Math.ceil(
      parts.reduce((sum, part) => sum + (part.value?.getBoundingClientRect().height ?? 0), 0),
    );
    if (height === asked) {
      return;
    }
    asked = height;
    const got = await popupResize(height);
    // A later request has the last word.
    if (height === asked) {
      style.overflowY = got < height ? 'auto' : 'hidden';
    }
  }

  useResizeObserver(parts, fit);
  // A hidden window reports no resize, so its content is watched too.
  useMutationObserver(document.body, fit, { childList: true, characterData: true, subtree: true });
}
