// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { refAutoReset } from '@vueuse/core';
import { useErrorStore } from '@/stores/errors';

/** How long "Copied" shows, ms. */
const COPIED_MS = 2000;

/**
 * "Copy": writes a text to the clipboard, which the app never reads, and
 * says "Copied" for a while; a failure becomes the last error. Not VueUse's
 * useClipboard, whose fallback reports a success even when it fails.
 */
export function useCopy() {
  const errors = useErrorStore();
  const copied = refAutoReset(false, COPIED_MS);

  /** Takes a text still on its way, since WebKit refuses a write that starts after the click. */
  async function copy(text: string | Promise<string>): Promise<void> {
    const blob = Promise.resolve(text).then((plain) => new Blob([plain], { type: 'text/plain' }));
    await errors.attempt(navigator.clipboard.write([new ClipboardItem({ 'text/plain': blob })]));
    copied.value = true;
  }

  return { copied, copy };
}
