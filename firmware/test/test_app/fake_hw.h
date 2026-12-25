/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * The drivers, the board support and USB, faked at link time.
 */
#ifndef DISLED_FAKE_HW_H
#define DISLED_FAKE_HW_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "disled_types.h"
#include "protocol.h"

#define FAKE_SENT_MAX 64u

typedef struct {
    uint32_t now_ms;
    usb_link_t link;
    uint16_t touch_raw; /* one sample a millisecond */
    bool light_sensor_fails;
    uint8_t command[PROTO_REPORT_SIZE];
    bool command_waits;

    uint16_t duty[LED_CHANNEL_COUNT];
    bool led_running;
    bool touch_running;
    uint32_t touch_sampled_ms;
    bool light_sensor_on;
    bool slow_clock;
    bool wakes_on_usb;
    size_t sent_count;
    uint8_t sent[FAKE_SENT_MAX][PROTO_REPORT_SIZE];
} fake_hw_t;

extern fake_hw_t hw;

#endif /* DISLED_FAKE_HW_H */
