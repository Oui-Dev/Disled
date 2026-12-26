<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { useI18n } from 'vue-i18n';

const emit = defineEmits<{ close: [confirmed: boolean] }>();
defineProps<{
  title: string;
  description: string;
  action: string;
  danger?: boolean;
}>();

const { t } = useI18n();
</script>

<template>
  <UModal :title="title" :description="description" :close="false" :ui="{ content: 'max-w-sm' }">
    <template #footer>
      <UButton
        :label="t('common.cancel')"
        color="neutral"
        variant="outline"
        @click="emit('close', false)"
      />
      <UButton :label="action" :color="danger ? 'error' : 'primary'" @click="emit('close', true)" />
    </template>
  </UModal>
</template>
