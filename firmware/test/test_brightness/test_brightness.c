/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include <unity.h>

#include "brightness.h"

#define LUX(x) ((uint32_t)(x) * 1000u)

static const brightness_point_t curve[] = {
    { LUX(1), 20 }, { LUX(10), 80 }, { LUX(100), 300 }, { LUX(1000), 800 }, { LUX(3000), 1000 },
};

static const brightness_config_t config = {
    .curve = curve,
    .curve_points = sizeof curve / sizeof curve[0],
    .slow_percent = 41,
    .fast_percent = 80,
    .large_q8 = 256,
    .settled_q8 = 32,
    .hold_q8 = 8,
    .fallback_permille = 500,
};

static brightness_t b;

void setUp(void)
{
    brightness_init(&b, &config);
}

/* The level in automatic mode, where the manual level counts for nothing. */
static uint16_t auto_level(void)
{
    return brightness_level_permille(&b, BRIGHTNESS_MODE_AUTO, BRIGHTNESS_MANUAL_MAX);
}

/* Readings of a steady light, which the lamp takes every 400 ms. */
static void read_lux(uint32_t lux_milli, int count)
{
    for (int i = 0; i < count; i++) {
        brightness_update_lux(&b, lux_milli);
    }
}

static uint16_t curve_level(uint32_t lux_milli)
{
    brightness_init(&b, &config);
    read_lux(lux_milli, 1);
    return auto_level();
}

static void test_curve_hits_its_points_on_a_log_scale(void)
{
    TEST_ASSERT_EQUAL_UINT16(80, curve_level(LUX(10)));
    TEST_ASSERT_EQUAL_UINT16(300, curve_level(LUX(100)));
    TEST_ASSERT_EQUAL_UINT16(800, curve_level(LUX(1000)));
    /* 31.6 lx is halfway between 10 and 100 lx on a log scale. */
    TEST_ASSERT_UINT16_WITHIN(15, 190, curve_level(31623u));
    TEST_ASSERT_UINT16_WITHIN(15, 388, curve_level(LUX(150)));
    TEST_ASSERT_EQUAL_UINT16(20, curve_level(0));
    TEST_ASSERT_EQUAL_UINT16(1000, curve_level(LUX(100000)));
    uint16_t previous = 0;
    for (uint32_t lux_milli = 1; lux_milli < LUX(5000); lux_milli = lux_milli * 11u / 10u + 1u) {
        const uint16_t level = curve_level(lux_milli);
        TEST_ASSERT_TRUE(level >= previous);
        previous = level;
    }
}

static void test_fallback_without_a_reading(void)
{
    TEST_ASSERT_EQUAL_UINT16(500, auto_level());
    read_lux(LUX(1), 1);
    TEST_ASSERT_EQUAL_UINT16(20, auto_level());
    brightness_lux_lost(&b);
    TEST_ASSERT_EQUAL_UINT16(500, auto_level());
    read_lux(LUX(100), 1); /* found again: no crawl from the fallback */
    TEST_ASSERT_EQUAL_UINT16(300, auto_level());
}

static void test_a_large_change_is_followed_once_confirmed(void)
{
    read_lux(LUX(1000), 1); /* 800 per mille */
    read_lux(LUX(10), 1);   /* target 80 */
    TEST_ASSERT_EQUAL_UINT16(800, auto_level());
    read_lux(LUX(10), 1); /* confirmed: most of the way */
    TEST_ASSERT_TRUE(auto_level() < 200);
    read_lux(LUX(10), 2); /* 1.6 s after the switch at most */
    TEST_ASSERT_UINT16_WITHIN(5, 80, auto_level());
}

static void test_a_second_change_the_same_way_is_followed_at_once(void)
{
    read_lux(LUX(10), 1);   /* 80 per mille */
    read_lux(LUX(1000), 2); /* light on: followed, not settled yet */
    const uint16_t level = auto_level();
    read_lux(LUX(3000), 1); /* a second light while the first one is followed */
    TEST_ASSERT_TRUE(auto_level() > level);
}

static void test_brief_shadows_do_not_move_the_lamp(void)
{
    /* A hand that comes back, in a light that varies a little. */
    read_lux(LUX(100), 1);
    for (int i = 0; i < 4; i++) {
        const uint16_t level = auto_level();
        read_lux(LUX(10), 1);
        TEST_ASSERT_EQUAL_UINT16(level, auto_level());
        read_lux((i % 2) ? LUX(80) : LUX(125), 1);
    }
}

static void test_a_shadow_while_following_a_change_does_not_move_the_lamp(void)
{
    read_lux(LUX(10), 1);   /* 80 per mille */
    read_lux(LUX(1000), 2); /* light on: confirmed, the fast filter takes its first step */
    const uint16_t level = auto_level();
    TEST_ASSERT_TRUE(level > 80);
    read_lux(LUX(10), 1); /* a hand over the sensor */
    TEST_ASSERT_EQUAL_UINT16(level, auto_level());
    read_lux(LUX(600), 1);
    const uint16_t after = auto_level();
    read_lux(LUX(10), 1); /* the hand again */
    TEST_ASSERT_EQUAL_UINT16(after, auto_level());
    read_lux(LUX(1000), 8);
    TEST_ASSERT_UINT16_WITHIN(10, 800, auto_level());
}

static void test_small_changes_are_followed_gently(void)
{
    const uint16_t way = (uint16_t)(curve_level(LUX(150)) - 300u);
    for (int i = 0; i < 2; i++) {
        brightness_init(&b, &config);
        read_lux((i == 0) ? LUX(100) : LUX(1000), 1); /* even after a large change */
        read_lux(LUX(100), 12);
        const uint16_t level = auto_level();
        read_lux(LUX(150), 1);
        TEST_ASSERT_UINT16_WITHIN(4, way * 41u / 100u, auto_level() - level);
        read_lux(LUX(150), 8);
        TEST_ASSERT_UINT16_WITHIN(6, way, auto_level() - 300u);
    }
}

static void test_noise_within_the_hold_band_does_not_move_the_lamp(void)
{
    read_lux(LUX(100), 1);
    const uint16_t level = auto_level();
    for (int i = 0; i < 100; i++) {
        read_lux((i % 2) ? LUX(101) : LUX(99), 1);
    }
    TEST_ASSERT_EQUAL_UINT16(level, auto_level());
}

static void test_manual_mode_uses_the_host_level(void)
{
    read_lux(LUX(100), 1);
    brightness_set_auto_bias(&b, 50); /* for the automatic mode alone */
    TEST_ASSERT_EQUAL_UINT16(370, brightness_level_permille(&b, BRIGHTNESS_MODE_MANUAL, 37));
    TEST_ASSERT_EQUAL_UINT8(37, brightness_level_percent(&b, BRIGHTNESS_MODE_MANUAL, 37));
    TEST_ASSERT_EQUAL_UINT16(450, brightness_level_permille(&b, BRIGHTNESS_MODE_AUTO, 37));
}

static void test_bias_scales_the_automatic_level(void)
{
    read_lux(LUX(100), 1); /* 300 per mille */
    brightness_set_auto_bias(&b, 20);
    TEST_ASSERT_EQUAL_UINT16(360, auto_level());
    brightness_set_auto_bias(&b, -50);
    TEST_ASSERT_EQUAL_UINT16(150, auto_level());
    brightness_set_auto_bias(&b, -1);
    TEST_ASSERT_EQUAL_UINT16(297, auto_level());
    TEST_ASSERT_EQUAL_UINT8(30, brightness_level_percent(&b, BRIGHTNESS_MODE_AUTO, 1));

    TEST_ASSERT_EQUAL_UINT16(1000, curve_level(LUX(3000)));
    brightness_set_auto_bias(&b, 50);
    TEST_ASSERT_EQUAL_UINT16(1000, auto_level());
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_curve_hits_its_points_on_a_log_scale);
    RUN_TEST(test_fallback_without_a_reading);
    RUN_TEST(test_a_large_change_is_followed_once_confirmed);
    RUN_TEST(test_a_second_change_the_same_way_is_followed_at_once);
    RUN_TEST(test_brief_shadows_do_not_move_the_lamp);
    RUN_TEST(test_a_shadow_while_following_a_change_does_not_move_the_lamp);
    RUN_TEST(test_small_changes_are_followed_gently);
    RUN_TEST(test_noise_within_the_hold_band_does_not_move_the_lamp);
    RUN_TEST(test_manual_mode_uses_the_host_level);
    RUN_TEST(test_bias_scales_the_automatic_level);
    return UNITY_END();
}
