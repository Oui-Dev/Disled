/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Lamp colors by slot: the four built-in colors, which never change, then
 * custom colors set by the host. A color is a chromaticity, the brightness
 * set apart, with the LED drive that shows it (led_cal.h).
 */
#ifndef DISLED_PALETTE_H
#define DISLED_PALETTE_H

#include <stdbool.h>
#include <stdint.h>

#include "disled_types.h"
#include "led_cal.h"

/* All zeros in an empty slot. */
typedef struct {
    rgb16_t drive;
    xy16_t xy;
} palette_color_t;

typedef struct {
    palette_color_t slots[LAMP_SLOT_COUNT];
} palette_t;

/* The built-in colors only, every custom slot empty. */
void palette_init(palette_t *palette, const palette_color_t builtin[LAMP_COLOR_COUNT]);

bool palette_defined(const palette_t *palette, uint32_t slot);

/* A custom color is a chromaticity (led_cal_xy_valid); 0, 0 empties a slot. */
bool palette_color_is_valid(xy16_t color);

/* Sets a custom slot to a valid color, or empties it with 0, 0. */
void palette_set(palette_t *palette, const led_color_cal_t *cal, uint32_t slot, xy16_t color);

#endif /* DISLED_PALETTE_H */
