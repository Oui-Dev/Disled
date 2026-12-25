/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * LED current budget: the cap in force, which the random test of led_output
 * (test_led_output) takes as its oracle.
 */
#include <unity.h>

#include "power_limiter.h"

/* Worst-case full-scale currents (constraint N2 in hardware/README.md). */
static const power_config_t config = {
    .full_scale_ma = { 86, 63, 125 },
    .unconfigured_cap_ma = 70,
    .configured_cap_ma = 125,
};

static void test_cap_depends_on_the_usb_state_then_on_the_override(void)
{
    const struct {
        usb_link_t link;
        uint16_t override_ma;
        uint16_t cap_ma;
    } cases[] = {
        { USB_LINK_UNCONFIGURED, 0, 70 }, { USB_LINK_UNCONFIGURED, 40, 40 },
        { USB_LINK_CONFIGURED, 0, 125 },  { USB_LINK_CONFIGURED, 300, 300 },
        { USB_LINK_SUSPENDED, 0, 0 },     { USB_LINK_SUSPENDED, 300, 0 },
        { (usb_link_t)3, 0, 0 }, /* an unknown state allows nothing */
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        TEST_ASSERT_EQUAL_UINT16(cases[i].cap_ma,
                                 power_cap_ma(&config, cases[i].link, cases[i].override_ma));
    }
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_cap_depends_on_the_usb_state_then_on_the_override);
    return UNITY_END();
}
