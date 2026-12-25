// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

/** The touch cycle with a color one place up (-1) or down (1). */
export function moved(cycle: readonly number[], slot: number, by: -1 | 1): number[] {
  const at = cycle.indexOf(slot);
  const other = cycle[at + by];
  if (at < 0 || other === undefined) {
    return [...cycle];
  }
  return cycle.map((kept) => (kept === slot ? other : kept === other ? slot : kept));
}
