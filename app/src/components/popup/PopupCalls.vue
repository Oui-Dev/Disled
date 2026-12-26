<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { openWindow } from '@/ipc/commands';
import { useColorsStore } from '@/stores/colors';
import { useControlStore } from '@/stores/control';
import { useLampStore } from '@/stores/lamp';
import { useSettingsStore } from '@/stores/settings';

const { t } = useI18n();
const lamp = useLampStore();
const control = useControlStore();
const colors = useColorsStore();
const settings = useSettingsStore();

/** The calls count only while the user chooses the color. */
const paused = computed(() => control.status.mode !== null);
const color = computed(() => colors.color(settings.settings.calls.color));

const on = computed({
  get: () => control.status.calls.available && settings.settings.calls.mic,
  set: (mic) => void settings.update({ calls: { ...settings.settings.calls, mic } }),
});
const text = computed(() => {
  const { available, in_call, imposed } = control.status.calls;
  if (paused.value) {
    return t('popup.calls.pausedText');
  }
  if (!available) {
    return t('popup.calls.unavailable');
  }
  if (!on.value) {
    return t('popup.calls.change');
  }
  if (in_call) {
    return t(imposed ? 'popup.calls.inCall' : 'popup.calls.kept');
  }
  return t('popup.calls.during', { name: color.value?.name });
});
const icon = computed(() => {
  if (paused.value) {
    return 'i-lucide-phone-off';
  }
  return control.status.calls.in_call ? 'i-lucide-phone-call' : 'i-lucide-phone';
});
</script>

<template>
  <div class="border-default flex min-h-13.5 items-center gap-2.5 border-t px-4 py-1.5">
    <button
      type="button"
      class="flex min-w-0 flex-1 items-center gap-2.5 rounded-md text-start focus-visible:outline-3"
      :title="t('popup.calls.open')"
      @click="openWindow('general')"
    >
      <PopupIcon :name="icon" :fill="control.status.calls.in_call ? color?.swatch : undefined" />
      <span class="min-w-0 flex-1 wrap-break-word">
        <span class="text-highlighted block font-semibold">
          {{ t(paused ? 'popup.calls.paused' : 'popup.calls.title') }}
        </span>
        <span class="text-muted block text-xs">{{ text }}</span>
      </span>
    </button>
    <USwitch
      v-if="!paused"
      v-model="on"
      :disabled="!lamp.state || !control.status.calls.available"
      :aria-label="t('popup.calls.change')"
    />
  </div>
</template>
