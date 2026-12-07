/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Auto-off: a lamp that no host drives, as on a charger or on the hub of a
 * monitor whose computer left, turns itself off after a long while without a
 * touch. Breaths warn of it first, and a touch during them keeps the lamp on.
 * A host that comes back turns the lamp on again (docs/behavior.md).
 */
#ifndef DISLED_AUTO_OFF_H
#define DISLED_AUTO_OFF_H

#include <stdbool.h>
#include <stdint.h>

#include "disled_types.h"

typedef struct {
    uint32_t idle_ms;           /* without a host or a touch, before the warning */
    uint16_t warning_period_ms; /* one breath of the warning (alert.h) */
    uint8_t warning_breaths;    /* then the lamp turns off */
} auto_off_config_t;

typedef enum {
    AUTO_OFF_NONE = 0,
    AUTO_OFF_CUT,      /* the warning stopped mid-breath: the lamp stays on */
    AUTO_OFF_TURN_OFF, /* the warning ran to its end */
    AUTO_OFF_TURN_ON,  /* a host configured the lamp that turned itself off */
} auto_off_action_t;

typedef struct {
    const auto_off_config_t *config;
    uint32_t since_ms; /* the latest touch or host, or the start of the warning */
    bool touched;      /* since the latest update */
    bool warning;
    bool turned_off; /* by itself, and off ever since */
} auto_off_t;

void auto_off_init(auto_off_t *a, const auto_off_config_t *config, uint32_t now_ms);

/* A finger on the lid, at any sample of a press, whatever the lamp does
 * with it. */
void auto_off_touch(auto_off_t *a);

/* The warning breathes. The touch then acts on the auto-off alone. */
bool auto_off_warning(const auto_off_t *a);

/* Follows the USB link and the power of the lamp at `now_ms`. Returns what
 * the lamp must do, and in `*breath` the amplitude of the warning (alert.h),
 * 0 without one. */
auto_off_action_t auto_off_update(auto_off_t *a, uint32_t now_ms, usb_link_t link, bool on,
                                  uint16_t *breath);

#endif /* DISLED_AUTO_OFF_H */
