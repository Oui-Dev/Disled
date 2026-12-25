<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useDiagnosticsStore } from '@/stores/diagnostics';
import { useLampStore } from '@/stores/lamp';

const { t, n } = useI18n();
const lamp = useLampStore();
const diagnostics = useDiagnosticsStore();

const RESULTS = {
  pending: { icon: 'i-lucide-circle-dashed', color: 'neutral' },
  passed: { icon: 'i-lucide-check', color: 'success' },
  failed: { icon: 'i-lucide-x', color: 'error' },
} as const;

const checks = computed(() => {
  const r = diagnostics.selfTestResult;
  const check = (label: string, ok?: boolean, detail?: string) => {
    const result = ok === undefined ? 'pending' : ok ? 'passed' : 'failed';
    return { label, detail, text: t(`lamp.test.${result}`), ...RESULTS[result] };
  };
  return [
    check(
      t('lamp.test.light'),
      r?.light_sensor_ok,
      r ? t('lamp.measures.lux', { value: n(r.lux_centi / 100, 'decimal') }) : undefined,
    ),
    check(
      t('lamp.test.idle'),
      r?.touch_idle_ok,
      r ? t('lamp.test.baseline', { value: n(r.touch_baseline) }) : undefined,
    ),
    check(
      t('lamp.test.pressed'),
      r?.touch_pressed,
      r
        ? t('lamp.test.peak', {
            value: t('lamp.measures.permille', { value: n(r.touch_peak_permille) }),
          })
        : undefined,
    ),
  ];
});

const action = computed(() => {
  if (diagnostics.selfTestRunning) {
    return t('lamp.test.running');
  }
  return diagnostics.selfTestResult ? t('lamp.test.again') : t('lamp.test.run');
});
</script>

<template>
  <UModal
    :title="t('lamp.test.title')"
    :description="t('lamp.test.text')"
    :close="false"
    :ui="{ content: 'max-w-md', body: 'py-0 sm:py-0' }"
  >
    <UButton
      :label="t('lamp.test.action')"
      :aria-label="t('lamp.test.open')"
      color="neutral"
      variant="outline"
      size="sm"
      :disabled="!lamp.state"
    />

    <template #body>
      <ul aria-live="polite" class="divide-default divide-y text-sm">
        <li v-for="check in checks" :key="check.label" class="flex h-11 items-center gap-3">
          <span class="text-highlighted font-medium">{{ check.label }}</span>
          <span class="text-muted ms-auto text-xs tabular-nums">{{ check.detail }}</span>
          <UBadge :icon="check.icon" :color="check.color" :label="check.text" />
        </li>
      </ul>
    </template>

    <template #footer="{ close }">
      <UButton :label="t('common.close')" color="neutral" variant="outline" @click="close" />
      <!-- Not disabled while the test runs: it would lose the focus, and the dialog with it. -->
      <UButton
        :label="action"
        :icon="diagnostics.selfTestRunning ? 'i-lucide-loader-circle' : undefined"
        :ui="{ leadingIcon: 'motion-safe:animate-spin' }"
        :aria-disabled="diagnostics.selfTestRunning || undefined"
        :disabled="!lamp.state"
        @click="diagnostics.startSelfTest"
      />
    </template>
  </UModal>
</template>
