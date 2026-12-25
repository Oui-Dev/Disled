/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include <unity.h>

#include "self_test.h"

/* A warm white at full drive, as the palette holds it. */
static const rgb16_t white = { 65535, 50000, 10000 };

static const self_test_config_t config = {
    .color_ms = 1500,
    .touch_wait_ms = 10000,
    .color_permille = 500,
    .white = &white,
    .wait_permille = 200,
    .touch_idle_min = 1000,
    .touch_idle_max = 3800,
};

static self_test_t t;
static self_test_inputs_t in;

void setUp(void)
{
    self_test_init(&t, &config);
    in = (self_test_inputs_t){
        .light_present = true,
        .lux_centi = 12345,
        .touch_baseline = 2620,
        .touch_delta_permille = 0,
        .touch_pressed = false,
    };
}

/* Runs the test from `from_ms` to `to_ms` in 10 ms steps; returns the time
 * at which it ended, or 0. */
static uint32_t run(uint32_t from_ms, uint32_t to_ms)
{
    for (uint32_t now = from_ms; now <= to_ms; now += 10u) {
        if (self_test_update(&t, now, &in)) {
            return now;
        }
    }
    return 0;
}

static void expect_light(rgb16_t drive, uint16_t level_permille, uint32_t now_ms)
{
    const self_test_light_t light = self_test_light(&t, now_ms);
    TEST_ASSERT_EQUAL_UINT16(drive.r, light.drive.r);
    TEST_ASSERT_EQUAL_UINT16(drive.g, light.drive.g);
    TEST_ASSERT_EQUAL_UINT16(drive.b, light.drive.b);
    TEST_ASSERT_EQUAL_UINT16(level_permille, light.level_permille);
}

static void test_shows_red_green_blue_white_then_waits_in_blue(void)
{
    self_test_start(&t, 1000);
    const rgb16_t blue = { 0, 0, 65535 };
    expect_light((rgb16_t){ 65535, 0, 0 }, 500, 1000);
    expect_light((rgb16_t){ 0, 65535, 0 }, 500, 2600);
    expect_light(blue, 500, 4100);
    expect_light(white, 500, 5600);
    expect_light(white, 500, 6999);

    TEST_ASSERT_EQUAL_UINT32(0, run(1000, 7000)); /* colors done at 7000 */
    expect_light(blue, 200, 7000);
}

static void test_a_touch_passes_the_test(void)
{
    self_test_start(&t, 0);
    TEST_ASSERT_EQUAL_UINT32(0, run(0, 8000)); /* waiting since 6000 */
    in.touch_delta_permille = 52;
    in.touch_pressed = true;
    TEST_ASSERT_EQUAL_UINT32(8010, run(8010, 8100));
    TEST_ASSERT_FALSE(self_test_running(&t));
    /* Every bit of the SELF_TEST_RESULT byte: light, idle touch, touch, done. */
    TEST_ASSERT_EQUAL_HEX8(0x0F, t.results);
    TEST_ASSERT_EQUAL_INT16(52, t.touch_peak_permille);
    TEST_ASSERT_EQUAL_UINT16(2620, t.touch_baseline);
    TEST_ASSERT_EQUAL_UINT32(12345, t.lux_centi);
}

static void test_a_bad_board_without_a_touch_passes_nothing(void)
{
    in.light_present = false;
    in.touch_baseline = 4090; /* saturated TouchKey */
    /* A hand above the lid: as large a drop as a light tap, but no press. */
    in.touch_delta_permille = 70;
    self_test_start(&t, 0);
    TEST_ASSERT_EQUAL_UINT32(16000, run(0, 20000)); /* 4 colors x 1.5 s, then 10 s */
    TEST_ASSERT_EQUAL_HEX8(SELF_TEST_COMPLETED, t.results);
    TEST_ASSERT_EQUAL_INT16(70, t.touch_peak_permille);
}

static void test_a_finger_held_from_the_colors_must_lift_first(void)
{
    self_test_start(&t, 0);
    in.touch_pressed = true; /* down since the colors */
    TEST_ASSERT_EQUAL_UINT32(0, run(0, 9000));
    in.touch_pressed = false;
    TEST_ASSERT_EQUAL_UINT32(0, run(9010, 9100));
    in.touch_pressed = true;
    TEST_ASSERT_EQUAL_UINT32(9110, run(9110, 9200));
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_shows_red_green_blue_white_then_waits_in_blue);
    RUN_TEST(test_a_touch_passes_the_test);
    RUN_TEST(test_a_bad_board_without_a_touch_passes_nothing);
    RUN_TEST(test_a_finger_held_from_the_colors_must_lift_first);
    return UNITY_END();
}
