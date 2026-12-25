<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useLampStatus } from '@/composables/useLampStatus';
import { useColorsStore } from '@/stores/colors';
import { useControlStore } from '@/stores/control';
import { useLampStore } from '@/stores/lamp';
import { useSettingsStore } from '@/stores/settings';

const { t } = useI18n();
const status = useLampStatus();
const lamp = useLampStore();
const control = useControlStore();
const colors = useColorsStore();
const settings = useSettingsStore();

/** The color of a new lamp, green. */
const FIRST_SLOT = 0;

const header = computed(() => {
  const { state } = lamp;
  if (!state) {
    return status.value;
  }
  const green = state.on && state.color === FIRST_SLOT;
  return {
    color: status.value.color,
    name: t('popup.welcome.ready'),
    reason: green ? t('popup.welcome.green', { name: status.value.name }) : status.value.reason,
  };
});

const platform = import.meta.env.TAURI_ENV_PLATFORM ?? 'windows';
const withoutDisled =
  platform === 'windows' ? 'common.withoutDisled.windows' : 'common.withoutDisled.other';

const calls = computed(() => settings.settings.calls);
const callsText = computed(() =>
  control.status.calls.available
    ? t('popup.welcome.calls', { name: colors.color(calls.value.color)?.name })
    : t('popup.calls.unavailable'),
);
</script>

<template>
  <PopupHeader v-bind="header" />

  <div class="bg-elevated mx-4 mb-4 flex gap-3 rounded-lg px-3.5 py-3">
    <ColorSwatch :color="status.color ?? 'var(--ui-color-neutral-400)'" class="mt-px size-4.5" />
    <div class="flex flex-col gap-0.5">
      <p class="text-highlighted font-semibold">
        {{ t(`popup.welcome.place.${platform}.title`) }}
      </p>
      <p class="text-toned text-xs text-pretty">{{ t(`popup.welcome.place.${platform}.text`) }}</p>
    </div>
  </div>

  <UFormField
    orientation="horizontal"
    :label="t('popup.welcome.autostart')"
    :description="t(withoutDisled)"
    class="border-default min-h-15 gap-3 border-t px-4"
  >
    <USwitch
      :model-value="settings.autostart"
      :aria-label="t('popup.welcome.autostart')"
      @update:model-value="settings.setAutostart"
    />
  </UFormField>
  <UFormField
    orientation="horizontal"
    :label="t('popup.calls.change')"
    :description="callsText"
    class="border-default min-h-15 gap-3 border-t px-4"
  >
    <USwitch
      :model-value="control.status.calls.available && calls.mic"
      :disabled="!control.status.calls.available"
      :aria-label="t('popup.calls.change')"
      @update:model-value="settings.update({ calls: { ...calls, mic: $event } })"
    />
  </UFormField>

  <div class="border-default border-t px-4 pt-3.5 pb-4">
    <UButton
      :label="t('popup.welcome.start')"
      block
      class="h-10"
      @click="settings.update({ welcomed: true })"
    />
  </div>
</template>
