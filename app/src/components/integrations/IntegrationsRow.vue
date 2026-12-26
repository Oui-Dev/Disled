<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import type { PluginSummary } from '@/bindings/PluginSummary';
import { PLUGIN_ICONS } from '@/utils/pluginIcons';

const { tone = 'neutral' } = defineProps<{
  plugin: PluginSummary;
  text: string;
  tone?: 'error' | 'warning' | 'neutral';
  selected: boolean;
}>();

const TONES = { error: 'text-error', warning: 'text-warning', neutral: 'text-toned' };
</script>

<template>
  <UButton
    color="neutral"
    variant="ghost"
    block
    class="justify-start gap-2.5 rounded-lg px-2.5 py-2 text-start"
    :class="{ 'bg-elevated font-semibold': selected }"
    :aria-current="selected || undefined"
  >
    <span
      class="bg-muted border-default flex size-9 shrink-0 items-center justify-center rounded-md border"
    >
      <UIcon :name="PLUGIN_ICONS[plugin.icon]" class="size-4.5" />
    </span>
    <span class="min-w-0">
      <span class="text-highlighted block truncate" :title="plugin.name">{{ plugin.name }}</span>
      <span class="block truncate text-xs/4 font-normal" :class="TONES[tone]" :title="text">
        {{ text }}
      </span>
    </span>
  </UButton>
</template>
