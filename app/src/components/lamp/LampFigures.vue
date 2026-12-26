<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Telemetry } from '@/bindings/Telemetry';

const { sample } = defineProps<{ sample: Telemetry }>();

const { t, n } = useI18n();

const figures = computed(() => [
  {
    icon: 'i-lucide-pointer',
    color: 'text-(--measure-touch)',
    label: t('lamp.measures.touch'),
    value: t(`lamp.measures.touchState.${sample.touch_state}`),
    detail: t('lamp.measures.drop', {
      value: t('lamp.measures.permille', { value: n(sample.touch_delta_permille) }),
    }),
  },
  {
    icon: 'i-lucide-sun',
    color: 'text-(--measure-light)',
    label: t('lamp.measures.light'),
    value: t('lamp.measures.lux', { value: n(sample.lux_centi / 100, 'decimal') }),
    detail: t('lamp.measures.raw', { value: n(sample.als_raw) }),
  },
  {
    icon: 'i-lucide-zap',
    label: t('lamp.measures.current'),
    value: t('lamp.measures.milliamps', { value: n(sample.led_current_ma_x10 / 10, 'decimal') }),
    detail: t('lamp.measures.limit', { value: n(sample.cap_ma) }),
  },
  {
    icon: 'i-lucide-lightbulb',
    label: t('lamp.measures.level'),
    value: n(sample.level_permille / 1000, 'percent'),
    detail: t('lamp.measures.duty', { duty: sample.duty.join(' / ') }),
  },
]);
</script>

<template>
  <dl class="grid grid-cols-4 gap-3">
    <div
      v-for="figure in figures"
      :key="figure.label"
      class="border-default flex min-w-0 flex-col rounded-lg border px-3.5 py-2.5"
    >
      <dt class="text-muted flex items-center gap-1.5 text-xs">
        <UIcon :name="figure.icon" :class="figure.color" class="size-3.5 shrink-0" />
        {{ figure.label }}
      </dt>
      <!-- Tabular figures, since the values change with every sample. -->
      <dd class="text-highlighted text-lg/7 font-semibold tabular-nums first-letter:uppercase">
        {{ figure.value }}
      </dd>
      <dd class="text-muted truncate text-xs tabular-nums" :title="figure.detail">
        {{ figure.detail }}
      </dd>
    </div>
  </dl>
</template>
