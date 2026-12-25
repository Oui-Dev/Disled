<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useConfirm } from '@/composables/useConfirm';
import { usePluginTexts } from '@/composables/usePluginTexts';
import { useDiagnosticsStore } from '@/stores/diagnostics';
import { useLampStore } from '@/stores/lamp';

const { t } = useI18n();
const { ago } = usePluginTexts();
const lamp = useLampStore();
const store = useDiagnosticsStore();
const confirm = useConfirm();

/** The cause of the last restart, and how long ago once the lamp says it. */
const restarted = computed(() => {
  const cause = t(`lamp.restart.cause.${lamp.info?.reset_cause ?? 'unknown'}`);
  if (!store.diagnostics) {
    return cause;
  }
  const now = new Date();
  return `${cause}, ${ago((now.getTime() - store.diagnostics.uptime_ms) / 1000, now)}`;
});

async function restart(): Promise<void> {
  const confirmed = await confirm({
    title: t('lamp.restart.title'),
    description: t('lamp.restart.text'),
    action: t('lamp.restart.action'),
  });
  if (confirmed) {
    await lamp.send({ kind: 'reset' });
  }
}
</script>

<template>
  <section class="flex flex-col gap-2">
    <h2 class="text-highlighted font-semibold">{{ t('lamp.about') }}</h2>
    <UCard>
      <UFormField
        v-if="lamp.generation === 'current'"
        orientation="horizontal"
        :label="t('lamp.restart.last')"
        :description="restarted"
      >
        <UButton
          :label="t('lamp.restart.action')"
          :aria-label="t('lamp.restart.open')"
          color="neutral"
          variant="outline"
          size="sm"
          @click="restart"
        />
      </UFormField>
      <UFormField
        v-if="lamp.info"
        orientation="horizontal"
        :label="t('lamp.firmware.title', { version: lamp.info.firmware_version })"
        :description="
          t('lamp.firmware.serial', { serial: lamp.info.uid.replace(/.{4}(?=.)/g, '$& ') })
        "
      >
        <UBadge
          v-if="lamp.connection.debug_build"
          icon="i-lucide-bug"
          :label="t('lamp.firmware.debug')"
        />
        <LampInstall />
      </UFormField>
      <UFormField
        v-else
        orientation="horizontal"
        :label="t('lamp.firmware.noLamp')"
        :description="t('lamp.firmware.noLampText')"
      >
        <LampInstall />
      </UFormField>
    </UCard>
  </section>
</template>
