<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { useNow } from '@vueuse/core';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { PluginView } from '@/bindings/PluginView';
import { usePluginTexts } from '@/composables/usePluginTexts';
import { useControlStore } from '@/stores/control';

const props = defineProps<{ plugin: PluginView }>();

const { t } = useI18n();
const control = useControlStore();
const { ago } = usePluginTexts();
const now = useNow({ interval: 1000 });

const followed = computed(() => control.status.mode === props.plugin.id);
const ignored = computed(
  () => props.plugin.enabled && props.plugin.capabilities.color && !followed.value,
);
const state = computed(() => {
  if (!props.plugin.enabled) {
    return t('integrations.state.off');
  }
  if (followed.value) {
    return t('integrations.state.follows');
  }
  return t(ignored.value ? 'integrations.state.ignores' : 'integrations.state.on');
});
const event = computed(() => {
  const { status } = props.plugin;
  switch (status.kind) {
    case 'heard':
      return t('integrations.state.lastEvent', { ago: ago(status.at, now.value) });
    case 'waiting':
      return t('integrations.state.noEvent');
    default:
      return '';
  }
});
</script>

<template>
  <div class="flex min-h-7 items-center gap-2">
    <span
      class="size-2 shrink-0 rounded-full"
      :class="plugin.enabled && !ignored ? 'bg-success' : 'bg-(--ui-text-muted)'"
    />
    <!-- Only the state is announced, since the age of the event runs. -->
    <p class="text-highlighted flex-1 tabular-nums">
      <span role="status">{{ state }}</span>
      {{ event }}
    </p>
    <UButton
      v-if="ignored"
      :label="t('integrations.state.follow')"
      size="sm"
      color="neutral"
      variant="outline"
      @click="control.setMode(plugin.id)"
    />
  </div>
</template>
