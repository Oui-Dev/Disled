<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  What an integration can do, from its manifest only, never from a text of its own.
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { PluginSummary } from '@/bindings/PluginSummary';

const props = defineProps<{
  plugin: PluginSummary;
  /** The command that it runs, which the catalog does not tell. */
  command?: string | null;
}>();

const { t } = useI18n();

const ABILITIES = [
  { key: 'color', icon: 'i-lucide-palette' },
  { key: 'alert', icon: 'i-lucide-bell' },
  { key: 'lamp', icon: 'i-lucide-eye' },
  { key: 'events', icon: 'i-lucide-radio' },
] as const;
const shown = computed(() => ABILITIES.filter(({ key }) => props.plugin.capabilities[key]));
</script>

<template>
  <ul class="flex flex-col gap-2">
    <li v-if="plugin.capabilities.run" class="flex gap-2.5">
      <UIcon name="i-lucide-triangle-alert" class="text-warning mt-0.5 size-4.25 shrink-0" />
      <i18n-t v-if="command" keypath="integrations.perm.process" tag="span" scope="global">
        <template #command>
          <code
            class="bg-default border-default inline-block rounded-sm border px-1.5 py-px font-mono text-xs wrap-anywhere"
            >{{
              command
            }}</code
          >
        </template>
      </i18n-t>
      <span v-else>{{ t('integrations.perm.run') }}</span>
    </li>
    <li v-for="{ key, icon } in shown" :key="key" class="flex gap-2.5">
      <UIcon :name="icon" class="text-muted mt-0.5 size-4.25 shrink-0" />
      <span class="min-w-0 wrap-anywhere">
        {{ t(`integrations.perm.${key}`, { name: plugin.from ?? '' }) }}
      </span>
    </li>
    <li v-if="!plugin.capabilities.run" class="flex gap-2.5">
      <UIcon name="i-lucide-shield-check" class="text-success mt-0.5 size-4.25 shrink-0" />
      <span>{{ t('integrations.perm.nothingElse') }}</span>
    </li>
  </ul>
</template>
