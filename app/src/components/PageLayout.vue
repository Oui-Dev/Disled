<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  A page of the main window, which scrolls as a whole unless it lays out its own `body`.
-->
<script setup lang="ts">
defineSlots<{ default?(): unknown; back?(): unknown; action?(): unknown; body?(): unknown }>();
defineProps<{ title: string }>();
</script>

<template>
  <header class="flex h-19 shrink-0 items-center gap-3 px-7">
    <slot name="back" />
    <h1 tabindex="-1" class="text-highlighted me-auto text-xl/7 font-semibold outline-none">
      {{ title }}
    </h1>
    <slot name="action" />
  </header>
  <ErrorAlert class="mx-7 mb-4.5 w-auto shrink-0" />
  <slot name="body">
    <!-- The scroll must not cut the focus rings, nor shrink the cards. -->
    <div
      class="-mt-2 flex min-h-0 flex-1 flex-col gap-4.5 overflow-y-auto px-7 pt-2 pb-6 *:shrink-0"
    >
      <slot />
    </div>
  </slot>
</template>
