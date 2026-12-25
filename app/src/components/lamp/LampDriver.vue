<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  How to install the driver that Windows needs, with Zadig, whose own words stay in English.
-->
<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { openLink } from '@/ipc/commands';

const { t } = useI18n();
</script>

<template>
  <div class="bg-muted flex flex-col gap-3 rounded-lg px-5 py-4.5">
    <p class="text-highlighted font-semibold">{{ t('lamp.update.driver.intro') }}</p>
    <ol class="marker:text-muted flex list-decimal flex-col gap-2 ps-5">
      <i18n-t keypath="lamp.update.driver.download" tag="li" scope="global">
        <template #zadig>
          <UButton
            label="Zadig"
            variant="link"
            trailing-icon="i-lucide-external-link"
            class="p-0"
            @click="openLink('zadig')"
          />
        </template>
      </i18n-t>
      <i18n-t keypath="lamp.update.driver.options" tag="li" scope="global">
        <template #options><strong>Options</strong></template>
        <template #listAll><strong>List All Devices</strong></template>
      </i18n-t>
      <i18n-t keypath="lamp.update.driver.select" tag="li" scope="global">
        <template #id><strong class="whitespace-nowrap">4348 55E0</strong></template>
        <template #otherId><strong class="whitespace-nowrap">1A86 55E0</strong></template>
      </i18n-t>
      <i18n-t keypath="lamp.update.driver.install" tag="li" scope="global">
        <template #winusb><strong>WinUSB</strong></template>
        <template #install><strong>Install Driver</strong></template>
        <template #replace><strong>Replace Driver</strong></template>
      </i18n-t>
    </ol>
  </div>
</template>
