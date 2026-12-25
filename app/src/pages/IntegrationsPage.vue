<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computedAsync, until } from '@vueuse/core';
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { usePluginTexts } from '@/composables/usePluginTexts';
import { usePluginsStore } from '@/stores/plugins';

const props = defineProps<{
  /** The popup asked for the catalog, whose first plugin is then selected. */
  catalog: boolean;
}>();

const { t } = useI18n();
const plugins = usePluginsStore();
const { reason, catalogError } = usePluginTexts();

/** The folder was read, so an empty list is a true one. */
const read = computedAsync(() => plugins.ready.then(() => true), false);

/** What the catalog has and the folder has not: none before both were read. */
const offers = computed(() =>
  read.value
    ? (plugins.catalog ?? []).filter(
        ({ id }) => !plugins.plugins.some((plugin) => plugin.id === id),
      )
    : [],
);

const selected = ref<string | null>(null);
const installed = computed(() => plugins.plugins.find(({ id }) => id === selected.value));
const offer = computed(() => offers.value.find(({ id }) => id === selected.value));

/** Nothing is selected before the answer to the popup. */
const exploring = ref(false);
async function explore(): Promise<void> {
  const before = selected.value;
  exploring.value = true;
  try {
    await Promise.all([plugins.loadCatalog(), until(read).toBe(true)]);
    if (selected.value === before) {
      selected.value = offers.value[0]?.id ?? before;
    }
  } finally {
    exploring.value = false;
  }
}
watch(
  () => props.catalog,
  (wanted) => {
    if (wanted) {
      return explore();
    }
    if (!plugins.catalog) {
      return plugins.loadCatalog();
    }
  },
  { immediate: true },
);

// The first plugin is selected, and a plugin that left gives its place.
watch(
  [() => plugins.plugins, offers, exploring],
  () => {
    if (!installed.value && !offer.value && !exploring.value) {
      selected.value = plugins.plugins[0]?.id ?? offers.value[0]?.id ?? null;
    }
  },
  { immediate: true },
);

/** Counts the arrivals, so that a new version of the one shown starts its page afresh. */
const arrivals = ref(0);
async function install(id: string): Promise<void> {
  if (await plugins.install(id)) {
    arrivals.value++;
  }
}
async function importPlugin(): Promise<void> {
  const plugin = await plugins.importPlugin();
  if (plugin) {
    selected.value = plugin.id;
    arrivals.value++;
  }
}
</script>

<template>
  <PageLayout :title="t('integrations.title')">
    <template #body>
      <UAlert
        v-if="plugins.importRefused"
        role="alert"
        color="error"
        icon="i-lucide-circle-alert"
        :title="t('integrations.importFailed')"
        :description="reason(plugins.importRefused)"
        :close="{ size: 'sm' }"
        class="mx-7 mb-4.5 w-auto shrink-0"
        @update:open="plugins.importRefused = null"
      />
      <div class="flex min-h-0 flex-1">
        <IntegrationsList v-model="selected" :offers="offers" @import="importPlugin" />
        <section
          tabindex="-1"
          data-resume
          :aria-label="(installed ?? offer)?.name ?? t('integrations.title')"
          class="min-w-0 flex-1 overflow-y-auto px-7 pb-5 outline-none"
        >
          <UAlert
            v-if="plugins.installFailed && plugins.installFailed.id === selected"
            role="alert"
            color="error"
            icon="i-lucide-circle-alert"
            :description="catalogError(plugins.installFailed.error)"
            :close="{ size: 'sm' }"
            class="mb-4.5"
            @update:open="plugins.installFailed = null"
          />
          <IntegrationsDetail
            v-if="installed"
            :key="`${installed.id} ${arrivals}`"
            :plugin="installed"
            @install="install(installed.id)"
          />
          <IntegrationsOffer
            v-else-if="offer"
            :key="offer.id"
            :plugin="offer"
            @install="install(offer.id)"
          />
          <UEmpty
            v-else-if="read && !plugins.plugins.length && !plugins.catalogLoading"
            variant="naked"
            icon="i-lucide-puzzle"
            :title="t('integrations.empty.title')"
            :description="t('integrations.empty.text')"
            class="h-full"
          />
        </section>
      </div>
    </template>
  </PageLayout>
</template>
