/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Alert: the breath curve, its bounds, the end of the alert, and the level
 * rule (up from a dim lamp, down from a bright one).
 */
#include <unity.h>

#include "alert.h"

static uint16_t breath(uint32_t elapsed_ms, uint16_t period_ms)
{
    alert_t alert;
    uint16_t amplitude;
    alert_start(&alert, ALERT_COUNT_MAX, period_ms, 0);
    (void)alert_update(&alert, elapsed_ms, &amplitude);
    return amplitude;
}

static void test_breath_starts_and_ends_at_zero_and_peaks_at_mid_period(void)
{
    TEST_ASSERT_EQUAL_UINT16(0, breath(0, 1300));
    TEST_ASSERT_EQUAL_UINT16(ALERT_AMPLITUDE_MAX, breath(650, 1300));
    TEST_ASSERT_UINT16_WITHIN(2, 0, breath(1299, 1300));
    TEST_ASSERT_EQUAL_UINT16(0, breath(1300, 1300)); /* the next breath */
    TEST_ASSERT_EQUAL_UINT16(ALERT_AMPLITUDE_MAX, breath(1300 + 650, 1300));
    /* Smoothstep: the first and last 5 % of a breath barely move. */
    TEST_ASSERT_TRUE(breath(50, 1000) < ALERT_AMPLITUDE_MAX / 30u);
    TEST_ASSERT_TRUE(breath(950, 1000) < ALERT_AMPLITUDE_MAX / 30u);
}

static void test_breath_rises_then_falls_without_steps_at_every_period(void)
{
    for (uint32_t period = ALERT_PERIOD_MIN_MS; period <= ALERT_PERIOD_MAX_MS; period += 97u) {
        /* The steepest point of the smoothstep, mid-rise, moves 1.5 x 8192 /
         * period per ms: 12 at 1 s. */
        const uint32_t steepest = 12288u / period + 4u;
        int32_t previous = 0;
        for (uint32_t t = 1; t < period; t++) {
            const int32_t a = breath(t, (uint16_t)period);
            const int32_t change = a - previous;
            TEST_ASSERT_TRUE(a <= (int32_t)ALERT_AMPLITUDE_MAX);
            TEST_ASSERT_INT32_WITHIN(steepest, 0, change);
            TEST_ASSERT_TRUE((t <= period / 2u) ? change >= -1 : change <= 1); /* 1: rounding */
            previous = a;
        }
    }
}

static void test_alert_ends_after_its_breaths_and_says_so_once(void)
{
    alert_t alert = { 0 };
    uint16_t amplitude = 1;
    const uint32_t start = 0xFFFFFF00u; /* across the millisecond wrap */
    alert_start(&alert, 3, 1300, start);
    TEST_ASSERT_FALSE(alert_update(&alert, start + 2u * 1300u + 650u, &amplitude));
    TEST_ASSERT_EQUAL_UINT16(ALERT_AMPLITUDE_MAX, amplitude);
    TEST_ASSERT_FALSE(alert_update(&alert, start + 3u * 1300u - 1u, &amplitude));
    TEST_ASSERT_TRUE(alert_running(&alert));

    TEST_ASSERT_TRUE(alert_update(&alert, start + 3u * 1300u, &amplitude));
    TEST_ASSERT_EQUAL_UINT16(0, amplitude);
    TEST_ASSERT_FALSE(alert_running(&alert));
    TEST_ASSERT_FALSE(alert_update(&alert, start + 3u * 1300u + 10u, &amplitude));
    TEST_ASSERT_EQUAL_UINT16(0, amplitude);

    alert_start(&alert, 2, 1000, 0);
    TEST_ASSERT_TRUE(alert_update(&alert, 60000, &amplitude)); /* late */
    TEST_ASSERT_EQUAL_UINT16(0, amplitude);
}

static void test_level_rises_from_a_dim_lamp_and_dips_from_a_bright_one(void)
{
    TEST_ASSERT_EQUAL_UINT16(315, alert_level_permille(15, 300, ALERT_AMPLITUDE_MAX));
    TEST_ASSERT_EQUAL_UINT16(165, alert_level_permille(15, 300, ALERT_AMPLITUDE_MAX / 2u));
    TEST_ASSERT_EQUAL_UINT16(15, alert_level_permille(15, 300, 0));
    /* 700 still has room for the whole swing above it, 701 no longer. */
    TEST_ASSERT_EQUAL_UINT16(1000, alert_level_permille(700, 300, ALERT_AMPLITUDE_MAX));
    TEST_ASSERT_EQUAL_UINT16(401, alert_level_permille(701, 300, ALERT_AMPLITUDE_MAX));
    TEST_ASSERT_EQUAL_UINT16(700, alert_level_permille(1000, 300, ALERT_AMPLITUDE_MAX));
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_breath_starts_and_ends_at_zero_and_peaks_at_mid_period);
    RUN_TEST(test_breath_rises_then_falls_without_steps_at_every_period);
    RUN_TEST(test_alert_ends_after_its_breaths_and_says_so_once);
    RUN_TEST(test_level_rises_from_a_dim_lamp_and_dips_from_a_bright_one);
    return UNITY_END();
}
