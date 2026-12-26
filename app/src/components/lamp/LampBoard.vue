<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  The board of the lamp from above, to find BOOT and RESET. In mm from its middle, with every
  part where the 3D model has it (hardware/pcb/connected_status_light.step).
-->
<script setup lang="ts">
import { useI18n } from 'vue-i18n';

const { t } = useI18n();

const BUTTONS = [
  { name: 'BOOT', x: -14.62, y: 1.3, width: 2.9, height: 4.8, label: { x: -25, y: 1.3 } },
  { name: 'RESET', x: -5.46, y: 14.61, width: 4.8, height: 2.9, label: { x: -5.46, y: 22.6 } },
];
const LABEL = { width: 11.6, height: 4.8 };
</script>

<template>
  <svg role="img" viewBox="-31 -19 49 44.2">
    <title>{{ t('lamp.update.board') }}</title>
    <rect x="-17.5" y="-17.5" width="35" height="35" rx="2" fill="var(--ui-color-neutral-700)" />
    <!-- The resistors and the chips, then the capacitors. -->
    <path
      d="M10.5 2.34h1.6v3.2h-1.6zM13.8 2.34h1.6v3.2h-1.6zM7.2-2.87h1.6v3.2h-1.6zM7.2 2.34h1.6v3.2h-1.6zM13.8-2.87h1.6v3.2h-1.6zM10.5-2.87h1.6v3.2h-1.6zM-12.04-6.34h1.62v.81h-1.62zM-12.6 3.38h.81v1.62h-.81zM-.91-15.16h.81v1.62h-.81zM-10.84-9.86h.81v1.62h-.81zM9.95 11.26h.81v1.62h-.81zM14.84 11.26h.81v1.62h-.81zM11.53 11.26h.81v1.62h-.81zM8.23 11.26h.81v1.62h-.81zM-8.15-2.84h.81v1.62h-.81zM13.25 11.26h.81v1.62h-.81zM6.65 11.26h.81v1.62h-.81zM11.03-12.11h.81v1.62h-.81zM-9.56 2.35h5.66v5.66h-5.66zM1.89 6.67h2.9v2.8h-2.9zM13.16 7h2.89v2.5h-2.89zM9.86 7h2.89v2.5h-2.89zM6.55 7h2.89v2.5h-2.89zM-3.43-10.46h2.79v2.88h-2.79z"
      fill="var(--ui-color-neutral-950)"
    />
    <path
      d="M-.01 6.89h1.3v2h-1.3zM2.34 10.29h2v1.3h-2zM-2.75 3.99h1.68v1.68h-1.68zM-7.28 11.66h1.6v.8h-1.6zM-12.87-9.08h.8v1.6h-.8zM-15.13 7.79h.8v1.6h-.8zM-9.42 9.99h.8v1.6h-.8zM-6.64 9.13h1.6v.8h-1.6z"
      fill="var(--ui-color-neutral-500)"
    />
    <!-- The crystal, the light sensor, the connector of the touch, the USB-C socket and the LED. -->
    <g fill="var(--ui-color-neutral-300)">
      <rect x="-13.09" y="7.39" width="2.5" height="3.2" rx="0.3" />
      <rect x="0.71" y="-18.65" width="9.5" height="8.3" rx="1.2" />
    </g>
    <g fill="var(--ui-color-neutral-50)">
      <rect x="-16.6" y="-11.3" width="2.35" height="6.8" rx="0.3" />
      <rect x="-12.21" y="-17.08" width="7.4" height="5.75" rx="0.4" />
      <rect x="-5.45" y="-5.45" width="10.91" height="10.91" rx="0.6" />
    </g>
    <circle r="3.4" fill="var(--ui-color-warning-100)" />

    <g
      v-for="button in BUTTONS"
      :key="button.name"
      :transform="`translate(${button.x} ${button.y})`"
    >
      <circle r="4.3" fill="none" stroke="var(--ui-color-neutral-950)" stroke-width="3.2" />
      <circle r="4.3" fill="none" stroke="var(--ui-color-warning-400)" stroke-width="1.5" />
      <rect
        :x="-button.width / 2"
        :y="-button.height / 2"
        :width="button.width"
        :height="button.height"
        rx="0.5"
        fill="var(--ui-color-neutral-300)"
      />
      <circle r="1.05" fill="var(--ui-color-neutral-800)" />
    </g>
    <g
      v-for="{ name, label } in BUTTONS"
      :key="name"
      :transform="`translate(${label.x} ${label.y})`"
    >
      <rect
        :x="-LABEL.width / 2"
        :y="-LABEL.height / 2"
        :width="LABEL.width"
        :height="LABEL.height"
        rx="1.3"
        class="fill-primary"
      />
      <text
        dy="0.36em"
        text-anchor="middle"
        class="fill-(--ui-text-inverted) text-[2.9px] font-semibold"
      >
        {{ name }}
      </text>
    </g>
  </svg>
</template>
