<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors
-->
<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import type { PluginView } from '@/bindings/PluginView';
import { useConfirm } from '@/composables/useConfirm';
import { needsLink, usePluginTexts } from '@/composables/usePluginTexts';
import { usePluginsStore } from '@/stores/plugins';
import { cssOf } from '@/utils/color';

const emit = defineEmits<{ install: [] }>();
const props = defineProps<{ plugin: PluginView }>();

const { t } = useI18n();
const plugins = usePluginsStore();
const confirm = useConfirm();
const { trouble } = usePluginTexts();

const kind = computed(() => props.plugin.status.kind);
/** Approved, with the files that it has now. */
const settled = computed(
  () => !['unreadable', 'other_system', 'new', 'modified'].includes(kind.value),
);
const troubled = computed(() => trouble(props.plugin, plugins.catalog !== null) !== null);
const linking = computed(() => needsLink(props.plugin));
/** The program that the note links to Disled. */
const program = computed(() => props.plugin.from ?? props.plugin.name);

const colors = computed(() =>
  props.plugin.states.map((state) => ({
    id: state.id,
    label: state.label,
    slot: 'slot' in state.color ? state.color.slot : null,
    own: 'xy' in state.default ? cssOf(state.default.xy) : undefined,
  })),
);

const removing = ref(false);
async function remove(): Promise<void> {
  const { id, name } = props.plugin;
  const confirmed = await confirm({
    title: t('integrations.removeConfirm.title', { name }),
    description: t('integrations.removeConfirm.text'),
    action: t('integrations.remove'),
    danger: true,
  });
  if (!confirmed) {
    return;
  }
  removing.value = true;
  try {
    await plugins.remove(id);
  } finally {
    removing.value = false;
  }
}
</script>

<template>
  <div class="flex min-h-full flex-col gap-4.5">
    <IntegrationsHeader :plugin="plugin" :reviewed="plugin.reviewed && settled">
      <USwitch
        v-if="settled"
        :model-value="plugin.enabled"
        :aria-label="t('integrations.enable', { name: plugin.name })"
        @update:model-value="(on: boolean) => plugins.setEnabled(plugin.id, on)"
      />
      <UBadge
        v-else-if="kind === 'new' || kind === 'modified'"
        :label="t(`integrations.question.${kind}`)"
      />
    </IntegrationsHeader>

    <IntegrationsTrouble v-if="troubled" :plugin="plugin" @install="emit('install')" />
    <UAlert
      v-else-if="plugin.update"
      icon="i-lucide-download"
      :title="t('integrations.update.title', { version: plugin.update })"
      :description="t('integrations.update.text')"
      orientation="horizontal"
      :actions="[
        {
          label: t('integrations.update.action'),
          size: 'md',
          loading: plugins.installing === plugin.id,
          disabled: plugins.installing !== null,
          onClick: () => emit('install'),
        },
      ]"
    />

    <section
      v-if="linking && plugin.note"
      class="bg-elevated flex flex-col gap-3.5 rounded-lg px-4.5 pt-4 pb-4.5"
    >
      <h3 class="text-highlighted font-semibold wrap-anywhere">
        {{ t('integrations.steps.title', { name: program }) }}
      </h3>
      <IntegrationsSteps :note="plugin.note" :name="program" :done="false" />
    </section>
    <IntegrationsState v-else-if="settled && !troubled" :plugin="plugin" />

    <p v-if="plugin.description && !linking" class="wrap-anywhere">{{ plugin.description }}</p>

    <IntegrationsQuestion
      v-if="kind === 'new' || kind === 'modified'"
      :plugin="plugin"
      :removing="removing"
      @remove="remove"
    />
    <template v-else>
      <section v-if="settled && colors.length" class="flex flex-col gap-2">
        <h3 class="text-highlighted font-semibold">{{ t('integrations.colors') }}</h3>
        <UCard>
          <UFormField
            v-for="state in colors"
            :key="state.id"
            orientation="horizontal"
            :label="state.label"
          >
            <ColorSelect
              :model-value="state.slot"
              :own="state.own"
              :aria-label="state.label"
              :class="colors.some(({ own }) => own) ? 'w-52' : 'w-44'"
              @update:model-value="(slot) => plugins.setColor(plugin.id, state.id, slot)"
            />
          </UFormField>
        </UCard>
      </section>

      <section v-if="kind !== 'unreadable'" class="flex flex-col gap-2.5">
        <h3 class="text-highlighted font-semibold">{{ t('integrations.can') }}</h3>
        <IntegrationsAbilities :plugin="plugin" :command="plugin.command" />
      </section>

      <footer class="border-default mt-auto flex justify-end gap-2 border-t pt-3">
        <UModal
          v-if="settled && plugin.note && !linking"
          :title="t('integrations.steps.title', { name: program })"
          :ui="{ content: 'divide-y', body: 'flex flex-col gap-3.5 text-sm' }"
        >
          <UButton
            :label="t('integrations.steps.review')"
            icon="i-lucide-book-open"
            size="sm"
            color="neutral"
            variant="ghost"
            class="me-auto"
          />
          <template #body>
            <ErrorAlert />
            <IntegrationsSteps :note="plugin.note" :name="program" :done="plugin.linked" />
          </template>
        </UModal>
        <UButton
          :label="t('integrations.remove')"
          :loading="removing"
          icon="i-lucide-trash-2"
          size="sm"
          color="error"
          variant="ghost"
          @click="remove"
        />
      </footer>
    </template>
  </div>
</template>
