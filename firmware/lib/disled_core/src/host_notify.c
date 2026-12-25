/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "host_notify.h"

#include <string.h>

#include "time_utils.h"

/* The number and the cause aside. A packed struct has no padding to compare. */
static bool same_content(proto_state_t a, const proto_state_t *b)
{
    a.state_seq = b->state_seq;
    a.source = b->source;
    return memcmp(&a, b, sizeof a) == 0;
}

static bool same_but_level(proto_state_t a, const proto_state_t *b)
{
    a.applied_level = b->applied_level;
    return same_content(a, b);
}

static bool same_lamp(proto_state_t a, const proto_state_t *b)
{
    a.link = b->link;
    a.xy = b->xy;
    return same_but_level(a, b);
}

void host_notify_init(host_notify_t *n, const proto_state_t *now, uint16_t level_period_ms)
{
    *n = (host_notify_t){
        .seen = *now,
        .sent = *now,
        .level_period_ms = level_period_ms,
    };
}

void host_notify_observe(host_notify_t *n, const proto_state_t *now)
{
    if (now->link != USB_LINK_CONFIGURED) {
        n->telemetry_period_ms = 0;
    }
    uint8_t source = n->seen.source;
    if (!same_lamp(*now, &n->seen)) {
        source = now->source;
    } else if (now->link != n->seen.link) {
        source = CHANGE_SOURCE_USB;
    } else if (now->applied_level != n->seen.applied_level) {
        source = CHANGE_SOURCE_AUTO_BRIGHTNESS;
    } else if (!same_content(*now, &n->seen)) {
        source = CHANGE_SOURCE_HOST; /* only the host redefines a color */
    }
    n->seen = *now;
    n->seen.source = source;
    n->seen.state_seq = n->sent.state_seq;
    if (!same_content(n->seen, &n->sent)) {
        n->seen.state_seq++;
    }
}

bool host_notify_state_due(const host_notify_t *n, uint32_t now_ms)
{
    if (same_content(n->seen, &n->sent)) {
        return false;
    }
    return !same_but_level(n->seen, &n->sent) ||
           time_elapsed_ms(now_ms, n->level_sent_ms) >= n->level_period_ms;
}

void host_notify_state_sent(host_notify_t *n, uint32_t now_ms)
{
    if (!same_content(n->seen, &n->sent) && same_but_level(n->seen, &n->sent)) {
        n->level_sent_ms = now_ms;
    }
    n->sent = n->seen;
}

void host_notify_set_telemetry(host_notify_t *n, uint16_t period_ms, uint32_t now_ms)
{
    n->telemetry_period_ms = period_ms;
    n->telemetry_next_ms = now_ms;
}

bool host_notify_take_telemetry(host_notify_t *n, uint32_t now_ms)
{
    if (n->telemetry_period_ms == 0u || !time_reached(now_ms, n->telemetry_next_ms)) {
        return false;
    }
    n->telemetry_next_ms = now_ms + n->telemetry_period_ms;
    return true;
}
