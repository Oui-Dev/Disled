// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// The plugins. The backend reads their folder, keeps their approvals and runs
// them (plugins/). The catalog comes from the network, when the integrations open.

import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { open } from '@tauri-apps/plugin-dialog';
import { defineStore } from 'pinia';
import { computed, ref, watch } from 'vue';
import type { CatalogError } from '@/bindings/CatalogError';
import type { PluginSummary } from '@/bindings/PluginSummary';
import type { PluginView } from '@/bindings/PluginView';
import type { Reason } from '@/bindings/Reason';
import {
  pluginApprove,
  pluginInstall,
  pluginRemove,
  pluginRestart,
  pluginSetColor,
  pluginSetEnabled,
  pluginsCatalog,
  pluginsImport,
  pluginsList,
} from '@/ipc/commands';
import { useBackendValue } from '@/ipc/events';
import { useErrorStore } from './errors';

/** Made for an earlier Disled, it waits for its update. */
export function isOutdated({ status }: PluginView): boolean {
  return status.kind === 'unreadable' && status.reason.kind === 'earlier';
}

export const usePluginsStore = defineStore('plugins', () => {
  const errors = useErrorStore();

  const { value: plugins, ready } = useBackendValue('plugins-changed', pluginsList, []);
  const importing = ref(false);
  /** Why the last import was refused, until the next one. */
  const importRefused = ref<Reason | null>(null);

  /** The plugins of the catalog, none until it was read. */
  const catalog = ref<PluginSummary[] | null>(null);
  /** How many plugins have an update, or may have one. */
  const updates = computed(
    () =>
      plugins.value.filter((plugin) => plugin.update || (isOutdated(plugin) && !catalog.value))
        .length,
  );
  /** The catalog is being read. */
  const catalogLoading = ref(false);
  const catalogError = ref<CatalogError | null>(null);
  /** The plugin of the catalog being installed. */
  const installing = ref<string | null>(null);
  const installFailed = ref<{ id: string; error: CatalogError } | null>(null);

  /** Reads the folder again. */
  async function refresh(): Promise<void> {
    plugins.value = await pluginsList();
  }

  // The user may have changed the folder meanwhile.
  void getCurrentWebviewWindow().onFocusChanged(({ payload: focused }) => {
    if (focused) {
      return refresh();
    }
  });

  // The one that failed to install came another way, by a zip file or the folder.
  watch(plugins, (now, before) => {
    const failed = installFailed.value?.id;
    const version = (list: PluginView[]) => list.find(({ id }) => id === failed)?.version;
    if (version(now) !== version(before)) {
      installFailed.value = null;
    }
  });

  /** Lists a plugin that just came, by id as the backend does, since its event may come later. */
  function arrive(plugin: PluginView): PluginView {
    const others = plugins.value.filter(({ id }) => id !== plugin.id);
    plugins.value = [...others, plugin].sort((a, b) => (a.id < b.id ? -1 : 1));
    return plugin;
  }

  /** Reads the catalog again, from the network. */
  async function loadCatalog(): Promise<void> {
    catalogLoading.value = true;
    try {
      catalog.value = await pluginsCatalog();
      catalogError.value = null;
    } catch (error) {
      catalogError.value = error as CatalogError;
    } finally {
      catalogLoading.value = false;
    }
  }

  async function install(id: string): Promise<PluginView | null> {
    installing.value = id;
    installFailed.value = null;
    try {
      return arrive(await pluginInstall(id));
    } catch (error) {
      installFailed.value = { id, error: error as CatalogError };
      return null;
    } finally {
      installing.value = null;
    }
  }

  async function importPlugin(): Promise<PluginView | null> {
    const path = await open({ filters: [{ name: 'Plugin', extensions: ['zip'] }] });
    if (path === null) {
      return null;
    }
    importing.value = true;
    try {
      const imported = await pluginsImport(path);
      importRefused.value = null;
      return arrive(imported);
    } catch (reason) {
      importRefused.value = reason as Reason;
      return null;
    } finally {
      importing.value = false;
    }
  }

  /**
   * Turns a plugin on for the files that the question showed. False when they
   * changed since: the list then has the new ones, to ask again.
   */
  async function approve(id: string, fingerprint: string): Promise<boolean> {
    const approved = await errors.attempt(pluginApprove(id, fingerprint));
    if (!approved) {
      await refresh();
    }
    return approved;
  }

  return {
    plugins,
    ready,
    updates,
    refresh,
    importing,
    importRefused,
    catalog,
    catalogLoading,
    catalogError,
    installing,
    installFailed,
    loadCatalog,
    install,
    importPlugin,
    approve,
    setEnabled: (id: string, enabled: boolean) => errors.attempt(pluginSetEnabled(id, enabled)),
    restart: (id: string) => errors.attempt(pluginRestart(id)),
    setColor: (id: string, state: string, slot: number | null) =>
      errors.attempt(pluginSetColor(id, state, slot)),
    remove: (id: string) => errors.attempt(pluginRemove(id)),
  };
});
