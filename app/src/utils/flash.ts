// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import type { FirmwareStatus } from '@/bindings/FirmwareStatus';
import type { Flash } from '@/bindings/Flash';
import { compare } from './version';

export const UPDATE_STEPS = ['download', 'open', 'install', 'close'] as const;

type UpdateStep = (typeof UPDATE_STEPS)[number];

export interface UpdateView {
  screen: UpdateStep | 'driver' | 'device' | 'failed';
  /** The step it is at, or stopped at. */
  step: UpdateStep;
}

function viewOf(flash: Flash): UpdateView | null {
  switch (flash.step) {
    case 'idle':
      return null;
    case 'downloading':
      return { screen: 'download', step: 'download' };
    case 'waiting_for_bootloader':
      return { screen: 'open', step: 'open' };
    case 'driver_missing':
      return { screen: 'driver', step: 'open' };
    case 'no_permission':
    case 'several_bootloaders':
    case 'other_chip':
      return { screen: 'device', step: 'open' };
    case 'flashing':
    case 'waiting_for_lamp':
      return { screen: 'install', step: 'install' };
    case 'done':
      return { screen: 'close', step: 'close' };
  }
}

/**
 * The screen of an update, null without one. A lamp that was late to start may
 * still come back with the new `firmware`, and the update is then done.
 */
export function updateView(
  { flash, failure, target }: Pick<FirmwareStatus, 'flash' | 'failure' | 'target'>,
  firmware?: readonly number[],
): UpdateView | null {
  const view = viewOf(flash);
  if (!view || !failure) {
    return view;
  }
  const back = target !== null && firmware !== undefined && compare(target, firmware) === 0;
  return failure.kind === 'no_restart' && back
    ? { screen: 'close', step: 'close' }
    : { screen: 'failed', step: view.step };
}
