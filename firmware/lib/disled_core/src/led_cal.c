/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "led_cal.h"

#include <stddef.h>

#include "mul_div.h"

#define N          LED_LIGHT_TICKS
#define LU_SUBTICK 256u /* LU per sub-tick in the linear part */
#define TABLE_UNIT 16u  /* LU per unit of a table entry */

_Static_assert(LED_DUTY_FULL + (uint32_t)(-LED_OFFSET_MIN) <= 0xFFFFu,
               "100 % duty less the lowest offset fits the 16 bits of mul_div");
_Static_assert(LED_PWM_PERIOD >= LED_LIGHT_TICKS, "the light tables end within a period");

static const rgb16_t black = { 0, 0, 0 };

/* The drive of the chromaticity x, y through the matrix, unscaled. With x,
 * y and z = 1 - x - y from 0 to 65535 each, and the magnitudes of a row at
 * most 32767 in all, |d| < 2^31. */
static void through(const led_color_cal_t *cal, uint32_t x, uint32_t y,
                    int32_t d[LED_CHANNEL_COUNT])
{
    const int32_t in[3] = { (int32_t)x, (int32_t)y, (int32_t)(XY_ONE - x - y) };
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        int32_t sum = 0;
        for (size_t j = 0; j < 3u; j++) {
            sum += (int32_t)cal->matrix[i][j] * in[j];
        }
        d[i] = sum;
    }
}

bool led_cal_xy_valid(xy16_t xy)
{
    return xy.y != 0u && (uint32_t)xy.x + xy.y <= XY_ONE;
}

rgb16_t led_cal_drive(const led_color_cal_t *cal, xy16_t xy)
{
    if (!led_cal_xy_valid(xy)) {
        return black;
    }
    /* With y at 1 or more, z <= 65535. */
    int32_t d[LED_CHANNEL_COUNT];
    int32_t white[LED_CHANNEL_COUNT];
    through(cal, xy.x, xy.y, d);
    through(cal, LED_WHITE_X, LED_WHITE_Y, white);

    /* Outside the gamut, add k white, k = max(-d / white) over the negative
     * channels: the channel m that sets k reads 0. */
    size_t m = LED_CHANNEL_COUNT;
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        if (d[i] < 0 &&
            (m == LED_CHANNEL_COUNT || -(int64_t)d[i] * white[m] > -(int64_t)d[m] * white[i])) {
            m = i;
        }
    }
    uint64_t e[LED_CHANNEL_COUNT];
    uint64_t top = 0;
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        if (m == LED_CHANNEL_COUNT) {
            e[i] = (uint64_t)d[i]; /* no channel is negative */
        } else {
            /* white[m] * (d[i] + k * white[i]), from 0 to below 2^63. */
            e[i] = (uint64_t)((int64_t)d[i] * white[m] - (int64_t)d[m] * white[i]);
        }
        if (e[i] > top) {
            top = e[i];
        }
    }
    if (top == 0u) {
        return black;
    }

    /* The largest channel to 65535, without a 64-bit division: 65535^2 < 2^32. */
    uint32_t shift = 0;
    while ((top >> shift) > 0xFFFFu) {
        shift++;
    }
    const uint32_t den = (uint32_t)(top >> shift);
    uint16_t out[LED_CHANNEL_COUNT];
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        out[i] = (uint16_t)(((uint32_t)(e[i] >> shift) * 65535u + den / 2u) / den);
    }
    const rgb16_t result = { out[LED_CHANNEL_RED], out[LED_CHANNEL_GREEN], out[LED_CHANNEL_BLUE] };
    return result;
}

uint16_t led_cal_duty(const led_light_cal_t *cal, uint32_t light)
{
    if (light == 0u) {
        return 0;
    }
    if (light > LED_LIGHT_FULL) {
        light = LED_LIGHT_FULL;
    }
    /* The full light is (LED_DUTY_FULL - offset) * 256 LU. */
    const uint32_t span = (uint32_t)((int32_t)LED_DUTY_FULL - cal->offset);
    const uint32_t lu = mul_div(light, span, 65535u);
    const uint32_t table_top = (uint32_t)cal->light[N] * TABLE_UNIT;
    if (lu >= table_top) {
        /* The linear part: lu / 256 >= 16 N - offset, so the duty is at
         * least 16 N. */
        const int32_t duty = cal->offset + (int32_t)((lu + LU_SUBTICK / 2u) / LU_SUBTICK);
        return (uint16_t)((duty > (int32_t)LED_DUTY_FULL) ? (int32_t)LED_DUTY_FULL : duty);
    }
    /* The tick where the light passes lu: light[low] <= lu < light[high].
     * Flat stretches, with no light yet, never satisfy it. */
    uint32_t low = 0;
    uint32_t high = N;
    while (high - low > 1u) {
        const uint32_t middle = (low + high) / 2u;
        if ((uint32_t)cal->light[middle] * TABLE_UNIT <= lu) {
            low = middle;
        } else {
            high = middle;
        }
    }
    const uint32_t base = (uint32_t)cal->light[low] * TABLE_UNIT;
    const uint32_t step = (uint32_t)cal->light[low + 1u] * TABLE_UNIT - base; /* > 0 */
    /* (lu - base) * 16 < step * 16 < 2^24. */
    const uint32_t sub = ((lu - base) * PWM_DITHER_SUBTICKS + step / 2u) / step; /* 0 to 16 */
    if (sub == 0u) {
        /* On a flat stretch, the shortest pulse gives the same light. */
        while (low > 0u && cal->light[low - 1u] == cal->light[low]) {
            low--;
        }
    }
    return (uint16_t)(low * PWM_DITHER_SUBTICKS + sub);
}
