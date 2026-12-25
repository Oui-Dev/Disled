<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { onUnmounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useCopy } from '@/composables/useCopy';
import { report } from '@/ipc/commands';
import { on } from '@/ipc/events';
import { useDiagnosticsStore } from '@/stores/diagnostics';
import { useFirmwareStore } from '@/stores/firmware';
import { useLampStore } from '@/stores/lamp';
import { useTelemetryStore } from '@/stores/telemetry';

const { t } = useI18n();
const lamp = useLampStore();
const firmware = useFirmwareStore();
const diagnostics = useDiagnosticsStore();
const telemetry = useTelemetryStore();
const { copied, copy } = useCopy();

// Someone who comes back during a recording finds it at once, unless an update waits.
const measuring = ref(telemetry.recording && !firmware.updateForLamp);
// The popup sends here for an update, which the measurements would hide.
const unlisten = on('window-page', () => {
  measuring.value = false;
});

diagnostics.shown = true;
// An older lamp needs a firmware on offer, even with the daily check off.
watch(
  () => lamp.generation === 'older',
  (older) => older && firmware.look(),
  { immediate: true },
);

onUnmounted(async () => {
  diagnostics.shown = false;
  // An update that is done closes with the page. One that failed waits for the user.
  if (firmware.view?.screen === 'close') {
    void firmware.dismiss();
  }
  (await unlisten)();
});
</script>

<template>
  <LampUpdate v-if="firmware.view" :view="firmware.view" />
  <LampMeasures v-else-if="measuring" @back="measuring = false" />
  <PageLayout v-else :title="t('lamp.title')">
    <LampBanner />

    <LampHealth v-if="lamp.generation === 'current'" />

    <section class="flex flex-col gap-2">
      <h2 class="text-highlighted font-semibold">{{ t('lamp.tools') }}</h2>
      <UCard>
        <template v-if="lamp.generation === 'current'">
          <UFormField
            orientation="horizontal"
            :label="t('lamp.test.title')"
            :description="t('lamp.test.hint')"
          >
            <LampSelfTest />
          </UFormField>
          <UFormField
            orientation="horizontal"
            :label="t('lamp.measures.title')"
            :description="t('lamp.measures.hint')"
          >
            <UBadge
              v-if="telemetry.recording"
              icon="i-lucide-circle-dot"
              :label="t('lamp.measures.recording')"
              :ui="{ leadingIcon: 'text-error' }"
            />
            <UButton
              :label="t('lamp.measures.action')"
              :aria-label="t('lamp.measures.open')"
              color="neutral"
              variant="outline"
              size="sm"
              @click="measuring = true"
            />
          </UFormField>
        </template>
        <UFormField
          orientation="horizontal"
          :label="t('lamp.report.title')"
          :description="t('lamp.report.hint')"
        >
          <UButton
            :label="copied ? t('common.copied') : t('common.copy')"
            :aria-label="copied ? t('lamp.report.copied') : t('lamp.report.copy')"
            color="neutral"
            variant="outline"
            size="sm"
            @click="copy(report())"
          />
          <span role="status" class="sr-only">{{ copied ? t('lamp.report.copied') : '' }}</span>
        </UFormField>
      </UCard>
    </section>

    <LampAbout />
  </PageLayout>
</template>
