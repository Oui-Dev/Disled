/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Application wiring: the drivers feed the core logic, which drives the
 * outputs, in one cooperative loop (data flow in docs/architecture.md).
 */
#include "app.h"

#include "app_config.h"
#include "app_console.h"
#include "app_context.h"
#include "app_host.h"
#include "bsp/bsp.h"
#include "bsp/bsp_power.h"
#include "bsp/bsp_time.h"
#include "bsp/bsp_watchdog.h"
#include "disled_assert.h"
#include "drivers/i2c_bus.h"
#include "drivers/led_pwm.h"
#include "drivers/tkey.h"
#include "drivers/veml7700.h"
#include "time_utils.h"
#include "usb/usb_device.h"

app_context_t app;

static uint32_t s_output_ms;    /* next run of task_output() */
static bool s_breathing;        /* an alert ran at the latest touch sample */
static uint16_t s_usb_suspends; /* since boot (diagnostics) */
static uint8_t s_alert_seq;     /* seq of the ALERT command running */

typedef struct {
    uint32_t wait_ms;
    uint32_t since_ms; /* the latest touch or host */
    bool touched;      /* since the latest update */
    bool warning;      /* the running alert is its warning */
    bool turned_off;   /* the lamp turned itself off, and has been off ever since */
} auto_off_t;

static auto_off_t s_auto_off;

void app_apply_request(const lamp_request_t *request)
{
    if (lamp_fsm_apply(&app.lamp, request)) {
        app.source = CHANGE_SOURCE_HOST;
    }
}

xy16_t app_lamp_xy(void)
{
    return palette_color(&app.palette, app.lamp.color);
}

uint16_t app_level_permille(void)
{
    return brightness_level_permille(&app.brightness, app.lamp.brightness_mode,
                                     app.lamp.manual_level);
}

/* --- Colors and touch cycle ------------------------------------------ */

bool app_set_touch_cycle(const touch_cycle_t *cycle)
{
    /* A body may carry anything past its count. */
    touch_cycle_t next = { .count = cycle->count };
    for (uint32_t i = 0; i < cycle->count; i++) {
        if (!palette_defined(&app.palette, cycle->slots[i])) {
            return false;
        }
        next.slots[i] = cycle->slots[i];
    }
    app.cycle = next;
    return true;
}

bool app_set_color(uint32_t slot, xy16_t color)
{
    if (!palette_set(&app.palette, slot, color)) {
        return false;
    }
    if (palette_defined(&app.palette, slot)) {
        return true; /* a lamp showing it fades to the new color */
    }
    touch_cycle_remove(&app.cycle, slot);
    if (app.lamp.color == slot) {
        app.lamp.color = app.cycle.slots[0];
        app.source = CHANGE_SOURCE_HOST;
    }
    return true;
}

/* --- Alert ----------------------------------------------------------- */

static void report_alert_end(uint8_t reason)
{
    app.alert_done_seq = s_alert_seq;
    app.alert_done_reason = reason;
    app.alert_report = true;
}

/* Cut short: the light fades back from where the breath left it. */
static void end_alert(uint8_t reason, uint32_t now_ms)
{
    if (!alert_running(&app.alert)) {
        return;
    }
    alert_stop(&app.alert);
    led_output_settle(&app.output, now_ms);
    if (s_auto_off.warning) {
        s_auto_off.warning = false; /* no host asked for it */
    } else {
        report_alert_end(reason);
    }
}

proto_status_t app_alert(uint8_t seq, uint8_t count, uint16_t period_ms)
{
    const uint32_t now_ms = bsp_time_ms();
    if (count == 0u) {
        end_alert(PROTO_ALERT_CANCELLED, now_ms);
        return PROTO_OK;
    }
    if (!app.lamp.on) {
        return PROTO_ERR_LAMP_OFF;
    }
    if (alert_running(&app.alert)) {
        /* Replaced without an ALERT_DONE: the ACK of the new one says it. */
        led_output_settle(&app.output, now_ms);
    }
    s_alert_seq = seq;
    s_auto_off.warning = false; /* the end of this alert keeps the lamp on */
    alert_start(&app.alert, count, period_ms, now_ms);
    return PROTO_OK;
}

/* No gesture acts during an alert (task_touch()), though a touch cuts the warning
 * of the auto-off. An alert ends with the lamp turned off by the host, at a USB
 * suspend, when the self-test takes the LED or the host leaves (task_usb()), and
 * after its last breath. Returns the breath to show now. */
static uint16_t update_alert(uint32_t now_ms, bool testing)
{
    if (app.link == USB_LINK_SUSPENDED) {
        end_alert(PROTO_ALERT_SUSPENDED, now_ms);
    } else if (testing) {
        end_alert(PROTO_ALERT_SELF_TEST, now_ms);
    } else if (!app.lamp.on) {
        end_alert(PROTO_ALERT_LAMP_OFF, now_ms);
    }
    uint16_t breath;
    if (alert_update(&app.alert, now_ms, &breath)) {
        if (s_auto_off.warning) {
            s_auto_off.warning = false;
            s_auto_off.turned_off = true;
            app.lamp.on = false;
            app.source = CHANGE_SOURCE_USB; /* no host on the link for so long */
        } else {
            report_alert_end(PROTO_ALERT_COMPLETED);
        }
    }
    return breath;
}

/* --- Auto-off -------------------------------------------------------- */

void app_set_auto_off(uint32_t wait_ms)
{
    s_auto_off = (auto_off_t){ .wait_ms = wait_ms, .since_ms = bsp_time_ms() };
}

/* Breaths warn first, and update_alert() turns the lamp off after the last. */
static void update_auto_off(uint32_t now_ms)
{
    const bool alone = app.link == USB_LINK_UNCONFIGURED && !s_auto_off.touched;
    s_auto_off.touched = false;

    if (app.lamp.on) {
        s_auto_off.turned_off = false;
    } else if (s_auto_off.turned_off && app.link == USB_LINK_CONFIGURED) {
        s_auto_off.turned_off = false;
        app.lamp.on = true;
        app.source = CHANGE_SOURCE_USB; /* a host on the link again */
    }
    if (!alone) {
        s_auto_off.since_ms = now_ms; /* someone is there: the wait starts over */
        if (s_auto_off.warning) {
            end_alert(PROTO_ALERT_CANCELLED, now_ms);
        }
    } else if (app.lamp.on && !alert_running(&app.alert) &&
               time_elapsed_ms(now_ms, s_auto_off.since_ms) >= s_auto_off.wait_ms) {
        s_auto_off.warning = true;
        alert_start(&app.alert, APP_AUTO_OFF_BREATHS, APP_ALERT_DEFAULT_PERIOD_MS, now_ms);
    }
}

/* --- Tasks ----------------------------------------------------------- */

static void task_output(uint32_t now_ms);
static void als_start(app_als_t *als, uint32_t now_ms, uint32_t retry_delay_ms);

/* Host asleep: the LED goes dark, the touch and the light sensor stop, and
 * the core drops to the slow clock until the bus wakes up. */
static void enter_suspend(uint32_t now_ms)
{
    if (self_test_running(&app.self_test)) {
        /* Reported at resume, without SELF_TEST_COMPLETED: the host waits for the result. */
        self_test_abort(&app.self_test);
        app.self_test_report = true;
    }
    tkey_stop();
    task_output(now_ms); /* app.link is suspended: duties drop to 0 */
    led_pwm_stop();
    if (app.als.present) {
        (void)veml7700_shutdown();
    }
    if (s_usb_suspends < UINT16_MAX) {
        s_usb_suspends++;
    }
    usb_device_wake_irq(true);
    bsp_power_slow_clock();
}

static void leave_suspend(uint32_t now_ms)
{
    /* The USB wake-up interrupt normally restarted the crystal already; if
     * it failed, this tries again, since USB has no clock without it. A
     * second failure goes unreported: no message could leave without USB. */
    (void)bsp_power_full_clock();
    usb_device_wake_irq(false);
    led_pwm_start();
    if (app.als.present) {
        als_start(&app.als, now_ms, APP_ALS_FIRST_RETRY_MS); /* wakes the sensor */
    }
    touch_detector_recalibrate(&app.touch);
    tkey_start();
}

static void task_usb(uint32_t now_ms)
{
    usb_device_task();

    const usb_link_t link = usb_device_link();
    if (link == app.link) {
        return;
    }
    const usb_link_t previous = app.link;
    app.link = link;
    if (link == USB_LINK_SUSPENDED) {
        enter_suspend(now_ms);
    } else if (previous == USB_LINK_SUSPENDED) {
        leave_suspend(now_ms);
    }
    if (link == USB_LINK_UNCONFIGURED) {
        /* A suspended host still waits for the result; the next one never asked. */
        end_alert(PROTO_ALERT_CANCELLED, now_ms);
        self_test_abort(&app.self_test);
        app.alert_report = false;
        app.self_test_report = false;
    }
}

static void task_touch(uint32_t now_ms)
{
    uint16_t raw;
    uint32_t sample_ms;
    while (tkey_read(&raw, &sample_ms)) {
        /* No gesture acts during an alert, nor at the release of a press it covered. */
        const bool breathing = alert_running(&app.alert);
        if (s_breathing && !breathing) {
            /* Before the sample, which may be the one that confirms the release. */
            touch_detector_consume(&app.touch);
        }
        s_breathing = breathing;
        const touch_event_t event = touch_detector_feed(&app.touch, raw, sample_ms);
        if (touch_detector_state(&app.touch) == TOUCH_STATE_PRESSED) {
            s_auto_off.touched = true;
        }
        if (self_test_running(&app.self_test)) {
            continue; /* the self-test watches the touch signal itself */
        }
        /* The host hears of every short press, even one that changes nothing,
         * as in power-only mode or during an alert. Dated by the clock of the
         * tasks, which app_host_task() reads: a sample may come later. */
        if (event == TOUCH_EVENT_SHORT_PRESS && app.link == USB_LINK_CONFIGURED) {
            app.touch_report = true;
            app.touch_report_ms = now_ms;
        }
        if (breathing) {
            continue;
        }
        bool changed = false;
        if (event == TOUCH_EVENT_SHORT_PRESS) {
            changed = lamp_fsm_short_press(&app.lamp, &app.cycle);
        } else if (event == TOUCH_EVENT_LONG_PRESS) {
            lamp_fsm_long_press(&app.lamp);
            changed = true;
        }
        if (changed) {
            app.source = CHANGE_SOURCE_TOUCH;
#if DISLED_DEBUG
            app_console_log_press(event);
#endif
        }
    }
}

/* Starts (or wakes) the sensor. The first readings after power-on are not
 * valid until an integration completes, so they are skipped. */
static void als_start(app_als_t *als, uint32_t now_ms, uint32_t retry_delay_ms)
{
    als->present = veml7700_init();
    als->errors = 0;
    als->retry_ms = now_ms + retry_delay_ms;
    als->read_ms = now_ms + 2u * VEML7700_INTEGRATION_MS;
}

/* A detection attempt (start-up, sensor lost): counted for the diagnostics. */
static void als_probe(app_als_t *als, uint32_t now_ms, uint32_t retry_delay_ms)
{
    if (als->probes < UINT16_MAX) {
        als->probes++;
    }
    als_start(als, now_ms, retry_delay_ms);
}

static void task_als(uint32_t now_ms)
{
    app_als_t *als = &app.als;

    if (app.link == USB_LINK_SUSPENDED) {
        return; /* sensor asleep, I2C idle on the slow clock */
    }
    if (!als->present) {
        if (time_reached(now_ms, als->retry_ms)) {
            als_probe(als, now_ms, APP_ALS_RETRY_MS);
        }
        return;
    }
    if (!time_reached(now_ms, als->read_ms)) {
        return;
    }

    uint16_t count;
    if (veml7700_read(&count)) {
        als->errors = 0;
        als->count = count;
        als->lux_milli = veml7700_lux_milli(count);
        brightness_update_lux(&app.brightness, als->lux_milli, now_ms);
        als->read_ms = now_ms + VEML7700_INTEGRATION_MS;
        return;
    }
    als->read_ms = now_ms + APP_ALS_ERROR_DELAY_MS;
    if (++als->errors >= APP_ALS_MAX_ERRORS) {
        /* Fixed brightness until the sensor answers again. */
        als->present = false;
        als->retry_ms = now_ms + APP_ALS_RETRY_MS;
        brightness_lux_lost(&app.brightness);
    }
}

/* Feeds the running self-test; returns the color it wants shown. */
static rgb16_t run_self_test(uint32_t now_ms)
{
    const self_test_inputs_t measurements = {
        .light_present = app.als.present,
        .lux_centi = (app.als.lux_milli + 5u) / 10u,
        .touch_baseline = touch_detector_baseline(&app.touch),
        .touch_delta_permille = touch_detector_delta_permille(&app.touch),
        .touch_pressed = touch_detector_state(&app.touch) == TOUCH_STATE_PRESSED,
    };
    if (self_test_update(&app.self_test, now_ms, &measurements)) {
        if ((app.self_test.results & SELF_TEST_TOUCH_PRESSED) != 0u) {
            touch_detector_consume(&app.touch); /* the finger is still down */
        }
        app.self_test_report = true;
    }
    return self_test_color(&app.self_test, now_ms);
}

void app_start_self_test(uint8_t seq)
{
    app.self_test_seq = seq;
    app.self_test_report = false;
    self_test_start(&app.self_test, bsp_time_ms());
}

static void task_output(uint32_t now_ms)
{
    const bool testing = self_test_running(&app.self_test);
    update_auto_off(now_ms);
    const uint16_t breath = update_alert(now_ms, testing); /* may turn the lamp off */
    const led_output_inputs_t inputs = {
        .on = app.lamp.on,
        .drive = palette_light(&app.palette, app.lamp.color, &app_led_color_cal),
        .level_permille = color_level_shown(app_level_permille(), APP_LED_FLOOR_PERMILLE),
        .link = app.link,
        .cap_override_ma = app.cap_override_ma,
        .show_override = testing,
        .override_drive = testing ? run_self_test(now_ms) : (rgb16_t){ 0, 0, 0 },
        .breath = breath,
    };
    led_output_update(&app.output, &inputs, now_ms, app.duty);
#if DISLED_DEBUG
    app_console_raw_output(app.duty);
#endif
    led_pwm_set(app.duty);
}

void app_diagnostics(proto_diagnostics_t *diagnostics)
{
    const fault_stats_t stats = bsp_fault_stats();
    *diagnostics = (proto_diagnostics_t){
        .uptime_ms = bsp_time_ms(),
        .boots = stats.boots,
        .watchdog_resets = stats.watchdog_resets,
        .faults = stats.faults,
        .last_fault = { stats.last.mcause, stats.last.mepc, stats.last.mtval },
        .stack_free_min = bsp_stack_free_min(),
        .i2c_errors = i2c_bus_error_count(),
        .light_sensor_probes = app.als.probes,
        .touch_samples_lost = tkey_samples_lost(),
        .touch_recalibrations = touch_detector_recalibrations(&app.touch),
        .usb_suspends = s_usb_suspends,
        .auto_bias = brightness_auto_bias(&app.brightness),
        .flags = (uint8_t)((app.als.present ? PROTO_DIAG_FLAG_LIGHT_SENSOR : 0u) |
                           (bsp_crystal_ok() ? PROTO_DIAG_FLAG_CRYSTAL : 0u)),
        .touch_sensitivity = touch_detector_sensitivity(&app.touch),
    };
}

/* --- Start-up -------------------------------------------------------- */

static led_output_config_t output_config; /* led_output keeps a pointer to it */

void app_init(const fault_record_t *fault)
{
    app.fault = *fault;

    /* LED first, dark: from here on only led_output drives it, apart from
     * the calibration commands of the debug console. */
    led_pwm_init(APP_PWM_FREQUENCY_HZ);
    DISLED_ASSERT(led_cal_color_valid(&app_led_color_cal));
    /* The light tables hold only for the period they were measured at: on
     * the slower clock of a failed crystal, the duty follows the light. */
    output_config = (led_output_config_t){
        .power = &app_power_config,
        .light = (led_pwm_period() == APP_LED_CAL_PERIOD) ? app_led_light_cal : NULL,
        .fade_ms = APP_LED_FADE_MS,
        .pwm_period = led_pwm_period(),
        .alert_depth_permille = APP_ALERT_DEPTH_PERMILLE,
    };
    led_output_init(&app.output, &output_config);

    lamp_fsm_init(&app.lamp);
    app.source = CHANGE_SOURCE_BOOT;
    palette_init(&app.palette, app_builtin_colors);
    touch_cycle_init(&app.cycle);
    brightness_init(&app.brightness, &app_brightness_config);
    self_test_init(&app.self_test, &app_self_test_config);
    app_set_auto_off(APP_AUTO_OFF_WAIT_MS);

    i2c_bus_init(APP_I2C_SPEED_HZ);
    als_probe(&app.als, bsp_time_ms(), APP_ALS_FIRST_RETRY_MS);

    touch_detector_init(&app.touch, &app_touch_config);
    s_breathing = false;
    tkey_init(&app_tkey_config);
    tkey_start();

    usb_device_init(bsp_crystal_ok());
    app.link = usb_device_link();
    app_host_init();
#if DISLED_DEBUG
    app_console_init();
#endif
    s_output_ms = bsp_time_ms();

    bsp_watchdog_start(APP_WATCHDOG_MS);
}

void app_poll(uint32_t now_ms)
{
    task_usb(now_ms);
    task_touch(now_ms);
    task_als(now_ms);
    if (time_reached(now_ms, s_output_ms)) {
        s_output_ms = now_ms + APP_OUTPUT_PERIOD_MS;
        task_output(now_ms);
    }
    app_host_task(now_ms);
#if DISLED_DEBUG
    app_console_task(now_ms);
#endif
}

void app_run(void)
{
    for (;;) {
        app_poll(bsp_time_ms());
        /* Every task ran in this pass: the loop is alive. */
        bsp_watchdog_feed();
        /* No WFI: in this loop the core never wakes up from it. */
    }
}
