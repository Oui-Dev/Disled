/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include <unity.h>

#include "touch_cycle.h"

static touch_cycle_t cycle;

void setUp(void)
{
    touch_cycle_init(&cycle);
}

static void assert_cycle(const uint8_t *expected, uint32_t count)
{
    TEST_ASSERT_EQUAL_UINT8(count, cycle.count);
    TEST_ASSERT_EQUAL_UINT8_ARRAY(expected, cycle.slots, count);
    for (uint32_t i = count; i < TOUCH_CYCLE_MAX; i++) {
        TEST_ASSERT_EQUAL_UINT8(0, cycle.slots[i]);
    }
}

static void test_custom_cycle_in_its_order(void)
{
    cycle = (touch_cycle_t){ 4, { 12, LAMP_COLOR_RED, 4, LAMP_COLOR_GREEN } };
    TEST_ASSERT_EQUAL(LAMP_COLOR_RED, touch_cycle_next(&cycle, 12));
    TEST_ASSERT_EQUAL(4, touch_cycle_next(&cycle, LAMP_COLOR_RED));
    TEST_ASSERT_EQUAL(LAMP_COLOR_GREEN, touch_cycle_next(&cycle, 4));
    TEST_ASSERT_EQUAL(12, touch_cycle_next(&cycle, LAMP_COLOR_GREEN));
    TEST_ASSERT_EQUAL(12, touch_cycle_next(&cycle, LAMP_COLOR_ORANGE)); /* outside */
}

static void test_a_deleted_color_leaves_the_cycle(void)
{
    cycle = (touch_cycle_t){ 4, { LAMP_COLOR_GREEN, 9, LAMP_COLOR_RED, 12 } };
    touch_cycle_remove(&cycle, 9);
    const uint8_t expected[] = { LAMP_COLOR_GREEN, LAMP_COLOR_RED, 12 };
    assert_cycle(expected, 3);
    touch_cycle_remove(&cycle, 4); /* not in the cycle */
    assert_cycle(expected, 3);
}

static void test_an_emptied_cycle_is_the_default_again(void)
{
    cycle = (touch_cycle_t){ 1, { 9 } };
    touch_cycle_remove(&cycle, 9);
    const uint8_t expected[] = { LAMP_COLOR_GREEN, LAMP_COLOR_ORANGE, LAMP_COLOR_RED };
    assert_cycle(expected, 3);
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_custom_cycle_in_its_order);
    RUN_TEST(test_a_deleted_color_leaves_the_cycle);
    RUN_TEST(test_an_emptied_cycle_is_the_default_again);
    return UNITY_END();
}
