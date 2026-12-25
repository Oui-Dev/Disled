<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script lang="ts">
import type { Telemetry } from '@/bindings/Telemetry';

export interface ChartSeries {
  key: keyof Telemetry;
  label: string;
  /** A theme color or any CSS color. */
  color: string;
}
</script>

<script setup lang="ts">
import { useElementSize } from '@vueuse/core';
import { computed, useTemplateRef } from 'vue';
import { useTelemetryStore } from '@/stores/telemetry';

const props = defineProps<{
  title: string;
  description: string;
  series: ChartSeries[];
  /** The smallest plot, px. */
  minHeight: number;
  /** The values on the axis and in the tooltip, with their unit. */
  format: (value: number) => string;
}>();

const telemetry = useTelemetryStore();

/** The last one is drawn on top. */
const drawn = computed(() => [...props.series].reverse());

// The plot box gets its height from the layout, never from the chart in it.
const { height: boxHeight } = useElementSize(useTemplateRef('box'));
const height = computed(() => Math.max(Math.floor(boxHeight.value), props.minHeight));
</script>

<template>
  <figure class="flex flex-col gap-1">
    <figcaption class="text-muted flex justify-between gap-4 text-xs">
      <span class="text-highlighted font-medium">{{ title }}</span>
      <!-- Ours rather than the chart's, which sits on top, centered. -->
      <span v-if="series.length > 1" class="flex gap-4">
        <span v-for="line in series" :key="line.key" class="flex items-center gap-1.5">
          <span
            aria-hidden="true"
            class="h-0.5 w-3 rounded-full"
            :style="{ background: line.color }"
          />
          {{ line.label }}
        </span>
      </span>
    </figcaption>
    <div ref="box" class="relative flex-1" :style="{ minHeight: `${minHeight}px` }">
      <!-- An animated redraw at each refresh would make the lines pulse. The axis is drawn paler
           than the text color, so muted text would be too pale. -->
      <UChart
        :data="telemetry.history"
        index="uptime"
        :categories="drawn"
        :height="height"
        :x-axis="false"
        :legend="false"
        :transition="false"
        :format="format"
        :aria-label="title"
        :aria-description="description"
        class="text-highlighted absolute inset-0"
      />
    </div>
  </figure>
</template>
