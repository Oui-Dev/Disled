<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  The live measurements, for tuning the touch, the light sensor and the heat.
-->
<script setup lang="ts">
import { computed, onUnmounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { useLampStore } from '@/stores/lamp';
import { useTelemetryStore } from '@/stores/telemetry';
import type { ChartSeries } from './LampChart.vue';

const emit = defineEmits<{ back: [] }>();

/** Stream periods offered, ms; 0 stops the stream. */
const PERIODS = [0, 50, 100, 250, 1000];

const { t, n } = useI18n();
const lamp = useLampStore();
const telemetry = useTelemetryStore();

telemetry.shown = true;
onUnmounted(() => {
  telemetry.shown = false;
});

const periods = computed(() =>
  PERIODS.map((ms) => ({
    value: ms,
    label:
      ms === 0
        ? t('lamp.measures.pause')
        : ms < 1000
          ? n(ms, 'milliseconds')
          : n(ms / 1000, 'seconds'),
  })),
);

/** What stands in for the figures and the charts before the first sample. */
const placeholder = computed(() => {
  if (!lamp.connected) {
    return {
      icon: 'i-lucide-unplug',
      title: t('lamp.status.not_found.name'),
      description: t('lamp.measures.noLamp'),
    };
  }
  if (telemetry.periodMs === 0) {
    return {
      icon: 'i-lucide-circle-pause',
      title: t('lamp.measures.paused'),
      description: t('lamp.measures.pausedText'),
    };
  }
  return { loading: true, description: t('lamp.measures.waiting') };
});

// The samples are whole numbers, but the axis of a small range has ticks
// every 0.5, which one decimal at most keeps apart.
const count = (value: number) => n(value, 'tick');
const permille = (value: number) => t('lamp.measures.permille', { value: count(value) });
// In a dim room the ticks of the light fall 0.05 lx apart or closer, which
// one decimal would show twice.
const lux = (centi: number) => t('lamp.measures.lux', { value: n(centi / 100, 'luxTick') });

const charts = computed<
  {
    title: string;
    description: string;
    /** Its share of the height left for the charts, and its smallest plot, px. */
    grow: number;
    minHeight: number;
    series: ChartSeries[];
    format: (value: number) => string;
  }[]
>(() => [
  {
    title: t('lamp.measures.touchChart'),
    description: t('lamp.measures.touchText'),
    grow: 1.4,
    minHeight: 100,
    format: count,
    series: [
      { key: 'touch_value', label: t('lamp.measures.average'), color: 'var(--measure-touch)' },
      { key: 'touch_baseline', label: t('lamp.measures.baseline'), color: 'var(--ui-text-muted)' },
    ],
  },
  {
    title: t('lamp.measures.dropChart'),
    description: t('lamp.measures.dropText'),
    grow: 1,
    minHeight: 70,
    format: permille,
    series: [
      {
        key: 'touch_delta_permille',
        label: t('lamp.measures.dropChart'),
        color: 'var(--measure-touch)',
      },
    ],
  },
  {
    title: t('lamp.measures.lightChart'),
    description: t('lamp.measures.lightText'),
    grow: 1,
    minHeight: 70,
    format: lux,
    series: [{ key: 'lux_centi', label: t('lamp.measures.light'), color: 'var(--measure-light)' }],
  },
]);
</script>

<template>
  <PageLayout :title="t('lamp.measures.title')">
    <template #back>
      <UButton
        icon="i-lucide-arrow-left"
        color="neutral"
        variant="ghost"
        class="-ms-2"
        :aria-label="t('lamp.measures.back')"
        :title="t('lamp.measures.back')"
        @click="emit('back')"
      />
    </template>
    <template #action>
      <USelect
        :model-value="telemetry.periodMs"
        :items="periods"
        :disabled="!lamp.state"
        :aria-label="t('lamp.measures.period')"
        :title="t('lamp.measures.period')"
        icon="i-lucide-timer"
        class="w-36"
        @update:model-value="telemetry.setPeriod($event)"
      />
    </template>

    <template #body>
      <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-7 pb-4">
        <template v-if="telemetry.latest">
          <LampFigures :sample="telemetry.latest" />
          <!-- The charts share the height left; below their minimum, the page scrolls. -->
          <LampChart
            v-for="chart in charts"
            :key="chart.title"
            :title="chart.title"
            :description="chart.description"
            :min-height="chart.minHeight"
            :series="chart.series"
            :format="chart.format"
            class="basis-0"
            :style="{ flexGrow: chart.grow }"
          />
        </template>
        <UEmpty v-else v-bind="placeholder" variant="naked" class="flex-1" />
      </div>

      <!-- The recording, at hand whatever the scroll. -->
      <footer class="border-default flex h-14 shrink-0 items-center gap-3 border-t px-7">
        <!-- One button, so that it keeps the focus. -->
        <UButton
          :label="telemetry.recording ? t('lamp.measures.stop') : t('lamp.measures.record')"
          :icon="telemetry.recording ? 'i-lucide-square' : 'i-lucide-circle-dot'"
          :color="telemetry.recording ? 'error' : 'neutral'"
          :variant="telemetry.recording ? 'solid' : 'outline'"
          :disabled="!telemetry.recording && (!telemetry.latest || telemetry.periodMs === 0)"
          @click="telemetry.recording ? telemetry.stopRecording() : telemetry.startRecording()"
        />
        <span
          v-if="telemetry.recording || telemetry.recordedRows"
          class="text-muted text-xs tabular-nums"
        >
          {{ t('lamp.measures.rows', telemetry.recordedRows) }}
        </span>
        <UButton
          :label="t('lamp.measures.export')"
          icon="i-lucide-file-down"
          color="neutral"
          variant="outline"
          class="ms-auto"
          :disabled="telemetry.recording || telemetry.recordedRows === 0"
          @click="telemetry.exportRecording(t('lamp.measures.saveTitle'))"
        />
      </footer>
    </template>
  </PageLayout>
</template>
