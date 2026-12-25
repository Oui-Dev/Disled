/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "app_host.h"

#include <stdbool.h>
#include <string.h>

#include "app_config.h"
#include "app_context.h"
#include "bsp/bsp.h"
#include "bsp/bsp_uid.h"
#include "host_notify.h"
#include "protocol.h"
#include "time_utils.h"
#include "usb/usb_device.h"

static host_notify_t s_notify; /* STATE notifications and the telemetry */

static bool s_reset_pending;
static uint32_t s_reset_at_ms;

static uint32_t s_host_seen_ms; /* last command, for the touch mode fallback */

static uint16_t subticks_to_ticks(uint16_t subticks)
{
    return (uint16_t)((subticks + PWM_DITHER_SUBTICKS / 2u) / PWM_DITHER_SUBTICKS);
}

static proto_state_t observe(void)
{
    const proto_state_t state = {
        .on = app.lamp.on,
        .color = app.lamp.color,
        .brightness_mode = (uint8_t)app.lamp.brightness_mode,
        .manual_level = app.lamp.manual_level,
        .applied_level = brightness_level_percent(&app.brightness, app.lamp.brightness_mode,
                                                  app.lamp.manual_level),
        .link = (uint8_t)app.link,
        .source = (uint8_t)app.source,
        .touch_mode = (uint8_t)app.lamp.touch_mode,
        .xy = app_lamp_xy(),
    };
    return state;
}

/* Power-only touch needs a host that drives the lamp (APP_HOST_SILENCE_MS). */
static void check_touch_mode(uint32_t now_ms)
{
    change_source_t cause;
    if (lamp_fsm_touch_fallback(&app.lamp, app.link, time_elapsed_ms(now_ms, s_host_seen_ms),
                                APP_HOST_SILENCE_MS, &cause)) {
        app.source = cause;
    }
}

static void observe_changes(void)
{
    if (app.link == USB_LINK_UNCONFIGURED) {
        /* A suspended host still waits for the result; the next one never asked. */
        app.self_test_report = false;
        app.alert_report = false;
    }
    const proto_state_t now = observe();
    host_notify_observe(&s_notify, &now);
}

static void begin(proto_report_t *message, uint8_t type, uint8_t seq, size_t length)
{
    /* An initializer would clear only the member of the union that it names. */
    memset(message, 0, sizeof *message);
    message->type = type;
    message->seq = seq;
    message->length = (uint8_t)length;
}

static bool send(const proto_report_t *message, uint32_t now_ms)
{
    if (!usb_hid_send(message)) {
        return false;
    }
    if (message->type == PROTO_MSG_STATE) {
        host_notify_state_sent(&s_notify, now_ms);
    }
    return true;
}

/* `seq` is the command it answers (0: none). */
static void write_state(proto_report_t *message, uint8_t seq)
{
    begin(message, PROTO_MSG_STATE, seq, sizeof message->body.state);
    message->body.state = s_notify.seen;
}

static uint32_t capabilities(void)
{
    uint32_t caps = PROTO_CAP_TELEMETRY | PROTO_CAP_AUTO_BIAS | PROTO_CAP_DIAGNOSTICS |
                    PROTO_CAP_SELF_TEST | PROTO_CAP_CUSTOM_COLORS | PROTO_CAP_TOUCH_CYCLE |
                    PROTO_CAP_TOUCH_MODE | PROTO_CAP_ALERT | PROTO_CAP_TOUCH_SENSITIVITY |
                    PROTO_CAP_PRESSES;
#if DISLED_DEBUG
    caps |= PROTO_CAP_DEBUG_CONSOLE;
#endif
    return caps;
}

static void write_info(proto_report_t *message, uint8_t seq)
{
    proto_info_t *info = &message->body.info;
    begin(message, PROTO_MSG_INFO, seq, sizeof *info);
    *info = (proto_info_t){
        .protocol = { PROTO_VERSION_MAJOR, PROTO_VERSION_MINOR },
        .firmware = { DISLED_FW_VERSION_MAJOR, DISLED_FW_VERSION_MINOR, DISLED_FW_VERSION_PATCH },
        .board_revision = BOARD_REVISION,
        .capabilities = capabilities(),
        .reset_cause = (uint8_t)bsp_reset_cause(),
        .flags = (uint8_t)(app.fault.valid ? PROTO_INFO_FLAG_FAULT : 0u),
        .fault = { app.fault.mcause, app.fault.mepc },
    };
#if DISLED_DEBUG
    info->flags |= PROTO_INFO_FLAG_DEBUG_BUILD;
#endif
    bsp_uid_read(info->uid);
    strncpy(info->firmware_version, DISLED_FW_VERSION_STRING, sizeof info->firmware_version);
}

static void send_self_test_result(uint32_t now_ms)
{
    const self_test_t *test = &app.self_test;
    proto_report_t message;
    begin(&message, PROTO_MSG_SELF_TEST_RESULT, app.self_test_seq,
          sizeof message.body.self_test_result);
    message.body.self_test_result = (proto_self_test_result_t){
        .results = test->results,
        .lux_centi = test->lux_centi,
        .touch_baseline = test->touch_baseline,
        .touch_peak_permille = test->touch_peak_permille,
    };
    app.self_test_report = !send(&message, now_ms);
}

static void send_alert_done(uint32_t now_ms)
{
    proto_report_t message;
    begin(&message, PROTO_MSG_ALERT_DONE, app.alert_done_seq, sizeof message.body.alert_done);
    message.body.alert_done.reason = app.alert_done_reason;
    app.alert_report = !send(&message, now_ms);
}

static void send_touch(uint32_t now_ms)
{
    proto_report_t message;
    begin(&message, PROTO_MSG_TOUCH, 0, sizeof message.body.touch);
    message.body.touch.press = PROTO_PRESS_SHORT;
    app.touch_report = !send(&message, now_ms);
}

/* A short press goes out before the STATE of the color it changed. It waits
 * for the way to be clear, as STATE does, but only while it is fresh. */
static void report_touch(uint32_t now_ms)
{
    if (!app.touch_report) {
        return;
    }
    if (app.link != USB_LINK_CONFIGURED ||
        time_elapsed_ms(now_ms, app.touch_report_ms) >= APP_TOUCH_FRESH_MS) {
        app.touch_report = false;
    } else if (usb_hid_idle()) {
        send_touch(now_ms);
    }
}

/* Commands that change what the lamp shows wait for the self-test: SET_COLOR
 * may redefine the color shown. */
static bool busy_with_self_test(uint8_t type)
{
    if (!self_test_running(&app.self_test)) {
        return false;
    }
    switch (type) {
        case PROTO_CMD_SET_STATE:
        case PROTO_CMD_SET_AUTO_BIAS:
        case PROTO_CMD_SELF_TEST:
        case PROTO_CMD_SET_COLOR:
        case PROTO_CMD_ALERT:
            return true;
        default:
            return false;
    }
}

/* `reply` holds the ACK, which a command with another answer replaces. */
static proto_status_t execute(const proto_report_t *command, proto_report_t *reply, uint32_t now_ms)
{
    const proto_body_t *body = &command->body;
    const uint8_t seq = command->seq;

    switch (command->type) {
        case PROTO_CMD_GET_INFO:
            write_info(reply, seq);
            break;
        case PROTO_CMD_GET_STATE:
            observe_changes();
            write_state(reply, seq);
            break;
        case PROTO_CMD_SET_STATE:
            if (!app_request_allowed(&body->set_state)) {
                return PROTO_ERR_BAD_VALUE;
            }
            app_apply_request(&body->set_state);
            /* The answer is the new state; it also serves as the
             * notification of the change. */
            observe_changes();
            write_state(reply, seq);
            break;
        case PROTO_CMD_SET_COLOR:
            if (!app_set_color(body->set_color.slot, body->set_color.xy)) {
                return PROTO_ERR_BAD_VALUE;
            }
            break;
        case PROTO_CMD_GET_COLOR:
            begin(reply, PROTO_MSG_COLOR, seq, sizeof reply->body.color);
            reply->body.color.slot = body->get_color.slot;
            reply->body.color.xy = palette_color(&app.palette, body->get_color.slot);
            break;
        case PROTO_CMD_SET_TOUCH_CYCLE:
            if (!app_set_touch_cycle(&body->set_touch_cycle)) {
                return PROTO_ERR_BAD_VALUE;
            }
            break;
        case PROTO_CMD_GET_TOUCH_CYCLE:
            begin(reply, PROTO_MSG_TOUCH_CYCLE, seq, sizeof reply->body.touch_cycle);
            reply->body.touch_cycle = app.cycle;
            break;
        case PROTO_CMD_GET_GAMUT:
            begin(reply, PROTO_MSG_GAMUT, seq, sizeof reply->body.gamut);
            reply->body.gamut = (proto_gamut_t){
                .red = app_led_gamut[LED_CHANNEL_RED],
                .green = app_led_gamut[LED_CHANNEL_GREEN],
                .blue = app_led_gamut[LED_CHANNEL_BLUE],
            };
            break;
        case PROTO_CMD_ALERT:
            return app_alert(seq, body->alert.count, body->alert.period_ms);
        case PROTO_CMD_SET_TELEMETRY:
            host_notify_set_telemetry(&s_notify, body->set_telemetry.period_ms, now_ms);
            break;
        case PROTO_CMD_RESET:
            s_reset_pending = true;
            s_reset_at_ms = now_ms + APP_RESET_DELAY_MS;
            break;
        case PROTO_CMD_SET_AUTO_BIAS:
            brightness_set_auto_bias(&app.brightness, body->set_auto_bias.bias);
            break;
        case PROTO_CMD_SET_TOUCH_SENSITIVITY:
            /* Never busy: it changes nothing the lamp shows, and the
             * self-test then judges the touch as the user set it. */
            touch_detector_set_sensitivity(&app.touch, body->set_touch_sensitivity.percent);
            break;
        case PROTO_CMD_GET_DIAGNOSTICS:
            begin(reply, PROTO_MSG_DIAGNOSTICS, seq, sizeof reply->body.diagnostics);
            app_diagnostics(&reply->body.diagnostics);
            break;
        case PROTO_CMD_SELF_TEST:
            app_start_self_test(seq);
            break;
        default:
            /* Unreachable: proto_check_command() refuses any other command. */
            return PROTO_ERR_UNKNOWN_COMMAND;
    }
    return PROTO_OK;
}

static void handle_command(const proto_report_t *command, uint32_t now_ms)
{
    s_host_seen_ms = now_ms; /* any command is a heartbeat */
    proto_report_t reply;
    begin(&reply, PROTO_MSG_ACK, command->seq, sizeof reply.body.ack);
    reply.body.ack.command = command->type;

    proto_status_t status = proto_check_command(command);
    if (status == PROTO_OK) {
        status =
            busy_with_self_test(command->type) ? PROTO_ERR_BUSY : execute(command, &reply, now_ms);
    }
    if (status != PROTO_OK) {
        begin(&reply, PROTO_MSG_ERROR, command->seq, sizeof reply.body.error);
        reply.body.error.command = command->type;
        reply.body.error.error = (uint8_t)status;
    }
    (void)send(&reply, now_ms);
}

static void send_telemetry(uint32_t now_ms)
{
    /* A sample due waits for the previous messages to leave. */
    if (!usb_hid_idle() || !host_notify_take_telemetry(&s_notify, now_ms)) {
        return;
    }
    proto_report_t message;
    begin(&message, PROTO_MSG_TELEMETRY, 0, sizeof message.body.telemetry);
    message.body.telemetry = (proto_telemetry_t){
        .uptime_ms = now_ms,
        .touch_raw = touch_detector_raw(&app.touch),
        .touch_value = touch_detector_value(&app.touch),
        .touch_baseline = touch_detector_baseline(&app.touch),
        .touch_delta_permille = touch_detector_delta_permille(&app.touch),
        .touch_state = (uint8_t)touch_detector_state(&app.touch),
        .lux_centi = (app.als.lux_milli + 5u) / 10u,
        .als_raw = app.als.count,
        /* The protocol reports whole ticks. */
        .duty = { subticks_to_ticks(app.duty[LED_CHANNEL_RED]),
                  subticks_to_ticks(app.duty[LED_CHANNEL_GREEN]),
                  subticks_to_ticks(app.duty[LED_CHANNEL_BLUE]) },
        .led_current_ma_x10 = (uint16_t)led_output_estimate_ma_x10(&app.output),
        .cap_ma = led_output_cap_ma(&app.output),
        .link = (uint8_t)app.link,
        .level_permille = app_level_permille(),
    };
    (void)send(&message, now_ms);
}

void app_host_init(void)
{
    const proto_state_t now = observe();
    host_notify_init(&s_notify, &now, APP_AUTO_LEVEL_NOTIFY_MS);
    s_reset_pending = false;
}

void app_host_task(uint32_t now_ms)
{
    proto_report_t message;
    while (usb_hid_receive(&message)) {
        handle_command(&message, now_ms);
    }

    check_touch_mode(now_ms);
    observe_changes();
    report_touch(now_ms);
    /* Until the way is clear, the changes merge and go out as one STATE. */
    if (usb_hid_idle() && host_notify_state_due(&s_notify, now_ms)) {
        write_state(&message, 0);
        (void)send(&message, now_ms);
    }

    send_telemetry(now_ms);

    if (app.self_test_report && app.link == USB_LINK_CONFIGURED) {
        send_self_test_result(now_ms);
    }
    if (app.alert_report && app.link == USB_LINK_CONFIGURED) {
        send_alert_done(now_ms);
    }

    if (s_reset_pending && time_reached(now_ms, s_reset_at_ms)) {
        bsp_system_reset();
    }
}
