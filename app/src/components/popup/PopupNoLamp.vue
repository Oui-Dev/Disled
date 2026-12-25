<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { openLink } from '@/ipc/commands';

const props = defineProps<{ presence: 'not_found' | 'refused' }>();

const { t } = useI18n();

/** The access to the lamp comes with the package of Disled, on Linux only. */
const packaged = import.meta.env.TAURI_ENV_PLATFORM === 'linux';
const hints = computed(() => {
  const { presence } = props;
  const second = presence === 'not_found' || packaged;
  return [
    t(`popup.noLamp.${presence}.first`),
    ...(second ? [t(`popup.noLamp.${presence}.second`)] : []),
  ];
});
</script>

<template>
  <div class="flex flex-col gap-2.5 px-4 pb-4.5">
    <p class="text-highlighted font-medium">{{ t(`popup.noLamp.${presence}.title`) }}</p>
    <ul class="text-toned marker:text-muted flex list-disc flex-col gap-1.5 ps-3.5 text-xs">
      <li v-for="hint in hints" :key="hint">{{ hint }}</li>
      <li>
        <ULink as="button" class="text-highlighted underline" @click="openLink('troubleshooting')">
          {{ t('popup.noLamp.guide') }}
        </ULink>
      </li>
    </ul>
  </div>
</template>
