// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useMoment } from '@/composables/useMoment';
import { usePluginTexts } from '@/composables/usePluginTexts';
import { useColorsStore } from '@/stores/colors';
import { useControlStore } from '@/stores/control';
import { useFirmwareStore } from '@/stores/firmware';
import { useLampStore } from '@/stores/lamp';
import { cssOf } from '@/utils/color';
import { PREVIEW_SLOT } from '@/utils/lamp';

interface LampStatus {
  /** A CSS color, null for an unlit lamp. */
  color: string | null;
  name: string;
  reason: string;
  trouble?: boolean;
}

/** What the lamp shows, and why. */
export function useLampStatus() {
  const { t } = useI18n();
  const moment = useMoment();
  const { problem } = usePluginTexts();
  const lamp = useLampStore();
  const control = useControlStore();
  const colors = useColorsStore();
  const firmware = useFirmwareStore();

  return computed<LampStatus>(() => {
    const { state, generation } = lamp;
    const { presence } = lamp.connection;
    if (firmware.lampAway) {
      return {
        color: null,
        name: t('lamp.status.updating.name'),
        reason: t('lamp.status.updating.reason'),
      };
    }
    if (presence === 'not_found' || presence === 'refused') {
      return {
        color: null,
        name: t(`lamp.status.${presence}.name`),
        reason: t(`lamp.status.${presence}.reason`),
      };
    }
    if (generation === 'older' || generation === 'newer') {
      return {
        color: null,
        name: t(`lamp.status.${generation}.name`),
        reason: t(`lamp.status.${generation}.reason`),
      };
    }
    if (!state) {
      return { color: null, name: t('lamp.status.searching'), reason: '' };
    }

    const shown = colors.color(state.color);
    const preview = state.color === PREVIEW_SLOT;
    const name = shown?.name ?? t(preview ? 'lamp.status.preview.name' : 'integrations.ownColor');
    const { integration, status } = control;
    if (!state.on) {
      return {
        color: null,
        name: t('lamp.status.off'),
        reason: integration
          ? t('lamp.status.stillFollows', { integration: integration.name })
          : t('lamp.status.comesBack', { name }),
      };
    }

    const color = shown?.swatch ?? cssOf(state.xy);
    if (preview) {
      return { color, name, reason: t('lamp.status.preview.reason') };
    }
    if (integration?.problem) {
      return { color, name, reason: problem(integration.problem), trouble: true };
    }
    if (integration && status.state) {
      const time = moment(status.state.since);
      return {
        color,
        name: status.state.label,
        reason: t('lamp.status.since', { integration: integration.name, time }),
      };
    }
    if (integration) {
      return {
        color,
        name,
        reason: t('lamp.status.nothing', { integration: integration.name }),
      };
    }
    const back = status.calls.back === null ? undefined : colors.color(status.calls.back);
    if (status.calls.imposed && back) {
      return { color, name, reason: t('lamp.status.call', { name: back.name }) };
    }
    return { color, name, reason: t('lamp.status.manual') };
  });
}
