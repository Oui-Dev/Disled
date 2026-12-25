/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "color.h"

/* CIE 1976: Y = ((L* + 16) / 116)^3 above L* = 8, L* / 903.3 below. */
uint16_t color_perceived_to_linear(uint16_t level_permille)
{
    if (level_permille >= 1000u) {
        return COLOR_LINEAR_MAX;
    }
    if (level_permille <= 80u) {
        return (uint16_t)((level_permille * COLOR_LINEAR_MAX + 4516u) / 9033u);
    }
    const uint32_t x = level_permille + 160u;
    return (uint16_t)((x * x * x + 11909u) / 23818u); /* 1160^3 / 65535, x^3 < 2^32 */
}

uint16_t color_level_shown(uint16_t level_permille, uint16_t floor_permille)
{
    if (level_permille <= 10u) {
        return floor_permille;
    }
    if (level_permille >= 1000u) {
        return 1000u;
    }
    /* (level - 10) * (1000 - floor) < 990 * 1000: no overflow. */
    const uint32_t span = 1000u - floor_permille;
    return (uint16_t)(floor_permille + ((uint32_t)(level_permille - 10u) * span + 495u) / 990u);
}
