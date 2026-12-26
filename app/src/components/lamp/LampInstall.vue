<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  Installs any firmware on offer, even without a lamp in sight, since one may no longer start.
-->
<script setup lang="ts">
import { createReusableTemplate } from '@vueuse/core';
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { openLink } from '@/ipc/commands';
import { useFirmwareStore } from '@/stores/firmware';
import { useLampStore } from '@/stores/lamp';
import { compare } from '@/utils/version';

const { t } = useI18n();
const lamp = useLampStore();
const firmware = useFirmwareStore();

const open = ref(false);
const picked = ref<string>();
const versions = computed(() => firmware.status.versions);
const chosen = computed({
  get: () => picked.value ?? versions.value[0],
  set: (version) => {
    picked.value = version;
  },
});

/** A version and its badges, alike in the list and once chosen. */
const [DefineVersion, Version] = createReusableTemplate<{ version: string }>();

function current(version: string): boolean {
  return lamp.info !== null && compare(version, lamp.info.firmware) === 0;
}

function opened(now: boolean): void {
  if (now) {
    picked.value = undefined;
    void firmware.look();
  }
}

function install(): Promise<void> {
  open.value = false;
  return firmware.install(chosen.value);
}
</script>

<template>
  <UModal
    v-model:open="open"
    :title="t('lamp.install.title')"
    :description="t('lamp.install.text')"
    :close="false"
    :ui="{ content: 'max-w-md', body: 'py-0 sm:py-0' }"
    @update:open="opened"
  >
    <UButton
      :label="lamp.info ? t('lamp.install.open') : t('lamp.install.choose')"
      color="neutral"
      variant="outline"
      size="sm"
    />

    <template #body>
      <DefineVersion v-slot="{ version }">
        <span class="inline-flex items-center gap-2 tabular-nums">
          {{ version }}
          <UBadge
            v-if="version === versions[0]"
            color="success"
            :label="t('lamp.install.recommended')"
          />
          <UBadge v-if="current(version)" color="warning" :label="t('lamp.install.current')" />
        </span>
      </DefineVersion>
      <ErrorAlert class="mb-4" />
      <UFormField v-if="versions.length" :label="t('lamp.install.version')">
        <USelect v-model="chosen" :items="versions" class="w-full">
          <template #default><Version v-if="chosen" :version="chosen" /></template>
          <template #item-label="{ item }"><Version :version="item" /></template>
        </USelect>
      </UFormField>
      <WaitingLine
        v-else-if="firmware.status.checking"
        :text="t('lamp.offer.checking')"
        class="text-sm"
      />
      <p v-else role="alert" class="text-sm wrap-break-word">
        {{
          firmware.status.error
            ? t('lamp.offer.error', { detail: firmware.status.error })
            : t('lamp.offer.none')
        }}
      </p>
    </template>

    <template #footer>
      <UButton
        v-if="chosen"
        :label="t('lamp.install.notes')"
        color="neutral"
        variant="link"
        trailing-icon="i-lucide-external-link"
        class="me-auto px-0"
        @click="openLink({ release_notes: { version: chosen } })"
      />
      <UButton
        :label="t('common.cancel')"
        color="neutral"
        variant="outline"
        @click="open = false"
      />
      <UButton
        v-if="chosen"
        :label="
          current(chosen)
            ? t('lamp.install.reinstall', { version: chosen })
            : t('lamp.install.install', { version: chosen })
        "
        @click="install"
      />
      <UButton v-else :label="t('lamp.look')" @click="firmware.check" />
    </template>
  </UModal>
</template>
