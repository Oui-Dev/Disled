<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { useNow } from '@vueuse/core';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { CallSettings } from '@/bindings/CallSettings';
import type { ColorMode } from '@/bindings/ColorMode';
import type { Language } from '@/bindings/Language';
import { useCopy } from '@/composables/useCopy';
import { openLink, report } from '@/ipc/commands';
import { useControlStore } from '@/stores/control';
import { useFirmwareStore } from '@/stores/firmware';
import { useSettingsStore } from '@/stores/settings';
import { useUpdatesStore } from '@/stores/updates';

const { t, d, n } = useI18n();
const store = useSettingsStore();
const updates = useUpdatesStore();
const firmware = useFirmwareStore();
const control = useControlStore();
const { copy } = useCopy();

const settings = computed(() => store.settings);

/** Only Windows puts the lamp to sleep without Disled. */
const autostartHint =
  import.meta.env.TAURI_ENV_PLATFORM === 'windows' ? 'common.withoutDisled.windows' : null;

const checking = computed(() => updates.status.checking || firmware.status.checking);
function check(): Promise<unknown> {
  return Promise.all([updates.check(), firmware.check()]);
}

const now = useNow({ interval: 60_000 });
function dayOf(date: Date): string {
  const days =
    (new Date(date).setHours(0, 0, 0, 0) - new Date(now.value).setHours(0, 0, 0, 0)) / 86_400_000;
  return new Intl.RelativeTimeFormat(store.locale, { numeric: 'auto' }).format(
    Math.round(days),
    'day',
  );
}

const checked = computed(() => {
  const { available, error, checked_at } = updates.status;
  if (checking.value) {
    return t('general.check.running');
  }
  // An install that failed has its own alert.
  if (error && !available) {
    return t('general.check.failed', { detail: error });
  }
  if (firmware.status.error) {
    return t('general.check.lampFailed', { detail: firmware.status.error });
  }
  if (checked_at === null) {
    return '';
  }
  const date = new Date(checked_at * 1000);
  return t(available || firmware.updateForLamp ? 'general.check.last' : 'general.check.upToDate', {
    day: dayOf(date),
    time: d(date, 'time'),
  });
});

const callColor = computed({
  get: () => settings.value.calls.color,
  set: (color) => updateCalls({ color }),
});
function updateCalls(patch: Partial<CallSettings>): Promise<void> {
  return store.update({ calls: { ...settings.value.calls, ...patch } });
}

const colorMode = computed({
  get: () => settings.value.color_mode,
  set: (color_mode) => void store.update({ color_mode }),
});
const colorModes = computed<{ value: ColorMode; label: string; icon: string }[]>(() => [
  { value: 'system', label: t('general.appearance.system'), icon: 'i-lucide-monitor' },
  { value: 'light', label: t('general.appearance.light'), icon: 'i-lucide-sun' },
  { value: 'dark', label: t('general.appearance.dark'), icon: 'i-lucide-moon' },
]);

const language = computed({
  get: () => settings.value.language,
  set: (language) => void store.update({ language }),
});
const languages = computed<{ value: Language; label: string }[]>(() => [
  { value: 'system', label: t('general.language.system') },
  { value: 'en', label: 'English' },
  { value: 'fr', label: 'Français' },
]);

async function reportProblem(): Promise<void> {
  await copy(report());
  await openLink('issues');
}
</script>

<template>
  <PageLayout :title="t('general.title')">
    <UAlert
      v-if="updates.status.progress !== null"
      icon="i-lucide-download"
      :title="t('general.update.installing', { version: updates.status.available })"
      :ui="{ description: 'flex items-center gap-3 mt-1.5' }"
    >
      <template #description>
        <UProgress
          :model-value="updates.status.progress"
          size="sm"
          :get-value-label="
            () => t('general.update.installing', { version: updates.status.available })
          "
        />
        <span class="shrink-0 tabular-nums">{{ n(updates.status.progress / 100, 'percent') }}</span>
      </template>
    </UAlert>
    <UAlert
      v-else-if="updates.status.available && updates.status.error"
      role="alert"
      color="error"
      icon="i-lucide-circle-alert"
      :title="t('general.update.failed', { version: updates.status.available })"
      :description="t('errors.backend', { detail: updates.status.error })"
      orientation="horizontal"
      :actions="[{ label: t('general.update.retry'), size: 'md', onClick: updates.install }]"
    />
    <UAlert
      v-else-if="updates.status.available"
      icon="i-lucide-download"
      :title="t('general.update.available', { version: updates.status.available })"
      :description="t(firmware.running ? 'general.update.waits' : 'general.update.restarts')"
      orientation="horizontal"
      :actions="[
        {
          label: t('general.update.install'),
          size: 'md',
          disabled: firmware.running,
          onClick: updates.install,
        },
      ]"
    />

    <UCard>
      <UFormField
        orientation="horizontal"
        :label="t('general.autostart')"
        :description="autostartHint ? t(autostartHint) : undefined"
      >
        <!-- Each switch says its own name: from its label, Reka would keep the former language. -->
        <USwitch
          :model-value="store.autostart"
          :aria-label="t('general.autostart')"
          @update:model-value="store.setAutostart"
        />
      </UFormField>
      <UFormField
        orientation="horizontal"
        :label="t('general.check.daily')"
        :ui="{ description: 'wrap-anywhere' }"
      >
        <template #description>
          <span role="status">{{ checked }}</span>
        </template>
        <UButton
          :label="t('general.check.now')"
          color="neutral"
          variant="outline"
          size="sm"
          @click="check"
        />
        <USwitch
          id="check-updates"
          :model-value="settings.check_updates"
          :aria-label="t('general.check.daily')"
          @update:model-value="store.update({ check_updates: $event })"
        />
      </UFormField>
      <UFormField
        orientation="horizontal"
        :label="t('general.calls.label')"
        :description="
          control.status.calls.available ? t('general.calls.hint') : t('general.calls.unavailable')
        "
      >
        <ColorSelect
          v-model="callColor"
          :disabled="!control.status.calls.available"
          :aria-label="t('general.calls.color')"
        />
        <USwitch
          id="calls"
          :model-value="control.status.calls.available && settings.calls.mic"
          :disabled="!control.status.calls.available"
          :aria-label="t('general.calls.label')"
          @update:model-value="updateCalls({ mic: $event })"
        />
      </UFormField>
    </UCard>

    <UCard>
      <UFormField orientation="horizontal" :label="t('general.appearance.label')">
        <UTabs
          v-model="colorMode"
          :content="false"
          size="sm"
          as="fieldset"
          :aria-label="t('general.appearance.label')"
          :items="colorModes"
        />
      </UFormField>
      <UFormField orientation="horizontal" :label="t('general.language.label')">
        <UTabs
          v-model="language"
          :content="false"
          size="sm"
          as="fieldset"
          :aria-label="t('general.language.label')"
          :items="languages"
        />
      </UFormField>
    </UCard>

    <UCard>
      <div class="flex min-h-13.5 items-center justify-between gap-4 py-2">
        <div>
          <h2 class="text-highlighted font-medium">{{ t('general.help.label') }}</h2>
          <p class="text-muted text-xs">{{ t('general.help.hint') }}</p>
        </div>
        <div class="flex shrink-0 gap-2">
          <UButton
            :label="t('general.help.guide')"
            icon="i-lucide-book-open"
            color="neutral"
            variant="outline"
            size="sm"
            @click="openLink('user_guide')"
          />
          <UButton
            :label="t('general.help.report')"
            icon="i-lucide-message-circle-warning"
            color="neutral"
            variant="outline"
            size="sm"
            loading-auto
            @click="reportProblem"
          />
        </div>
      </div>
    </UCard>
  </PageLayout>
</template>
