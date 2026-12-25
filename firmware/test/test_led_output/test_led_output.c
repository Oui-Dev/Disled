/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * LED output: the fade in light, the alert breath and the
 * current cap, through light tables shaped like the measured ones.
 */
#include <stdio.h>
#include <string.h>
#include <unity.h>

#include "alert.h"
#include "led_output.h"
#include "test_support.h"

#define PERIOD 3600u
#define FULL   (PERIOD * PWM_DITHER_SUBTICKS)

static const power_config_t power = {
    .full_scale_ma = { 86, 63, 125 },
    .unconfigured_cap_ma = 70,
    .configured_cap_ma = 125,
};

static led_light_cal_t tables[LED_CHANNEL_COUNT];

static const led_output_config_t config = {
    .power = &power,
    .light = tables,
    .fade_ms = 300,
    .pwm_period = PERIOD,
    .alert_depth_permille = 300,
};

/* Tables whose long pulses lose light instead: the duties then exceed their
 * share of the light, which the cap must allow for. */
static led_light_cal_t losing_tables[LED_CHANNEL_COUNT];

static const led_output_config_t losing_config = {
    .power = &power,
    .light = losing_tables,
    .fade_ms = 300,
    .pwm_period = PERIOD,
    .alert_depth_permille = 300,
};

static const rgb16_t green = { 0, 65535, 0 };
static const rgb16_t white = { 65535, 65535, 65535 };

static led_output_t out;
static uint16_t duty[LED_CHANNEL_COUNT];
static led_output_inputs_t in;

void setUp(void)
{
    /* As measured: no light up to 4 ticks, a steep start, and long pulses
     * that gain 12.5 to 14.4 ticks of light. */
    tables[LED_CHANNEL_RED] = make_table(4, 16, -203);
    tables[LED_CHANNEL_GREEN] = make_table(4, 16, -200);
    tables[LED_CHANNEL_BLUE] = make_table(4, 18, -230);
    losing_tables[LED_CHANNEL_RED] = make_table(18, 19, 300);
    losing_tables[LED_CHANNEL_GREEN] = make_table(10, 12, 150);
    losing_tables[LED_CHANNEL_BLUE] = make_table(18, 19, 300);
    led_output_init(&out, &config);
    in = (led_output_inputs_t){
        .on = true,
        .drive = green,
        .level_permille = 1000,
        .link = USB_LINK_CONFIGURED,
    };
}

/* The light in LU that a channel shows at a duty. */
static uint32_t light_at(size_t channel, uint32_t d)
{
    return light_of_duty(&tables[channel], d);
}

/* The light of one more sub-tick at a duty: how close a duty can get. */
static void expect_light(size_t channel, uint32_t expected)
{
    const uint32_t shown = light_at(channel, duty[channel]);
    TEST_ASSERT_UINT32_WITHIN(light_at(channel, duty[channel] + 1u) - shown, expected, shown);
}

/* Duties once a fade to the inputs has ended. */
static void settle_on_inputs(void)
{
    led_output_init(&out, &config);
    led_output_update(&out, &in, 0, duty);
    led_output_update(&out, &in, 400, duty);
}

static void test_a_fade_passes_half_of_the_light_half_way(void)
{
    const uint16_t levels[] = { 1000, 20 }; /* 2 %: a duty in the steep start of the table */
    for (size_t i = 0; i < sizeof levels / sizeof levels[0]; i++) {
        in.on = true;
        in.level_permille = levels[i];
        settle_on_inputs();
        const uint16_t lit = duty[LED_CHANNEL_GREEN];
        const uint32_t half = light_at(LED_CHANNEL_GREEN, lit) / 2u;

        led_output_init(&out, &config);
        led_output_update(&out, &in, 1000, duty);
        TEST_ASSERT_EQUAL_UINT16(0, duty[LED_CHANNEL_GREEN]);
        led_output_update(&out, &in, 1150, duty);
        expect_light(LED_CHANNEL_GREEN, half);
        led_output_update(&out, &in, 1300, duty);
        TEST_ASSERT_EQUAL_UINT16(lit, duty[LED_CHANNEL_GREEN]);

        in.on = false;
        led_output_update(&out, &in, 2000, duty);
        TEST_ASSERT_EQUAL_UINT16(lit, duty[LED_CHANNEL_GREEN]);
        led_output_update(&out, &in, 2150, duty);
        expect_light(LED_CHANNEL_GREEN, half);
        led_output_update(&out, &in, 2300, duty);
        TEST_ASSERT_EQUAL_UINT16(0, duty[LED_CHANNEL_GREEN]);
    }
}

static void test_a_new_target_during_a_fade_starts_from_what_is_shown(void)
{
    const uint32_t green_light = light_at(LED_CHANNEL_GREEN, FULL);
    const uint32_t red_light = light_at(LED_CHANNEL_RED, FULL);
    in.drive = (rgb16_t){ 16384, 65535, 0 }; /* a quarter of red */
    led_output_update(&out, &in, 0, duty);
    led_output_update(&out, &in, 150, duty);

    in.drive = (rgb16_t){ 65535, 16384, 0 }; /* a quarter of green */
    led_output_update(&out, &in, 150, duty);
    expect_light(LED_CHANNEL_GREEN, green_light / 2u);
    expect_light(LED_CHANNEL_RED, red_light / 8u);
    led_output_update(&out, &in, 300, duty);
    expect_light(LED_CHANNEL_GREEN, green_light * 3u / 8u);
    expect_light(LED_CHANNEL_RED, red_light * 9u / 16u);
    led_output_update(&out, &in, 450, duty);
    expect_light(LED_CHANNEL_GREEN, green_light / 4u);
    TEST_ASSERT_EQUAL_UINT16(FULL, duty[LED_CHANNEL_RED]);
}

static void test_suspend_turns_off_immediately(void)
{
    settle_on_inputs();
    in.link = USB_LINK_SUSPENDED;
    led_output_update(&out, &in, 401, duty);
    TEST_ASSERT_EQUAL_UINT16(0, duty[LED_CHANNEL_GREEN]);
    TEST_ASSERT_EQUAL_UINT16(0, led_output_cap_ma(&out));
    TEST_ASSERT_EQUAL_UINT32(0, led_output_estimate_ma_x10(&out));
}

/* Each channel's light as a share of its full light, in 1/65535. */
static uint32_t light_share(size_t channel)
{
    return (uint32_t)((uint64_t)light_at(channel, duty[channel]) * 65535u /
                      light_at(channel, FULL));
}

static void test_white_is_capped_by_the_usb_state(void)
{
    in.drive = white;
    settle_on_inputs();
    TEST_ASSERT_EQUAL_UINT16(125, led_output_cap_ma(&out));
    TEST_ASSERT_TRUE(led_output_estimate_ma_x10(&out) <= 1250u);
    TEST_ASSERT_TRUE(led_output_estimate_ma_x10(&out) >= 1240u);
    /* The light of all channels scales alike, so the hue stays; scaling
     * the duties would not, the long pulses gaining different lights. */
    TEST_ASSERT_UINT32_WITHIN(2, light_share(LED_CHANNEL_RED), light_share(LED_CHANNEL_GREEN));
    TEST_ASSERT_UINT32_WITHIN(2, light_share(LED_CHANNEL_RED), light_share(LED_CHANNEL_BLUE));

    in.link = USB_LINK_UNCONFIGURED;
    led_output_update(&out, &in, 401, duty);
    TEST_ASSERT_EQUAL_UINT16(70, led_output_cap_ma(&out));
    TEST_ASSERT_TRUE(led_output_estimate_ma_x10(&out) <= 700u);
    TEST_ASSERT_TRUE(led_output_estimate_ma_x10(&out) >= 690u);
}

static void test_a_pure_color_at_full_brightness_keeps_its_full_duty(void)
{
    const rgb16_t pure[LED_CHANNEL_COUNT] = { { 65535, 0, 0 }, { 0, 65535, 0 }, { 0, 0, 65535 } };
    for (size_t c = 0; c < LED_CHANNEL_COUNT; c++) {
        in.drive = pure[c];
        settle_on_inputs();
        for (size_t i = 0; i < LED_CHANNEL_COUNT; i++) {
            TEST_ASSERT_EQUAL_UINT16((i == c) ? FULL : 0u, duty[i]);
        }
    }
}

static uint16_t random_below(uint32_t *state, uint32_t limit)
{
    return (uint16_t)(next_random(state) % limit);
}

static char message[120];

/* Random lamp settings: any drive, often white or with a channel at full
 * scale as the palette gives, mostly bright, any link and cap override,
 * sometimes an alert. */
static void random_inputs(uint32_t *state)
{
    in.drive.r = random_below(state, 65536);
    in.drive.g = random_below(state, 65536);
    in.drive.b = random_below(state, 65536);
    const uint32_t kind = random_below(state, 4);
    if (kind == 0u) {
        in.drive = white;
    } else if (kind == 1u) {
        in.drive.g = 65535;
    }
    in.on = random_below(state, 8) != 0u;
    in.level_permille = (random_below(state, 4) != 0u) ? (uint16_t)(600u + random_below(state, 401))
                                                       : random_below(state, 1001);
    in.link = (usb_link_t)random_below(state, 3);
    in.cap_override_ma = (random_below(state, 4) == 0u) ? random_below(state, 250) : 0u;
    in.breath = (random_below(state, 3) == 0u) ? random_below(state, ALERT_AMPLITUDE_MAX + 1u) : 0u;
}

#define RANDOM_UPDATES 40000u

/* Random updates through `cfg`, each checked against the cap; returns how
 * many the cap had to limit. */
static uint32_t check_random_updates(const led_output_config_t *cfg)
{
    led_output_init(&out, cfg);
    uint32_t state = 1;
    uint32_t now_ms = 0;
    uint32_t capped = 0;
    for (uint32_t i = 0; i < RANDOM_UPDATES; i++) {
        /* New settings every 4 updates, so that fades end as well as being
         * caught at any point; a breath moves at every update. */
        if (i % 4u == 0u) {
            random_inputs(&state);
        } else if (in.breath != 0u) {
            in.breath = (uint16_t)(1u + random_below(&state, ALERT_AMPLITUDE_MAX));
        }
        now_ms += random_below(&state, 200);
        led_output_update(&out, &in, now_ms, duty);

        const uint16_t cap_ma = power_cap_ma(&power, in.link, in.cap_override_ma);
        TEST_ASSERT_EQUAL_UINT16(cap_ma, led_output_cap_ma(&out));
        /* The current of the duties, in tenths of mA times FULL. */
        uint64_t current = 0;
        uint64_t uncapped = 0; /* what the light would draw without the cap */
        for (size_t c = 0; c < LED_CHANNEL_COUNT; c++) {
            current += (uint64_t)duty[c] * power.full_scale_ma[c] * 10u;
            uncapped += (uint64_t)led_cal_duty(&cfg->light[c], out.visible[c], FULL) *
                        power.full_scale_ma[c] * 10u;
        }
        if (current > (uint64_t)cap_ma * 10u * FULL) {
            snprintf(message, sizeof message,
                     "update %u: %u/%u tenths of mA, over the cap of %u mA", (unsigned)i,
                     (unsigned)current, (unsigned)FULL, cap_ma);
            TEST_FAIL_MESSAGE(message);
        }
        TEST_ASSERT_EQUAL_UINT32((uint32_t)((current + FULL - 1u) / FULL),
                                 led_output_estimate_ma_x10(&out));
        if (uncapped > (uint64_t)cap_ma * 10u * FULL) {
            capped++;
        }
    }
    return capped;
}

static void test_the_current_never_exceeds_the_cap(void)
{
    /* The cap had work to do in a good share of the updates. */
    TEST_ASSERT_TRUE(check_random_updates(&config) > RANDOM_UPDATES / 5u);
    TEST_ASSERT_TRUE(check_random_updates(&losing_config) > RANDOM_UPDATES / 5u);
}

static void test_breath_raises_a_dim_lamp_and_dims_a_bright_one(void)
{
    const uint16_t levels[][2] = { { 200, 500 }, { 900, 600 } }; /* the depth of 300 */
    in.drive = white;
    for (size_t i = 0; i < sizeof levels / sizeof levels[0]; i++) {
        in.level_permille = levels[i][1];
        in.breath = 0;
        settle_on_inputs();
        uint16_t expected[LED_CHANNEL_COUNT];
        memcpy(expected, duty, sizeof expected);

        in.level_permille = levels[i][0];
        in.breath = ALERT_AMPLITUDE_MAX;
        settle_on_inputs();
        TEST_ASSERT_EQUAL_UINT16_ARRAY(expected, duty, LED_CHANNEL_COUNT);
    }
}

static void test_settle_fades_back_from_the_breath_without_a_jump(void)
{
    in.level_permille = 200;
    in.breath = ALERT_AMPLITUDE_MAX;
    settle_on_inputs();
    const uint16_t peak = duty[LED_CHANNEL_GREEN];

    /* The alert stops at its peak: the light leaves from there. */
    led_output_settle(&out, 500);
    in.breath = 0;
    led_output_update(&out, &in, 500, duty);
    TEST_ASSERT_EQUAL_UINT16(peak, duty[LED_CHANNEL_GREEN]);
    led_output_update(&out, &in, 650, duty);
    TEST_ASSERT_TRUE(duty[LED_CHANNEL_GREEN] < peak);

    led_output_update(&out, &in, 800, duty);
    const uint16_t settled = duty[LED_CHANNEL_GREEN];
    settle_on_inputs();
    TEST_ASSERT_EQUAL_UINT16(duty[LED_CHANNEL_GREEN], settled);
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_a_fade_passes_half_of_the_light_half_way);
    RUN_TEST(test_a_new_target_during_a_fade_starts_from_what_is_shown);
    RUN_TEST(test_suspend_turns_off_immediately);
    RUN_TEST(test_white_is_capped_by_the_usb_state);
    RUN_TEST(test_a_pure_color_at_full_brightness_keeps_its_full_duty);
    RUN_TEST(test_the_current_never_exceeds_the_cap);
    RUN_TEST(test_breath_raises_a_dim_lamp_and_dims_a_bright_one);
    RUN_TEST(test_settle_fades_back_from_the_breath_without_a_jump);
    return UNITY_END();
}
