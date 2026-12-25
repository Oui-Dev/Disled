<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts" generic="T extends string | number">
import { RadioGroupIndicator, RadioGroupItem, RadioGroupRoot } from 'reka-ui';

defineSlots<{ default?(): unknown }>();
/** Null for none. Without a value, Reka would keep a choice of its own. */
const chosen = defineModel<T | null>({ required: true });
defineProps<{
  label: string;
  items: { value: T; label: string; color: string }[];
  /** The squares alone, their names in their tooltips. */
  bare?: boolean;
  disabled?: boolean;
}>();
</script>

<template>
  <RadioGroupRoot v-model="chosen" :aria-label="label" :disabled="disabled">
    <RadioGroupItem
      v-for="item in items"
      :key="item.value"
      :value="item.value"
      class="data-[state=checked]:ring-inverted relative transition-shadow focus-visible:outline-3 disabled:cursor-not-allowed disabled:opacity-75 data-[state=checked]:ring-2"
      :class="
        bare
          ? 'ring-offset-bg size-7.5 rounded-[26%] ring-offset-2'
          : 'ring-accented text-highlighted flex h-15 min-w-0 flex-col items-center justify-center gap-1.5 rounded-lg px-0.5 text-xs font-medium ring ring-inset data-[state=checked]:font-semibold'
      "
    >
      <ColorSwatch
        :color="item.color"
        :title="item.label"
        :class="bare ? 'size-full' : 'size-5.5'"
      />
      <span :title="item.label" :class="bare ? 'sr-only' : 'max-w-full truncate'">
        {{ item.label }}
      </span>
      <RadioGroupIndicator v-if="!bare" class="absolute inset-e-2 top-1.5 flex">
        <UIcon name="i-lucide-check" class="size-3.5" />
      </RadioGroupIndicator>
    </RadioGroupItem>
    <slot />
  </RadioGroupRoot>
</template>
