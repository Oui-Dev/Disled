<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useSettingSlider } from '@/composables/useSettingSlider';
import { useLampStore } from '@/stores/lamp';
import { useSettingsStore } from '@/stores/settings';
import { AUTO_BIAS_MAX, AUTO_BIAS_MIN } from '@/utils/lamp';

const { t, n } = useI18n();
const lamp = useLampStore();
const settings = useSettingsStore();

const correction = useSettingSlider('auto_bias');
const level = useSettingSlider('manual_level');
const levelText = computed(() => n(level.value / 100, 'percent'));

const auto = computed({
  get: () => settings.settings.brightness_mode === 'auto',
  set: (on) => {
    // Keep the brightness the eye sees, by starting the fixed level at the level in use.
    const manual_level = lamp.state?.applied_level ?? level.value;
    void settings.update(
      on ? { brightness_mode: 'auto' } : { brightness_mode: 'manual', manual_level },
    );
  },
});
</script>

<template>
  <div class="border-default flex h-12 items-center gap-2.5 border-t px-4">
    <UIcon name="i-lucide-sun-dim" class="text-muted size-4 shrink-0" />
    <CorrectionSlider
      v-if="auto"
      v-model="correction"
      :min="AUTO_BIAS_MIN"
      :max="AUTO_BIAS_MAX"
      :disabled="!lamp.state"
      :aria-label="t('popup.brightness.correction')"
    />
    <USlider
      v-else
      v-model="level"
      :min="1"
      :disabled="!lamp.state"
      :tooltip="{ text: levelText }"
      :aria-label="t('popup.brightness.level')"
      :aria-valuetext="levelText"
      :ui="{ track: 'h-1' }"
    />
    <UIcon name="i-lucide-sun" class="text-muted size-4.75 shrink-0" />
    <label for="popup-auto" class="text-highlighted ps-1 text-xs font-medium">
      {{ t('popup.brightness.auto') }}
    </label>
    <USwitch
      id="popup-auto"
      v-model="auto"
      :disabled="!lamp.state"
      :aria-label="t('popup.brightness.autoLabel')"
    />
  </div>
</template>
