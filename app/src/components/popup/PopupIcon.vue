<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
defineProps<{
  name: string;
  fill?: string;
}>();
</script>

<template>
  <span
    class="flex size-8 shrink-0 items-center justify-center rounded-md"
    :class="fill ? 'filled' : 'bg-elevated text-highlighted'"
    :style="{ '--fill': fill }"
  >
    <UIcon :name="name" class="size-4" />
  </span>
</template>

<style scoped>
.filled {
  background: var(--fill);
  /* White on a dark fill, black on a light one. */
  color: oklch(from var(--fill) clamp(0, (0.68 - l) * 1000, 1) 0 0);
}
</style>
