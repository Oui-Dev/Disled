/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Touch detection on synthetic TouchKey signals sampled at 1 kHz.
 */
#include <unity.h>

#include "test_support.h"
#include "touch_detector.h"

/* A touch lowers the reading by 5 % (50 per mille). */
#define TOUCHED 1900u

/* Detector settings for that signal. */
static const touch_config_t touch_config = {
    .window_samples = 20,
    .calibration_windows = 8,
    .baseline_shift = 6,
    .press_permille = 40,
    .release_permille = 25,
    .press_rise_permille = 18,
    .proximity_permille = 10,
    .debounce_ms = 60,
    .tap_ms = 500,
    .long_press_ms = 2000,
    .object_ms = 10000,
    .inverted_permille = 30,
    .inverted_ms = 1000,
};

static touch_detector_t td;
static uint32_t now_ms;
static unsigned short_presses;
static unsigned long_presses;
static uint32_t last_event_ms;

static void record(touch_event_t event)
{
    if (event == TOUCH_EVENT_SHORT_PRESS) {
        short_presses++;
        last_event_ms = now_ms;
    } else if (event == TOUCH_EVENT_LONG_PRESS) {
        long_presses++;
        last_event_ms = now_ms;
    }
}

/* One sample per millisecond. */
static void hold(uint16_t raw, uint32_t duration_ms)
{
    for (uint32_t i = 0; i < duration_ms; i++) {
        now_ms++;
        record(touch_detector_feed(&td, raw, now_ms));
    }
}

/* 50 Hz hum of the given amplitude (counts) on top of `raw`. */
static void hold_with_hum(uint16_t raw, int16_t amplitude, uint32_t duration_ms)
{
    /* sin(2*pi*k/20) * 1000, one 50 Hz period at 1 kHz. */
    static const int16_t sine[20] = { 0, 309,  588,  809,  951,  1000,  951,  809,  588,  309,
                                      0, -309, -588, -809, -951, -1000, -951, -809, -588, -309 };
    for (uint32_t i = 0; i < duration_ms; i++) {
        now_ms++;
        const int32_t hum = (amplitude * sine[now_ms % 20u]) / 1000;
        record(touch_detector_feed(&td, (uint16_t)((int32_t)raw + hum), now_ms));
    }
}

void setUp(void)
{
    now_ms = 0;
    short_presses = 0;
    long_presses = 0;
    last_event_ms = 0;
    touch_detector_init(&td, &touch_config);
    hold(BASELINE, 200); /* 8 calibration windows take 160 ms */
}

static void test_calibration_sets_the_baseline(void)
{
    TEST_ASSERT_EQUAL(TOUCH_STATE_IDLE, touch_detector_state(&td));
    TEST_ASSERT_EQUAL_UINT16(BASELINE, touch_detector_baseline(&td));

    /* As at the end of a USB suspend: the old baseline may no longer hold. */
    touch_detector_recalibrate(&td);
    TEST_ASSERT_EQUAL(TOUCH_STATE_CALIBRATING, touch_detector_state(&td));
    TEST_ASSERT_EQUAL_UINT16(0, touch_detector_baseline(&td));

    hold(BASELINE + 100u, 200);
    TEST_ASSERT_EQUAL(TOUCH_STATE_IDLE, touch_detector_state(&td));
    TEST_ASSERT_EQUAL_UINT16(BASELINE + 100u, touch_detector_baseline(&td));
}

static void test_short_press_fires_once_on_release(void)
{
    hold(TOUCHED, 300);
    TEST_ASSERT_EQUAL(TOUCH_STATE_PRESSED, touch_detector_state(&td));
    TEST_ASSERT_EQUAL_UINT(0, short_presses);

    hold(BASELINE, 300);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
    TEST_ASSERT_EQUAL_UINT(0, long_presses);
    TEST_ASSERT_EQUAL(TOUCH_STATE_IDLE, touch_detector_state(&td));

    hold(TOUCHED, 40); /* shorter than the debounce */
    hold(BASELINE, 500);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
}

static void test_long_press_fires_at_two_seconds_while_held(void)
{
    const uint32_t start = now_ms;
    hold(TOUCHED, 2100);
    TEST_ASSERT_EQUAL_UINT(1, long_presses);
    /* Timed from the first contact, within one window. */
    TEST_ASSERT_UINT32_WITHIN(25, start + 2000u, last_event_ms);

    hold(TOUCHED, 1000);
    hold(BASELINE, 300);
    TEST_ASSERT_EQUAL_UINT(1, long_presses);
    TEST_ASSERT_EQUAL_UINT(0, short_presses);
}

static void test_object_on_lid_fires_once_then_is_absorbed(void)
{
    hold(TOUCHED, 15000);
    TEST_ASSERT_EQUAL_UINT(1, long_presses);
    TEST_ASSERT_EQUAL_UINT(0, short_presses);
    TEST_ASSERT_EQUAL(TOUCH_STATE_IDLE, touch_detector_state(&td));
    TEST_ASSERT_UINT16_WITHIN(2, TOUCHED, touch_detector_baseline(&td));

    /* Object removed: the reading rises, the baseline recalibrates and
     * nothing fires. */
    hold(BASELINE, 2000);
    TEST_ASSERT_EQUAL_UINT(1, long_presses);
    TEST_ASSERT_EQUAL_UINT(0, short_presses);
    TEST_ASSERT_UINT16_WITHIN(2, BASELINE, touch_detector_baseline(&td));

    /* The touch works again. */
    hold(TOUCHED, 300);
    hold(BASELINE, 300);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
}

static void test_mains_hum_is_averaged_out(void)
{
    /* +-3 % hum, close to the press threshold, without any touch. */
    hold_with_hum(BASELINE, 60, 5000);
    TEST_ASSERT_EQUAL_UINT(0, short_presses + long_presses);
    TEST_ASSERT_EQUAL_UINT16(0, touch_detector_recalibrations(&td));

    /* A touch with the same hum is still detected. */
    hold_with_hum(TOUCHED, 60, 300);
    hold_with_hum(BASELINE, 60, 300);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
}

static void test_baseline_follows_slow_drift(void)
{
    /* +5 % over 50 s: as large as a touch, but far too slow. */
    for (uint16_t step = 0; step <= 100; step++) {
        hold((uint16_t)(BASELINE + step), 500);
    }
    TEST_ASSERT_EQUAL_UINT(0, short_presses + long_presses);
    TEST_ASSERT_UINT16_WITHIN(5, BASELINE + 100u, touch_detector_baseline(&td));
}

static void test_finger_at_power_up_recalibrates(void)
{
    touch_detector_init(&td, &touch_config);
    hold(TOUCHED, 200);   /* calibrated with the finger on the lid */
    hold(BASELINE, 1500); /* finger lifted: reading above the baseline */
    TEST_ASSERT_EQUAL_UINT(0, short_presses + long_presses);
    TEST_ASSERT_UINT16_WITHIN(2, BASELINE, touch_detector_baseline(&td));

    hold(TOUCHED, 300);
    hold(BASELINE, 300);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
}

static void test_hand_near_the_lid_freezes_the_baseline_until_it_is_an_object(void)
{
    /* 2 % drop for 5 s: a hand close to the lid, no touch. */
    hold(dropped(20), 5000);
    TEST_ASSERT_EQUAL_UINT16(BASELINE, touch_detector_baseline(&td));

    hold(dropped(20), 7000); /* 12 s in all */
    TEST_ASSERT_UINT16_WITHIN(1, dropped(20), touch_detector_baseline(&td));
    TEST_ASSERT_EQUAL_UINT16(1, touch_detector_recalibrations(&td));
    TEST_ASSERT_EQUAL_UINT(0, short_presses + long_presses);
}

static void test_the_delay_of_a_hand_near_the_lid_starts_again(void)
{
    /* Without the restart, the hand would pass for an object 1 s after the tap. */
    const struct {
        uint16_t raw;
        uint32_t ms;
    } cases[] = {
        { dropped(55), 150 },   /* a tap */
        { dropped(45), 150 },   /* a tap short of a press */
        { BASELINE + 80u, 900 } /* a rise, which waits its own delay */
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        setUp();
        hold(dropped(30), 9000);
        hold(cases[i].raw, cases[i].ms);
        hold(dropped(30), 2000);
        TEST_ASSERT_EQUAL_UINT16(0, touch_detector_recalibrations(&td));
        TEST_ASSERT_EQUAL_UINT16(BASELINE, touch_detector_baseline(&td));
    }
}

static void test_presses_with_the_hand_resting_near_the_lid(void)
{
    /* The resting hand (30 per mille) sits above the release threshold:
     * without the floor, the taps would merge into one long press. */
    hold(dropped(30), 500);
    for (int i = 0; i < 5; i++) {
        hold(dropped(55), 150);
        hold(dropped(30), 400);
    }
    TEST_ASSERT_EQUAL_UINT(5, short_presses);
    TEST_ASSERT_EQUAL_UINT(0, long_presses);

    hold(dropped(55), 2100);
    TEST_ASSERT_EQUAL_UINT(1, long_presses);
    hold(dropped(30), 400);
    TEST_ASSERT_EQUAL_UINT(5, short_presses);
}

static void test_a_finger_that_leaves_does_not_pull_the_baseline_down(void)
{
    /* Between fast taps the finger stays at 8 per mille, under the proximity
     * band, too briefly for the baseline to follow it. */
    for (int i = 0; i < 20; i++) {
        hold(TOUCHED, 150);
        hold(dropped(8), 250);
    }
    TEST_ASSERT_EQUAL_UINT(20, short_presses);
    TEST_ASSERT_EQUAL_UINT16(BASELINE, touch_detector_baseline(&td));

    /* A level that stays is still followed. */
    hold(dropped(8), 3000);
    TEST_ASSERT_UINT16_WITHIN(4, dropped(8), touch_detector_baseline(&td));
}

static void assert_thresholds(uint16_t press, uint16_t release, uint16_t rise)
{
    const touch_thresholds_t thresholds = touch_detector_thresholds(&td);
    TEST_ASSERT_EQUAL_UINT16(press, thresholds.press);
    TEST_ASSERT_EQUAL_UINT16(release, thresholds.release);
    TEST_ASSERT_EQUAL_UINT16(rise, thresholds.rise);
}

static void test_a_correction_while_idle_applies_at_once_and_keeps_the_baseline(void)
{
    hold(dropped(5), 2000); /* a baseline that moved a little */
    const uint16_t baseline = touch_detector_baseline(&td);
    touch_detector_set_sensitivity(&td, 30);
    assert_thresholds(28, 18, 13);
    TEST_ASSERT_EQUAL_UINT16(baseline, touch_detector_baseline(&td));

    /* A tap of about 31 per mille below that baseline, under 40, counts at once. */
    hold(dropped(35), 150);
    hold(dropped(5), 500);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);

    /* A recalibration, as after a USB suspend, keeps the correction. */
    touch_detector_recalibrate(&td);
    TEST_ASSERT_EQUAL_INT8(30, touch_detector_sensitivity(&td));
    assert_thresholds(28, 18, 13);

    touch_detector_set_sensitivity(&td, 0);
    assert_thresholds(40, 25, 18);
}

static void test_a_correction_during_a_press_waits_for_its_release(void)
{
    /* A light press at 50 per mille that relaxes to 30, the finger still down. */
    hold(dropped(50), 300);
    hold(dropped(30), 200);
    TEST_ASSERT_EQUAL(TOUCH_STATE_PRESSED, touch_detector_state(&td));

    /* Applied now, a release of 38 would end the press, finger down, with a
     * short press. It waits. */
    touch_detector_set_sensitivity(&td, -50);
    TEST_ASSERT_EQUAL_INT8(-50, touch_detector_sensitivity(&td));
    assert_thresholds(40, 25, 18);
    hold(dropped(30), 500);
    TEST_ASSERT_EQUAL(TOUCH_STATE_PRESSED, touch_detector_state(&td));
    TEST_ASSERT_EQUAL_UINT(0, short_presses + long_presses);

    /* The finger leaves: one short press, then the new thresholds. */
    hold(BASELINE, 300);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
    assert_thresholds(60, 38, 27);
    hold(dropped(50), 300);
    hold(BASELINE, 300);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_calibration_sets_the_baseline);
    RUN_TEST(test_short_press_fires_once_on_release);
    RUN_TEST(test_long_press_fires_at_two_seconds_while_held);
    RUN_TEST(test_object_on_lid_fires_once_then_is_absorbed);
    RUN_TEST(test_mains_hum_is_averaged_out);
    RUN_TEST(test_baseline_follows_slow_drift);
    RUN_TEST(test_finger_at_power_up_recalibrates);
    RUN_TEST(test_hand_near_the_lid_freezes_the_baseline_until_it_is_an_object);
    RUN_TEST(test_the_delay_of_a_hand_near_the_lid_starts_again);
    RUN_TEST(test_presses_with_the_hand_resting_near_the_lid);
    RUN_TEST(test_a_finger_that_leaves_does_not_pull_the_baseline_down);
    RUN_TEST(test_a_correction_while_idle_applies_at_once_and_keeps_the_baseline);
    RUN_TEST(test_a_correction_during_a_press_waits_for_its_release);
    return UNITY_END();
}
