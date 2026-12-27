# Disled desktop app

The desktop app is a Tauri 2 app that lives in the tray, with a popup to
control the lamp and a main window for everything else. The
[user guide](../docs/user-guide.md) describes what it does for its users,
and [docs/architecture.md](../docs/architecture.md#desktop-app) how it
works. This page is for working on it.

## Run it

You need Node.js 26 and npm 11, and Rust through `rustup`, at the pinned
versions ([CONTRIBUTING.md](../CONTRIBUTING.md#before-you-start)), plus the
Visual Studio Build Tools with the C++ workload on Windows, the Xcode
command line tools on macOS, or these packages on Debian and Ubuntu:
`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
libudev-dev`.

```sh
npm install
npm run tauri dev
```

The app finds the lamp by itself, by its USB IDs `1209:0001` and
`1209:0002`, and reconnects when you plug it back in. It needs no driver.
`tauri dev` never checks for updates by itself, and never turns on start at
login, which would register the debug executable. It shares the
configuration folder of the installed app, since both have the same
identifier: the same settings, colors and plugins
([docs/plugins](../docs/plugins/README.md#where-plugins-live)).

To try a lamp update from `tauri dev`, install on the PATH the
[version of wchisp](src-tauri/third-party/wchisp/VERSION) that the app
ships ([production.md](../docs/production.md#before-a-batch) gives the
command). The app offers only published firmware signed with the update key,
but a debug build also takes a local file, unsigned. Start it with
`DISLED_FIRMWARE_HEX` set to the path of a `disled-fw-X.Y.Z.hex`, whose
name gives the version, then click **Check now** on the page **General**.
Release builds ignore that variable.

## The udev rule on Linux

By default, only root may open a USB HID device on Linux. The `.deb`
installs a udev rule, `/usr/lib/udev/rules.d/70-disled.rules`
([source](src-tauri/linux/70-disled.rules)), that gives the logged-in user
access to the lamp, `1209:0001` and `1209:0002`, and to the WCH bootloader,
for `wchisp`. When the release firmware moves to the lamp's own PID,
`1209:D1ED`, a version of the app adds it to the rule first, and keeps the
other two for the lamps not moved yet. To run the app from source, install
the rule once by hand:

```sh
sudo cp src-tauri/linux/70-disled.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

## Front end

The front end is Vue 3 with [Nuxt UI](https://ui.nuxt.com) 4 through its
Vite plugin, without Nuxt, and uses its components wherever one fits,
charts included. The plugin imports the components by itself and writes
`src/components.d.ts`. A component name starts with its folder:
`lamp/LampBoard.vue` is `<LampBoard>`. Functions are imported
explicitly, through the `@/` alias of `src/`. Vite finds the Nuxt UI
components in use when it starts, and only those get their styles, so
restart `npm run tauri dev` after using one for the first time. The type
check knows the colors, sizes and slots of these components from the theme
that Vite writes to `node_modules/.nuxt-ui`, so build once in a new clone.

- **Windows.** The popup is one view, and the main window a menu of pages
  (`src/pages`). Each page is a `PageLayout`, which holds its title, its
  action and the last error. The backend opens the main window on a page of
  its choice (`Page`), and there is no router.
- **State.** One Pinia store per domain lives in `src/stores`. The backend
  owns the values: a store reads its own once, at its first use, then follows
  the event that tells of each change (`useBackendValue`). The stores talk to
  the backend through `src/ipc`: typed wrappers of the Tauri commands and a
  typed map of the events.
- **Failures.** A command that the backend refuses rejects. The code that
  sent it stops at its `await`, and `src/main.ts` shows the failure in the
  window (`ErrorAlert`), so nothing needs a `catch` of its own, but for the
  typed errors that a window words.
- **Types from Rust.** ts-rs writes the types exchanged with the backend to
  `src/bindings` when the Rust tests run, and schemars the schema of the
  plugin manifests to `docs/plugins/plugin-3.schema.json`. After a change to
  one of those Rust types, run `npm run bindings`. The checks fail when the committed
  files are out of date ([CONTRIBUTING.md](../CONTRIBUTING.md#checks)).
- **Tests.** `npm test` runs the `*.test.ts` files, next to the code they
  test, with Vitest in Node. Rust tests check that the windows name the
  commands, events and limits of the backend.
- **Accessibility.** The windows aim at WCAG 2.2 AA.

### Design system

Only the lamp and its measurements have a color: the controls are ink on
white, or white on ink in dark mode. In the measurements, a figure and its
curves share one. Red, amber and green serve errors, warnings and "all is
well", always with words. Red also marks what deletes and a recording under
way. Two things more have a color: the badges of the firmware list, and the
buttons to press on the drawing of the board.

`src/assets/css/main.css` brings Tailwind, Nuxt UI and the tokens that
differ from its own, such as the primary color, black or white. The look of
the components is in `vite.config.ts` (`ui`), so that the windows use them
bare: `UAlert` is a tinted line, `UTabs` a segmented control, `UCard` a card
of rows, and `UFormField` with `orientation="horizontal"` a row, with its
label, its description and its control. When a row holds two fields, such as a
select and a switch, the one that the label names takes an `id`. A slider takes
an `aria-label`, and tabs too, with `as="fieldset"`, since the label of the row
does not reach them. What Nuxt UI lacks is at the root of `src/components/`:
the lamp as a cube (`LampCube`), the colors (`ColorSwatch`, `ColorTiles`,
`ColorSelect`) and a correction in percent (`CorrectionSlider`).

fontless (`vite.config.ts`) downloads the font, Geist, from Google Fonts at
build time and bundles it, so the build needs Google Fonts but the app never
fetches a font. Figures that change take `tabular-nums`, so that they do not
move the text beside them.

Nothing checks the contrasts, so a change of color must keep text at 4.5:1,
and at 3:1 what shows a state, such as an off switch or the focus ring.
Muted text is too pale on `bg-elevated`, where `text-toned` replaces it.

### Translations

The messages live in `src/locales/en.json` and `src/locales/fr.json`. The
windows read them with [vue-i18n](https://vue-i18n.intlify.dev), compiled
at build time. The backend reads the `tray` and `lamp.colors` sections for
the tray menu and tooltip (`src-tauri/src/i18n.rs`), so these must stay plain
text. English is the reference: TypeScript rejects a French file that lacks a
message. Errors from the libraries of the backend stay in English, inside a
translated sentence.

To add a language:

- **Messages.** `src/locales/<code>.json`, with every message of `en.json`.
- **Rust.** A variant of `Language` (`src-tauri/src/settings.rs`) and of
  `Locale` (`src-tauri/src/i18n.rs`). In `i18n.rs`, its file in `MESSAGES`,
  in the order of `Locale`, its arm in `Locale::of` and its system tag in
  `from_tag`. Then `npm run bindings`.
- **Windows.** In `src/i18n.ts`, its messages, number and date formats,
  plural rule when the default of vue-i18n does not fit, and Nuxt UI words
  (`nuxtUiLocales`). In `src/pages/GeneralPage.vue`, its entry in
  the language choices, named in that language.

## Layout

| Path                                  | Content                                                                          |
| ------------------------------------- | -------------------------------------------------------------------------------- |
| `src-tauri/src/`                      | The backend. The header of each file says what it does                           |
| `src/views/`, `src/pages/`            | The popup and the main window, and the pages of the latter                       |
| `src/components/`                     | Their parts: the shared ones at the root, the others by domain                   |
| `src/stores/`                         | The state, one Pinia store per domain                                            |
| `src/ipc/`, `src/bindings/`           | The Tauri commands and events, and their types, generated from the Rust ones     |
| `src/locales/`                        | The messages in English and French, shared with the backend                      |
| `src/composables/`, `src/utils/`      | The logic that the components share                                              |
| `src/assets/css/`                     | Tailwind, Nuxt UI and the tokens of the theme                                    |
| `src-tauri/installer/`, `linux/`      | What the Windows, macOS and Linux installers add                                 |
| `src-tauri/tauri.wchisp.conf.json`    | What the installers of a release add to `tauri.conf.json`: wchisp                |
| `scripts/`                            | The `latest.json` of a release                                                   |
| `app-icon.png`                        | The logo, source of the app icons                                                |

The Rust code is one Cargo workspace at the repository root, with this app
(`src-tauri`), the shared crates (`../crates`) and the production tool
(`../tools`). Its build output goes to `../target`.

## Logo

The logo is the lamp in isometric view, at the enclosure's dimensions, lit
green. `app-icon.png` is the source of the app icons. After a change,
regenerate them, then delete those that no bundle uses:

```sh
npx tauri icon
rm -r src-tauri/icons/android src-tauri/icons/ios src-tauri/icons/64x64.png \
  src-tauri/icons/icon.png src-tauri/icons/Square*Logo.png src-tauri/icons/StoreLogo.png
```

The tray icon is not an image. `src-tauri/src/tray.rs` draws it at run time
in the color of the lamp.

## Checks

The checks of the app and of the Rust workspace are in
[CONTRIBUTING.md](../CONTRIBUTING.md#checks).
