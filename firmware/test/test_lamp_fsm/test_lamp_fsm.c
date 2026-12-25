/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Lamp rules from docs/behavior.md.
 */
#include <unity.h>

#include "lamp_fsm.h"

static lamp_state_t lamp;
static touch_cycle_t cycle;

void setUp(void)
{
    lamp_fsm_init(&lamp);
    touch_cycle_init(&cycle);
}

static bool short_press(void)
{
    return lamp_fsm_short_press(&lamp, &cycle);
}

static void test_short_press_takes_the_next_color(void)
{
    TEST_ASSERT_TRUE(short_press());
    TEST_ASSERT_EQUAL(LAMP_COLOR_ORANGE, lamp.color);

    lamp.on = false;
    TEST_ASSERT_FALSE(short_press());
    lamp.on = true;
    lamp.touch_mode = TOUCH_MODE_POWER_ONLY;
    TEST_ASSERT_FALSE(short_press());
    lamp.touch_mode = TOUCH_MODE_NORMAL;
    cycle = (touch_cycle_t){ .count = 1, .slots = { LAMP_COLOR_ORANGE } };
    TEST_ASSERT_FALSE(short_press());
    TEST_ASSERT_TRUE(lamp.on);
    TEST_ASSERT_EQUAL(LAMP_COLOR_ORANGE, lamp.color);
}

static void test_long_press_turns_off_then_back_on_with_last_color(void)
{
    lamp.color = LAMP_COLOR_ORANGE;
    lamp.touch_mode = TOUCH_MODE_POWER_ONLY; /* in this mode too */
    lamp_fsm_long_press(&lamp);
    TEST_ASSERT_FALSE(lamp.on);
    lamp_fsm_long_press(&lamp);
    TEST_ASSERT_TRUE(lamp.on);
    TEST_ASSERT_EQUAL(LAMP_COLOR_ORANGE, lamp.color);
}

static void test_request_applies_only_selected_fields(void)
{
    const struct {
        uint8_t field;
        lamp_state_t after; /* power, color, brightness mode, manual level, touch mode */
    } cases[] = {
        { LAMP_FIELD_POWER, { false, 0, BRIGHTNESS_MODE_AUTO, 50, TOUCH_MODE_NORMAL } },
        { LAMP_FIELD_COLOR, { true, 3, BRIGHTNESS_MODE_AUTO, 50, TOUCH_MODE_NORMAL } },
        { LAMP_FIELD_BRIGHTNESS_MODE, { true, 0, BRIGHTNESS_MODE_MANUAL, 50, TOUCH_MODE_NORMAL } },
        { LAMP_FIELD_MANUAL_LEVEL, { true, 0, BRIGHTNESS_MODE_AUTO, 7, TOUCH_MODE_NORMAL } },
        { LAMP_FIELD_TOUCH_MODE, { true, 0, BRIGHTNESS_MODE_AUTO, 50, TOUCH_MODE_POWER_ONLY } },
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        const lamp_request_t request = {
            .fields = cases[i].field,
            .on = false,
            .color = LAMP_COLOR_WARM_WHITE,
            .brightness_mode = BRIGHTNESS_MODE_MANUAL,
            .manual_level = 7,
            .touch_mode = TOUCH_MODE_POWER_ONLY,
        };
        lamp_fsm_init(&lamp);
        TEST_ASSERT_TRUE(lamp_fsm_apply(&lamp, &request));
        TEST_ASSERT_TRUE(lamp_state_equal(&cases[i].after, &lamp));
        TEST_ASSERT_FALSE(lamp_fsm_apply(&lamp, &request)); /* the current values */
    }
}

static void test_request_limits_that_the_vectors_leave_out(void)
{
    const struct {
        lamp_request_t request;
        bool valid;
    } cases[] = {
        { { .fields = LAMP_FIELD_COLOR, .color = LAMP_SLOT_COUNT - 1u }, true },
        { { .fields = LAMP_FIELD_BRIGHTNESS_MODE, .brightness_mode = 2 }, false },
        { { .fields = LAMP_FIELD_MANUAL_LEVEL, .manual_level = 0 }, false },
        { { .fields = LAMP_FIELD_MANUAL_LEVEL, .manual_level = 1 }, true },
        { { .fields = LAMP_FIELD_MANUAL_LEVEL, .manual_level = 100 }, true },
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        TEST_ASSERT_EQUAL(cases[i].valid, lamp_request_is_valid(&cases[i].request));
    }
}

static void test_touch_mode_falls_back_when_the_host_leaves_or_falls_silent(void)
{
    const struct {
        usb_link_t link;
        uint32_t silent_ms;
        touch_mode_t mode;
        change_source_t source;
    } cases[] = {
        { USB_LINK_CONFIGURED, 9999, TOUCH_MODE_POWER_ONLY, CHANGE_SOURCE_BOOT },
        { USB_LINK_CONFIGURED, 10000, TOUCH_MODE_NORMAL, CHANGE_SOURCE_HOST_SILENCE },
        { USB_LINK_SUSPENDED, 0, TOUCH_MODE_NORMAL, CHANGE_SOURCE_USB },
        { USB_LINK_UNCONFIGURED, 0, TOUCH_MODE_NORMAL, CHANGE_SOURCE_USB },
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        change_source_t source = CHANGE_SOURCE_BOOT;
        lamp.touch_mode = TOUCH_MODE_POWER_ONLY;
        TEST_ASSERT_EQUAL(
            cases[i].mode == TOUCH_MODE_NORMAL,
            lamp_fsm_touch_fallback(&lamp, cases[i].link, cases[i].silent_ms, 10000, &source));
        TEST_ASSERT_EQUAL(cases[i].mode, lamp.touch_mode);
        TEST_ASSERT_EQUAL(cases[i].source, source);
        /* Normal mode has nothing to fall back from. */
        lamp.touch_mode = TOUCH_MODE_NORMAL;
        TEST_ASSERT_FALSE(lamp_fsm_touch_fallback(&lamp, cases[i].link, 99999, 10000, &source));
    }
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_short_press_takes_the_next_color);
    RUN_TEST(test_long_press_turns_off_then_back_on_with_last_color);
    RUN_TEST(test_request_applies_only_selected_fields);
    RUN_TEST(test_request_limits_that_the_vectors_leave_out);
    RUN_TEST(test_touch_mode_falls_back_when_the_host_leaves_or_falls_silent);
    return UNITY_END();
}
