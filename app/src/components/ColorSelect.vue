<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed, useId } from 'vue';
import { useI18n } from 'vue-i18n';
import { type ShownColor, useColorsStore } from '@/stores/colors';

const slot = defineModel<number | null>({ required: true });
const props = defineProps<{
  /** The color of the integration itself, which the model tells as null. */
  own?: string;
  except?: number[];
}>();

/** Stands for null in the list, where null means that nothing is chosen. */
const OWN = 'own';

const { t } = useI18n();
const colors = useColorsStore();
/** Its own, or it would get that of a switch beside it in the row. */
const id = useId();

const items = computed(() => {
  const listed = (group: ShownColor[]) =>
    group
      .filter((color) => !props.except?.includes(color.slot))
      .map((color) => ({ value: color.slot, label: color.name, swatch: color.swatch }));
  return [
    props.own ? [{ value: OWN, label: t('integrations.ownColor'), swatch: props.own }] : [],
    listed(colors.builtIn),
    listed(colors.custom),
  ].filter((group) => group.length);
});

const value = computed({
  get: () => slot.value ?? (props.own ? OWN : null),
  set: (chosen) => {
    slot.value = chosen === OWN ? null : chosen;
  },
});
</script>

<template>
  <USelect :id="id" v-model.nullable="value" :items="items" size="sm">
    <template v-if="value !== null" #leading="{ item }">
      <ColorSwatch v-if="item" :color="item.swatch" class="size-3.5" />
    </template>
    <template #item-leading="{ item }">
      <ColorSwatch :color="item.swatch" class="size-3.5" />
    </template>
  </USelect>
</template>
