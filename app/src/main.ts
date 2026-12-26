// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import ui from '@nuxt/ui/vue-plugin';
import { createPinia } from 'pinia';
import { createApp } from 'vue';
import App from './App.vue';
import { i18n } from './i18n';
import { useColorsStore } from './stores/colors';
import { useControlStore } from './stores/control';
import { useErrorStore } from './stores/errors';
import { useFirmwareStore } from './stores/firmware';
import { useLampStore } from './stores/lamp';
import { useSettingsStore } from './stores/settings';
import { useUpdatesStore } from './stores/updates';
import './assets/css/main.css';

const app = createApp(App).use(createPinia()).use(i18n).use(ui);

// What nobody catches, such as a refused command, shows as the last error of the window.
const errors = useErrorStore();
app.config.errorHandler = (error) => {
  // Vue logs nothing once it has a handler.
  console.error(error);
  errors.reportFailure(error);
};
window.addEventListener('unhandledrejection', ({ reason }) => errors.reportFailure(reason));

// The menu of the browser reloads or prints the page. A field keeps it, to paste.
if (import.meta.env.PROD) {
  window.addEventListener('contextmenu', (event) => {
    if (!(event.target as Element).closest('input, textarea')) {
      event.preventDefault();
    }
  });
}

// The stores first, so that the window opens in its language and color mode, with its lamp.
await Promise.all([
  useSettingsStore().ready,
  useLampStore().ready,
  useControlStore().ready,
  useColorsStore().ready,
  useUpdatesStore().ready,
  useFirmwareStore().ready,
]);
app.mount('#app');
