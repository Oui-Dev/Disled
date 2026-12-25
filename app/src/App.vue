<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  One page for both windows, whose label picks the view.
-->
<script setup lang="ts">
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { useColorMode } from '@vueuse/core';
import { type Component, computed, defineAsyncComponent, watch, watchEffect } from 'vue';
import { nuxtUiLocales, setLocale } from '@/i18n';
import { useSettingsStore } from '@/stores/settings';

/** The windows of src-tauri/src/windows.rs. */
const VIEWS: Record<string, Component> = {
  popup: defineAsyncComponent(() => import('@/views/PopupView.vue')),
  main: defineAsyncComponent(() => import('@/views/MainView.vue')),
};

const view = VIEWS[getCurrentWebviewWindow().label];
const settings = useSettingsStore();

// Nuxt UI follows the `dark` class on <html>, the window frames follow the backend.
const { store: colorMode } = useColorMode();
watchEffect(() => {
  const mode = settings.settings.color_mode;
  colorMode.value = mode === 'system' ? 'auto' : mode;
});
watch(() => settings.locale, setLocale, { immediate: true });
const nuxtUiLocale = computed(() => nuxtUiLocales[settings.locale]);
</script>

<template>
  <UApp :locale="nuxtUiLocale" :toaster="null">
    <component :is="view" />
  </UApp>
</template>
