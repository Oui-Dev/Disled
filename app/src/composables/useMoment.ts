// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { useNow } from '@vueuse/core';
import { useI18n } from 'vue-i18n';

/** "10:35", or "Wed 18:12" on another day, `at` in seconds since 1970. */
export function useMoment() {
  const { d } = useI18n();
  const now = useNow({ interval: 60_000 });
  return (at: number): string => {
    const date = new Date(at * 1000);
    return d(date, date.toDateString() === now.value.toDateString() ? 'time' : 'dayTime');
  };
}
