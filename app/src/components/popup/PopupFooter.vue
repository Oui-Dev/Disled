<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { openWindow } from '@/ipc/commands';
import { useControlStore } from '@/stores/control';
import { useFirmwareStore } from '@/stores/firmware';
import { useLampStore } from '@/stores/lamp';
import { useUpdatesStore } from '@/stores/updates';

const props = defineProps<{ mode: 'manual' | 'integration' }>();

const { t } = useI18n();
const lamp = useLampStore();
const control = useControlStore();
const updates = useUpdatesStore();
const firmware = useFirmwareStore();

/** The header has the button of a lamp that the app cannot drive. */
const action = computed(() => {
  // The backend refuses any other update meanwhile.
  if (firmware.running) {
    return null;
  }
  if (updates.status.available) {
    return lamp.generation === 'newer' ? null : 'app';
  }
  if (firmware.updateForLamp) {
    return lamp.generation === 'older' ? null : 'lamp';
  }
  // An empty list has its own button.
  return lamp.state && props.mode === 'integration' && control.status.integrations.length
    ? 'add'
    : null;
});
</script>

<template>
  <div
    class="border-default flex min-h-11 flex-wrap items-center justify-between gap-2 border-t px-2.5 py-1.5"
  >
    <UButton
      :label="t('common.settings')"
      icon="i-lucide-settings"
      color="neutral"
      variant="ghost"
      size="sm"
      @click="openWindow('general')"
    />
    <PopupInstall v-if="action === 'app'" icon="i-lucide-download" />
    <UButton
      v-else-if="action === 'lamp'"
      :label="t('popup.update.lamp')"
      size="sm"
      @click="openWindow('lamp')"
    />
    <UButton
      v-else-if="action === 'add'"
      :label="t('popup.integrations.add')"
      icon="i-lucide-plus"
      color="neutral"
      variant="ghost"
      size="sm"
      @click="openWindow('catalog')"
    />
  </div>
</template>
