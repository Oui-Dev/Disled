<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import type { ButtonProps } from '@nuxt/ui';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { PluginView } from '@/bindings/PluginView';
import { usePluginTexts } from '@/composables/usePluginTexts';
import { openLink } from '@/ipc/commands';
import { isOutdated, usePluginsStore } from '@/stores/plugins';

const emit = defineEmits<{ install: [] }>();
const props = defineProps<{ plugin: PluginView }>();

const { t } = useI18n();
const plugins = usePluginsStore();
const { trouble } = usePluginTexts();

const shown = computed(() => trouble(props.plugin, plugins.catalog !== null));

/** What helps, the first one as the main button. */
const actions = computed(() => {
  const { id, status, update } = props.plugin;
  const helps: ButtonProps[] = [];
  if (status.kind === 'failed') {
    helps.push({
      label: t('integrations.trouble.restart'),
      icon: 'i-lucide-rotate-ccw',
      onClick: () => plugins.restart(id),
    });
  }
  if (status.kind === 'not_found') {
    helps.push({
      label: t('integrations.trouble.not_found.action'),
      icon: 'i-lucide-rotate-ccw',
      onClick: plugins.refresh,
    });
  }
  if (status.kind === 'failed' || status.kind === 'stopped') {
    helps.push({
      label: t('integrations.trouble.log'),
      icon: 'i-lucide-file-text',
      onClick: () => openLink({ plugin_log: { id } }),
    });
  }
  if (update) {
    helps.push({
      label: t('integrations.update.actionTo', { version: update }),
      loading: plugins.installing === id,
      disabled: plugins.installing !== null,
      onClick: () => emit('install'),
    });
  } else if (isOutdated(props.plugin) && !plugins.catalog) {
    helps.push({
      label: t('integrations.trouble.earlier.action'),
      loading: plugins.catalogLoading,
      onClick: plugins.loadCatalog,
    });
  }
  if (status.kind === 'unreadable' && !['earlier', 'later'].includes(status.reason.kind)) {
    helps.push({
      label: t('integrations.column.folder'),
      icon: 'i-lucide-folder-open',
      onClick: () => openLink('plugins_folder'),
    });
  }
  return helps.map(
    (help, at): ButtonProps => ({
      size: 'sm',
      ...(at ? { color: 'neutral', variant: 'outline' } : {}),
      ...help,
    }),
  );
});
</script>

<template>
  <UAlert
    v-if="shown"
    role="status"
    :color="shown.tone"
    :icon="shown.tone === 'error' ? 'i-lucide-circle-alert' : 'i-lucide-triangle-alert'"
    :title="shown.title"
    :description="shown.text"
    :actions="actions"
  />
</template>
