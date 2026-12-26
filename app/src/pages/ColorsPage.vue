<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { until } from '@vueuse/core';
import { computed, nextTick, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useConfirm } from '@/composables/useConfirm';
import { useSuggestions } from '@/composables/useSuggestions';
import { type ShownColor, useColorsStore } from '@/stores/colors';
import { CUSTOM_MAX } from '@/utils/lamp';

const emit = defineEmits<{
  /** The new color is under way, so the popup may ask for another. */
  created: [];
}>();
const props = defineProps<{
  create: boolean;
}>();

const { t } = useI18n();
const colors = useColorsStore();
const confirm = useConfirm();
const { free } = useSuggestions();

const selected = ref<number | null>(null);
const fresh = ref<number | null>(null);
const color = computed(
  () => colors.color(selected.value ?? -1) ?? colors.custom[0] ?? colors.builtIn[0],
);

const groups = computed(() => [
  { title: t('colors.lamp'), colors: colors.builtIn },
  {
    title: t('colors.mine.title'),
    colors: colors.custom,
    count: t('colors.count', { n: colors.custom.length, max: CUSTOM_MAX }),
  },
]);

function select(slot: number): void {
  selected.value = slot;
  fresh.value = null;
}

async function add(): Promise<void> {
  const { label, xy } = free.value;
  const slot = await colors.saveCustom(null, label, xy);
  fresh.value = slot;
  selected.value = slot;
}

async function remove({ slot, name }: ShownColor): Promise<void> {
  const confirmed = await confirm({
    title: t('colors.delete.title', { name }),
    description: t('colors.delete.text'),
    action: t('colors.delete.action'),
    danger: true,
  });
  if (!confirmed) {
    return;
  }
  await colors.remove(slot);
  // The button that asked goes with the color: the focus moves to the next one.
  await until(() => colors.color(slot)).toBeUndefined({ timeout: 1000 });
  await nextTick();
  document.getElementById(rowId(color.value.slot))?.focus();
}

function rowId(slot: number): string {
  return `color-${slot}`;
}

watch(
  () => props.create,
  async (asked) => {
    if (asked) {
      emit('created');
      if (!colors.full) {
        await add();
      }
    }
  },
  { immediate: true },
);
</script>

<template>
  <PageLayout :title="t('colors.title')">
    <template #action>
      <ColorsShare />
    </template>

    <div class="flex flex-1 gap-7">
      <div class="flex min-w-0 flex-1 flex-col gap-5">
        <section v-for="group in groups" :key="group.title" class="flex flex-col gap-2">
          <div class="flex items-center justify-between">
            <h2 class="text-highlighted font-semibold">{{ group.title }}</h2>
            <span class="text-muted text-xs tabular-nums">{{ group.count }}</span>
          </div>
          <UCard v-if="group.colors.length" as="ul" :ui="{ body: 'p-0 sm:p-0' }">
            <li v-for="item in group.colors" :key="item.slot">
              <!-- The focus ring is inside, since the card cuts what comes out of it. -->
              <button
                :id="rowId(item.slot)"
                type="button"
                :aria-current="item.slot === color.slot || undefined"
                class="text-highlighted aria-current:bg-elevated hover:bg-elevated/50 flex h-10.5 w-full items-center gap-3 px-4 text-start font-medium focus-visible:outline-3 focus-visible:-outline-offset-3 aria-current:font-semibold"
                @click="select(item.slot)"
              >
                <ColorSwatch :color="item.swatch" class="size-5.5" />
                <span class="min-w-0 flex-1 truncate" :title="item.name">{{ item.name }}</span>
                <UIcon
                  v-if="item.slot === color.slot"
                  name="i-lucide-chevron-right"
                  class="text-muted size-4"
                />
              </button>
            </li>
          </UCard>
        </section>
        <UButton
          v-if="!colors.full"
          :label="t('colors.new')"
          icon="i-lucide-plus"
          color="neutral"
          variant="outline"
          class="-mt-2 self-start"
          @click="add"
        />
      </div>

      <!-- One editor a color: a draft and its preview end with the selection. -->
      <div class="flex w-79 shrink-0 flex-col">
        <ColorsEditor
          v-if="color.xy"
          :key="color.slot"
          :color="color"
          :saved="color.xy"
          :fresh="color.slot === fresh"
          @remove="remove(color)"
        />
        <ColorsOriginal v-else :key="color.slot" :color="color" />
      </div>
    </div>
  </PageLayout>
</template>
