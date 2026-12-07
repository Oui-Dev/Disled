/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "auto_off.h"

#include "alert.h"
#include "disled_assert.h"
#include "time_utils.h"

void auto_off_init(auto_off_t *a, const auto_off_config_t *config, uint32_t now_ms)
{
    DISLED_ASSERT(config->warning_breaths > 0u && config->warning_period_ms > 0u);
    *a = (auto_off_t){
        .config = config,
        .since_ms = now_ms,
    };
}

void auto_off_touch(auto_off_t *a)
{
    a->touched = true;
}

bool auto_off_warning(const auto_off_t *a)
{
    return a->warning;
}

static auto_off_action_t update_warning(auto_off_t *a, uint32_t now_ms, bool cut, uint16_t *breath)
{
    const auto_off_config_t *config = a->config;
    if (cut) {
        a->warning = false;
        a->since_ms = now_ms;
        return AUTO_OFF_CUT;
    }
    const uint32_t elapsed = time_elapsed_ms(now_ms, a->since_ms);
    if (elapsed >= (uint32_t)config->warning_breaths * config->warning_period_ms) {
        a->warning = false;
        a->turned_off = true;
        return AUTO_OFF_TURN_OFF;
    }
    *breath = alert_breath(elapsed, config->warning_period_ms);
    return AUTO_OFF_NONE;
}

auto_off_action_t auto_off_update(auto_off_t *a, uint32_t now_ms, usb_link_t link, bool on,
                                  uint16_t *breath)
{
    /* Only a lamp that no host drives turns itself off: with a host, its
     * sleep turns the lamp off. */
    const bool alone = link == USB_LINK_UNCONFIGURED;
    const bool touched = a->touched;
    a->touched = false;
    *breath = 0;

    if (a->warning) {
        return update_warning(a, now_ms, touched || !alone || !on, breath);
    }
    if (on) {
        a->turned_off = false;
    } else if (a->turned_off && link == USB_LINK_CONFIGURED) {
        a->turned_off = false;
        return AUTO_OFF_TURN_ON;
    }
    if (touched || !alone) {
        a->since_ms = now_ms; /* someone is there: the wait starts over */
    } else if (on && time_elapsed_ms(now_ms, a->since_ms) >= a->config->idle_ms) {
        a->warning = true;
        a->since_ms = now_ms;
    }
    return AUTO_OFF_NONE;
}
