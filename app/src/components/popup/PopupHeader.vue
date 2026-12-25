<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
defineSlots<{ default?(): unknown }>();
defineProps<{
  color: string | null;
  name: string;
  reason: string;
  trouble?: boolean;
}>();
</script>

<template>
  <!-- As tall for one line of text or two, so that nothing below moves. -->
  <header class="flex min-h-20.25 items-center gap-3.5 py-1.5 ps-4.25 pe-4">
    <LampCube :color="color" :size="52" />
    <div role="status" class="min-w-0 flex-1 wrap-break-word">
      <p class="text-highlighted text-lg/6 font-semibold text-balance">{{ name }}</p>
      <p class="text-muted text-[13px]/4.5">
        <UIcon
          v-if="trouble"
          name="i-lucide-triangle-alert"
          class="text-warning me-0.5 inline-block size-3.5 align-text-bottom"
        />
        {{ reason }}
      </p>
    </div>
    <slot />
  </header>
</template>
