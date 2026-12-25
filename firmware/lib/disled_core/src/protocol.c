/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "protocol.h"

#include "alert.h"
#include "brightness.h"
#include "palette.h"
#include "touch_detector.h"

static bool alert_is_valid(proto_alert_t alert)
{
    /* A count of 0 stops the alert, whatever the period. */
    return alert.count == 0u ||
           (alert.count <= ALERT_COUNT_MAX && alert.period_ms >= ALERT_PERIOD_MIN_MS &&
            alert.period_ms <= ALERT_PERIOD_MAX_MS);
}

/* The built-in colors never change. */
static bool new_color_is_valid(proto_color_t color)
{
    return color.slot >= LAMP_COLOR_COUNT && color.slot < LAMP_SLOT_COUNT &&
           palette_color_is_valid(color.xy);
}

proto_status_t proto_check_command(const proto_report_t *command)
{
    const proto_body_t *body = &command->body;
    size_t needed = 0; /* bytes of body */
    bool valid = true;

    if (command->length > PROTO_MAX_BODY_SIZE) {
        return PROTO_ERR_BAD_LENGTH;
    }
    switch (command->type) {
        case PROTO_CMD_GET_INFO:
        case PROTO_CMD_GET_STATE:
        case PROTO_CMD_RESET:
        case PROTO_CMD_GET_DIAGNOSTICS:
        case PROTO_CMD_SELF_TEST:
        case PROTO_CMD_GET_TOUCH_CYCLE:
        case PROTO_CMD_GET_GAMUT:
            break;
        case PROTO_CMD_SET_STATE:
            needed = sizeof body->set_state;
            valid = lamp_request_is_valid(&body->set_state);
            break;
        case PROTO_CMD_SET_TELEMETRY:
            needed = sizeof body->set_telemetry;
            valid = body->set_telemetry.period_ms == 0u ||
                    body->set_telemetry.period_ms >= PROTO_TELEMETRY_MIN_MS;
            break;
        case PROTO_CMD_SET_AUTO_BIAS:
            needed = sizeof body->set_auto_bias;
            valid = body->set_auto_bias.bias >= BRIGHTNESS_BIAS_MIN &&
                    body->set_auto_bias.bias <= BRIGHTNESS_BIAS_MAX;
            break;
        case PROTO_CMD_SET_COLOR:
            needed = sizeof body->set_color;
            valid = new_color_is_valid(body->set_color);
            break;
        case PROTO_CMD_GET_COLOR:
            needed = sizeof body->get_color;
            valid = body->get_color.slot < LAMP_SLOT_COUNT;
            break;
        case PROTO_CMD_SET_TOUCH_CYCLE: {
            const uint8_t count = body->set_touch_cycle.count;
            needed = 1u + ((count <= TOUCH_CYCLE_MAX) ? count : 0u);
            valid = touch_cycle_is_valid(&body->set_touch_cycle);
            break;
        }
        case PROTO_CMD_ALERT:
            needed = sizeof body->alert;
            valid = alert_is_valid(body->alert);
            break;
        case PROTO_CMD_SET_TOUCH_SENSITIVITY:
            needed = sizeof body->set_touch_sensitivity;
            valid = body->set_touch_sensitivity.percent >= TOUCH_SENSITIVITY_MIN &&
                    body->set_touch_sensitivity.percent <= TOUCH_SENSITIVITY_MAX;
            break;
        default:
            return PROTO_ERR_UNKNOWN_COMMAND;
    }
    if (command->length < needed) {
        return PROTO_ERR_BAD_LENGTH;
    }
    return valid ? PROTO_OK : PROTO_ERR_BAD_VALUE;
}
