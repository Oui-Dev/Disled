<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { whenever } from '@vueuse/core';
import { computed, onBeforeUnmount, ref, useTemplateRef, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { type ShownColor, useColorsStore } from '@/stores/colors';

const props = defineProps<{
  color: ShownColor;
  swatch: string;
  /** A color just made, whose name waits to be typed over. */
  fresh?: boolean;
}>();

const { t } = useI18n();
const colors = useColorsStore();

const typed = ref<string | null>(null);
const name = computed(() => typed.value?.trim() || props.color.name);
const field = useTemplateRef<{ inputRef: HTMLInputElement | null }>('field');

async function rename(): Promise<void> {
  const { slot, xy } = props.color;
  if (name.value === props.color.name) {
    typed.value = null;
    return;
  }
  try {
    await (xy ? colors.saveCustom(slot, name.value, xy) : colors.renameOriginal(slot, name.value));
  } catch (error) {
    typed.value = null;
    throw error;
  }
}
watch(
  () => props.color.name,
  () => {
    typed.value = null;
  },
);

function focus(): void {
  field.value?.inputRef?.focus();
}

// Not at the mount: the palette may have the new color before the page marks it as fresh.
whenever(
  () => props.fresh && field.value?.inputRef,
  (input) => {
    input.focus();
    input.select();
  },
);
// Another page or a closing window: the field is left first, which saves the name.
const leave = () => field.value?.inputRef?.blur();
const closing = getCurrentWebviewWindow().onCloseRequested(leave);
onBeforeUnmount(async () => {
  leave();
  (await closing)();
});

defineExpose({ focus, name });
</script>

<template>
  <div class="flex items-center gap-3">
    <ColorSwatch :color="swatch" class="size-10" />
    <UFormField
      :label="t('colors.name')"
      class="min-w-0 flex-1"
      :ui="{ label: 'text-muted text-xs', container: 'mt-1' }"
    >
      <!-- The change event comes with Enter, and when the field is left. -->
      <UInput
        ref="field"
        :model-value="typed ?? color.name"
        maxlength="16"
        size="lg"
        class="w-full"
        :ui="{ base: 'font-medium' }"
        @update:model-value="typed = String($event)"
        @change="rename"
      />
    </UFormField>
  </div>
</template>
