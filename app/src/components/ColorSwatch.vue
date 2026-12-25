<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
defineProps<{
  color: string;
}>();
</script>

<template>
  <span
    aria-hidden="true"
    class="border-inverted/15 block shrink-0 rounded-[26%] border"
    :style="{ background: color }"
  />
</template>
