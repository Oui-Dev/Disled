/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * LED calibration: a chromaticity to LED drive with its gamut mapping,
 * against an exact 64-bit reference, and light to duty on synthetic light
 * tables shaped like the measured ones: no light from the shortest pulses, a
 * steep start, long pulses that gain light or lose it.
 */
#include <stdio.h>
#include <stdlib.h>
#include <unity.h>

#include "led_cal.h"
#include "test_support.h"

#define N    LED_LIGHT_TICKS
#define FULL (3600u * PWM_DITHER_SUBTICKS)

static char message[120];

/* For the loops over thousands of values: says which one failed. */
#define FAIL_AT(...)                                    \
    do {                                                \
        snprintf(message, sizeof message, __VA_ARGS__); \
        TEST_FAIL_MESSAGE(message);                     \
    } while (0)

/* --- Chromaticity to drive -------------------------------------------- */

/* An LED with the sRGB primaries: the XYZ to linear sRGB matrix of IEC
 * 61966-2-1, its red row at the 32767 that the products allow. A color of
 * the sRGB triangle shows as its linear sRGB, normalized, and one outside
 * needs white. */
static const led_color_cal_t cal = {
    .matrix =
        {
            { 20125, -9546, -3096 },
            { -6020, 11651, 258 },
            { 346, -1267, 6566 },
        },
};

/* led_cal_drive in exact integers: d, the matrix times x, y and 1 - x - y;
 * outside the gamut, white[m] * (d + k * white), the white being d for D65
 * and k = -d[m] / white[m] the largest over the negative channels; then the
 * largest channel to 65535. |d| and the white stay below 2^31, so their
 * products fit 64 bits, and the last ratio needs no more than a double. */
static rgb16_t reference_drive(xy16_t xy)
{
    const int64_t in[3] = { xy.x, xy.y, (int64_t)XY_ONE - xy.x - xy.y };
    const int64_t at_white[3] = { LED_WHITE_X, LED_WHITE_Y,
                                  (int64_t)XY_ONE - LED_WHITE_X - LED_WHITE_Y };
    int64_t d[LED_CHANNEL_COUNT] = { 0 };
    int64_t white[LED_CHANNEL_COUNT] = { 0 };
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        for (size_t j = 0; j < 3u; j++) {
            d[i] += cal.matrix[i][j] * in[j];
            white[i] += cal.matrix[i][j] * at_white[j];
        }
    }
    size_t m = LED_CHANNEL_COUNT;
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        if (d[i] < 0 && (m == LED_CHANNEL_COUNT || -d[i] * white[m] > -d[m] * white[i])) {
            m = i;
        }
    }
    int64_t e[LED_CHANNEL_COUNT];
    int64_t top = 0;
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        e[i] = (m == LED_CHANNEL_COUNT) ? d[i] : d[i] * white[m] - d[m] * white[i];
        if (e[i] > top) {
            top = e[i];
        }
    }
    uint16_t drive[LED_CHANNEL_COUNT];
    for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
        drive[i] = (uint16_t)((double)e[i] / (double)top * 65535.0 + 0.5);
    }
    return (rgb16_t){ drive[LED_CHANNEL_RED], drive[LED_CHANNEL_GREEN], drive[LED_CHANNEL_BLUE] };
}

static bool close_to(rgb16_t expected, rgb16_t actual, int tolerance)
{
    return abs(expected.r - actual.r) <= tolerance && abs(expected.g - actual.g) <= tolerance &&
           abs(expected.b - actual.b) <= tolerance;
}

static void test_a_chromaticity_has_y_above_0_and_x_plus_y_at_most_1(void)
{
    const xy16_t valid[] = { { 0, 1 }, { 65535, 1 }, { 30000, 35536 } };
    const xy16_t invalid[] = { { 0, 0 }, { 20000, 0 }, { 30000, 35537 } };
    const rgb16_t black = { 0, 0, 0 };
    for (size_t i = 0; i < 3u; i++) {
        TEST_ASSERT_TRUE(led_cal_xy_valid(valid[i]));
        TEST_ASSERT_FALSE(led_cal_xy_valid(invalid[i]));
        TEST_ASSERT_TRUE(close_to(black, led_cal_drive(&cal, invalid[i]), 0));
    }
}

static void test_the_drive_of_known_colors(void)
{
    static const struct {
        const char *name;
        xy16_t xy;
        rgb16_t drive;
    } cases[] = {
        { "D65, but for the rounding of the matrix",
          { LED_WHITE_X, LED_WHITE_Y },
          { 65507, 65507, 65535 } },
        { "sRGB red, 0.64 0.33", { 41943, 21627 }, { 65535, 0, 0 } },
        { "sRGB green, 0.30 0.60", { 19661, 39322 }, { 0, 65535, 0 } },
        { "sRGB blue, 0.15 0.06", { 9830, 3932 }, { 0, 0, 65535 } },
        { "a spectral green, 0.15 0.70", { 9830, 45875 }, { 0, 65535, 24561 } },
        { "a deep red, 0.70 0.29", { 45875, 19005 }, { 65535, 0, 4182 } },
        { "a yellow, 0.50 0.49", { 32768, 32113 }, { 65535, 35232, 0 } },
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        TEST_ASSERT_TRUE_MESSAGE(close_to(cases[i].drive, led_cal_drive(&cal, cases[i].xy), 5),
                                 cases[i].name);
    }
}

static void test_drive_matches_an_exact_reference(void)
{
    uint32_t state = 1;
    for (uint32_t i = 0; i < 200000u; i++) {
        /* Any chromaticity: y from 1, x up to 1 - y. */
        const uint32_t y = 1u + next_random(&state) % 65535u;
        const uint32_t x = next_random(&state) % (XY_ONE - y + 1u);
        const xy16_t xy = { (uint16_t)x, (uint16_t)y };
        const rgb16_t ref = reference_drive(xy);
        const rgb16_t got = led_cal_drive(&cal, xy);
        if (!close_to(ref, got, 2)) { /* led_cal_drive divides on 16 bits */
            FAIL_AT("xy %u %u: %u %u %u, the reference %u %u %u", xy.x, xy.y, got.r, got.g, got.b,
                    ref.r, ref.g, ref.b);
        }
    }
}

/* --- Light to duty ---------------------------------------------------- */

#define TABLE_COUNT 6u

static led_light_cal_t tables[TABLE_COUNT];
static const char *const table_names[TABLE_COUNT] = {
    "measured-like", "creeping", "losing", "gaining most", "gaining late", "flat for 2 ticks",
};

void setUp(void)
{
    /* As measured: no light up to 4 ticks, the next ones rising 2.4 times
     * as fast as the line, long pulses gaining 12.5 ticks of light. */
    tables[0] = make_table(4, 16, -200);
    /* The same with a few LU from the first tick, as the red LED shows. */
    tables[1] = tables[0];
    tables[1].light[1] = 1;
    tables[1].light[2] = 2;
    tables[1].light[3] = 4;
    tables[1].light[4] = 8;
    /* Long pulses that lose 300 sub-ticks of light: no light up to 18 ticks. */
    tables[2] = make_table(18, 19, 300);
    /* The largest gain a table may hold. */
    tables[3] = make_table(4, 40, LED_OFFSET_MIN);
    /* The same gain, all of it in the last tick. */
    tables[4] = (led_light_cal_t){ .offset = LED_OFFSET_MIN };
    for (uint32_t n = 1; n < N; n++) {
        tables[4].light[n] = (uint16_t)(256u * n);
    }
    tables[4].light[N] = (uint16_t)((16u * N + 1024u) * 16u);
    tables[5] = tables[0];
    tables[5].light[30] = tables[5].light[29];
    tables[5].light[31] = tables[5].light[29];
}

/* Lights run from 0 to LED_LIGHT_FULL, the light of 100 % duty, which is
 * (full - offset) * 256 LU: led_cal_duty reads light * span / 65535 LU,
 * rounded. */
static uint32_t lu_of_light(const led_light_cal_t *t, uint32_t light)
{
    const uint32_t span = (uint32_t)((int32_t)FULL - t->offset);
    return (uint32_t)(((uint64_t)light * span + 32767u) / 65535u);
}

static int64_t distance(uint32_t a, uint32_t b)
{
    return (a > b) ? (int64_t)a - (int64_t)b : (int64_t)b - (int64_t)a;
}

/* The light of the duty is the nearest that any duty gives: with the light
 * rising with the duty, the next lower and next higher lights are enough. */
static bool is_the_best_duty(const led_light_cal_t *t, uint32_t d, uint32_t lu)
{
    const uint32_t shown = light_of_duty(t, d);
    const int64_t miss = distance(shown, lu);
    uint32_t up = d + 1u;
    while (up <= FULL && light_of_duty(t, up) == shown) {
        up++;
    }
    if (up <= FULL && distance(light_of_duty(t, up), lu) < miss) {
        return false;
    }
    return d == 0u ||
           (light_of_duty(t, d - 1u) < shown && distance(light_of_duty(t, d - 1u), lu) >= miss);
}

static void test_duty_is_the_shortest_that_gives_the_nearest_light(void)
{
    for (size_t i = 0; i < TABLE_COUNT; i++) {
        const led_light_cal_t *t = &tables[i];
        uint16_t d = 0;
        /* Every light up to the end of the table, every 61st beyond, where the duty
         * follows a line. */
        for (uint32_t light = 0; light <= LED_LIGHT_FULL; light += (d < 16u * N) ? 1u : 61u) {
            d = led_cal_duty(t, light, FULL);
            if (!is_the_best_duty(t, d, lu_of_light(t, light))) {
                FAIL_AT("%s: light %u gives duty %u", table_names[i], (unsigned)light, d);
            }
        }
        TEST_ASSERT_EQUAL_UINT16_MESSAGE(FULL, led_cal_duty(t, LED_LIGHT_FULL, FULL),
                                         table_names[i]);
        TEST_ASSERT_EQUAL_UINT16_MESSAGE(FULL, led_cal_duty(t, LED_LIGHT_FULL + 1000u, FULL),
                                         table_names[i]);
    }
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_a_chromaticity_has_y_above_0_and_x_plus_y_at_most_1);
    RUN_TEST(test_the_drive_of_known_colors);
    RUN_TEST(test_drive_matches_an_exact_reference);
    RUN_TEST(test_duty_is_the_shortest_that_gives_the_nearest_light);
    return UNITY_END();
}
