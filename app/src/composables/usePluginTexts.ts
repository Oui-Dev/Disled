// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { formatTimeAgoIntl } from '@vueuse/core';
import { useI18n } from 'vue-i18n';
import type { CatalogError } from '@/bindings/CatalogError';
import type { PluginView } from '@/bindings/PluginView';
import type { Problem } from '@/bindings/Problem';
import type { Reason } from '@/bindings/Reason';

type Tone = 'error' | 'warning' | 'neutral';

/** Its note asks for a step that no event confirmed yet. */
export function needsLink({ note, linked, status }: PluginView): boolean {
  return !!note && !linked && (status.kind === 'waiting' || status.kind === 'running');
}

/** How the windows word the plugins. */
export function usePluginTexts() {
  const { t, locale } = useI18n();

  /** Why a plugin cannot be read, or an import was refused. */
  function reason(why: Reason): string {
    return t(`integrations.reason.${why.kind}`, why);
  }

  function catalogError(error: CatalogError): string {
    return error.kind === 'unreadable'
      ? t('integrations.catalogError.unreadable', { reason: reason(error.reason) })
      : t(`integrations.catalogError.${error.kind}`, error);
  }

  function problem(what: Problem): string {
    return t(`integrations.problem.${what.kind}`, what);
  }

  /** The line under the name of a plugin in the list. */
  function line(plugin: PluginView, followed: boolean): { text: string; tone: Tone } {
    const { status, update } = plugin;
    switch (status.kind) {
      case 'unreadable': {
        const { kind } = status.reason;
        if (kind !== 'earlier' && kind !== 'later') {
          return { text: t('integrations.line.unreadable'), tone: 'error' };
        }
        return { text: t(`integrations.line.${kind}`), tone: 'warning' };
      }
      case 'failed':
        return { text: t('integrations.line.failed'), tone: 'error' };
      case 'stopped':
      case 'not_found':
      case 'port_taken':
        return { text: t(`integrations.line.${status.kind}`, status), tone: 'warning' };
      case 'other_system':
      case 'new':
      case 'modified':
        return { text: t(`integrations.line.${status.kind}`), tone: 'neutral' };
    }
    const text = needsLink(plugin)
      ? t('integrations.line.finish')
      : update
        ? t('integrations.line.update', { version: update })
        : status.kind === 'off'
          ? t('integrations.line.off')
          : status.kind === 'waiting'
            ? t('integrations.noEvent')
            : t(followed ? 'integrations.line.follows' : 'integrations.line.on');
    return { text, tone: 'neutral' };
  }

  /** What keeps a plugin from working, beyond a choice of the user, and what helps. */
  function trouble(
    { status, update }: PluginView,
    catalogRead: boolean,
  ): { title: string; text: string; tone: Tone } | null {
    switch (status.kind) {
      case 'unreadable': {
        const { reason: why } = status;
        if (why.kind !== 'earlier' && why.kind !== 'later') {
          return { title: t('integrations.trouble.unreadable'), text: reason(why), tone: 'error' };
        }
        if (why.kind === 'later') {
          return {
            title: t('integrations.trouble.later.title'),
            text: t('integrations.trouble.later.text'),
            tone: 'warning',
          };
        }
        const known = update ? 'update' : catalogRead ? 'none' : 'ask';
        return {
          title: t('integrations.trouble.earlier.title'),
          text: t(`integrations.trouble.earlier.${known}`),
          tone: 'warning',
        };
      }
      case 'failed':
      case 'stopped':
        return {
          title: t(`integrations.trouble.${status.kind}`),
          text: status.error
            ? t('integrations.trouble.lastError', { error: status.error })
            : t('integrations.trouble.noError'),
          tone: status.kind === 'failed' ? 'error' : 'warning',
        };
      case 'not_found':
      case 'port_taken':
      case 'other_system':
        return {
          title: t(`integrations.trouble.${status.kind}.title`, status),
          text: t(`integrations.trouble.${status.kind}.text`),
          tone: status.kind === 'other_system' ? 'neutral' : 'warning',
        };
      default:
        return null;
    }
  }

  /** "3 sec. ago", `at` in seconds since 1970. */
  function ago(at: number, now: Date): string {
    // One second at least: an event may be later than `now`, read once a second.
    const before = Math.min(at * 1000, now.getTime() - 1000);
    return formatTimeAgoIntl(
      new Date(before),
      {
        locale: locale.value,
        relativeTimeFormatOptions: { numeric: 'auto', style: 'short' },
        insertSpace: false,
      },
      now,
    );
  }

  return { reason, catalogError, problem, line, trouble, ago };
}
