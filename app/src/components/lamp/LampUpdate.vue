<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useLampStatus } from '@/composables/useLampStatus';
import { openLink } from '@/ipc/commands';
import { useFirmwareStore } from '@/stores/firmware';
import { UPDATE_STEPS, type UpdateView } from '@/utils/flash';

const { view } = defineProps<{ view: UpdateView }>();

const { t } = useI18n();
const firmware = useFirmwareStore();
const lampStatus = useLampStatus();

const flash = computed(() => firmware.status.flash);
const version = computed(() => firmware.status.target ?? '');

const title = computed(() => {
  if (view.screen === 'failed') {
    return t('lamp.update.title.failed');
  }
  const step = view.screen === 'close' ? 'done' : flash.value.step;
  return step === 'idle' ? '' : t(`lamp.update.title.${step}`);
});

const steps = computed(() => {
  const at = UPDATE_STEPS.indexOf(view.step);
  return UPDATE_STEPS.map((name, index) => ({
    name,
    reached: index <= at,
    current: index === at,
    done: index < at,
    stopped: index === at && view.screen === 'failed',
  }));
});

/** In words, since nothing tells how far the flash is. */
const stage = computed(() =>
  t(`lamp.update.stage.${flash.value.step === 'flashing' ? flash.value.stage : 'waiting'}`, {
    version: version.value,
  }),
);

const device = computed(() => {
  switch (flash.value.step) {
    case 'no_permission':
    case 'several_bootloaders':
      return t(`lamp.update.${flash.value.step}`);
    case 'other_chip':
      return t('lamp.update.other_chip', { chip: flash.value.chip });
    default:
      return '';
  }
});

const failure = computed(() => {
  const why = firmware.status.failure;
  if (!why) {
    return null;
  }
  if (why.kind !== 'other') {
    return {
      title: t(`lamp.update.failure.${why.kind}`, why),
      text: t(`lamp.update.failure.${why.kind}Text`),
    };
  }
  // An update that is done has no failure.
  const step = view.step === 'close' ? 'install' : view.step;
  return {
    title: t(`lamp.update.failure.${step}`),
    text: t(`lamp.update.failure.${step}Text`),
    detail: why.detail,
  };
});
</script>

<template>
  <PageLayout :title="title">
    <template #action>
      <span class="text-muted tabular-nums">
        {{
          firmware.status.from
            ? t('lamp.update.versions', { from: firmware.status.from, to: version })
            : t('lamp.firmware.title', { version })
        }}
      </span>
    </template>

    <template #body>
      <!-- Announces each screen, since most come by themselves. -->
      <p role="status" class="sr-only">{{ title }}</p>

      <ol class="mx-7 flex shrink-0 gap-2" :aria-label="t('lamp.update.steps.label')">
        <li
          v-for="step in steps"
          :key="step.name"
          class="flex flex-1 flex-col gap-1.5 text-xs font-medium"
          :aria-current="step.current ? 'step' : undefined"
        >
          <span
            class="h-1 rounded-full"
            :class="step.stopped ? 'bg-error' : step.reached ? 'bg-primary' : 'bg-accented'"
          />
          <span
            class="flex items-center gap-1.5"
            :class="
              step.stopped
                ? 'text-error font-semibold'
                : step.current
                  ? 'text-highlighted font-semibold'
                  : 'text-muted'
            "
          >
            <UIcon v-if="step.stopped" name="i-lucide-x" class="size-3.5" />
            <UIcon v-else-if="step.done" name="i-lucide-check" class="size-3.5" />
            {{ t(`lamp.update.steps.${step.name}`) }}
            <span v-if="step.stopped || step.done" class="sr-only">
              , {{ step.stopped ? t('lamp.update.steps.stopped') : t('lamp.update.steps.done') }}
            </span>
          </span>
        </li>
      </ol>

      <div class="min-h-0 flex-1 overflow-y-auto px-7 pt-5">
        <div v-if="view.screen === 'open'" class="grid grid-cols-2 gap-6 text-center">
          <div class="bg-muted flex flex-col items-center gap-3 rounded-lg px-4.5 pt-4.5 pb-4">
            <LampLifted class="h-47" />
            <p class="text-highlighted text-balance">{{ t('lamp.update.lift') }}</p>
          </div>
          <div class="bg-muted flex flex-col items-center gap-3 rounded-lg px-4.5 pt-4.5 pb-4">
            <LampBoard class="h-47" />
            <i18n-t
              keypath="lamp.update.buttons"
              tag="p"
              scope="global"
              class="text-highlighted text-balance"
            >
              <template #boot><strong>BOOT</strong></template>
              <template #reset><strong>RESET</strong></template>
            </i18n-t>
          </div>
        </div>

        <LampDriver v-else-if="view.screen === 'driver'" />

        <UAlert
          v-else-if="view.screen === 'device'"
          role="alert"
          color="warning"
          icon="i-lucide-triangle-alert"
          :description="device"
          :ui="{ description: 'text-default text-sm' }"
        />

        <div
          v-else-if="view.screen === 'download' || view.screen === 'install'"
          class="flex flex-col gap-3.5 px-15 pt-11"
        >
          <p role="status" class="text-highlighted text-base font-semibold">
            {{ view.screen === 'download' ? t('lamp.update.downloading', { version }) : stage }}
          </p>
          <UProgress size="lg" :get-value-label="() => title" />
          <p class="text-muted">
            {{
              view.screen === 'download' ? t('lamp.update.downloadingText') : t('lamp.update.dark')
            }}
          </p>
        </div>

        <div v-else-if="view.screen === 'close'" class="flex items-center gap-7 px-10 pt-7.5">
          <LampCube :color="lampStatus.color" :size="132" />
          <div class="flex flex-col gap-2.5 text-base">
            <p class="text-highlighted font-semibold">{{ t('lamp.update.done', { version }) }}</p>
            <p>{{ t('lamp.update.doneText') }}</p>
          </div>
        </div>

        <UAlert
          v-else-if="failure"
          role="alert"
          color="error"
          icon="i-lucide-circle-x"
          :title="failure.title"
          :ui="{ description: 'flex flex-col gap-1.5' }"
        >
          <template #description>
            <p class="text-default text-sm">{{ failure.text }}</p>
            <p v-if="failure.detail" class="select-text">{{ failure.detail }}</p>
          </template>
        </UAlert>
      </div>

      <footer class="flex h-18 shrink-0 items-center gap-2 px-7">
        <template v-if="view.screen === 'failed'">
          <UButton
            :label="t('lamp.update.guide')"
            variant="link"
            trailing-icon="i-lucide-external-link"
            class="me-auto px-0"
            @click="openLink('flashing_guide')"
          />
          <UButton
            :label="t('common.close')"
            color="neutral"
            variant="outline"
            @click="firmware.dismiss"
          />
          <UButton :label="t('lamp.update.retry')" @click="firmware.install(version)" />
        </template>
        <template v-else-if="view.screen === 'close'">
          <UButton
            :label="t('lamp.install.notes')"
            variant="link"
            trailing-icon="i-lucide-external-link"
            class="me-auto px-0"
            @click="openLink({ release_notes: { version } })"
          />
          <UButton :label="t('common.close')" @click="firmware.dismiss" />
        </template>
        <template v-else-if="view.step === 'open'">
          <UButton
            :label="t('common.cancel')"
            color="neutral"
            variant="outline"
            class="me-auto"
            @click="firmware.cancel"
          />
          <WaitingLine
            :text="view.screen === 'open' ? t('lamp.update.waiting') : t('lamp.update.resumes')"
          />
        </template>
      </footer>
    </template>
  </PageLayout>
</template>
