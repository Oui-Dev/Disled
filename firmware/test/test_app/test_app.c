/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * The application on faked hardware: scenarios of docs/behavior.md.
 */
#include <string.h>
#include <unity.h>

#include "app/app.h"
#include "app/app_config.h"
#include "app/app_context.h"
#include "fake_hw.h"

#define LID_FREE    2100u
#define LID_TOUCHED 1800u

#define SLOT    5
#define BLUE_XY 0x33, 0x27, 0xC3, 0x0F /* x and y, 16 bits each, little-endian */

static uint8_t s_seq; /* of the last command */

static void run(uint32_t duration_ms)
{
    for (uint32_t i = 0; i < duration_ms; i++) {
        hw.now_ms++;
        app_poll(hw.now_ms);
    }
}

static void press(uint32_t duration_ms)
{
    hw.touch_raw = LID_TOUCHED;
    run(duration_ms);
    hw.touch_raw = LID_FREE;
    run(300);
}

static void change_link(usb_link_t link)
{
    hw.link = link;
    run(1);
}

/* Since the last command. */
static size_t count_of(uint8_t type)
{
    size_t count = 0;
    for (size_t i = 0; i < hw.sent_count; i++) {
        count += (hw.sent[i].type == type) ? 1u : 0u;
    }
    return count;
}

static const proto_report_t *the_only(uint8_t type)
{
    TEST_ASSERT_EQUAL_UINT(1, count_of(type));
    size_t i = 0;
    while (hw.sent[i].type != type) {
        i++;
    }
    return &hw.sent[i];
}

static const proto_report_t *send_command(uint8_t type, const uint8_t *body, size_t length)
{
    memset(&hw.command, 0, sizeof hw.command);
    hw.command.type = type;
    hw.command.seq = ++s_seq;
    hw.command.length = (uint8_t)length;
    memcpy(&hw.command.body, body, length);
    hw.command_waits = true;
    hw.sent_count = 0;
    app_poll(hw.now_ms);
    TEST_ASSERT_GREATER_THAN_UINT_MESSAGE(0, hw.sent_count, "no answer");
    TEST_ASSERT_EQUAL_UINT8_MESSAGE(s_seq, hw.sent[0].seq, "the seq of the command");
    return &hw.sent[0];
}

/* The bytes follow a first one that is not sent, for a body without any. */
#define COMMAND(type, ...)                                        \
    send_command(type, &((const uint8_t[]){ 0, __VA_ARGS__ })[1], \
                 sizeof((const uint8_t[]){ 0, __VA_ARGS__ }) - 1u)

#define SET_STATE(field, on, color, touch_mode) \
    COMMAND(PROTO_CMD_SET_STATE, field, on, color, 0, 0, touch_mode)

static void expect_ack(const proto_report_t *answer)
{
    TEST_ASSERT_EQUAL_HEX8(PROTO_MSG_ACK, answer->type);
    TEST_ASSERT_EQUAL_HEX8(hw.command.type, answer->body.ack.command);
}

static void expect_error(proto_status_t error, const proto_report_t *answer)
{
    TEST_ASSERT_EQUAL_HEX8(PROTO_MSG_ERROR, answer->type);
    TEST_ASSERT_EQUAL_HEX8(hw.command.type, answer->body.error.command);
    TEST_ASSERT_EQUAL_UINT8(error, answer->body.error.error);
}

static void expect_lamp(bool on, uint8_t color)
{
    const proto_report_t *answer = COMMAND(PROTO_CMD_GET_STATE);
    TEST_ASSERT_EQUAL_HEX8(PROTO_MSG_STATE, answer->type);
    TEST_ASSERT_EQUAL_UINT8(on, answer->body.state.on);
    TEST_ASSERT_EQUAL_UINT8(color, answer->body.state.color);
}

static void expect_dark(void)
{
    TEST_ASSERT_EACH_EQUAL_UINT16(0, hw.duty, LED_CHANNEL_COUNT);
}

static void power_up(void)
{
    const fault_record_t no_fault = { 0 };
    memset(&hw, 0, sizeof hw);
    memset(&app, 0, sizeof app);
    hw.now_ms = UINT32_MAX - 3000u; /* the clock wraps during the scenario */
    hw.touch_raw = LID_FREE;
    app_init(&no_fault);
}

void setUp(void)
{
    power_up();
    run(1000);
    change_link(USB_LINK_CONFIGURED);
    run(500);
    hw.sent_count = 0;
}

static void test_the_led_is_dark_at_power_up_then_fades_to_green(void)
{
    power_up();
    expect_dark();
    run(100);
    const uint16_t fading = hw.duty[LED_CHANNEL_GREEN];
    TEST_ASSERT_GREATER_THAN_UINT16(0, fading);
    run(300);
    TEST_ASSERT_GREATER_THAN_UINT16(fading, hw.duty[LED_CHANNEL_GREEN]);
    TEST_ASSERT_EQUAL_UINT16(0, hw.duty[LED_CHANNEL_RED]);
}

static void test_the_light_sensor_sets_the_level_and_is_found_again_once_lost(void)
{
    const uint16_t level = hw.duty[LED_CHANNEL_GREEN];
    hw.light_sensor_fails = true;
    run(2000);
    TEST_ASSERT_NOT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_GREEN]); /* the fallback */
    hw.light_sensor_fails = false;
    run(APP_ALS_RETRY_MS + 2000u);
    TEST_ASSERT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_GREEN]);
}

static void test_a_refused_command_changes_nothing(void)
{
    expect_error(PROTO_ERR_UNKNOWN_COMMAND, COMMAND(0x7F));
    expect_error(PROTO_ERR_BAD_LENGTH, COMMAND(PROTO_CMD_SET_STATE, LAMP_FIELD_POWER, 0));
    /* A slot without a color: not even the power changes. */
    expect_error(PROTO_ERR_BAD_VALUE, SET_STATE(LAMP_FIELD_POWER | LAMP_FIELD_COLOR, 0, SLOT, 0));
    expect_error(PROTO_ERR_BAD_VALUE, COMMAND(PROTO_CMD_SET_TOUCH_CYCLE, 2, LAMP_COLOR_RED, SLOT));
    expect_lamp(true, LAMP_COLOR_GREEN);
    press(200);
    expect_lamp(true, LAMP_COLOR_ORANGE); /* the cycle is still the default one */

    (void)SET_STATE(LAMP_FIELD_POWER, 0, 0, 0);
    expect_error(PROTO_ERR_LAMP_OFF, COMMAND(PROTO_CMD_ALERT, 3, 0xDC, 0x05));

    expect_ack(COMMAND(PROTO_CMD_SELF_TEST));
    expect_error(PROTO_ERR_BUSY, SET_STATE(LAMP_FIELD_POWER, 1, 0, 0));
    expect_error(PROTO_ERR_BUSY, COMMAND(PROTO_CMD_SET_AUTO_BIAS, 10));
    expect_error(PROTO_ERR_BUSY, COMMAND(PROTO_CMD_SET_COLOR, SLOT, BLUE_XY));
    expect_error(PROTO_ERR_BUSY, COMMAND(PROTO_CMD_ALERT, 3, 0xDC, 0x05));
    expect_error(PROTO_ERR_BUSY, COMMAND(PROTO_CMD_SELF_TEST));
    expect_lamp(false, LAMP_COLOR_ORANGE);
}

static const proto_body_t *answered(uint8_t type, size_t length, const proto_report_t *answer)
{
    TEST_ASSERT_EQUAL_HEX8(type, answer->type);
    TEST_ASSERT_EQUAL_UINT8(length, answer->length);
    return &answer->body;
}

static void test_the_host_reads_the_lamp_and_what_it_set(void)
{
    const proto_info_t info =
        answered(PROTO_MSG_INFO, sizeof info, COMMAND(PROTO_CMD_GET_INFO))->info;
    TEST_ASSERT_EQUAL_UINT8(PROTO_VERSION_MAJOR, info.protocol[0]);
    TEST_ASSERT_EACH_EQUAL_HEX8(FAKE_UID, info.uid, sizeof info.uid);

    const proto_gamut_t gamut =
        answered(PROTO_MSG_GAMUT, sizeof gamut, COMMAND(PROTO_CMD_GET_GAMUT))->gamut;
    TEST_ASSERT_EQUAL_MEMORY(&app_led_gamut[LED_CHANNEL_RED], &gamut.red, sizeof gamut.red);
    TEST_ASSERT_EQUAL_MEMORY(&app_led_gamut[LED_CHANNEL_GREEN], &gamut.green, sizeof gamut.green);
    TEST_ASSERT_EQUAL_MEMORY(&app_led_gamut[LED_CHANNEL_BLUE], &gamut.blue, sizeof gamut.blue);

    expect_ack(COMMAND(PROTO_CMD_SET_COLOR, SLOT, BLUE_XY));
    const uint8_t blue[] = { SLOT, BLUE_XY };
    TEST_ASSERT_EQUAL_MEMORY(
        blue, answered(PROTO_MSG_COLOR, sizeof blue, COMMAND(PROTO_CMD_GET_COLOR, SLOT)),
        sizeof blue);

    expect_ack(COMMAND(PROTO_CMD_SET_TOUCH_CYCLE, 2, LAMP_COLOR_RED, SLOT));
    const uint8_t cycle[sizeof(touch_cycle_t)] = { 2, LAMP_COLOR_RED, SLOT };
    TEST_ASSERT_EQUAL_MEMORY(
        cycle, answered(PROTO_MSG_TOUCH_CYCLE, sizeof cycle, COMMAND(PROTO_CMD_GET_TOUCH_CYCLE)),
        sizeof cycle);

    expect_ack(COMMAND(PROTO_CMD_SET_AUTO_BIAS, 10));
    expect_ack(COMMAND(PROTO_CMD_SET_TOUCH_SENSITIVITY, 20));
    const proto_diagnostics_t diagnostics =
        answered(PROTO_MSG_DIAGNOSTICS, sizeof diagnostics, COMMAND(PROTO_CMD_GET_DIAGNOSTICS))
            ->diagnostics;
    TEST_ASSERT_EQUAL_INT8(10, diagnostics.auto_bias);
    TEST_ASSERT_EQUAL_INT8(20, diagnostics.touch_sensitivity);

    expect_ack(COMMAND(PROTO_CMD_SET_TELEMETRY, 100, 0));
    hw.sent_count = 0;
    run(100);
    const proto_telemetry_t telemetry =
        answered(PROTO_MSG_TELEMETRY, sizeof telemetry, the_only(PROTO_MSG_TELEMETRY))->telemetry;
    TEST_ASSERT_EQUAL_UINT16(LID_FREE, telemetry.touch_raw);
    expect_ack(COMMAND(PROTO_CMD_SET_TELEMETRY, 0, 0));
    run(200);
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_TELEMETRY));
}

static void test_the_touch_acts_and_the_host_hears_of_it(void)
{
    press(200);
    TEST_ASSERT_EQUAL_UINT(2, hw.sent_count);
    TEST_ASSERT_EQUAL_HEX8(PROTO_MSG_TOUCH, hw.sent[0].type);
    TEST_ASSERT_EQUAL_HEX8(PROTO_MSG_STATE, hw.sent[1].type);
    TEST_ASSERT_EQUAL_UINT8(LAMP_COLOR_ORANGE, hw.sent[1].body.state.color);
    TEST_ASSERT_EQUAL_UINT8(CHANGE_SOURCE_TOUCH, hw.sent[1].body.state.source);

    hw.sent_count = 0;
    press(2500);
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_TOUCH)); /* its STATE tells of it */
    expect_lamp(false, LAMP_COLOR_ORANGE);
    expect_dark();

    press(200);
    TEST_ASSERT_EQUAL_UINT(1, count_of(PROTO_MSG_TOUCH));
    expect_lamp(false, LAMP_COLOR_ORANGE);
    press(2500);
    expect_lamp(true, LAMP_COLOR_ORANGE);

    /* A change of the host never passes for a touch: the app would take it for
     * the choice of the user. */
    const proto_state_t *state = &SET_STATE(LAMP_FIELD_COLOR, 0, LAMP_COLOR_RED, 0)->body.state;
    TEST_ASSERT_EQUAL_UINT8(LAMP_COLOR_RED, state->color);
    TEST_ASSERT_EQUAL_UINT8(CHANGE_SOURCE_HOST, state->source);
}

static void test_an_emptied_color_leaves_the_cycle_and_the_lamp(void)
{
    expect_ack(COMMAND(PROTO_CMD_SET_COLOR, SLOT, BLUE_XY));
    expect_ack(COMMAND(PROTO_CMD_SET_TOUCH_CYCLE, 2, SLOT, LAMP_COLOR_RED));
    expect_lamp(true, LAMP_COLOR_GREEN); /* the color shown stays */
    press(200);
    expect_lamp(true, SLOT);

    expect_ack(COMMAND(PROTO_CMD_SET_COLOR, SLOT, 0, 0, 0, 0));
    TEST_ASSERT_EQUAL_UINT8(CHANGE_SOURCE_HOST, the_only(PROTO_MSG_STATE)->body.state.source);
    expect_lamp(true, LAMP_COLOR_RED);
    press(200); /* alone in the cycle */
    expect_lamp(true, LAMP_COLOR_RED);
}

static void test_power_only_touch_lasts_while_the_host_talks(void)
{
    (void)SET_STATE(LAMP_FIELD_TOUCH_MODE, 0, 0, TOUCH_MODE_POWER_ONLY);
    press(200);
    TEST_ASSERT_EQUAL_UINT(1, count_of(PROTO_MSG_TOUCH));
    expect_lamp(true, LAMP_COLOR_GREEN);

    run(9000);
    expect_error(PROTO_ERR_UNKNOWN_COMMAND, COMMAND(0x7F)); /* even a refused command counts */
    run(9999);
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_STATE));
    run(1);
    const proto_state_t *state = &the_only(PROTO_MSG_STATE)->body.state;
    TEST_ASSERT_EQUAL_UINT8(TOUCH_MODE_NORMAL, state->touch_mode);
    TEST_ASSERT_EQUAL_UINT8(CHANGE_SOURCE_HOST_SILENCE, state->source);
}

/* Three breaths of 1.5 s. Returns the seq of the command. */
static uint8_t start_alert(void)
{
    expect_ack(COMMAND(PROTO_CMD_ALERT, 3, 0xDC, 0x05));
    return s_seq;
}

static void expect_alert_done(uint8_t seq, uint8_t reason)
{
    const proto_report_t *done = the_only(PROTO_MSG_ALERT_DONE);
    TEST_ASSERT_EQUAL_UINT8(seq, done->seq);
    TEST_ASSERT_EQUAL_UINT8(reason, done->body.alert_done.reason);
}

static void test_an_alert_breathes_then_ends_by_itself(void)
{
    const uint16_t level = hw.duty[LED_CHANNEL_GREEN];
    (void)start_alert();
    run(1000);
    const uint8_t seq = start_alert(); /* replaces the first, whose end nobody hears */
    run(750);                          /* the middle of a breath */
    TEST_ASSERT_NOT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_GREEN]);
    run(3740);
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_ALERT_DONE));
    run(20);
    expect_alert_done(seq, PROTO_ALERT_COMPLETED);
    TEST_ASSERT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_GREEN]);
}

static void test_what_cuts_an_alert_tells_why(void)
{
    uint8_t seq = start_alert();
    expect_ack(COMMAND(PROTO_CMD_ALERT, 0, 0, 0));
    run(10);
    expect_alert_done(seq, PROTO_ALERT_CANCELLED);

    seq = start_alert();
    (void)SET_STATE(LAMP_FIELD_POWER, 0, 0, 0);
    run(10);
    expect_alert_done(seq, PROTO_ALERT_LAMP_OFF);

    (void)SET_STATE(LAMP_FIELD_POWER, 1, 0, 0);
    seq = start_alert();
    expect_ack(COMMAND(PROTO_CMD_SELF_TEST));
    run(10);
    expect_alert_done(seq, PROTO_ALERT_SELF_TEST);
}

static void test_the_host_hears_at_the_resume_of_what_its_sleep_cut(void)
{
    uint8_t seq = start_alert();
    change_link(USB_LINK_SUSPENDED);
    run(20000);
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_ALERT_DONE));
    change_link(USB_LINK_CONFIGURED);
    expect_alert_done(seq, PROTO_ALERT_SUSPENDED);

    expect_ack(COMMAND(PROTO_CMD_SELF_TEST));
    seq = s_seq;
    change_link(USB_LINK_SUSPENDED);
    run(20000);
    change_link(USB_LINK_CONFIGURED);
    const proto_report_t *result = the_only(PROTO_MSG_SELF_TEST_RESULT);
    TEST_ASSERT_EQUAL_UINT8(seq, result->seq);
    TEST_ASSERT_EQUAL_HEX8(0, result->body.self_test_result.results & SELF_TEST_COMPLETED);
}

static void test_the_touch_does_nothing_during_an_alert(void)
{
    static const struct {
        int32_t down_ms; /* from the start of the alert, which lasts 4.5 s */
        int32_t up_ms;
        uint8_t touch_mode;
        uint8_t heard; /* short presses, by the host */
    } presses[] = {
        { 500, 700, TOUCH_MODE_NORMAL, 1 },
        { 500, 3000, TOUCH_MODE_POWER_ONLY, 0 },
        { -100, 100, TOUCH_MODE_NORMAL, 1 }, /* down before the alert */
        { -1000, 1500, TOUCH_MODE_POWER_ONLY, 0 },
        { 4000, 5000, TOUCH_MODE_NORMAL, 0 }, /* held past its end */
        { 4000, 6500, TOUCH_MODE_NORMAL, 0 },
    };
    for (size_t i = 0; i < sizeof presses / sizeof presses[0]; i++) {
        (void)SET_STATE(LAMP_FIELD_TOUCH_MODE, 0, 0, presses[i].touch_mode);
        for (int32_t ms = -1000; ms < 7000; ms++) {
            if (ms == 0) {
                (void)start_alert();
            }
            const bool down = ms >= presses[i].down_ms && ms < presses[i].up_ms;
            hw.touch_raw = down ? LID_TOUCHED : LID_FREE;
            run(1);
        }
        TEST_ASSERT_EQUAL_UINT(presses[i].heard, count_of(PROTO_MSG_TOUCH));
        expect_lamp(true, LAMP_COLOR_GREEN);
    }
    press(200); /* then the touch acts again */
    expect_lamp(true, LAMP_COLOR_ORANGE);
}

static void test_a_release_around_the_end_of_an_alert_does_nothing(void)
{
    /* The alert ends before, right on and after the sample that confirms the
     * release, whatever the phase of the readings to the output task. */
    for (uint32_t i = 0; i < 150u; i++) {
        hw.now_ms += (i % 15u == 0u) ? 2u : 0u; /* a millisecond without a sample */
        (void)start_alert();
        run(4200);
        hw.touch_raw = LID_TOUCHED;
        run(200u + 10u * (i % 15u));
        hw.touch_raw = LID_FREE;
        run(400);
        expect_lamp(true, LAMP_COLOR_GREEN);
    }
}

static void test_a_self_test_shows_on_a_lamp_turned_off_and_takes_the_touch(void)
{
    (void)SET_STATE(LAMP_FIELD_POWER, 0, 0, 0);
    expect_ack(COMMAND(PROTO_CMD_SELF_TEST));
    const uint8_t seq = s_seq;
    run(1000);
    TEST_ASSERT_GREATER_THAN_UINT16(0, hw.duty[LED_CHANNEL_RED]);
    TEST_ASSERT_EQUAL_UINT16(0, hw.duty[LED_CHANNEL_GREEN]);
    press(200); /* during the colors: nothing */
    run(6000);
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_SELF_TEST_RESULT));
    press(2500);

    const proto_report_t *result = the_only(PROTO_MSG_SELF_TEST_RESULT);
    TEST_ASSERT_EQUAL_UINT8(seq, result->seq);
    TEST_ASSERT_EQUAL_HEX8(SELF_TEST_LIGHT_OK | SELF_TEST_TOUCH_IDLE_OK | SELF_TEST_TOUCH_PRESSED |
                               SELF_TEST_COMPLETED,
                           result->body.self_test_result.results);
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_TOUCH));
    expect_lamp(false, LAMP_COLOR_GREEN);
    expect_dark();
}

static void test_a_suspend_stops_everything_and_a_resume_brings_the_lamp_back(void)
{
    (void)SET_STATE(LAMP_FIELD_COLOR | LAMP_FIELD_TOUCH_MODE, 0, LAMP_COLOR_RED,
                    TOUCH_MODE_POWER_ONLY);
    run(500);
    const uint16_t level = hw.duty[LED_CHANNEL_RED];

    change_link(USB_LINK_SUSPENDED);
    expect_dark(); /* at once */
    TEST_ASSERT_FALSE(hw.led_running);
    TEST_ASSERT_FALSE(hw.touch_running);
    TEST_ASSERT_FALSE(hw.light_sensor_on);
    TEST_ASSERT_TRUE(hw.slow_clock);
    TEST_ASSERT_TRUE(hw.wakes_on_usb);
    press(2500);

    change_link(USB_LINK_CONFIGURED);
    TEST_ASSERT_TRUE(hw.led_running);
    TEST_ASSERT_TRUE(hw.light_sensor_on);
    TEST_ASSERT_FALSE(hw.slow_clock);
    TEST_ASSERT_FALSE(hw.wakes_on_usb);
    TEST_ASSERT_EQUAL(TOUCH_STATE_CALIBRATING, touch_detector_state(&app.touch));
    run(100);
    TEST_ASSERT_GREATER_THAN_UINT16(0, hw.duty[LED_CHANNEL_RED]);
    TEST_ASSERT_LESS_THAN_UINT16(level, hw.duty[LED_CHANNEL_RED]);
    run(400);
    TEST_ASSERT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_RED]);
    expect_lamp(true, LAMP_COLOR_RED);
    press(200); /* in the normal touch mode again */
    expect_lamp(true, LAMP_COLOR_GREEN);
}

static void expect_no_end_told(void)
{
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_ALERT_DONE));
    TEST_ASSERT_EQUAL_UINT(0, count_of(PROTO_MSG_SELF_TEST_RESULT));
}

static void test_an_alert_and_a_self_test_end_with_their_host(void)
{
    const uint16_t level = hw.duty[LED_CHANNEL_GREEN];
    const uint8_t started[] = { PROTO_CMD_ALERT, PROTO_CMD_SELF_TEST };
    for (size_t i = 0; i < 2u * sizeof started; i++) {
        expect_ack(COMMAND(started[i / 2u], 3, 0xDC, 0x05));
        run(500);
        if (i % 2u == 1u) {
            change_link(USB_LINK_SUSPENDED); /* the host slept first */
        }
        change_link(USB_LINK_UNCONFIGURED);
        run(500);
        TEST_ASSERT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_GREEN]);

        change_link(USB_LINK_CONFIGURED);
        run(20000);
        expect_no_end_told(); /* the next host never asked for them */
    }
}

#define WARNING_MS (APP_AUTO_OFF_BREATHS * APP_ALERT_DEFAULT_PERIOD_MS)

/* The host or the finger left less than half a second ago. */
static void wait_for_the_warning(void)
{
    hw.now_ms += APP_AUTO_OFF_WAIT_MS - 1000u;
    run(500);
    TEST_ASSERT_FALSE(alert_running(&app.alert));
    run(1000);
    TEST_ASSERT_TRUE(alert_running(&app.alert));
}

static void test_a_lamp_left_alone_warns_then_turns_off_until_a_host_comes(void)
{
    const uint16_t level = hw.duty[LED_CHANNEL_GREEN];
    change_link(USB_LINK_UNCONFIGURED);
    wait_for_the_warning();
    TEST_ASSERT_NOT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_GREEN]);
    run(WARNING_MS - 1000u);
    TEST_ASSERT_TRUE(app.lamp.on);
    run(1000);
    TEST_ASSERT_FALSE(app.lamp.on);
    expect_dark();

    /* A host asleep, or one that has not configured the lamp yet, is not
     * enough. */
    change_link(USB_LINK_SUSPENDED);
    run(1000);
    change_link(USB_LINK_UNCONFIGURED);
    run(1000);
    TEST_ASSERT_FALSE(app.lamp.on);

    change_link(USB_LINK_CONFIGURED);
    run(500);
    expect_no_end_told(); /* no host asked for the warning */
    TEST_ASSERT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_GREEN]);
}

static void test_a_touch_during_the_warning_only_starts_the_wait_over(void)
{
    const uint16_t level = hw.duty[LED_CHANNEL_GREEN];
    const uint32_t presses[] = { 200, 2500 };
    change_link(USB_LINK_UNCONFIGURED);
    for (size_t i = 0; i < 2u; i++) {
        wait_for_the_warning();
        press(presses[i]);
        TEST_ASSERT_FALSE(alert_running(&app.alert));
        TEST_ASSERT_TRUE(app.lamp.on);
        TEST_ASSERT_EQUAL_UINT8(LAMP_COLOR_GREEN, app.lamp.color);
        TEST_ASSERT_EQUAL_UINT16(level, hw.duty[LED_CHANNEL_GREEN]);
    }
    press(200); /* then the touch acts again */
    TEST_ASSERT_EQUAL_UINT8(LAMP_COLOR_ORANGE, app.lamp.color);
}

static void test_a_lamp_with_a_host_never_turns_itself_off(void)
{
    const usb_link_t links[] = { USB_LINK_CONFIGURED, USB_LINK_SUSPENDED };
    for (size_t i = 0; i < 2u; i++) {
        change_link(links[i]);
        hw.now_ms += 2u * APP_AUTO_OFF_WAIT_MS;
        run(1000);
        TEST_ASSERT_FALSE(alert_running(&app.alert));
    }
    change_link(USB_LINK_UNCONFIGURED);
    wait_for_the_warning();
    change_link(USB_LINK_CONFIGURED);
    run(WARNING_MS);
    expect_no_end_told();
    expect_lamp(true, LAMP_COLOR_GREEN);
}

static void test_a_lamp_turned_off_by_hand_stays_off_for_a_host(void)
{
    /* After an auto-off too, once a long press turned the lamp on and
     * another one off. */
    change_link(USB_LINK_UNCONFIGURED);
    wait_for_the_warning();
    run(WARNING_MS);
    TEST_ASSERT_FALSE(app.lamp.on);
    press(2500);
    TEST_ASSERT_TRUE(app.lamp.on);
    press(2500);
    TEST_ASSERT_FALSE(app.lamp.on);

    hw.now_ms += APP_AUTO_OFF_WAIT_MS;
    run(1000);
    TEST_ASSERT_FALSE(alert_running(&app.alert)); /* nothing to warn of */
    change_link(USB_LINK_CONFIGURED);
    run(1000);
    expect_lamp(false, LAMP_COLOR_GREEN);
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_the_led_is_dark_at_power_up_then_fades_to_green);
    RUN_TEST(test_the_light_sensor_sets_the_level_and_is_found_again_once_lost);
    RUN_TEST(test_a_refused_command_changes_nothing);
    RUN_TEST(test_the_host_reads_the_lamp_and_what_it_set);
    RUN_TEST(test_the_touch_acts_and_the_host_hears_of_it);
    RUN_TEST(test_an_emptied_color_leaves_the_cycle_and_the_lamp);
    RUN_TEST(test_power_only_touch_lasts_while_the_host_talks);
    RUN_TEST(test_an_alert_breathes_then_ends_by_itself);
    RUN_TEST(test_what_cuts_an_alert_tells_why);
    RUN_TEST(test_the_host_hears_at_the_resume_of_what_its_sleep_cut);
    RUN_TEST(test_the_touch_does_nothing_during_an_alert);
    RUN_TEST(test_a_release_around_the_end_of_an_alert_does_nothing);
    RUN_TEST(test_a_self_test_shows_on_a_lamp_turned_off_and_takes_the_touch);
    RUN_TEST(test_a_suspend_stops_everything_and_a_resume_brings_the_lamp_back);
    RUN_TEST(test_an_alert_and_a_self_test_end_with_their_host);
    RUN_TEST(test_a_lamp_left_alone_warns_then_turns_off_until_a_host_comes);
    RUN_TEST(test_a_touch_during_the_warning_only_starts_the_wait_over);
    RUN_TEST(test_a_lamp_with_a_host_never_turns_itself_off);
    RUN_TEST(test_a_lamp_turned_off_by_hand_stays_off_for_a_host);
    return UNITY_END();
}
