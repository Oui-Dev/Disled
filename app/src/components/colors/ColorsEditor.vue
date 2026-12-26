<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  A color of the user. Its name saves by itself, its shade waits for Save.
-->
<script setup lang="ts">
import { computed, nextTick, useTemplateRef } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Xy } from '@/bindings/Xy';
import { useColorDraft } from '@/composables/useColorDraft';
import { useSuggestions } from '@/composables/useSuggestions';
import { type ShownColor, useColorsStore } from '@/stores/colors';
import { useSettingsStore } from '@/stores/settings';
import { cssOf, sameXy } from '@/utils/color';

const emit = defineEmits<{ remove: [] }>();
const props = defineProps<{
  color: ShownColor;
  saved: Xy;
  fresh: boolean;
}>();

const { t } = useI18n();
const colors = useColorsStore();
const settings = useSettingsStore();
const { suggestions } = useSuggestions();
const { xy, changed, cancel } = useColorDraft(() => props.saved);

const suggestion = computed({
  get: () => suggestions.value.find((known) => sameXy(known.xy, xy.value))?.value ?? null,
  set: (chosen) => {
    xy.value = suggestions.value.find((known) => known.value === chosen)?.xy ?? xy.value;
  },
});

const square = useTemplateRef<{ focus: () => void }>('square');
const named = useTemplateRef<{ name: string }>('named');

/** The buttons of the draft go with it, so the focus returns to the square. */
async function finish(end: () => unknown): Promise<void> {
  await end();
  await nextTick();
  square.value?.focus();
}

/** With the name on show, which the palette may not have yet. */
const save = () =>
  finish(() =>
    colors.saveCustom(props.color.slot, named.value?.name ?? props.color.name, xy.value),
  );
</script>

<template>
  <div class="flex flex-1 flex-col gap-3.5">
    <ColorsName ref="named" :color="color" :swatch="cssOf(xy)" :fresh="fresh" />
    <ColorsSquare ref="square" v-model="xy" />
    <ColorTiles
      v-model="suggestion"
      bare
      :label="t('colors.suggestions')"
      :items="suggestions"
      class="flex justify-between"
    />
    <UFormField orientation="horizontal" :label="t('colors.try')" :ui="{ root: 'min-h-0 py-0' }">
      <USwitch
        :model-value="settings.settings.color_preview"
        @update:model-value="settings.update({ color_preview: $event })"
      />
    </UFormField>
    <div v-if="changed" class="flex justify-end gap-2">
      <UButton
        :label="t('common.cancel')"
        color="neutral"
        variant="outline"
        @click="finish(cancel)"
      />
      <UButton :label="t('common.save')" @click="save" />
    </div>
    <UButton
      :label="t('colors.delete.action')"
      icon="i-lucide-trash-2"
      color="error"
      variant="ghost"
      class="mt-auto self-end"
      @click="emit('remove')"
    />
  </div>
</template>
