<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  The main counters of the lamp, in words (GET_DIAGNOSTICS). The report has them all.
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useDiagnosticsStore } from '@/stores/diagnostics';

interface Row {
  icon: string;
  label: string;
  /** Empty when all is well. */
  problem: string;
  detail?: string | null;
}

const { t } = useI18n();
const store = useDiagnosticsStore();

const hex = (value: number) => `0x${value.toString(16).padStart(8, '0')}`;

const rows = computed<Row[]>(() => {
  const d = store.diagnostics;
  if (!d) {
    return [];
  }
  const crashes = [
    d.faults && t('lamp.health.crashes', d.faults),
    d.watchdog_resets && t('lamp.health.freezes', d.watchdog_resets),
  ].filter(Boolean);
  return [
    {
      icon: 'i-lucide-sun',
      label: t('lamp.health.light'),
      problem: !d.light_sensor_present
        ? t('lamp.health.lightMissing')
        : d.i2c_errors
          ? t('lamp.health.lightErrors', d.i2c_errors)
          : '',
    },
    {
      icon: 'i-lucide-hand',
      label: t('lamp.health.touch'),
      problem: d.touch_samples_lost ? t('lamp.health.touchLost', d.touch_samples_lost) : '',
    },
    {
      icon: 'i-lucide-heart-pulse',
      label: t('lamp.health.stability'),
      problem: crashes.join(' · '),
      detail:
        d.last_fault
        && t('lamp.health.lastCrash', {
          mcause: hex(d.last_fault.mcause),
          mepc: hex(d.last_fault.mepc),
          mtval: hex(d.last_fault.mtval),
        }),
    },
  ];
});
</script>

<template>
  <section class="flex flex-col gap-2">
    <h2 class="text-highlighted font-semibold">{{ t('lamp.health.title') }}</h2>
    <UCard>
      <WaitingLine v-if="!rows.length" :text="t('lamp.health.reading')" class="h-11.5" />
      <dl v-else class="divide-default divide-y">
        <div v-for="row in rows" :key="row.label" class="flex min-h-11.5 items-center gap-3 py-2">
          <UIcon :name="row.icon" class="text-muted size-4.5 shrink-0" />
          <dt class="text-highlighted font-medium">{{ row.label }}</dt>
          <dd class="ms-auto flex flex-col items-end gap-1 text-end tabular-nums">
            <UBadge
              v-if="row.problem"
              color="warning"
              icon="i-lucide-triangle-alert"
              :label="row.problem"
            />
            <UBadge v-else color="success" icon="i-lucide-check" :label="t('lamp.health.ok')" />
            <span v-if="row.detail" class="text-muted text-xs">{{ row.detail }}</span>
          </dd>
        </div>
      </dl>
    </UCard>
    <p v-if="rows.some((row) => row.problem)" class="text-muted text-xs">
      {{ t('lamp.health.advice') }}
    </p>
  </section>
</template>
