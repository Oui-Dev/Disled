<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { PluginSummary } from '@/bindings/PluginSummary';
import { usePluginTexts } from '@/composables/usePluginTexts';
import { openLink } from '@/ipc/commands';
import { useControlStore } from '@/stores/control';
import { usePluginsStore } from '@/stores/plugins';

const selected = defineModel<string | null>({ required: true });
const emit = defineEmits<{ import: [] }>();
const props = defineProps<{ offers: PluginSummary[] }>();

const { t } = useI18n();
const plugins = usePluginsStore();
const control = useControlStore();
const { line, catalogError } = usePluginTexts();

const note = computed(() => {
  if (plugins.catalogError) {
    return catalogError(plugins.catalogError);
  }
  if (!plugins.catalog) {
    return t('integrations.column.loading');
  }
  if (props.offers.length) {
    return '';
  }
  return t(plugins.catalog.length ? 'integrations.column.all' : 'integrations.column.empty');
});
</script>

<template>
  <nav
    :aria-label="t('integrations.title')"
    class="border-default flex w-64 shrink-0 flex-col gap-3 border-e ps-4.5 pe-3 pb-3.5"
  >
    <!-- The scroll would cut the focus rings without this padding. -->
    <div class="-m-1 flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto p-1">
      <section>
        <h2 class="text-muted px-2.5 pb-1 text-xs font-semibold">
          {{ t('integrations.column.installed') }}
        </h2>
        <ul class="flex flex-col gap-0.5">
          <li v-for="plugin in plugins.plugins" :key="plugin.id">
            <IntegrationsRow
              :plugin="plugin"
              v-bind="line(plugin, control.status.mode === plugin.id)"
              :selected="selected === plugin.id"
              @click="selected = plugin.id"
            />
          </li>
        </ul>
        <p v-if="!plugins.plugins.length" class="px-2.5">{{ t('integrations.column.none') }}</p>
      </section>

      <section>
        <div class="flex items-center justify-between ps-2.5 pb-1">
          <h2 class="text-muted text-xs font-semibold">
            {{ t('integrations.column.discover') }}
          </h2>
          <UButton
            icon="i-lucide-refresh-cw"
            loading-icon="i-lucide-refresh-cw"
            :loading="plugins.catalogLoading"
            :aria-label="t('integrations.column.refresh')"
            :title="t('integrations.column.refresh')"
            size="xs"
            color="neutral"
            variant="ghost"
            @click="plugins.loadCatalog()"
          />
        </div>
        <ul class="flex flex-col gap-0.5">
          <li v-for="offer in offers" :key="offer.id">
            <IntegrationsRow
              :plugin="offer"
              :text="offer.description"
              :selected="selected === offer.id"
              @click="selected = offer.id"
            />
          </li>
        </ul>
        <p role="status" class="text-muted px-2.5 text-xs wrap-anywhere">{{ note }}</p>
      </section>
    </div>

    <div class="flex flex-col items-start gap-0.5">
      <UButton
        :label="t('integrations.column.import')"
        :loading="plugins.importing"
        icon="i-lucide-plus"
        size="sm"
        color="neutral"
        variant="ghost"
        @click="emit('import')"
      />
      <UButton
        :label="t('integrations.column.folder')"
        icon="i-lucide-folder-open"
        size="sm"
        color="neutral"
        variant="ghost"
        @click="openLink('plugins_folder')"
      />
    </div>
  </nav>
</template>
