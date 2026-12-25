<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import type { NavigationMenuItem } from '@nuxt/ui';
import { getVersion } from '@tauri-apps/api/app';
import { computedAsync, useActiveElement } from '@vueuse/core';
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Page } from '@/bindings/Page';
import { useLampStatus } from '@/composables/useLampStatus';
import { quit } from '@/ipc/commands';
import { on } from '@/ipc/events';
import ColorsPage from '@/pages/ColorsPage.vue';
import GeneralPage from '@/pages/GeneralPage.vue';
import IntegrationsPage from '@/pages/IntegrationsPage.vue';
import LampPage from '@/pages/LampPage.vue';
import TouchPage from '@/pages/TouchPage.vue';
import { useFirmwareStore } from '@/stores/firmware';
import { useLampStore } from '@/stores/lamp';
import { usePluginsStore } from '@/stores/plugins';
import { useUpdatesStore } from '@/stores/updates';

const { t } = useI18n();
const lamp = useLampStore();
const firmware = useFirmwareStore();
const plugins = usePluginsStore();
const updates = useUpdatesStore();
const status = useLampStatus();
const version = computedAsync(() => getVersion(), '');

// A new window finds its page in the hash, and an open one hears of the next ones.
const page = ref((location.hash.slice(1) || 'general') as Page);
void on('window-page', (next) => {
  page.value = next;
});

function item(to: Page, label: string, icon: string, updates = 0): NavigationMenuItem {
  const active =
    page.value === to
    || (to === 'colors' && page.value === 'new_color')
    || (to === 'integrations' && page.value === 'catalog');
  return {
    label,
    icon,
    active,
    badge: updates || undefined,
    class: active ? 'font-semibold before:bg-default before:ring before:ring-accented' : undefined,
    onSelect: () => {
      page.value = to;
    },
  };
}

const items = computed(() => [
  item('general', t('general.title'), 'i-lucide-settings', updates.status.available ? 1 : 0),
  item('colors', t('colors.title'), 'i-lucide-palette'),
  item('touch', t('touch.title'), 'i-lucide-pointer'),
  item('integrations', t('integrations.title'), 'i-lucide-puzzle', plugins.updates),
  item('lamp', t('lamp.title'), 'i-lucide-wrench', firmware.updateForLamp ? 1 : 0),
]);

// A button that leaves the page or gets disabled loses the focus, which goes to the part of the
// page with `data-resume`, or to its title. A dialog keeps the focus by itself.
watch(useActiveElement({ triggerOnRemoval: true }), (_now, before) => {
  requestAnimationFrame(() => {
    const lost = before && (!before.isConnected || before.matches(':disabled'));
    if (
      lost
      && document.activeElement === document.body
      && !document.querySelector('[role=dialog]')
    ) {
      const page = document.querySelector('main');
      const resume = page?.querySelector<HTMLElement>('[data-resume]') ?? page?.querySelector('h1');
      resume?.focus({ preventScroll: true });
    }
  });
});

const withoutDisled =
  import.meta.env.TAURI_ENV_PLATFORM === 'windows'
    ? 'common.withoutDisled.windows'
    : 'common.withoutDisled.other';
</script>

<template>
  <div class="flex h-screen text-sm">
    <div class="bg-muted border-default flex w-53 shrink-0 flex-col border-e px-3 pt-3 pb-3.5">
      <!-- As tall for a name on two lines, so that the menu stays in place. -->
      <div class="mb-3 flex h-14 shrink-0 items-center gap-3 px-2">
        <LampCube :color="status.color" :size="40" />
        <div class="min-w-0">
          <p class="text-highlighted line-clamp-2 font-semibold wrap-anywhere" :title="status.name">
            {{ status.name }}
          </p>
          <p class="text-muted text-xs">
            <template v-if="firmware.lampAway">{{ status.reason }}</template>
            <template v-else>
              {{ lamp.connected ? t('lamp.status.connected') : t('lamp.status.disconnected') }}
            </template>
          </p>
        </div>
      </div>

      <UNavigationMenu
        orientation="vertical"
        :items="items"
        :aria-label="t('common.pages')"
        :ui="{ link: 'text-highlighted h-10 gap-2.5', linkLeadingIcon: 'size-4.5' }"
      >
        <template #item-trailing="{ item: { badge } }">
          <template v-if="badge">
            <UBadge
              color="primary"
              variant="solid"
              :label="String(badge)"
              aria-hidden="true"
              class="min-w-5 justify-center px-1.5"
            />
            <span class="sr-only">{{ t('common.updates', Number(badge)) }}</span>
          </template>
        </template>
      </UNavigationMenu>

      <p class="text-muted mt-auto px-2.5 pb-1 text-xs">{{ t('common.version', { version }) }}</p>
      <UButton
        :label="t('common.quit')"
        icon="i-lucide-log-out"
        color="neutral"
        variant="ghost"
        class="self-start"
        :title="t(withoutDisled)"
        @click="quit"
      />
    </div>

    <main class="flex min-w-0 flex-1 flex-col">
      <GeneralPage v-if="page === 'general'" />
      <ColorsPage
        v-else-if="page === 'colors' || page === 'new_color'"
        :create="page === 'new_color'"
        @created="page = 'colors'"
      />
      <TouchPage v-else-if="page === 'touch'" />
      <LampPage v-else-if="page === 'lamp'" />
      <IntegrationsPage v-else :catalog="page === 'catalog'" />
    </main>
  </div>
</template>
