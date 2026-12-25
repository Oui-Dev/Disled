/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Fixtures that several suites share: test/ is on the include path of each.
 */
#ifndef DISLED_TEST_SUPPORT_H
#define DISLED_TEST_SUPPORT_H

#include <stdint.h>

#include "led_cal.h"

/* xorshift32: the same sequence on every run. */
static inline uint32_t next_random(uint32_t *state)
{
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    return *state;
}

/* A light table: no light up to `dark` ticks, then a straight rise to the
 * line of the long pulses, (16 n - offset) * 16, met at `meet` ticks, and
 * that line beyond. A rise above the 256 per tick of the line is a steep
 * start, as the slow gate edges give. */
static inline led_light_cal_t make_table(uint32_t dark, uint32_t meet, int16_t offset)
{
    led_light_cal_t t = { .offset = offset };
    const int32_t met = (16 * (int32_t)meet - offset) * 16;
    const int32_t rise_ticks = (int32_t)(meet - dark);
    for (uint32_t n = dark + 1u; n <= LED_LIGHT_TICKS; n++) {
        const int32_t line = (16 * (int32_t)n - offset) * 16;
        const int32_t rising = (met * (int32_t)(n - dark) + rise_ticks / 2) / rise_ticks;
        t.light[n] = (uint16_t)((n >= meet) ? line : rising);
    }
    return t;
}

/* The light in LU of a duty in sub-ticks (led_cal.h), as the dithering mixes it. */
static inline uint32_t light_of_duty(const led_light_cal_t *t, uint32_t duty)
{
    const uint32_t n = duty / PWM_DITHER_SUBTICKS;
    const uint32_t f = duty % PWM_DITHER_SUBTICKS;
    if (n >= LED_LIGHT_TICKS) {
        return (uint32_t)((int32_t)duty - t->offset) * 256u;
    }
    const uint32_t a = t->light[n] * 16u;
    const uint32_t b = t->light[n + 1u] * 16u;
    return a + ((b - a) * f) / PWM_DITHER_SUBTICKS;
}

/* A synthetic TouchKey reading, with nothing on the lid. */
#define BASELINE 2000u

/* The reading `permille` below BASELINE. */
static inline uint16_t dropped(uint32_t permille)
{
    return (uint16_t)(BASELINE - (BASELINE * permille) / 1000u);
}

#endif /* DISLED_TEST_SUPPORT_H */
