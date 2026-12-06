// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { fileURLToPath } from 'node:url';
import VueI18nPlugin from '@intlify/unplugin-vue-i18n/vite';
import ui from '@nuxt/ui/vite';
import vue from '@vitejs/plugin-vue';
import { fontless } from 'fontless';
import { defineConfig } from 'vite';

const path = (relative: string) => fileURLToPath(new URL(relative, import.meta.url));

// https://vite.dev/config/
export default defineConfig({
  plugins: [
    vue(),
    ui({
      // Each window picks its view from its label, so there is no router.
      router: false,
      // The components of Nuxt UI and of src/components are auto-imported, a
      // file name starting with its folder: lamp/LampColorPicker.vue is
      // <LampColorPicker>. Functions are imported explicitly.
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
        colors: {
          primary: 'brand',
          // The type lists only the Tailwind neutrals; `ink` is ours
          // (src/assets/css/palettes.css).
          neutral: 'ink' as 'neutral',
        },
        // The alerts, all subtle, keep their color on the icon, the
        // background and the border, and their text in the neutral tokens,
        // because amber or green text on a tinted background is not readable.
        alert: {
          slots: { title: 'text-highlighted', description: 'text-default opacity-100' },
        },
        // The badges likewise keep their color on the background, the ring
        // and the icon, and their text in the neutral tokens.
        badge: { slots: { label: 'text-default' } },
        // The radios that take a click show the pointer. The theme's disabled
        // variant comes after these classes, so a disabled group keeps its
        // not-allowed cursor, which a class of a component would hide.
        radioGroup: {
          slots: { label: 'cursor-pointer' },
          compoundVariants: [
            { variant: ['card', 'table'], disabled: false, class: { item: 'cursor-pointer' } },
          ],
        },
      },
      // The app works offline and its CSP forbids other origins, so the icons
      // it uses are bundled, never fetched. The scan reads the TypeScript
      // files too, for the icons of the plugins (src/utils/pluginIcons.ts).
      icon: { clientBundle: { scan: { globInclude: ['**/*.{vue,ts}'] } } },
    }),
    // Montserrat, the font that main.css names, comes from Google Fonts at
    // build time and ships in the bundle, so the windows never fetch it: the
    // variable font, every weight in one file per script, upright only. The
    // dev server downloads it once, into node_modules/.cache.
    fontless({
      families: [
        { name: 'Montserrat', provider: 'google', weights: ['100 900'], styles: ['normal'] },
      ],
    }),
    // The messages are compiled at build time, so a malformed message fails
    // the build and the bundle ships without the message compiler.
    VueI18nPlugin({ include: [path('./src/locales/**')] }),
  ],

  resolve: {
    alias: { '@': path('./src') },
  },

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
