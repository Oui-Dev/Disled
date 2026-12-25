<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  A correction in percent, more or less than what the lamp does by itself.
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';

const percent = defineModel<number>({ required: true });
defineProps<{ min: number; max: number }>();

const { n } = useI18n();
const text = computed(() => n(percent.value / 100, 'signedPercent'));
</script>

<template>
  <USlider
    v-model="percent"
    :min="min"
    :max="max"
    :step="5"
    :tooltip="{ text }"
    :aria-valuetext="text"
    :ui="{
      track:
        'h-1 overflow-visible bg-(--ui-color-neutral-500) before:absolute before:start-1/2 before:-inset-y-1 before:w-0.5 before:-translate-x-1/2 before:rounded-full before:bg-inherit',
      range: 'bg-transparent',
    }"
  />
</template>
