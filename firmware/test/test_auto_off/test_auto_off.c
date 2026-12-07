/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Auto-off, driven as task_output() drives it: the wait of a lamp that no
 * host drives, the warning breaths, what keeps the lamp on, and the host
 * that turns it on again. Then the touch during the warning, wired as
 * task_touch() wires it.
 */
#include <unity.h>

#include "alert.h"
#include "auto_off.h"
#include "lamp_fsm.h"
#include "test_support.h"
#include "touch_cycle.h"
#include "touch_detector.h"
#include "touch_gate.h"

/* A wait of a minute, then three breaths of 1 s. */
#define IDLE_MS    60000u
#define PERIOD_MS  1000u
#define BREATHS    3u
#define WARNING_MS (BREATHS * PERIOD_MS)

static const auto_off_config_t config = {
    .idle_ms = IDLE_MS,
    .warning_period_ms = PERIOD_MS,
    .warning_breaths = BREATHS,
};

static auto_off_t a;
static uint32_t now_ms;
static usb_link_t link;
static lamp_state_t lamp;
static unsigned cuts;
static unsigned turn_offs;
static unsigned turn_ons;
static uint16_t breath;     /* at the last update */
static uint16_t breath_max; /* since the test started */

static touch_detector_t td;
static touch_gate_t gate;
static touch_cycle_t cycle;
static unsigned gestures; /* the gestures that reached the lamp */

/* An update at `now_ms`, as by task_output(), which carries out the power
 * changes. */
static void update(void)
{
    switch (auto_off_update(&a, now_ms, link, lamp.on, &breath)) {
        case AUTO_OFF_CUT:
            cuts++;
            break;
        case AUTO_OFF_TURN_OFF:
            turn_offs++;
            lamp.on = false;
            break;
        case AUTO_OFF_TURN_ON:
            turn_ons++;
            lamp.on = true;
            break;
        case AUTO_OFF_NONE:
            break;
    }
    if (breath > breath_max) {
        breath_max = breath;
    }
}

/* `duration_ms` of updates every 10 ms. */
static void run(uint32_t duration_ms)
{
    for (uint32_t t = 0; t < duration_ms; t += 10u) {
        now_ms += 10u;
        update();
    }
}

/* One touch sample per millisecond through the gate, closed during the
 * warning, a finger on the lid keeping the lamp on, as in task_touch(); and
 * an update every 10 ms. */
static void hold(uint16_t raw, uint32_t duration_ms)
{
    for (uint32_t i = 0; i < duration_ms; i++) {
        now_ms++;
        if (now_ms % 10u == 0u) {
            update();
        }
        touch_event_t seen;
        const touch_event_t event =
            touch_gate_feed(&gate, &td, raw, now_ms, auto_off_warning(&a), &seen);
        if (touch_detector_state(&td) == TOUCH_STATE_PRESSED) {
            auto_off_touch(&a);
        }
        if (event == TOUCH_EVENT_SHORT_PRESS) {
            gestures++;
            (void)lamp_fsm_short_press(&lamp, &cycle);
        } else if (event == TOUCH_EVENT_LONG_PRESS) {
            gestures++;
            lamp_fsm_long_press(&lamp);
        }
    }
}

/* A press, then the finger away past the debounce and the rearm delay. */
static void press(uint32_t duration_ms)
{
    hold(TOUCHED, duration_ms);
    hold(BASELINE, 300);
}

static void start(uint32_t at_ms)
{
    now_ms = at_ms;
    link = USB_LINK_UNCONFIGURED;
    lamp_fsm_init(&lamp);
    cuts = 0;
    turn_offs = 0;
    turn_ons = 0;
    breath = 0;
    breath_max = 0;
    auto_off_init(&a, &config, now_ms);
}

/* From the start of a wait to the first update of the warning. */
static void wait_for_the_warning(void)
{
    run(IDLE_MS);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
}

void setUp(void)
{
    start(0);
    touch_detector_init(&td, &touch_config);
    touch_gate_init(&gate);
    touch_cycle_init(&cycle);
    gestures = 0;
}

void tearDown(void)
{
}

static void test_a_lamp_alone_warns_after_the_wait_then_turns_off(void)
{
    run(IDLE_MS - 10u);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    TEST_ASSERT_EQUAL_UINT16(0, breath_max);

    run(10);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
    TEST_ASSERT_EQUAL_UINT16(0, breath); /* a breath starts flat */

    run(WARNING_MS - 10u);
    TEST_ASSERT_TRUE(lamp.on);
    TEST_ASSERT_EQUAL_UINT16(ALERT_AMPLITUDE_MAX, breath_max);
    run(10);
    TEST_ASSERT_EQUAL_UINT(1, turn_offs);
    TEST_ASSERT_FALSE(lamp.on);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    TEST_ASSERT_EQUAL_UINT16(0, breath);

    run(3u * IDLE_MS);
    TEST_ASSERT_EQUAL_UINT(1, turn_offs);
    TEST_ASSERT_EQUAL_UINT(0, cuts);
}

static void test_the_warning_breathes_as_an_alert(void)
{
    wait_for_the_warning();
    for (uint32_t elapsed = 10; elapsed < WARNING_MS; elapsed += 10u) {
        run(10);
        TEST_ASSERT_EQUAL_UINT16(alert_breath(elapsed, PERIOD_MS), breath);
    }
}

/* The wait starts over at the update that follows a touch. */
static void test_a_touch_starts_the_wait_over(void)
{
    run(IDLE_MS / 2u);
    auto_off_touch(&a);
    run(IDLE_MS);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    run(10);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
}

static void test_a_touch_during_the_warning_keeps_the_lamp_on(void)
{
    wait_for_the_warning();
    run(PERIOD_MS / 2u);
    auto_off_touch(&a);
    run(10);
    TEST_ASSERT_EQUAL_UINT(1, cuts);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    TEST_ASSERT_EQUAL_UINT16(0, breath);

    /* The wait starts over at the touch, and it still wins at the very end
     * of the next warning. */
    run(IDLE_MS - 10u);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    run(10);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
    run(WARNING_MS - 10u);
    auto_off_touch(&a);
    run(10);
    TEST_ASSERT_EQUAL_UINT(2, cuts);
    TEST_ASSERT_EQUAL_UINT(0, turn_offs);
    TEST_ASSERT_TRUE(lamp.on);
}

static void test_a_lamp_with_a_host_never_turns_itself_off(void)
{
    link = USB_LINK_CONFIGURED;
    run(3u * IDLE_MS);
    link = USB_LINK_SUSPENDED;
    run(3u * IDLE_MS);
    TEST_ASSERT_FALSE(auto_off_warning(&a));

    /* The wait starts when the host leaves. */
    link = USB_LINK_UNCONFIGURED;
    run(IDLE_MS - 10u);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    run(10);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
}

static void test_a_host_that_comes_back_cuts_the_warning(void)
{
    wait_for_the_warning();
    run(PERIOD_MS);
    link = USB_LINK_CONFIGURED;
    run(10);
    TEST_ASSERT_EQUAL_UINT(1, cuts);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    run(3u * IDLE_MS);
    TEST_ASSERT_EQUAL_UINT(0, turn_offs);
    TEST_ASSERT_TRUE(lamp.on);
}

static void test_a_lamp_off_waits_for_its_long_press(void)
{
    lamp.on = false;
    run(3u * IDLE_MS);
    TEST_ASSERT_FALSE(auto_off_warning(&a));

    /* The long press that turns it on is a touch. */
    auto_off_touch(&a);
    lamp.on = true;
    run(IDLE_MS);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    run(10);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
}

static void test_a_host_turns_on_the_lamp_that_turned_itself_off(void)
{
    wait_for_the_warning();
    run(WARNING_MS);
    TEST_ASSERT_FALSE(lamp.on);

    /* A host asleep, or one that has not configured the lamp yet, is not
     * enough. */
    link = USB_LINK_SUSPENDED;
    run(1000);
    link = USB_LINK_UNCONFIGURED;
    run(1000);
    TEST_ASSERT_FALSE(lamp.on);

    link = USB_LINK_CONFIGURED;
    run(10);
    TEST_ASSERT_EQUAL_UINT(1, turn_ons);
    TEST_ASSERT_TRUE(lamp.on);
    run(1000);
    TEST_ASSERT_EQUAL_UINT(1, turn_ons);
}

static void test_a_lamp_turned_off_by_hand_stays_off_for_a_host(void)
{
    lamp.on = false; /* a long press */
    run(1000);
    link = USB_LINK_CONFIGURED;
    run(1000);
    TEST_ASSERT_FALSE(lamp.on);

    /* After an auto-off too, once a long press turned the lamp on and
     * another one off. */
    link = USB_LINK_UNCONFIGURED;
    lamp.on = true;
    wait_for_the_warning();
    run(WARNING_MS);
    TEST_ASSERT_FALSE(lamp.on);
    lamp.on = true;
    run(1000);
    lamp.on = false;
    run(1000);
    link = USB_LINK_CONFIGURED;
    run(1000);
    TEST_ASSERT_EQUAL_UINT(0, turn_ons);
    TEST_ASSERT_FALSE(lamp.on);
}

static void test_the_auto_off_runs_across_the_millisecond_wrap(void)
{
    start(UINT32_MAX - IDLE_MS / 2u);
    run(IDLE_MS - 10u);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    run(10);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
    run(WARNING_MS);
    TEST_ASSERT_EQUAL_UINT(1, turn_offs);
}

static void test_a_press_during_the_warning_changes_nothing_else(void)
{
    /* A short press: the breaths stop, the color stays. */
    hold(BASELINE, IDLE_MS + PERIOD_MS);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
    press(200);
    TEST_ASSERT_EQUAL_UINT(1, cuts);
    TEST_ASSERT_FALSE(auto_off_warning(&a));
    TEST_ASSERT_EQUAL_UINT(0, gestures);
    TEST_ASSERT_EQUAL(LAMP_COLOR_GREEN, lamp.color);

    /* A long press during the next warning: the lamp stays on, even after
     * the release. */
    hold(BASELINE, IDLE_MS + PERIOD_MS);
    TEST_ASSERT_TRUE(auto_off_warning(&a));
    press(2500);
    TEST_ASSERT_EQUAL_UINT(2, cuts);
    TEST_ASSERT_EQUAL_UINT(0, gestures);
    TEST_ASSERT_TRUE(lamp.on);

    /* Then the touch acts again. */
    press(200);
    TEST_ASSERT_EQUAL_UINT(1, gestures);
    TEST_ASSERT_EQUAL(LAMP_COLOR_ORANGE, lamp.color);
    TEST_ASSERT_EQUAL_UINT(0, turn_offs);
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_a_lamp_alone_warns_after_the_wait_then_turns_off);
    RUN_TEST(test_the_warning_breathes_as_an_alert);
    RUN_TEST(test_a_touch_starts_the_wait_over);
    RUN_TEST(test_a_touch_during_the_warning_keeps_the_lamp_on);
    RUN_TEST(test_a_lamp_with_a_host_never_turns_itself_off);
    RUN_TEST(test_a_host_that_comes_back_cuts_the_warning);
    RUN_TEST(test_a_lamp_off_waits_for_its_long_press);
    RUN_TEST(test_a_host_turns_on_the_lamp_that_turned_itself_off);
    RUN_TEST(test_a_lamp_turned_off_by_hand_stays_off_for_a_host);
    RUN_TEST(test_the_auto_off_runs_across_the_millisecond_wrap);
    RUN_TEST(test_a_press_during_the_warning_changes_nothing_else);
    return UNITY_END();
}
