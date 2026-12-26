/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 *
 * Scaling in 32-bit operations: mul_div against 64-bit arithmetic.
 */
#include <unity.h>

#include "mul_div.h"
#include "test_support.h"

/* a * num / den rounded to the nearest, halves up, saturated: in 64 bits. */
static uint32_t reference(uint32_t a, uint32_t num, uint32_t den)
{
    const uint64_t v = ((uint64_t)a * num + den / 2u) / den;
    return (v > UINT32_MAX) ? UINT32_MAX : (uint32_t)v;
}

static void test_matches_64_bit_arithmetic(void)
{
    static const uint32_t edges[][3] = {
        /* Up to the top exactly. */
        { UINT32_MAX, 0xFFFF, 0xFFFF },
        { 65536, 0xFFFF, 1 },
        /* Beyond it, through each part of the sum: the high half of the
         * quotient times num, its low half, then the rounded remainder. */
        { 0x20000, 0xFFFF, 1 },
        { 0x1FFFF, 0xFFFF, 1 },
        { 131075, 0xFFFF, 2 },
    };
    for (size_t i = 0; i < sizeof edges / sizeof edges[0]; i++) {
        const uint32_t *e = edges[i];
        TEST_ASSERT_EQUAL_UINT32(reference(e[0], e[1], e[2]), mul_div(e[0], e[1], e[2]));
    }
    uint32_t state = 1;
    for (uint32_t i = 0; i < 1000000u; i++) {
        /* Any a, often small; num and den within the 16 bits allowed. */
        const uint32_t shift = next_random(&state) % 32u;
        const uint32_t a = next_random(&state) >> shift;
        const uint32_t num = next_random(&state) % 0x10000u;
        const uint32_t den = 1u + next_random(&state) % 0xFFFFu;
        TEST_ASSERT_EQUAL_UINT32(reference(a, num, den), mul_div(a, num, den));
    }
}

int main(void)
{
    UNITY_BEGIN();
    RUN_TEST(test_matches_64_bit_arithmetic);
    return UNITY_END();
}
