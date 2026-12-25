<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { openWindow } from '@/ipc/commands';
import { useColorsStore } from '@/stores/colors';
import { useLampStore } from '@/stores/lamp';

const { t } = useI18n();
const lamp = useLampStore();
const colors = useColorsStore();

/** None while the lamp is off, so that a click on any color turns it on. */
const slot = computed({
  get: () => (lamp.state?.on ? lamp.state.color : null),
  set: (chosen) => {
    if (chosen !== null) {
      void lamp.choose({ on: true, slot: chosen });
    }
  },
});
const items = computed(() =>
  [...colors.builtIn, ...colors.custom].map(({ slot: value, name, swatch }) => ({
    value,
    label: name,
    color: swatch,
  })),
);
</script>

<template>
  <ColorTiles
    v-model="slot"
    :label="t('popup.colors.label')"
    :items="items"
    :disabled="!lamp.state"
    class="grid grid-cols-3 gap-2 px-4 pb-4"
  >
    <UButton
      v-if="!colors.full"
      :label="t('popup.colors.new')"
      icon="i-lucide-plus"
      color="neutral"
      variant="outline"
      class="border-(--ui-color-neutral-500) h-15 flex-col justify-center gap-1.5 rounded-lg border border-dashed text-xs ring-0"
      :ui="{ leadingIcon: 'size-5.5' }"
      @click="openWindow('new_color')"
    />
  </ColorTiles>
</template>
