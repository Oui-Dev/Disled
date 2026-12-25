// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import VueI18nPlugin from '@intlify/unplugin-vue-i18n/vite';
import ui from '@nuxt/ui/vite';
import vue from '@vitejs/plugin-vue';
import { fontless } from 'fontless';
import { defineConfig } from 'vite';

// https://vite.dev/config/
export default defineConfig({
  plugins: [
    vue(),
    ui({
      // Each window picks its view from its label, so there is no router.
      router: false,
      // The components of Nuxt UI and of src/components are auto-imported, a
      // file name starting with its folder: lamp/LampBoard.vue is <LampBoard>.
      autoImport: false,
      components: {
        dts: 'src/components.d.ts',
        directoryAsNamespace: true,
        collapseSamePrefixes: true,
      },
      // Only the themes of the Nuxt UI components in use reach the CSS. They
      // are detected when Vite starts: restart `tauri dev` after using a Nuxt
      // UI component for the first time.
      experimental: { componentDetection: true },
      ui: {
        colors: { neutral: 'zinc', warning: 'amber' },
        alert: {
          slots: {
            root: 'gap-3 px-3.5 py-2.5',
            title: 'text-highlighted font-semibold',
            description: 'text-toned text-xs wrap-break-word opacity-100',
            icon: 'size-4.5',
          },
          defaultVariants: { color: 'neutral', variant: 'subtle' },
        },
        badge: {
          variants: { size: { md: { base: 'rounded-full py-0.5', leadingIcon: 'size-3' } } },
          defaultVariants: { color: 'neutral', variant: 'subtle' },
        },
        button: {
          variants: { size: { md: { leadingIcon: 'size-4', trailingIcon: 'size-4' } } },
        },
        card: { slots: { body: 'divide-default divide-y px-4 py-0 sm:px-4 sm:py-0' } },
        formField: {
          variants: {
            orientation: {
              horizontal: {
                root: 'min-h-13.5 items-center gap-4 py-2',
                wrapper: 'min-w-0 wrap-anywhere',
                label: 'text-highlighted',
                container: 'flex shrink-0 items-center gap-3',
                description: 'text-xs',
              },
            },
          },
        },
        modal: { slots: { content: 'divide-y-0', footer: 'justify-end' } },
        // An off switch that shows on the page, 3:1 at least.
        switch: { slots: { base: 'data-[state=unchecked]:bg-(--ui-text-muted)' } },
        tabs: {
          compoundVariants: [
            {
              color: 'primary',
              variant: 'pill',
              class: {
                indicator: 'bg-default ring-accented shadow-none ring',
                trigger:
                  'data-[state=inactive]:text-toned data-[state=active]:text-highlighted data-[state=active]:font-semibold',
              },
            },
          ],
        },
      },
      // The app works offline and its CSP forbids other origins, so the icons
      // it uses are bundled, never fetched. The scan reads the TypeScript
      // files too, for the icons of the plugins (src/utils/pluginIcons.ts).
      icon: { clientBundle: { scan: { globInclude: ['**/*.{vue,ts}'] } } },
    }),
    // Geist, the font that main.css names, comes from Google Fonts at
    // build time and ships in the bundle, so the windows never fetch it: the
    // variable font, every weight in one file per script, upright only. The
    // dev server downloads it once, into node_modules/.cache.
    fontless({
      // Otherwise a failed download only warns, and the app ships without its font.
      throwOnError: true,
      families: [{ name: 'Geist', provider: 'google', weights: ['100 900'], styles: ['normal'] }],
    }),
    // The messages are compiled at build time, so a malformed message fails
    // the build and the bundle ships without the message compiler.
    VueI18nPlugin({ include: [`${import.meta.dirname}/src/locales/**`] }),
  ],

  resolve: { tsconfigPaths: true },

  // TAURI_ENV_PLATFORM, for the texts that depend on the system (src/vite-env.d.ts).
  envPrefix: ['VITE_', 'TAURI_ENV_'],

  // Vite would find it late, and the first window of `tauri dev` would run two copies of it.
  optimizeDeps: { include: ['reka-ui'] },

  // `tauri dev` shows the Rust errors in the same terminal and expects the
  // fixed port of tauri.conf.json.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      // Cargo rebuilds the backend itself.
      ignored: ['**/src-tauri/**'],
    },
  },
});
