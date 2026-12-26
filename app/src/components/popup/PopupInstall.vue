<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  The button that installs the app update on offer, or looks for one.
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useUpdatesStore } from '@/stores/updates';

const { t, n } = useI18n();
const updates = useUpdatesStore();

const label = computed(() => {
  const { available, progress } = updates.status;
  if (progress !== null) {
    return t('popup.update.installing', { progress: n(progress / 100, 'percent') });
  }
  return available ? t('popup.update.install', { version: available }) : t('popup.update.check');
});
</script>

<template>
  <UButton
    :label="label"
    :loading="updates.status.progress !== null || updates.status.checking"
    size="sm"
    class="tabular-nums"
    @click="updates.status.available ? updates.install() : updates.check()"
  />
</template>
