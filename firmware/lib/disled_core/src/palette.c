/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "palette.h"

#include <string.h>

void palette_init(palette_t *palette, const palette_color_t builtin[LAMP_COLOR_COUNT])
{
    *palette = (palette_t){ 0 };
    memcpy(palette->slots, builtin, LAMP_COLOR_COUNT * sizeof builtin[0]);
}

/* A chromaticity has y above 0 (led_cal_xy_valid()). */
bool palette_defined(const palette_t *palette, uint32_t slot)
{
    return slot < LAMP_SLOT_COUNT && palette->slots[slot].xy.y != 0u;
}

bool palette_color_is_valid(xy16_t color)
{
    return (color.x == 0u && color.y == 0u) || led_cal_xy_valid(color);
}

void palette_set(palette_t *palette, const led_color_cal_t *cal, uint32_t slot, xy16_t color)
{
    palette->slots[slot] = (palette_color_t){ .drive = led_cal_drive(cal, color), .xy = color };
}
