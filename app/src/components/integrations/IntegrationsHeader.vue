<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import type { PluginSummary } from '@/bindings/PluginSummary';
import { PLUGIN_ICONS } from '@/utils/pluginIcons';

defineSlots<{ default?(): unknown }>();
defineProps<{
  plugin: PluginSummary;
  /** Its files are those that the Disled project reviewed. */
  reviewed: boolean;
}>();

const { t } = useI18n();
</script>

<template>
  <header class="flex items-center gap-3.5">
    <span
      class="bg-muted border-default flex size-11.5 shrink-0 items-center justify-center rounded-lg border"
    >
      <UIcon :name="PLUGIN_ICONS[plugin.icon]" class="text-highlighted size-5.5" />
    </span>
    <div class="min-w-0 flex-1">
      <h2 class="text-highlighted text-base font-semibold wrap-anywhere">{{ plugin.name }}</h2>
      <p v-if="plugin.version" class="text-muted text-xs">
        {{ t('integrations.meta', { ...plugin }) }}
      </p>
      <p v-if="reviewed" class="text-success flex items-center gap-1 text-xs">
        <UIcon name="i-lucide-shield-check" class="size-3.5 shrink-0" />
        {{ t('integrations.reviewed') }}
      </p>
    </div>
    <slot />
  </header>
</template>
