/*
 * SPDX-License-Identifier: GPL-3.0-or-later
 * SPDX-FileCopyrightText: 2026 The Disled contributors
 * Additional permission under GNU GPL version 3 section 7: see LICENSING.md.
 */
#include "bsp_power.h"

#include "bsp_time.h"
#include "ch32.h"

/* A few milliseconds at 8 MHz: the crystal starts in about 2 ms. */
#define START_TIMEOUT_LOOPS 0x8000u

/* 8 MHz x 18, from the crystal or from the internal oscillator. */
#define PLL_HZ 144000000u

/* On the internal oscillator: from reset until bsp_init() starts the
 * crystal, and in suspend. */
static volatile bool s_slow = true;

static bool wait_for(const volatile uint32_t *reg, uint32_t mask, uint32_t value)
{
    for (uint32_t i = 0; i < START_TIMEOUT_LOOPS; i++) {
        if ((*reg & mask) == value) {
            return true;
        }
    }
    return false;
}

static bool on_crystal(void)
{
    return (RCC->CFGR0 & (RCC_SWS | RCC_PLLSRC)) == (RCC_SWS_PLL | RCC_PLLSRC_HSE);
}

/* Back on the internal oscillator, which never stops, then the PLL and the
 * crystal off. The PLL settings stay in CFGR0 for the way back. */
static void stop_pll(void)
{
    RCC->CFGR0 = (RCC->CFGR0 & ~RCC_SW) | RCC_SW_HSI;
    (void)wait_for(&RCC->CFGR0, RCC_SWS, RCC_SWS_HSI);
    RCC->CTLR &= ~(RCC_PLLON | RCC_HSEON);
}

void bsp_power_slow_clock(void)
{
    if (s_slow) {
        return;
    }
    __disable_irq();
    stop_pll();
    /* 8 MHz / 8: the core and the buses run at 1 MHz (APB1 at 250 kHz). */
    RCC->CFGR0 = (RCC->CFGR0 & ~RCC_HPRE) | RCC_HPRE_DIV8;
    SystemCoreClock = HSI_VALUE / 8u;
    bsp_time_core_clock_changed();
    s_slow = true;
    __enable_irq();
}

bool bsp_power_full_clock_from_isr(void)
{
    if (!s_slow) {
        return on_crystal();
    }
    /* Full speed internal oscillator first, so that the waits below are
     * short and the time base stays right if the PLL fails. */
    RCC->CFGR0 = (RCC->CFGR0 & ~RCC_HPRE) | RCC_HPRE_DIV1;
    SystemCoreClock = HSI_VALUE;
    bsp_time_core_clock_changed();
    /* Cleared even if the crystal fails below, so that the next interrupt
     * does not wait for it again: bsp_power_full_clock() retries it. */
    s_slow = false;

    /* The source of the PLL changes only while the PLL is off, as here. */
    RCC->CTLR |= RCC_HSEON;
    const bool crystal = wait_for(&RCC->CTLR, RCC_HSERDY, RCC_HSERDY);
    if (crystal) {
        RCC->CFGR0 |= RCC_PLLSRC_HSE;
    } else {
        /* The internal oscillator undivided, as SetSysClockTo144_HSI() of the SDK does. */
        RCC->CTLR &= ~RCC_HSEON;
        EXTEN->EXTEN_CTR |= EXTEN_PLL_HSI_PRE;
        RCC->CFGR0 &= ~RCC_PLLSRC;
    }
    RCC->CTLR |= RCC_PLLON;
    bool ok = wait_for(&RCC->CTLR, RCC_PLLRDY, RCC_PLLRDY);
    if (ok) {
        RCC->CFGR0 = (RCC->CFGR0 & ~RCC_SW) | RCC_SW_PLL;
        ok = wait_for(&RCC->CFGR0, RCC_SWS, RCC_SWS_PLL);
    }
    if (!ok) {
        /* The core stays at 8 MHz, as SystemCoreClock says. */
        stop_pll();
        return false;
    }
    SystemCoreClock = PLL_HZ;
    bsp_time_core_clock_changed();
    return crystal;
}

bool bsp_power_full_clock(void)
{
    __disable_irq();
    /* A crystal that failed in the wake-up interrupt gets another try:
     * without USB, which needs it, no suspend would come to retry. */
    if (!on_crystal()) {
        stop_pll();
        s_slow = true;
    }
    const bool crystal = bsp_power_full_clock_from_isr();
    __enable_irq();
    return crystal;
}
