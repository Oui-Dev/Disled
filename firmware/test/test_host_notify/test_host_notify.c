/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * What the lamp sends the host on its own: STATE, with its sequence number,
 * its cause and the pace of the level changes, and the telemetry stream.
 */
#include <unity.h>

#include "host_notify.h"

#define LEVEL_PERIOD_MS 500u

static host_notify_t n;
static proto_state_t now;

void setUp(void)
{
    now = (proto_state_t){
        .on = 1,
        .color = LAMP_COLOR_GREEN,
        .applied_level = 50,
        .link = USB_LINK_CONFIGURED,
        .source = CHANGE_SOURCE_BOOT,
        .xy = { 9748, 46140 },
    };
    host_notify_init(&n, &now, LEVEL_PERIOD_MS);
}

static void observe(uint8_t lamp_source)
{
    now.source = lamp_source;
    host_notify_observe(&n, &now);
}

static void test_one_state_seq_step_per_state_with_new_content(void)
{
    observe(CHANGE_SOURCE_TOUCH); /* the boot state needs no message */
    TEST_ASSERT_FALSE(host_notify_state_due(&n, 1000));
    TEST_ASSERT_EQUAL_UINT16(0, n.seen.state_seq);
    TEST_ASSERT_EQUAL(CHANGE_SOURCE_BOOT, n.seen.source);

    now.color = LAMP_COLOR_ORANGE;
    observe(CHANGE_SOURCE_TOUCH);
    TEST_ASSERT_TRUE(host_notify_state_due(&n, 10));
    TEST_ASSERT_EQUAL_UINT16(1, n.seen.state_seq);
    TEST_ASSERT_EQUAL(LAMP_COLOR_ORANGE, n.seen.color);
    TEST_ASSERT_EQUAL(CHANGE_SOURCE_TOUCH, n.seen.source);
    host_notify_state_sent(&n, 10);
    TEST_ASSERT_FALSE(host_notify_state_due(&n, 20));

    /* An answer without a change repeats the number. */
    observe(CHANGE_SOURCE_TOUCH);
    host_notify_state_sent(&n, 30);
    TEST_ASSERT_EQUAL_UINT16(1, n.seen.state_seq);

    now.on = 0;
    observe(CHANGE_SOURCE_HOST);
    TEST_ASSERT_EQUAL_UINT16(2, n.seen.state_seq);
}

/* While the answers fill the way, the changes wait and merge: one STATE, one
 * step, the latest content and the cause of the latest change. */
static void test_changes_merge_while_the_way_is_blocked(void)
{
    now.color = LAMP_COLOR_ORANGE;
    observe(CHANGE_SOURCE_TOUCH);
    now.color = LAMP_COLOR_RED;
    observe(CHANGE_SOURCE_TOUCH);
    now.applied_level = 60;
    observe(CHANGE_SOURCE_TOUCH);

    TEST_ASSERT_TRUE(host_notify_state_due(&n, 10));
    TEST_ASSERT_EQUAL_UINT16(1, n.seen.state_seq);
    TEST_ASSERT_EQUAL(LAMP_COLOR_RED, n.seen.color);
    TEST_ASSERT_EQUAL_UINT8(60, n.seen.applied_level);
    TEST_ASSERT_EQUAL(CHANGE_SOURCE_AUTO_BRIGHTNESS, n.seen.source);
}

static void test_a_level_change_alone_waits_its_period(void)
{
    now.applied_level = 51;
    observe(CHANGE_SOURCE_BOOT);
    TEST_ASSERT_TRUE(host_notify_state_due(&n, 1000));
    host_notify_state_sent(&n, 1000);

    now.applied_level = 52;
    observe(CHANGE_SOURCE_BOOT);
    TEST_ASSERT_FALSE(host_notify_state_due(&n, 1100));

    /* Any other change leaves at once, and carries the level. */
    now.color = LAMP_COLOR_RED;
    observe(CHANGE_SOURCE_TOUCH);
    TEST_ASSERT_TRUE(host_notify_state_due(&n, 1100));
    TEST_ASSERT_EQUAL_UINT8(52, n.seen.applied_level);
    host_notify_state_sent(&n, 1100);

    /* The period counts from the last STATE of a level change alone. */
    now.applied_level = 53;
    observe(CHANGE_SOURCE_BOOT);
    TEST_ASSERT_FALSE(host_notify_state_due(&n, 1499));
    TEST_ASSERT_TRUE(host_notify_state_due(&n, 1500));
}

static void test_the_cause_of_a_change(void)
{
    now.link = USB_LINK_SUSPENDED;
    observe(CHANGE_SOURCE_BOOT);
    TEST_ASSERT_EQUAL(CHANGE_SOURCE_USB, n.seen.source);

    now.applied_level = 10;
    observe(CHANGE_SOURCE_BOOT);
    TEST_ASSERT_EQUAL(CHANGE_SOURCE_AUTO_BRIGHTNESS, n.seen.source);

    now.xy = (xy16_t){ 45170, 20347 }; /* the color shown, redefined */
    observe(CHANGE_SOURCE_BOOT);
    TEST_ASSERT_EQUAL(CHANGE_SOURCE_HOST, n.seen.source);

    /* A change of the lamp state takes its own cause, whatever else changed. */
    now.link = USB_LINK_CONFIGURED;
    now.touch_mode = TOUCH_MODE_POWER_ONLY;
    observe(CHANGE_SOURCE_HOST_SILENCE);
    TEST_ASSERT_EQUAL(CHANGE_SOURCE_HOST_SILENCE, n.seen.source);
}

static void test_the_telemetry_follows_its_period_until_the_host_leaves(void)
{
    TEST_ASSERT_FALSE(host_notify_take_telemetry(&n, 0));
    host_notify_set_telemetry(&n, 100, 1000);
    TEST_ASSERT_TRUE(host_notify_take_telemetry(&n, 1000));
    TEST_ASSERT_FALSE(host_notify_take_telemetry(&n, 1099));

    /* A late pass takes one sample, and the period counts from it. */
    TEST_ASSERT_TRUE(host_notify_take_telemetry(&n, 1350));
    TEST_ASSERT_FALSE(host_notify_take_telemetry(&n, 1449));
    TEST_ASSERT_TRUE(host_notify_take_telemetry(&n, 1450));

    host_notify_set_telemetry(&n, 0, 1500);
    TEST_ASSERT_FALSE(host_notify_take_telemetry(&n, 5000));

    const usb_link_t away[] = { USB_LINK_SUSPENDED, USB_LINK_UNCONFIGURED };
    for (size_t i = 0; i < sizeof away / sizeof away[0]; i++) {
        host_notify_set_telemetry(&n, 100, 0);
        /* The lamp changes at the same pass, as with a long press. */
        now.link = away[i];
        now.on = !now.on;
        observe(CHANGE_SOURCE_TOUCH);
        TEST_ASSERT_FALSE(host_notify_take_telemetry(&n, 1000));

        /* Back on a configured link, the host asks again. */
        now.link = USB_LINK_CONFIGURED;
        observe(CHANGE_SOURCE_USB);
        TEST_ASSERT_FALSE(host_notify_take_telemetry(&n, 2000));
    }
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_one_state_seq_step_per_state_with_new_content);
    RUN_TEST(test_changes_merge_while_the_way_is_blocked);
    RUN_TEST(test_a_level_change_alone_waits_its_period);
    RUN_TEST(test_the_cause_of_a_change);
    RUN_TEST(test_the_telemetry_follows_its_period_until_the_host_leaves);
    return UNITY_END();
}
