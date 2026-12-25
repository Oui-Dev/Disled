<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { until } from '@vueuse/core';
import { computed, nextTick, ref, useTemplateRef } from 'vue';
import { useI18n } from 'vue-i18n';
import { useSettingSlider } from '@/composables/useSettingSlider';
import { useColorsStore } from '@/stores/colors';
import { useControlStore } from '@/stores/control';
import { moved } from '@/utils/cycle';
import { TOUCH_SENSITIVITY_MAX, TOUCH_SENSITIVITY_MIN } from '@/utils/lamp';

const { t, n } = useI18n();
const colors = useColorsStore();
const control = useControlStore();

const steps = computed(() => colors.cycle.flatMap((slot) => colors.color(slot) ?? []));
const complete = computed(
  () => steps.value.length === colors.builtIn.length + colors.custom.length,
);

const said = ref('');

function buttonId(action: 'up' | 'down' | 'remove', slot: number | undefined): string {
  return `touch-${action}-${slot}`;
}

function focusFirst(...ids: string[]): void {
  ids
    .map((id) => document.getElementById(id))
    .find((button) => button?.matches(':enabled'))
    ?.focus();
}

/** Waits for the list to show the new order, so that the focus finds its buttons. */
async function save(cycle: number[]): Promise<void> {
  await colors.setCycle(cycle);
  await until(() => colors.cycle).toMatch((now) => now.join() === cycle.join(), { timeout: 1000 });
  await nextTick();
}

/** The focus follows the row. At an end, it goes to the button that still moves it. */
async function move(slot: number, by: -1 | 1): Promise<void> {
  const cycle = moved(colors.cycle, slot, by);
  await save(cycle);
  said.value = t('touch.short.moved', {
    name: colors.color(slot)?.name,
    rank: cycle.indexOf(slot) + 1,
    total: cycle.length,
  });
  const [same, other] = by < 0 ? (['up', 'down'] as const) : (['down', 'up'] as const);
  focusFirst(buttonId(same, slot), buttonId(other, slot));
}

async function remove(slot: number): Promise<void> {
  const at = colors.cycle.indexOf(slot);
  const cycle = colors.cycle.filter((kept) => kept !== slot);
  const name = colors.color(slot)?.name;
  await save(cycle);
  said.value = t('touch.short.removed', { name });
  focusFirst(buttonId('remove', cycle[at] ?? cycle.at(-1)), 'touch-add');
}

async function add(slot: number | null): Promise<void> {
  if (slot === null) {
    return;
  }
  const cycle = [...colors.cycle, slot];
  await save(cycle);
  said.value = t('touch.short.moved', {
    name: colors.color(slot)?.name,
    rank: cycle.length,
    total: cycle.length,
  });
  // The select goes with the last color to add, so the focus moves to that color.
  if (complete.value) {
    focusFirst(buttonId('up', slot));
  }
}

const sensitivity = useSettingSlider('touch_sensitivity');
const slider = useTemplateRef<HTMLElement>('slider');

/** The button goes with the correction, so the focus moves to the slider. */
function reset(): void {
  sensitivity.value = 0;
  slider.value?.querySelector<HTMLElement>('[role=slider]')?.focus();
}
</script>

<template>
  <PageLayout :title="t('touch.title')">
    <UAlert
      v-if="control.integration"
      icon="i-lucide-info"
      :description="t('touch.following', { name: control.integration.name })"
    />

    <section class="flex flex-col gap-3.5">
      <div class="flex flex-col gap-1">
        <h2 class="text-highlighted font-semibold">{{ t('touch.short.title') }}</h2>
        <p class="text-muted">{{ t('touch.short.hint') }}</p>
      </div>
      <UCard>
        <ol class="divide-default divide-y">
          <li v-for="(color, at) in steps" :key="color.slot" class="flex h-11.5 items-center gap-3">
            <span aria-hidden="true" class="text-muted w-3.5 font-semibold tabular-nums">
              {{ at + 1 }}
            </span>
            <ColorSwatch :color="color.swatch" class="size-5.5" />
            <span class="text-highlighted min-w-0 flex-1 truncate font-medium" :title="color.name">
              {{ color.name }}
            </span>
            <div class="flex gap-0.5">
              <UButton
                :id="buttonId('up', color.slot)"
                icon="i-lucide-chevron-up"
                color="neutral"
                variant="ghost"
                class="size-7 justify-center p-0 disabled:opacity-35"
                :disabled="at === 0"
                :aria-label="t('touch.short.up', { name: color.name })"
                @click="move(color.slot, -1)"
              />
              <UButton
                :id="buttonId('down', color.slot)"
                icon="i-lucide-chevron-down"
                color="neutral"
                variant="ghost"
                class="size-7 justify-center p-0 disabled:opacity-35"
                :disabled="at === steps.length - 1"
                :aria-label="t('touch.short.down', { name: color.name })"
                @click="move(color.slot, 1)"
              />
              <UButton
                :id="buttonId('remove', color.slot)"
                icon="i-lucide-x"
                color="neutral"
                variant="ghost"
                class="size-7 justify-center p-0 disabled:opacity-35"
                :disabled="steps.length === 1"
                :title="steps.length === 1 ? t('touch.short.last') : undefined"
                :aria-label="t('touch.short.remove', { name: color.name })"
                @click="remove(color.slot)"
              />
            </div>
          </li>
        </ol>
        <div v-if="!complete" class="flex h-12.5 items-center">
          <ColorSelect
            id="touch-add"
            :model-value="null"
            :except="colors.cycle"
            :placeholder="t('touch.short.add')"
            :aria-label="t('touch.short.add')"
            :ui="{ placeholder: 'text-highlighted font-medium' }"
            @update:model-value="add"
          />
        </div>
      </UCard>
      <p aria-live="polite" class="sr-only">{{ said }}</p>
    </section>

    <section class="flex flex-col gap-1">
      <h2 class="text-highlighted font-semibold">{{ t('touch.long.title') }}</h2>
      <p class="text-muted">{{ t('touch.long.hint') }}</p>
    </section>

    <section class="flex flex-col gap-2">
      <div class="flex h-5 items-center justify-between">
        <h2 class="text-highlighted font-semibold">{{ t('touch.sensitivity.title') }}</h2>
        <div v-if="sensitivity !== 0" class="flex items-center gap-2">
          <span class="text-muted text-xs tabular-nums">
            {{ n(sensitivity / 100, 'signedPercent') }}
          </span>
          <UButton
            :label="t('touch.sensitivity.reset')"
            icon="i-lucide-rotate-ccw"
            color="neutral"
            variant="ghost"
            size="xs"
            @click="reset"
          />
        </div>
      </div>
      <UCard>
        <div class="flex flex-col gap-1.5 py-3.5">
          <div ref="slider" class="text-muted flex items-center gap-3.5 text-xs">
            <span>{{ t('touch.sensitivity.less') }}</span>
            <CorrectionSlider
              v-model="sensitivity"
              :min="TOUCH_SENSITIVITY_MIN"
              :max="TOUCH_SENSITIVITY_MAX"
              :aria-label="t('touch.sensitivity.label')"
              class="flex-1"
            />
            <span>{{ t('touch.sensitivity.more') }}</span>
          </div>
          <p class="text-muted text-xs">{{ t('touch.sensitivity.hint') }}</p>
        </div>
      </UCard>
    </section>

    <p class="text-muted text-xs">{{ t('touch.alone') }}</p>
  </PageLayout>
</template>
