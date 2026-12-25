// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import type { Icon } from '@/bindings/Icon';

/** The icons a plugin may name, in full, since the bundle holds only the icons its code names. */
export const PLUGIN_ICONS: Record<Icon, string> = {
  terminal: 'i-lucide-terminal',
  timer: 'i-lucide-timer',
  bot: 'i-lucide-bot',
  code: 'i-lucide-code',
  'git-branch': 'i-lucide-git-branch',
  calendar: 'i-lucide-calendar',
  bell: 'i-lucide-bell',
  mail: 'i-lucide-mail',
  'message-square': 'i-lucide-message-square',
  music: 'i-lucide-music',
  headphones: 'i-lucide-headphones',
  coffee: 'i-lucide-coffee',
  zap: 'i-lucide-zap',
  puzzle: 'i-lucide-puzzle',
};
