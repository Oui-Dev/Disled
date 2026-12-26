<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  The question that enables an integration, when it is new or when its files changed.
-->
<script setup lang="ts">
import { nextTick, ref, shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import type { PluginView } from '@/bindings/PluginView';
import { usePluginsStore } from '@/stores/plugins';

const emit = defineEmits<{ remove: [] }>();
const props = defineProps<{ plugin: PluginView; removing: boolean }>();

const { t } = useI18n();
const plugins = usePluginsStore();

/** Stays as the user read it. The backend refuses its fingerprint once the files changed. */
const asked = shallowRef(props.plugin);
const refused = ref(false);

async function approve(): Promise<void> {
  const { id, fingerprint } = asked.value;
  if (fingerprint && (await plugins.approve(id, fingerprint))) {
    return;
  }
  await nextTick();
  asked.value = props.plugin;
  refused.value = true;
}
</script>

<template>
  <section class="bg-elevated flex flex-col gap-3 rounded-lg px-4.5 pt-4 pb-4.5">
    <p v-if="refused" role="alert" class="text-highlighted flex gap-2.5">
      <UIcon name="i-lucide-triangle-alert" class="text-warning mt-0.5 size-4.25 shrink-0" />
      {{ t('integrations.question.refused') }}
    </p>
    <p v-else-if="asked.status.kind === 'modified'">{{ t('integrations.question.changed') }}</p>
    <h3 class="text-highlighted font-semibold">{{ t('integrations.question.can') }}</h3>
    <IntegrationsAbilities :plugin="asked" :command="asked.command" />
    <p class="text-toned text-xs">
      {{ t(asked.reviewed ? 'integrations.question.reviewed' : 'integrations.question.trust') }}
    </p>
    <div class="flex flex-wrap gap-2">
      <UButton
        :label="t('integrations.enable', { name: asked.name })"
        class="max-w-full"
        :ui="{ label: 'whitespace-normal wrap-anywhere text-start' }"
        @click="approve"
      />
      <UButton
        :label="t('integrations.remove')"
        :loading="removing"
        color="neutral"
        variant="ghost"
        @click="emit('remove')"
      />
    </div>
  </section>
</template>
