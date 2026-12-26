<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { onKeyStroke } from '@vueuse/core';
import { computed, ref, useTemplateRef } from 'vue';
import { useI18n } from 'vue-i18n';
import { useLampStatus } from '@/composables/useLampStatus';
import { usePopupAutoSize } from '@/composables/usePopupAutoSize';
import { usePopupMode } from '@/composables/usePopupMode';
import { openWindow, popupHide } from '@/ipc/commands';
import { useControlStore } from '@/stores/control';
import { useErrorStore } from '@/stores/errors';
import { useFirmwareStore } from '@/stores/firmware';
import { useLampStore } from '@/stores/lamp';
import { useSettingsStore } from '@/stores/settings';
import { useUpdatesStore } from '@/stores/updates';

const { t } = useI18n();
const lamp = useLampStore();
const control = useControlStore();
const settings = useSettingsStore();
const updates = useUpdatesStore();
const firmware = useFirmwareStore();
const errors = useErrorStore();
const status = useLampStatus();
const { mode, browsing } = usePopupMode();

usePopupAutoSize(useTemplateRef('body'), useTemplateRef('footer'));

/** Each opening starts afresh: no scroll, no focus and no error of the last time. */
const visit = ref(0);
function renew(): void {
  errors.clear();
  browsing.value = false;
  visit.value++;
}
onKeyStroke('Escape', async () => {
  await popupHide();
  renew();
});
// The backend hides the popup when it loses the focus.
void getCurrentWebviewWindow().onFocusChanged(({ payload: focused }) => {
  if (!focused) {
    renew();
  }
});

const on = computed({
  get: () => lamp.state?.on ?? false,
  set: (lit) => void lamp.choose({ on: lit }),
});
const modes = computed(() => [
  {
    value: 'manual',
    label: t('popup.mode.manual'),
    icon: 'i-lucide-hand',
    disabled: !lamp.state,
  },
  {
    value: 'integration',
    label: t('popup.mode.integration'),
    icon: 'i-lucide-puzzle',
    disabled: !lamp.state,
  },
]);

const pausedCalls = computed(() => {
  const { mode: followed, calls } = control.status;
  return followed !== null && calls.available && settings.settings.calls.mic;
});

const absence = computed(() => {
  const { presence } = lamp.connection;
  const absent = presence === 'not_found' || presence === 'refused';
  return absent && !firmware.lampAway ? presence : null;
});
/** The header says it all: the lamp is away for its update, or the app cannot drive it. */
const alone = computed(
  () => firmware.lampAway || lamp.generation === 'older' || lamp.generation === 'newer',
);

/** A check that fails by itself says nothing, unless the lamp waits for a new app. */
const failure = computed(() => {
  const { available, error } = updates.status;
  return available || lamp.generation === 'newer' ? error : null;
});
</script>

<template>
  <!-- On Linux, a window that never showed has no width, so the page takes that of the popup. -->
  <main :key="visit" class="flex min-h-screen flex-col text-sm max-[300px]:w-90">
    <div ref="body">
      <h1 class="sr-only">Disled</h1>
      <PopupWelcome v-if="!settings.settings.welcomed" />
      <template v-else>
        <PopupHeader v-bind="status">
          <UButton
            v-if="firmware.lampAway"
            :label="t('popup.update.follow')"
            size="sm"
            @click="openWindow('lamp')"
          />
          <UButton
            v-else-if="lamp.generation === 'older'"
            :label="t('popup.update.older')"
            size="sm"
            @click="openWindow('lamp')"
          />
          <PopupInstall v-else-if="lamp.generation === 'newer'" />
          <USwitch
            v-else-if="!absence"
            v-model="on"
            :disabled="!lamp.state"
            :aria-label="t('popup.on')"
          />
        </PopupHeader>

        <PopupNoLamp v-if="absence" :presence="absence" />
        <template v-else-if="!alone">
          <!-- The focus alone changes nothing, since the lamp follows the mode at once. -->
          <UTabs
            v-model="mode"
            as="fieldset"
            :items="modes"
            :content="false"
            activation-mode="manual"
            size="sm"
            :aria-label="t('popup.mode.label')"
            class="px-4 pb-3.5"
          />
          <PopupColors v-if="mode === 'manual'" />
          <PopupIntegrations v-else />
          <PopupBrightness />
          <PopupCalls v-if="mode === 'manual' || pausedCalls" />
        </template>
      </template>
    </div>

    <footer ref="footer" class="bg-default sticky bottom-0 mt-auto">
      <ErrorAlert class="mx-4 my-3 w-auto" />
      <UAlert
        v-if="failure"
        role="alert"
        color="error"
        icon="i-lucide-circle-alert"
        orientation="horizontal"
        :title="t(updates.status.available ? 'popup.update.failed' : 'popup.update.checkFailed')"
        :description="failure"
        :actions="[
          {
            label: t('popup.update.retry'),
            onClick: updates.status.available ? updates.install : updates.check,
          },
        ]"
        class="mx-4 my-3 w-auto"
      />
      <PopupFooter v-if="settings.settings.welcomed" :mode="mode" />
    </footer>
  </main>
</template>
