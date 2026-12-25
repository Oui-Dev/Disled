/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * What the lamp sends the host on its own, without I/O: a STATE message when
 * what it shows changes, and the TELEMETRY stream at the period the host set.
 * The application observes the lamp at every pass, sends what is due once
 * the way is clear, and says when a STATE left. Changes made meanwhile merge
 * into the next STATE, whose state_seq grows by one: a gap tells the host
 * that it lost a message.
 */
#ifndef DISLED_HOST_NOTIFY_H
#define DISLED_HOST_NOTIFY_H

#include <stdbool.h>
#include <stdint.h>

#include "protocol.h"

typedef struct {
    proto_state_t seen; /* at the last observation: the STATE to send next */
    proto_state_t sent; /* the last STATE message */
    /* A change of the applied level alone leaves at most this often. */
    uint16_t level_period_ms;
    uint32_t level_sent_ms;
    uint16_t telemetry_period_ms; /* 0: no stream */
    uint32_t telemetry_next_ms;
} host_notify_t;

/* `now`: what the lamp shows at boot, which needs no message. */
void host_notify_init(host_notify_t *n, const proto_state_t *now, uint16_t level_period_ms);

/* Records what the lamp shows now, its `source` being the cause of the
 * latest change of the lamp state. Away from a configured link the stream
 * stops, whatever else changed: no host reads it. */
void host_notify_observe(host_notify_t *n, const proto_state_t *now);

/* New content waits since the last STATE, and a change of the level alone
 * has waited its period. */
bool host_notify_state_due(const host_notify_t *n, uint32_t now_ms);

/* `seen` left at `now_ms`. A send that failed takes no number. */
void host_notify_state_sent(host_notify_t *n, uint32_t now_ms);

/* A period of 0 stops the stream; the first sample is due at once. */
void host_notify_set_telemetry(host_notify_t *n, uint16_t period_ms, uint32_t now_ms);

/* True when a TELEMETRY sample is due at `now_ms`; the next one is then due a
 * period later. */
bool host_notify_take_telemetry(host_notify_t *n, uint32_t now_ms);

#endif /* DISLED_HOST_NOTIFY_H */
