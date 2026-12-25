/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "fake_hw.h"

#include <stdlib.h>
#include <string.h>
#include <unity.h>

#include "bsp/bsp.h"
#include "bsp/bsp_fault.h"
#include "bsp/bsp_power.h"
#include "bsp/bsp_time.h"
#include "bsp/bsp_uid.h"
#include "bsp/bsp_watchdog.h"
#include "drivers/i2c_bus.h"
#include "drivers/led_pwm.h"
#include "drivers/tkey.h"
#include "drivers/veml7700.h"
#include "usb/usb_device.h"

fake_hw_t hw;

uint32_t bsp_time_ms(void)
{
    return hw.now_ms;
}

bool bsp_crystal_ok(void)
{
    return true;
}

reset_cause_t bsp_reset_cause(void)
{
    return RESET_CAUSE_POWER_ON;
}

uint16_t bsp_stack_free_min(void)
{
    return 0;
}

void bsp_system_reset(void)
{
    abort(); /* no scenario resets the lamp */
}

fault_stats_t bsp_fault_stats(void)
{
    return (fault_stats_t){ 0 };
}

void bsp_uid_read(uint8_t uid[BSP_UID_BYTES])
{
    memset(uid, 0, BSP_UID_BYTES);
}

void bsp_watchdog_start(uint16_t timeout_ms)
{
    (void)timeout_ms;
}

void bsp_watchdog_feed(void)
{
}

void bsp_power_slow_clock(void)
{
    hw.slow_clock = true;
}

bool bsp_power_full_clock(void)
{
    hw.slow_clock = false;
    return true;
}

void led_pwm_init(uint32_t frequency_hz)
{
    (void)frequency_hz;
    hw.led_running = true;
}

uint16_t led_pwm_period(void)
{
    return 3600;
}

void led_pwm_start(void)
{
    hw.led_running = true;
}

void led_pwm_stop(void)
{
    hw.led_running = false;
}

void led_pwm_set(const uint16_t duty[LED_CHANNEL_COUNT])
{
    memcpy(hw.duty, duty, sizeof hw.duty);
}

void tkey_init(const tkey_config_t *config)
{
    (void)config;
}

void tkey_start(void)
{
    hw.touch_running = true;
}

void tkey_stop(void)
{
    hw.touch_running = false;
}

bool tkey_read(uint16_t *sample, uint32_t *time_ms)
{
    if (!hw.touch_running || hw.touch_sampled_ms == hw.now_ms) {
        return false;
    }
    hw.touch_sampled_ms = hw.now_ms;
    *sample = hw.touch_raw;
    *time_ms = hw.now_ms;
    return true;
}

uint16_t tkey_samples_lost(void)
{
    return 0;
}

bool veml7700_init(void)
{
    hw.light_sensor_on = !hw.light_sensor_fails;
    return hw.light_sensor_on;
}

bool veml7700_read(uint16_t *count)
{
    hw.light_sensor_on = hw.light_sensor_on && !hw.light_sensor_fails; /* until the next init */
    *count = 1000;
    return hw.light_sensor_on;
}

bool veml7700_shutdown(void)
{
    hw.light_sensor_on = false;
    return true;
}

void i2c_bus_init(uint32_t speed_hz)
{
    (void)speed_hz;
}

uint16_t i2c_bus_error_count(void)
{
    return 0;
}

void usb_device_init(bool crystal_ok)
{
    (void)crystal_ok;
}

void usb_device_task(void)
{
}

void usb_device_wake_irq(bool enabled)
{
    hw.wakes_on_usb = enabled;
}

usb_link_t usb_device_link(void)
{
    return hw.link;
}

bool usb_hid_idle(void)
{
    return hw.link == USB_LINK_CONFIGURED;
}

bool usb_hid_send(const uint8_t payload[PROTO_REPORT_SIZE])
{
    if (!usb_hid_idle()) {
        return false;
    }
    TEST_ASSERT_LESS_THAN_MESSAGE(FAKE_SENT_MAX, hw.sent_count, "raise FAKE_SENT_MAX");
    memcpy(hw.sent[hw.sent_count++], payload, PROTO_REPORT_SIZE);
    return true;
}

bool usb_hid_receive(uint8_t payload[PROTO_REPORT_SIZE])
{
    if (!hw.command_waits) {
        return false;
    }
    hw.command_waits = false;
    memcpy(payload, hw.command, PROTO_REPORT_SIZE);
    return true;
}
