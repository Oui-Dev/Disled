<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  Sharing the colors by a code. "Send" shows the code of this computer and
  copies it; "Receive" reads the code the user pastes into its field, never
  the clipboard. A code that reads opens the preview of the import.
-->
<script setup lang="ts">
import { computedAsync } from '@vueuse/core';
import { computed, ref, shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Palette } from '@/bindings/Palette';
import { useCopy } from '@/composables/useCopy';
import { colorsReadCode, colorsShareCode } from '@/ipc/commands';
import { builtInColors, customColors, cycleWords, useColorsStore } from '@/stores/colors';

const { t } = useI18n();
const colors = useColorsStore();
const { copied, copy } = useCopy();

const open = ref(false);
/** Reads the palette, so that the code follows the colors. */
const code = computedAsync(() => (colors.palette ? colorsShareCode() : ''), '', {
  lazy: true,
});

const text = ref('');
const unreadable = ref(false);
/** What the code holds, once it reads. */
const received = shallowRef<Palette | null>(null);

/** The field is read at every change; an empty one says nothing. */
async function read(pasted: string): Promise<void> {
  text.value = pasted;
  const palette = pasted.trim() ? await colorsReadCode(pasted) : null;
  // A newer text may have come meanwhile.
  if (pasted !== text.value) {
    return;
  }
  unreadable.value = palette === null && pasted.trim() !== '';
  received.value = palette;
}

const groups = computed(() =>
  [
    { title: t('colors.lamp'), colors: builtInColors(received.value) },
    { title: t('colors.mine.title'), colors: customColors(received.value) },
  ].filter((group) => group.colors.length),
);
const order = computed(() => {
  const known = groups.value.flatMap((group) => group.colors);
  return cycleWords(
    (received.value?.cycle ?? []).map((slot) => known.find((c) => c.slot === slot)?.name ?? ''),
  );
});

/** Closes first, so that the page shows a refusal. */
async function importColors(): Promise<void> {
  open.value = false;
  await colors.importCode(text.value);
}

function reset(): void {
  text.value = '';
  unreadable.value = false;
  received.value = null;
}
</script>

<template>
  <UModal
    v-model:open="open"
    :title="received ? t('colors.import.title') : t('colors.share.title')"
    :description="received ? t('colors.import.replaces') : undefined"
    :ui="{ content: 'max-w-110', body: 'pt-0 text-sm sm:pt-0' }"
    @after:leave="reset"
  >
    <UButton
      :label="t('colors.share.title')"
      icon="i-lucide-share-2"
      color="neutral"
      variant="outline"
    />

    <template #body>
      <ErrorAlert class="mb-4" />
      <div v-if="received" class="flex flex-col gap-4">
        <section v-for="group in groups" :key="group.title" class="flex flex-col gap-2">
          <h3 class="text-highlighted text-sm font-semibold">{{ group.title }}</h3>
          <ul class="flex flex-wrap gap-x-4 gap-y-2">
            <li v-for="color in group.colors" :key="color.slot" class="flex items-center gap-2">
              <ColorSwatch :color="color.swatch" class="size-4" />
              {{ color.name }}
            </li>
          </ul>
        </section>
        <section class="flex flex-col gap-2">
          <h3 class="text-highlighted text-sm font-semibold">{{ t('touch.short.title') }}</h3>
          <p>{{ order }}</p>
        </section>
      </div>

      <div v-else class="flex flex-col gap-6">
        <section class="flex flex-col gap-2">
          <h3 class="text-highlighted text-sm font-semibold">{{ t('colors.share.send') }}</h3>
          <p class="text-muted text-xs">{{ t('colors.share.sendHint') }}</p>
          <div class="flex items-center gap-2">
            <p
              class="ring-accented min-w-0 flex-1 truncate rounded-md px-3 py-2 font-mono text-xs ring"
            >
              {{ code }}
            </p>
            <UButton
              :label="copied ? t('common.copied') : t('colors.share.copy')"
              :icon="copied ? 'i-lucide-check' : 'i-lucide-copy'"
              color="neutral"
              variant="outline"
              @click="copy(code)"
            />
          </div>
          <p role="status" class="sr-only">{{ copied ? t('common.copied') : '' }}</p>
        </section>
        <UFormField
          :label="t('colors.share.receive')"
          :error="unreadable && t('colors.share.invalid')"
          :ui="{ label: 'text-highlighted font-semibold', container: 'mt-2', error: 'text-xs' }"
        >
          <UInput
            :model-value="text"
            :placeholder="t('colors.share.placeholder')"
            class="w-full"
            @update:model-value="read(String($event))"
          />
          <!-- Said by screen readers as soon as it shows. -->
          <template #error="{ error }">
            <span role="alert">{{ error }}</span>
          </template>
        </UFormField>
      </div>
    </template>

    <template v-if="received" #footer>
      <UButton :label="t('common.cancel')" color="neutral" variant="outline" @click="reset" />
      <UButton :label="t('colors.import.action')" @click="importColors" />
    </template>
  </UModal>
</template>
