/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include <unity.h>

#include "palette.h"

static const palette_color_t builtin[LAMP_COLOR_COUNT] = {
    { .drive = { 0, 65535, 0 }, .xy = { 9748, 46140 } },
    { .drive = { 65535, 29000, 0 }, .xy = { 37825, 25696 } },
    { .drive = { 65535, 0, 0 }, .xy = { 45170, 20347 } },
    { .drive = { 65535, 62887, 3435 }, .xy = { 30097, 26924 } },
};

/* An LED with the sRGB primaries (test_led_cal). */
static const led_color_cal_t cal = {
    .matrix = { { 20125, -9546, -3096 }, { -6020, 11651, 258 }, { 346, -1267, 6566 } },
};

static palette_t palette;

static void expect_custom(uint32_t slot, xy16_t color)
{
    const palette_color_t expected = { .drive = led_cal_drive(&cal, color), .xy = color };
    TEST_ASSERT_TRUE(palette_defined(&palette, slot));
    TEST_ASSERT_EQUAL_MEMORY(&expected, &palette.slots[slot], sizeof expected);
}

static void expect_built_in_colors_only(void)
{
    TEST_ASSERT_EQUAL_MEMORY(builtin, palette.slots, sizeof builtin);
    for (uint32_t slot = 0; slot < LAMP_SLOT_COUNT + 2u; slot++) {
        TEST_ASSERT_EQUAL(slot < LAMP_COLOR_COUNT, palette_defined(&palette, slot));
    }
}

static void test_set_redefine_and_empty_a_custom_slot(void)
{
    const xy16_t white = { LED_WHITE_X, LED_WHITE_Y };
    const xy16_t violet = { 16384, 7864 };
    palette_init(&palette, builtin);
    expect_built_in_colors_only();

    palette_set(&palette, &cal, 9, violet);
    expect_custom(9, violet);
    palette_set(&palette, &cal, 9, white);
    expect_custom(9, white);
    palette_set(&palette, &cal, 9, (xy16_t){ 0, 0 });
    expect_built_in_colors_only();
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_set_redefine_and_empty_a_custom_slot);
    return UNITY_END();
}
