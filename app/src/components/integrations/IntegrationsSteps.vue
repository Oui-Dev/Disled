<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  The installation note of an integration, as numbered steps.
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { NoteView } from '@/bindings/NoteView';
import { useCopy } from '@/composables/useCopy';

const props = defineProps<{
  note: NoteView;
  /** The program that the user links. */
  name: string;
  done: boolean;
}>();

const { t } = useI18n();
const { copied, copy } = useCopy();

const NUMBER =
  'flex size-6 shrink-0 items-center justify-center rounded-full text-[13px] font-semibold';

/** The paragraphs, cut at their backquotes: every other piece is code. */
const steps = computed(() => {
  const paragraphs = props.note.paragraphs.map((paragraph) => paragraph.split('`'));
  // A block without a word still makes a step.
  return paragraphs.length || !props.note.block ? paragraphs : [[t('integrations.steps.block')]];
});
</script>

<template>
  <ol class="flex flex-col gap-3.5">
    <li v-for="(pieces, step) in steps" :key="step" class="flex gap-3">
      <span :class="NUMBER" class="bg-inverted text-inverted">{{ step + 1 }}</span>
      <div class="flex min-w-0 flex-1 flex-col gap-2 pt-0.5">
        <p>
          <template v-for="(piece, at) in pieces" :key="at">
            <code
              v-if="at % 2"
              class="bg-default border-default rounded-sm border px-1 font-mono text-xs wrap-anywhere"
              >{{
                piece
              }}</code
            >
            <template v-else>{{ piece }}</template>
          </template>
        </p>
        <p v-if="step === 0 && note.block && note.file" class="text-toned text-xs wrap-anywhere">
          {{ t('integrations.steps.blockFor', { file: note.file }) }}
        </p>
        <div v-if="step === 0 && note.block" class="flex items-start gap-2">
          <UTextarea
            :model-value="note.block"
            readonly
            autoresize
            :rows="1"
            :maxrows="10"
            :aria-label="
              note.file
                ? t('integrations.steps.blockFor', { file: note.file })
                : t('integrations.steps.block')
            "
            class="flex-1"
            :ui="{ base: 'font-mono text-[13px]/5' }"
          />
          <UButton
            :icon="copied ? 'i-lucide-check' : 'i-lucide-copy'"
            :aria-label="t('common.copy')"
            :title="t('common.copy')"
            size="lg"
            class="p-2"
            @click="copy(note.block)"
          />
          <span role="status" class="sr-only">{{ copied ? t('common.copied') : '' }}</span>
        </div>
      </div>
    </li>
    <li class="flex gap-3">
      <span :class="NUMBER" class="bg-default ring-accented text-highlighted ring ring-inset">
        {{ steps.length + 1 }}
      </span>
      <p v-if="done" class="flex min-w-0 items-center gap-2">
        <UIcon name="i-lucide-circle-check" class="text-success size-4 shrink-0" />
        <span class="min-w-0 wrap-anywhere">{{ t('integrations.steps.done', { name }) }}</span>
      </p>
      <WaitingLine v-else :text="t('integrations.steps.waiting')" class="text-toned" />
    </li>
  </ol>
  <p v-if="note.block" class="text-toned text-xs wrap-anywhere">
    {{ t('integrations.steps.neverEdits', { name }) }}
  </p>
</template>
