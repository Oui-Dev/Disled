<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  An integration of the catalog that is not on this computer yet.
-->
<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import type { PluginSummary } from '@/bindings/PluginSummary';
import { openLink } from '@/ipc/commands';
import { usePluginsStore } from '@/stores/plugins';

const emit = defineEmits<{ install: [] }>();
defineProps<{ plugin: PluginSummary }>();

const { t } = useI18n();
const plugins = usePluginsStore();
</script>

<template>
  <div class="flex flex-col gap-4.5">
    <IntegrationsHeader :plugin="plugin" reviewed />
    <p class="wrap-anywhere">{{ plugin.description }}</p>
    <section class="bg-elevated flex flex-col gap-3 rounded-lg px-4.5 pt-4 pb-4.5">
      <h3 class="text-highlighted font-semibold">{{ t('integrations.question.can') }}</h3>
      <IntegrationsAbilities :plugin="plugin" />
      <p v-if="plugin.needs">{{ t('integrations.perm.needs', { program: plugin.needs }) }}</p>
      <div class="flex flex-wrap gap-2">
        <UButton
          :label="t('integrations.offer.install')"
          icon="i-lucide-download"
          :loading="plugins.installing === plugin.id"
          :disabled="plugins.installing !== null"
          @click="emit('install')"
        />
        <UButton
          :label="t('integrations.offer.source')"
          :aria-label="t('integrations.offer.sourceLabel', { name: plugin.name })"
          trailing-icon="i-lucide-external-link"
          color="neutral"
          variant="ghost"
          @click="openLink({ plugin_source: { id: plugin.id } })"
        />
      </div>
    </section>
  </div>
</template>
