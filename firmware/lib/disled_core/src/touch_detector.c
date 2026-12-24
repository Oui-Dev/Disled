/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "touch_detector.h"

#include <stddef.h>

#include "time_utils.h"

/* `permille` times (100 - percent) / 100, rounded half up: unchanged at 0. A
 * threshold that a drop can reach stays under 1000 per mille, and the result
 * under 1500. */
static uint16_t corrected(uint16_t permille, int32_t percent)
{
    return (uint16_t)(((uint32_t)permille * (uint32_t)(100 - percent) + 50u) / 100u);
}

static void rebaseline(touch_detector_t *td)
{
    td->baseline_q8 = (uint32_t)td->value << 8;
    if (td->recalibrations < UINT16_MAX) {
        td->recalibrations++;
    }
}

/* The next press rises from `drop`, or from lower. */
static void restart_range(touch_detector_t *td, int16_t drop)
{
    for (size_t i = 0; i < TOUCH_FLOOR_WINDOWS; i++) {
        td->recent[i] = drop;
    }
}

static void reset_contact(touch_detector_t *td)
{
    td->pending = false;
    td->long_fired = false;
    td->zone = TOUCH_ZONE_NONE;
    td->delta_permille = 0;
    restart_range(td, 0);
    td->clear_windows = TOUCH_FLOOR_WINDOWS;
}

void touch_detector_init(touch_detector_t *td, const touch_config_t *config)
{
    *td = (touch_detector_t){ .config = config };
    touch_detector_recalibrate(td);
}

void touch_detector_recalibrate(touch_detector_t *td)
{
    td->state = TOUCH_STATE_CALIBRATING;
    td->baseline_q8 = 0;
    td->calibration_sum = 0;
    td->calibration_count = 0;
    reset_contact(td);
}

static uint16_t baseline_counts(const touch_detector_t *td)
{
    return (uint16_t)((td->baseline_q8 + 128u) >> 8);
}

static int16_t compute_delta_permille(const touch_detector_t *td)
{
    const int32_t baseline = (int32_t)baseline_counts(td);
    if (baseline == 0) {
        return 0;
    }
    const int32_t drop = baseline - (int32_t)td->value;
    /* At most 1000, since the drop never exceeds the baseline; a reading far
     * above a small baseline (a failing electrode) goes far below. */
    int32_t permille = (drop * 1000) / baseline;
    if (permille < INT16_MIN) {
        permille = INT16_MIN;
    }
    return (int16_t)permille;
}

/* Lowest and highest drops of the last TOUCH_FLOOR_WINDOWS windows, since the
 * last release. */
typedef struct {
    int16_t floor;
    int16_t peak;
} recent_range_t;

static recent_range_t recent_range(const touch_detector_t *td)
{
    recent_range_t range = { .floor = td->recent[0], .peak = td->recent[0] };
    for (size_t i = 1; i < TOUCH_FLOOR_WINDOWS; i++) {
        if (td->recent[i] < range.floor) {
            range.floor = td->recent[i];
        }
        if (td->recent[i] > range.peak) {
            range.peak = td->recent[i];
        }
    }
    return range;
}

/* Called only while nothing touches the electrode. */
static void track_baseline(touch_detector_t *td, uint32_t now_ms)
{
    const touch_config_t *cfg = td->config;

    /* A hand near the lid would pull the baseline down and blunt the next
     * touches: hold it, unless the hand stays as long and as still as an
     * object would. A rise of half a press above the floor, as a tap makes
     * even short of a press, starts the wait again. A signal above the
     * baseline (a finger at power-up) holds it a shorter time. Either way,
     * the baseline then jumps to the signal. */
    touch_zone_t zone = TOUCH_ZONE_NONE;
    uint32_t hold_ms = 0;
    if (td->delta_permille >= (int32_t)cfg->proximity_permille) {
        zone = TOUCH_ZONE_NEAR;
        hold_ms = cfg->object_ms;
    } else if (td->delta_permille <= -(int32_t)cfg->inverted_permille) {
        zone = TOUCH_ZONE_INVERTED;
        hold_ms = cfg->inverted_ms;
    }
    const int32_t half_rise = (int32_t)touch_detector_thresholds(td).rise / 2;
    const bool tapping = zone == TOUCH_ZONE_NEAR &&
                         (int32_t)td->delta_permille - (int32_t)recent_range(td).floor >= half_rise;
    if (zone != td->zone || tapping) {
        td->zone = zone;
        td->zone_since_ms = now_ms;
    } else if (zone != TOUCH_ZONE_NONE && time_elapsed_ms(now_ms, td->zone_since_ms) >= hold_ms) {
        rebaseline(td);
        td->zone = TOUCH_ZONE_NONE;
    }
    if (zone != TOUCH_ZONE_NONE) {
        return;
    }
    /* Nor does it follow the signal until the last TOUCH_FLOOR_WINDOWS
     * windows are clear of the hand: the windows of a finger that leaves
     * would pull it down a little at each tap. */
    if (td->clear_windows < TOUCH_FLOOR_WINDOWS) {
        return;
    }

    /* Divided, not shifted: shifting a negative value is implementation-defined. */
    const int32_t target_q8 = (int32_t)((uint32_t)td->value << 8);
    const int32_t error = target_q8 - (int32_t)td->baseline_q8;
    const int32_t divisor = (int32_t)1 << cfg->baseline_shift;
    td->baseline_q8 = (uint32_t)((int32_t)td->baseline_q8 + (error / divisor));
}

static int32_t max_i32(int32_t a, int32_t b)
{
    return a > b ? a : b;
}

/* Hysteresis and debounce. Returns true when the debounced contact flips. */
static bool update_contact(touch_detector_t *td, uint32_t now_ms)
{
    const touch_config_t *cfg = td->config;
    const touch_thresholds_t t = touch_detector_thresholds(td);
    const bool contact = td->state == TOUCH_STATE_PRESSED;
    const int32_t delta = (int32_t)td->delta_permille;
    bool raw_contact;
    if (contact) {
        /* The finger of a quick tap often stays near the lid, above any fixed
         * release: a tap ends once it has lost half of its height. A longer
         * press keeps the lower release, for a finger that relaxes. */
        int32_t height = (int32_t)t.rise;
        if (time_elapsed_ms(now_ms, td->press_start_ms) < cfg->tap_ms) {
            td->press_peak = (int16_t)max_i32((int32_t)td->press_peak, delta);
            height = max_i32(height, (int32_t)td->press_peak - (int32_t)td->press_floor);
        }
        raw_contact = delta > max_i32((int32_t)t.release, (int32_t)td->press_floor + height / 2);
    } else {
        raw_contact =
            delta >= max_i32((int32_t)t.press, (int32_t)recent_range(td).floor + (int32_t)t.rise);
    }

    if (raw_contact == contact) {
        td->pending = false;
        return false;
    }
    if (!td->pending) {
        td->pending = true;
        td->pending_since_ms = now_ms;
        return false;
    }
    if (time_elapsed_ms(now_ms, td->pending_since_ms) < cfg->debounce_ms) {
        return false;
    }
    td->pending = false;
    if (!raw_contact) {
        /* A finger that lingers near the lid after a tap is not another one. */
        restart_range(td, td->delta_permille);
    }
    return true;
}

static touch_event_t process_window(touch_detector_t *td, uint32_t now_ms)
{
    const touch_config_t *cfg = td->config;

    /* A correction set during a press waits for its end: a higher release
     * would end it with the finger still down, and fire a short press. */
    if (td->state != TOUCH_STATE_PRESSED) {
        td->sensitivity_applied = td->sensitivity;
    }

    if (td->state == TOUCH_STATE_CALIBRATING) {
        td->calibration_sum += td->value;
        td->calibration_count++;
        if (td->calibration_count >= cfg->calibration_windows) {
            td->baseline_q8 = (td->calibration_sum / td->calibration_count) << 8;
            td->state = TOUCH_STATE_IDLE;
            reset_contact(td);
        }
        return TOUCH_EVENT_NONE;
    }

    td->delta_permille = compute_delta_permille(td);
    td->recent[td->recent_next] = td->delta_permille;
    td->recent_next = (uint8_t)((td->recent_next + 1u) % TOUCH_FLOOR_WINDOWS);
    if (td->delta_permille >= (int32_t)cfg->proximity_permille) {
        td->clear_windows = 0;
    } else if (td->clear_windows < TOUCH_FLOOR_WINDOWS) {
        td->clear_windows++;
    }
    const uint32_t contact_start_ms = td->pending_since_ms;
    const bool flipped = update_contact(td, now_ms);

    if (td->state == TOUCH_STATE_IDLE) {
        if (flipped) {
            /* Timed from the first raw contact, not from the end of the debounce. */
            td->state = TOUCH_STATE_PRESSED;
            td->press_start_ms = contact_start_ms;
            td->long_fired = false;
            td->zone = TOUCH_ZONE_NONE;
            /* The peak of a very short tap comes before the end of the debounce. */
            const recent_range_t recent = recent_range(td);
            td->press_floor = recent.floor;
            td->press_peak = recent.peak;
        } else if (!td->pending) {
            track_baseline(td, now_ms);
        }
        return TOUCH_EVENT_NONE;
    }

    /* TOUCH_STATE_PRESSED: the baseline is frozen. */
    if (flipped) {
        td->state = TOUCH_STATE_IDLE;
        return td->long_fired ? TOUCH_EVENT_NONE : TOUCH_EVENT_SHORT_PRESS;
    }

    const uint32_t held_ms = time_elapsed_ms(now_ms, td->press_start_ms);
    if (held_ms >= cfg->object_ms) {
        /* Object on the lid: absorb it into the baseline. */
        rebaseline(td);
        td->state = TOUCH_STATE_IDLE;
        reset_contact(td);
        return TOUCH_EVENT_NONE;
    }
    if (!td->long_fired && held_ms >= cfg->long_press_ms) {
        td->long_fired = true;
        return TOUCH_EVENT_LONG_PRESS;
    }
    return TOUCH_EVENT_NONE;
}

touch_event_t touch_detector_feed(touch_detector_t *td, uint16_t raw, uint32_t now_ms)
{
    td->last_raw = raw;
    td->window_sum += raw;
    td->window_count++;
    if (td->window_count < td->config->window_samples) {
        return TOUCH_EVENT_NONE;
    }

    td->value = (uint16_t)((td->window_sum + (td->window_count / 2u)) / td->window_count);
    td->window_sum = 0;
    td->window_count = 0;
    return process_window(td, now_ms);
}

touch_state_t touch_detector_state(const touch_detector_t *td)
{
    return td->state;
}

uint16_t touch_detector_raw(const touch_detector_t *td)
{
    return td->last_raw;
}

uint16_t touch_detector_value(const touch_detector_t *td)
{
    return td->value;
}

uint16_t touch_detector_baseline(const touch_detector_t *td)
{
    return baseline_counts(td);
}

int16_t touch_detector_delta_permille(const touch_detector_t *td)
{
    return td->delta_permille;
}

uint16_t touch_detector_recalibrations(const touch_detector_t *td)
{
    return td->recalibrations;
}

void touch_detector_consume(touch_detector_t *td)
{
    if (td->state == TOUCH_STATE_PRESSED) {
        td->long_fired = true; /* no long press, no event at the release */
    }
}

void touch_detector_set_sensitivity(touch_detector_t *td, int8_t percent)
{
    const touch_config_t *cfg = td->config;
    int32_t bounded = percent;
    if (bounded < TOUCH_SENSITIVITY_MIN) {
        bounded = TOUCH_SENSITIVITY_MIN;
    } else if (bounded > TOUCH_SENSITIVITY_MAX) {
        bounded = TOUCH_SENSITIVITY_MAX;
    }
    /* Only a positive correction lowers the release. It stays half a band above
     * the proximity band, itself just above the idle noise, so that a press
     * always ends once the finger leaves. */
    const uint32_t release_floor = cfg->proximity_permille + cfg->proximity_permille / 2u;
    while (bounded > 0 && corrected(cfg->release_permille, bounded) < release_floor) {
        bounded--;
    }
    td->sensitivity = (int8_t)bounded;
    if (td->state != TOUCH_STATE_PRESSED) {
        td->sensitivity_applied = td->sensitivity;
    }
}

int8_t touch_detector_sensitivity(const touch_detector_t *td)
{
    return td->sensitivity;
}

touch_thresholds_t touch_detector_thresholds(const touch_detector_t *td)
{
    /* The sensitivity in force: a change waits for the release. */
    const touch_config_t *cfg = td->config;
    const touch_thresholds_t thresholds = {
        .press = corrected(cfg->press_permille, td->sensitivity_applied),
        .release = corrected(cfg->release_permille, td->sensitivity_applied),
        .rise = corrected(cfg->press_rise_permille, td->sensitivity_applied),
    };
    return thresholds;
}
