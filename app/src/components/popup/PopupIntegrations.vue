<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { RadioGroupIndicator, RadioGroupItem, RadioGroupRoot } from 'reka-ui';
import { computed, useTemplateRef, watchPostEffect } from 'vue';
import { useI18n } from 'vue-i18n';
import { useMoment } from '@/composables/useMoment';
import { usePluginTexts } from '@/composables/usePluginTexts';
import { openWindow } from '@/ipc/commands';
import { useColorsStore } from '@/stores/colors';
import { useControlStore } from '@/stores/control';
import { useLampStore } from '@/stores/lamp';
import { PLUGIN_ICONS } from '@/utils/pluginIcons';

/** The padding of the list, px, for the focus ring of a row. */
const RING = 4;

const { t } = useI18n();
const moment = useMoment();
const { problem } = usePluginTexts();
const lamp = useLampStore();
const control = useControlStore();
const colors = useColorsStore();

const followed = computed({
  get: () => control.status.mode,
  set: (id) => void control.setMode(id),
});
const rows = computed(() =>
  control.status.integrations.map((known) => ({
    id: known.id,
    name: known.name,
    icon: PLUGIN_ICONS[known.icon],
    trouble: known.problem !== null,
    swatch: known.problem || !known.state ? undefined : colors.swatchOf(known.state.color),
    text: known.problem
      ? problem(known.problem)
      : known.state
        ? t('popup.integrations.since', {
            state: known.state.label,
            time: moment(known.state.since),
          })
        : t('popup.integrations.nothing'),
  })),
);

const place = computed(() => rows.value.findIndex(({ id }) => id === followed.value));
// The followed row stays in sight. After a scrollIntoView, Tab would start from the list.
const list = useTemplateRef('list');
watchPostEffect(() => {
  const row = list.value?.querySelectorAll('[role="radio"]')[place.value];
  if (list.value && row) {
    const [inner, outer] = [row.getBoundingClientRect(), list.value.getBoundingClientRect()];
    const above = Math.min(0, inner.top - RING - outer.top);
    const below = Math.max(0, inner.bottom + RING - outer.bottom);
    list.value.scrollTop += above + below;
  }
});
</script>

<template>
  <!-- Scrolls past three rows. The scroll would cut the focus rings without this padding. -->
  <div
    v-if="rows.length"
    ref="list"
    class="-mt-1 mb-2.5 max-h-55.5 scroll-py-1 overflow-y-auto px-4 py-1 [scrollbar-width:thin]"
  >
    <RadioGroupRoot
      v-model="followed"
      :aria-label="t('popup.integrations.label')"
      :disabled="!lamp.state"
      class="flex flex-col gap-2"
    >
      <RadioGroupItem
        v-for="row in rows"
        :key="row.id"
        :value="row.id"
        class="ring-accented data-[state=checked]:ring-inverted flex min-h-13 items-center gap-2.5 rounded-lg py-1.5 ps-2.5 pe-3 text-start ring transition-shadow ring-inset focus-visible:outline-3 disabled:cursor-not-allowed disabled:opacity-75 data-[state=checked]:ring-2"
      >
        <PopupIcon :name="row.icon" />
        <span class="min-w-0 flex-1 wrap-break-word">
          <span class="text-highlighted block font-semibold wrap-anywhere">{{ row.name }}</span>
          <span class="text-muted flex gap-1.5 text-xs">
            <UIcon
              v-if="row.trouble"
              name="i-lucide-triangle-alert"
              class="text-warning mt-0.5 size-3 shrink-0"
            />
            <ColorSwatch v-else-if="row.swatch" :color="row.swatch" class="mt-0.75 size-2.5" />
            <span class="min-w-0 wrap-anywhere">{{ row.text }}</span>
          </span>
        </span>
        <RadioGroupIndicator class="flex">
          <UIcon name="i-lucide-check" class="text-highlighted size-4" />
        </RadioGroupIndicator>
      </RadioGroupItem>
    </RadioGroupRoot>
  </div>

  <UEmpty
    v-else
    variant="naked"
    icon="i-lucide-puzzle"
    :title="t('integrations.empty.title')"
    :description="t('integrations.empty.text')"
    :actions="[
      {
        label: t('popup.integrations.empty.action'),
        size: 'sm',
        onClick: () => void openWindow('integrations'),
      },
    ]"
  />
</template>
