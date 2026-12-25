<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed, useTemplateRef } from 'vue';
import { useI18n } from 'vue-i18n';
import { defaultName, type ShownColor, useColorsStore } from '@/stores/colors';

const props = defineProps<{ color: ShownColor }>();

const { t } = useI18n();
const colors = useColorsStore();

const original = computed(() => defaultName(props.color.slot));
const field = useTemplateRef<{ focus: () => void }>('field');

/** The button goes with the name, so the focus moves to the field first. */
async function restore(): Promise<void> {
  field.value?.focus();
  await colors.renameOriginal(props.color.slot, null);
}
</script>

<template>
  <div class="flex flex-1 flex-col items-start gap-3.5">
    <ColorsName ref="field" :color="color" :swatch="color.swatch" class="w-full" />
    <p class="text-muted text-xs">{{ t('colors.fixed') }}</p>
    <UButton
      v-if="color.name !== original"
      :label="t('colors.restore', { name: original })"
      icon="i-lucide-rotate-ccw"
      color="neutral"
      variant="outline"
      @click="restore"
    />
  </div>
</template>
