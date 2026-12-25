// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { describe, expect, it } from 'vitest';
import type { Xy } from '@/bindings/Xy';
import { DEFAULT_GAMUT, HUES, pointOf, screenOf, VIVIDNESS_MAX, xyOf } from './color';

const D65 = { x: 20493, y: 21561 };

/** The distance of two chromaticities in CIE 1976 u'v', where 0.004 is about the least the eye sees. */
function distance(a: Xy, b: Xy): number {
  const uv = ({ x, y }: Xy) => {
    const d = -2 * x + 12 * y + 3 * 65536;
    return [(4 * x) / d, (9 * y) / d] as const;
  };
  const [ua, va] = uv(a);
  const [ub, vb] = uv(b);
  return Math.hypot(ua - ub, va - vb);
}

describe('the square of the editor', () => {
  it('goes from the white of the lamp, which keeps the hue, to its LEDs', () => {
    expect(xyOf(DEFAULT_GAMUT, 120, 0)).toEqual(D65);
    expect(pointOf(DEFAULT_GAMUT, D65, 42)).toEqual({ hue: 42, vividness: 0 });
    for (const led of [DEFAULT_GAMUT.red, DEFAULT_GAMUT.green, DEFAULT_GAMUT.blue]) {
      const { hue, vividness } = pointOf(DEFAULT_GAMUT, led);
      expect(vividness).toBe(VIVIDNESS_MAX);
      expect(distance(xyOf(DEFAULT_GAMUT, hue, vividness), led)).toBeLessThan(0.01);
    }
  });

  it('puts the thumb back on the color of each of its points', () => {
    // A point a degree off near a primary gives the same color to the eye.
    let worst = 0;
    for (let hue = 0; hue < HUES; hue++) {
      for (const vividness of [1, 2, 5, 10, 25, 50, 75, VIVIDNESS_MAX]) {
        const xy = xyOf(DEFAULT_GAMUT, hue, vividness);
        const back = pointOf(DEFAULT_GAMUT, xy);
        expect(back.vividness, `${hue} ${vividness}`).toBe(vividness);
        worst = Math.max(worst, distance(xy, xyOf(DEFAULT_GAMUT, back.hue, back.vividness)));
      }
    }
    expect(worst).toBeLessThan(0.001);
  });
});

describe('a chromaticity on screen', () => {
  it('shows as on the tray icon', () => {
    const cases: [Xy, number[], PredefinedColorSpace?][] = [
      [D65, [255, 255, 255]],
      [D65, [255, 255, 255], 'display-p3'],
      [{ x: 41943, y: 21627 }, [255, 0, 0]],
      [{ x: 30097, y: 26924 }, [0xff, 0xad, 0x59]],
      [DEFAULT_GAMUT.green, [0, 255, 35]],
    ];
    for (const [xy, rgb, space = 'srgb'] of cases) {
      expect(screenOf(xy, space).map((channel) => Math.round(channel * 255))).toEqual(rgb);
    }
  });
});
