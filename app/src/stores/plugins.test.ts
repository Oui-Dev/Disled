// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { createPinia } from 'pinia';
import { expect, it, vi } from 'vitest';
import { usePluginsStore } from './plugins';

let files = 'shown';
vi.mock('@/ipc/commands', () => ({
  pluginsList: async () => [{ id: 'timer', fingerprint: files }],
  pluginApprove: async (_id: string, fingerprint: string) => fingerprint === files,
}));
vi.mock('@tauri-apps/api/webviewWindow', () => ({
  getCurrentWebviewWindow: () => ({ listen: async () => {}, onFocusChanged: async () => {} }),
}));

it('approves the files that the question showed, never those that replaced them', async () => {
  const plugins = usePluginsStore(createPinia());
  await plugins.ready;
  files = 'changed';
  expect(await plugins.approve('timer', 'shown')).toBe(false);
  expect(plugins.plugins[0]?.fingerprint).toBe('changed');
  expect(await plugins.approve('timer', 'shown')).toBe(false);
});
