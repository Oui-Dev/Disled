/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include <unity.h>

#include "pwm_dither.h"

static void test_every_fraction_averages_out_over_16_periods(void)
{
    for (uint8_t left = 0; left < PWM_DITHER_SUBTICKS; left++) { /* over from a former duty */
        for (uint16_t subticks = 0; subticks < 200u; subticks++) {
            uint8_t accumulator = left;
            uint32_t total = 0;
            for (uint32_t periods = 1; periods <= PWM_DITHER_SUBTICKS; periods++) {
                total += pwm_dither_next(&accumulator, subticks);
                TEST_ASSERT_EQUAL_UINT32((left + periods * subticks) / PWM_DITHER_SUBTICKS, total);
            }
        }
    }
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_every_fraction_averages_out_over_16_periods);
    return UNITY_END();
}
