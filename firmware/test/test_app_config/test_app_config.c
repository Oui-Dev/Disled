/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * The configuration the lamp ships with, src/app/app_config.c: its LED
 * calibration, built-in colors and touch settings, on the build machine. The
 * core suites test the modules on synthetic settings; this one, the measured
 * ones.
 */
#include <stdio.h>
#include <unity.h>

#include "alert.h"
#include "app/app_config.h"
#include "color.h"
#include "led_cal.h"
#include "led_output.h"
#include "test_support.h"
#include "touch_detector.h"

static char message[80];

_Static_assert(APP_ALERT_DEPTH_PERMILLE <= ALERT_DEPTH_MAX_PERMILLE, "the breath fits any level");

/* --- LED -------------------------------------------------------------- */

/* As app_init() sets it up, at the period of the light tables. */
static const led_output_config_t output_config = {
    .power = &app_power_config,
    .light = app_led_light_cal,
    .fade_ms = APP_LED_FADE_MS,
    .pwm_period = APP_LED_CAL_PERIOD,
    .alert_depth_permille = APP_ALERT_DEPTH_PERMILLE,
};

static led_output_t out;

/* The duties of a built-in color at a level, once its fade is over. */
static void show(size_t slot, uint16_t level_permille, uint16_t duty[LED_CHANNEL_COUNT])
{
    led_output_init(&out, &output_config);
    const led_output_inputs_t in = {
        .on = true,
        .drive = app_builtin_colors[slot].drive,
        .level_permille = level_permille,
        .link = USB_LINK_CONFIGURED,
    };
    led_output_update(&out, &in, 0, duty);
    led_output_update(&out, &in, APP_LED_FADE_MS, duty);
}

/* What led_cal.h asks of the calibration: nothing checks it at boot. */
static void test_the_light_tables_rise_from_dark_to_their_line(void)
{
    for (size_t c = 0; c < LED_CHANNEL_COUNT; c++) {
        const led_light_cal_t *t = &app_led_light_cal[c];
        TEST_ASSERT_TRUE(t->offset >= LED_OFFSET_MIN && t->offset < 16 * (int32_t)LED_LIGHT_TICKS);
        TEST_ASSERT_EQUAL_UINT16(0, t->light[0]);
        for (uint32_t n = 1; n <= LED_LIGHT_TICKS; n++) {
            snprintf(message, sizeof message, "channel %u, tick %u", (unsigned)c, (unsigned)n);
            TEST_ASSERT_TRUE_MESSAGE(t->light[n] >= t->light[n - 1u], message);
        }
        TEST_ASSERT_EQUAL_INT32((16 * (int32_t)LED_LIGHT_TICKS - t->offset) * 16,
                                t->light[LED_LIGHT_TICKS]);
    }
}

static void test_the_color_matrix_fits_its_products(void)
{
    const int32_t white[3] = { LED_WHITE_X, LED_WHITE_Y, XY_ONE - LED_WHITE_X - LED_WHITE_Y };
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        int32_t magnitudes = 0;
        int32_t drive = 0;
        for (size_t j = 0; j < 3u; j++) {
            const int32_t factor = app_led_color_cal.matrix[i][j];
            magnitudes += (factor < 0) ? -factor : factor;
            drive += factor * white[j];
        }
        TEST_ASSERT_LESS_OR_EQUAL_INT32(32767, magnitudes);
        TEST_ASSERT_GREATER_THAN_INT32(0, drive); /* the white lies inside the gamut */
    }
}

/* At level 1 %, each channel that a built-in color uses still gets a pulse,
 * so that the color keeps its hue. */
static void test_the_dimmest_level_lights_every_channel_of_a_built_in_color(void)
{
    const uint16_t dimmest = color_level_shown(10, APP_LED_FLOOR_PERMILLE);
    for (size_t slot = 0; slot < LAMP_COLOR_COUNT; slot++) {
        const rgb16_t c = app_builtin_colors[slot].drive;
        const uint16_t drive[LED_CHANNEL_COUNT] = { c.r, c.g, c.b };
        uint16_t duty[LED_CHANNEL_COUNT];
        show(slot, dimmest, duty);
        for (size_t channel = 0; channel < LED_CHANNEL_COUNT; channel++) {
            snprintf(message, sizeof message, "color %u, channel %u", (unsigned)slot,
                     (unsigned)channel);
            TEST_ASSERT_TRUE_MESSAGE((drive[channel] == 0u) == (duty[channel] == 0u), message);
        }
    }
}

/* STATE gives the chromaticity of a built-in color, and a host may set it
 * as a custom color: the calibration shows it with the same drive. */
static void test_each_built_in_color_is_the_drive_of_its_chromaticity(void)
{
    for (size_t slot = 0; slot < LAMP_COLOR_COUNT; slot++) {
        const rgb16_t drive = led_cal_drive(&app_led_color_cal, app_builtin_colors[slot].xy);
        const rgb16_t built_in = app_builtin_colors[slot].drive;
        snprintf(message, sizeof message, "color %u", (unsigned)slot);
        TEST_ASSERT_UINT16_WITHIN_MESSAGE(2, built_in.r, drive.r, message);
        TEST_ASSERT_UINT16_WITHIN_MESSAGE(2, built_in.g, drive.g, message);
        TEST_ASSERT_UINT16_WITHIN_MESSAGE(2, built_in.b, drive.b, message);
    }
}

/* The corners of the gamut that GAMUT gives light each LED alone: the edge
 * of the color square of the app reaches the LED's own colors. Coordinates
 * in 1/65536 leave a trace of another LED, 16 of 65535 at most. */
static void test_the_gamut_is_each_led_alone(void)
{
    for (size_t c = 0; c < LED_CHANNEL_COUNT; c++) {
        const rgb16_t drive = led_cal_drive(&app_led_color_cal, app_led_gamut[c]);
        const uint16_t channels[LED_CHANNEL_COUNT] = { drive.r, drive.g, drive.b };
        for (size_t other = 0; other < LED_CHANNEL_COUNT; other++) {
            snprintf(message, sizeof message, "LED %u, channel %u", (unsigned)c, (unsigned)other);
            TEST_ASSERT_UINT16_WITHIN_MESSAGE(16, (other == c) ? 65535u : 0u, channels[other],
                                              message);
        }
    }
}

/* --- Touch ------------------------------------------------------------ */

/* The drops below describe the board as docs/bringup.md#6-touch records it,
 * through the closed lid and without correction. */

static touch_detector_t td;
static uint32_t now_ms;
static unsigned short_presses;
static unsigned long_presses;

/* One sample per millisecond. */
static void hold(uint16_t raw, uint32_t duration_ms)
{
    for (uint32_t i = 0; i < duration_ms; i++) {
        now_ms++;
        const touch_event_t event = touch_detector_feed(&td, raw, now_ms);
        if (event == TOUCH_EVENT_SHORT_PRESS) {
            short_presses++;
        } else if (event == TOUCH_EVENT_LONG_PRESS) {
            long_presses++;
        }
    }
}

/* A new detector with the shipped settings and this correction, calibrated,
 * then 340 ms at rest. */
static void start(int8_t percent)
{
    now_ms = 0;
    short_presses = 0;
    long_presses = 0;
    touch_detector_init(&td, &app_touch_config);
    touch_detector_set_sensitivity(&td, percent);
    hold(BASELINE, 500);
}

/* The drop goes from `from` to `to` per mille in a straight line. */
static void ramp(uint32_t from, uint32_t to, uint32_t duration_ms)
{
    for (uint32_t i = 0; i < duration_ms; i++) {
        const uint32_t permille = (to >= from) ? from + ((to - from) * i) / duration_ms
                                               : from - ((from - to) * i) / duration_ms;
        hold(dropped(permille), 1);
    }
}

static uint32_t noise_seed;

/* -9 to 9 counts, the same sequence at every run. */
static int32_t noise_counts(void)
{
    noise_seed = noise_seed * 1103515245u + 12345u;
    return (int32_t)((noise_seed >> 16) % 19u) - 9;
}

/* Idle reading with the user at the desk: each 20 ms window off by a random
 * amount (standard deviation about 5 per mille), and one window in 150 by
 * 25 per mille, the largest single windows of the calibration. */
static void hold_desk_noise(uint32_t duration_ms)
{
    for (uint32_t window = 0; window < duration_ms / 20u; window++) {
        int32_t counts = noise_counts() + noise_counts() + noise_counts() + noise_counts();
        if (window % 150u == 75u) {
            counts = (int32_t)(BASELINE - dropped(25));
        }
        hold((uint16_t)((int32_t)BASELINE - counts), 20);
    }
}

static void test_a_hand_above_the_lid_counts_for_nothing_up_to_plus_20(void)
{
    /* A hand settles 1 cm above the lid in 0.7 s, 80 to 89 per mille, stays
     * 3 s, then leaves: too slow a rise for a finger. */
    for (uint32_t drop = 80; drop <= 89; drop++) {
        start(20);
        ramp(0, drop, 700);
        hold(dropped(drop), 3000);
        ramp(drop, 0, 700);
        hold(BASELINE, 1000);
        snprintf(message, sizeof message, "a hand %u per mille down", (unsigned)drop);
        TEST_ASSERT_EQUAL_UINT_MESSAGE(0, short_presses + long_presses, message);
    }
}

/* A firm tap of 160 ms that leaves the finger `near` the lid, per mille. */
static void tap(uint32_t near)
{
    ramp(near, 150, 40);
    hold(dropped(150), 80);
    ramp(150, near, 40);
}

static void test_quick_taps_count_with_the_finger_near_the_lid(void)
{
    /* Four taps a second. 1 cm above the lid the finger reads 60 to 80 per
     * mille, over the release threshold. */
    for (uint32_t near = 0; near <= 70; near += 10) {
        start(0);
        for (int i = 0; i < 10; i++) {
            tap(near);
            hold(dropped(near), 90);
        }
        hold(BASELINE, 500);
        snprintf(message, sizeof message, "%u per mille between taps", (unsigned)near);
        TEST_ASSERT_EQUAL_UINT_MESSAGE(10, short_presses, message);
        TEST_ASSERT_EQUAL_UINT_MESSAGE(0, long_presses, message);
    }
}

static void test_a_finger_that_lingers_after_a_tap_counts_once(void)
{
    /* Still over the press threshold once the tap has ended. */
    for (uint32_t near = 40; near <= 100; near += 10) {
        start(0);
        tap(near);
        hold(dropped(near), 1500);
        ramp(near, 0, 200);
        hold(BASELINE, 500);
        snprintf(message, sizeof message, "a finger that stays %u per mille down", (unsigned)near);
        TEST_ASSERT_EQUAL_UINT_MESSAGE(1, short_presses, message);
        TEST_ASSERT_EQUAL_UINT_MESSAGE(0, long_presses, message);
    }
}

static void test_a_tap_is_as_high_as_its_peak(void)
{
    /* A very short tap peaks before the end of the debounce. */
    start(0);
    hold(dropped(110), 20);
    hold(dropped(190), 20);
    hold(dropped(150), 20);
    hold(dropped(80), 2500);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
    TEST_ASSERT_EQUAL_UINT(0, long_presses);

    /* A slower one peaks after it. */
    start(0);
    hold(dropped(100), 100);
    hold(dropped(190), 40);
    hold(dropped(90), 2500);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
    TEST_ASSERT_EQUAL_UINT(0, long_presses);
}

static void test_a_light_press_after_a_firm_tap_is_judged_on_its_own_height(void)
{
    start(0);
    hold(dropped(190), 160);
    hold(BASELINE, 400);
    hold(dropped(90), 2400);
    hold(BASELINE, 500);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
    TEST_ASSERT_EQUAL_UINT(1, long_presses);
}

static void test_a_finger_that_relaxes_still_makes_a_long_press(void)
{
    /* It loses two thirds of its signal once past the time of a tap. */
    start(0);
    hold(dropped(170), 600);
    ramp(170, 57, 200);
    hold(dropped(57), 1300);
    TEST_ASSERT_EQUAL_UINT(0, short_presses);
    TEST_ASSERT_EQUAL_UINT(1, long_presses);
    hold(BASELINE, 500);
    TEST_ASSERT_EQUAL_UINT(0, short_presses);
}

static void test_the_ends_of_the_range_on_the_measured_board(void)
{
    /* Most sensitive: a minute of idle noise at the desk fires nothing, and
     * the lightest tap of the record still ends, with the noise back, as a
     * short press. */
    noise_seed = 1u;
    start(TOUCH_SENSITIVITY_MAX);
    TEST_ASSERT_GREATER_OR_EQUAL_UINT(app_touch_config.proximity_permille * 3u / 2u,
                                      touch_detector_thresholds(&td).release);
    hold_desk_noise(60000);
    TEST_ASSERT_EQUAL_UINT(0, short_presses + long_presses);
    TEST_ASSERT_EQUAL_UINT16(0, touch_detector_recalibrations(&td));
    hold(dropped(69), 150);
    hold_desk_noise(3000);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
    TEST_ASSERT_EQUAL_UINT(0, long_presses);

    /* Least sensitive: a firm tap and a finger held still work. */
    start(TOUCH_SENSITIVITY_MIN);
    hold(dropped(130), 150);
    hold(BASELINE, 500);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
    hold(dropped(170), 2100);
    TEST_ASSERT_EQUAL_UINT(1, long_presses);
    hold(BASELINE, 500);
    TEST_ASSERT_EQUAL_UINT(1, short_presses);
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_the_light_tables_rise_from_dark_to_their_line);
    RUN_TEST(test_the_color_matrix_fits_its_products);
    RUN_TEST(test_the_dimmest_level_lights_every_channel_of_a_built_in_color);
    RUN_TEST(test_each_built_in_color_is_the_drive_of_its_chromaticity);
    RUN_TEST(test_the_gamut_is_each_led_alone);
    RUN_TEST(test_a_hand_above_the_lid_counts_for_nothing_up_to_plus_20);
    RUN_TEST(test_quick_taps_count_with_the_finger_near_the_lid);
    RUN_TEST(test_a_finger_that_lingers_after_a_tap_counts_once);
    RUN_TEST(test_a_tap_is_as_high_as_its_peak);
    RUN_TEST(test_a_light_press_after_a_firm_tap_is_judged_on_its_own_height);
    RUN_TEST(test_a_finger_that_relaxes_still_makes_a_long_press);
    RUN_TEST(test_the_ends_of_the_range_on_the_measured_board);
    return UNITY_END();
}
