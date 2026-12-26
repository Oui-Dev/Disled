<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  Why the app does not drive the lamp, or the firmware on offer.
-->
<script setup lang="ts">
import type { AlertProps } from '@nuxt/ui';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { openLink, openWindow } from '@/ipc/commands';
import { useFirmwareStore } from '@/stores/firmware';
import { useLampStore } from '@/stores/lamp';
import { useUpdatesStore } from '@/stores/updates';

const { t } = useI18n();
const lamp = useLampStore();
const firmware = useFirmwareStore();
const updates = useUpdatesStore();

const waiting = computed(
  () => lamp.connection.presence === 'searching' || (lamp.connected && !lamp.generation),
);

function action(label: string, onClick: () => unknown): AlertProps['actions'] {
  return [{ label, size: 'md', onClick: () => void onClick() }];
}

function older(): AlertProps {
  const { versions, checking, error } = firmware.status;
  const alert: AlertProps = {
    color: 'warning',
    icon: 'i-lucide-triangle-alert',
    title: t('lamp.status.older.name'),
  };
  if (versions[0]) {
    return {
      ...alert,
      description: t('lamp.offer.older'),
      actions: action(t('lamp.offer.action'), () => firmware.install(versions[0])),
    };
  }
  return {
    ...alert,
    description: checking
      ? t('lamp.offer.checking')
      : error
        ? t('lamp.offer.error', { detail: error })
        : t('lamp.offer.none'),
    actions: action(t('lamp.look'), firmware.check),
  };
}

const alert = computed<AlertProps | null>(() => {
  const { presence } = lamp.connection;
  if (presence === 'not_found' || presence === 'refused') {
    return {
      icon: presence === 'refused' ? 'i-lucide-triangle-alert' : 'i-lucide-unplug',
      color: presence === 'refused' ? 'warning' : 'neutral',
      title: t(`lamp.status.${presence}.name`),
      description: t(`lamp.status.${presence}.reason`),
      actions: [
        {
          label: t('lamp.guide'),
          color: 'neutral',
          variant: 'outline',
          trailingIcon: 'i-lucide-external-link',
          size: 'sm',
          onClick: () => void openLink('troubleshooting'),
        },
      ],
    };
  }
  if (lamp.generation === 'older') {
    return older();
  }
  if (lamp.generation === 'newer') {
    return {
      color: 'warning',
      icon: 'i-lucide-triangle-alert',
      title: t('lamp.status.newer.name'),
      description: t('lamp.status.newer.reason'),
      actions: action(t('lamp.offer.app'), () => openWindow('general')),
    };
  }
  const version = firmware.updateForLamp;
  if (!version) {
    return null;
  }
  const offer = { icon: 'i-lucide-cpu', title: t('lamp.offer.title', { version }) };
  const app = updates.status.available;
  // A new firmware may need a new app.
  return app
    ? {
        ...offer,
        description: t('lamp.offer.appFirst', { version: app }),
        actions: action(t('lamp.offer.showApp'), () => openWindow('general')),
      }
    : {
        ...offer,
        description: t('lamp.offer.text'),
        actions: action(t('lamp.offer.action'), () => firmware.install(version)),
      };
});
</script>

<template>
  <WaitingLine v-if="waiting" :text="t('lamp.status.searching')" />
  <UAlert v-else-if="alert" v-bind="alert" orientation="horizontal" />
</template>
