// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The colors, and what a change of the palette brings about.

use anyhow::{Context, anyhow, ensure};
use disled_protocol::{Command, Xy};
use tauri::{AppHandle, Manager, State};

use super::settings::apply_settings;
use crate::colors::{self, BUILT_IN, Palette};
use crate::control::{self, Input};
use crate::device::DeviceHandle;
use crate::error::Error;
use crate::i18n::Locale;
use crate::plugins::Plugins;
use crate::published::Published;
use crate::settings::{self, Settings};
use crate::tray;

#[tauri::command]
pub fn colors_get(colors: State<'_, Published<Palette>>) -> Palette {
    colors.get()
}

/// Saves a palette that the user changed, and brings what uses it in line.
fn apply_palette(app: &AppHandle, palette: Palette, commands: Vec<Command>) -> anyhow::Result<()> {
    let mut settings = app.state::<Published<Settings>>().get();
    settings.fit(&palette);
    apply_settings(app, settings)?;
    let first = palette.cycle[0];
    let former = app.state::<Published<Palette>>().get().custom;
    let left = former.iter().map(|color| color.slot);
    let left: Vec<u8> = left.filter(|slot| !palette.defines(*slot)).collect();
    settings::save_palette(app, palette.clone())?;
    app.state::<Plugins>()
        .send(move |host, outbox| host.set_palette(palette, outbox));
    // The lamp leaves a color that goes before its slot empties.
    for slot in left {
        control::input(app, Input::ColorLeft { slot, first });
    }
    let device = app.state::<DeviceHandle>();
    for command in commands {
        device.send(command);
    }
    Ok(())
}

/// Deletes a custom color, even in use: the lamp closes its cycle by itself.
fn delete_color(app: &AppHandle, slot: u8) -> anyhow::Result<()> {
    let palette = app.state::<Published<Palette>>().get();
    ensure!(
        slot >= BUILT_IN && palette.defines(slot),
        "no such custom color"
    );
    let emptied = Command::SetColor { slot, xy: Xy::NONE };
    apply_palette(app, palette.without(slot), vec![emptied])
}

/// A custom color made or changed in the editor, without `slot` for a new
/// one. Returns its slot.
#[tauri::command]
pub fn colors_save_custom(
    app: AppHandle,
    slot: Option<u8>,
    name: String,
    xy: Xy,
) -> Result<u8, Error> {
    let mut palette = app.state::<Published<Palette>>().get();
    let saved = palette.save_custom(slot, &name, xy)?;
    apply_palette(&app, palette, vec![Command::SetColor { slot: saved, xy }])?;
    Ok(saved)
}

/// A new name for a built-in color, `null` for its default name.
#[tauri::command]
pub fn colors_rename_original(
    app: AppHandle,
    locale: State<'_, Published<Locale>>,
    slot: u8,
    name: Option<String>,
) -> Result<(), Error> {
    let default = tray::default_name(slot, locale.get()).context("not a built-in color")?;
    let mut palette = app.state::<Published<Palette>>().get();
    palette.rename_original(slot, name.as_deref(), &default)?;
    Ok(apply_palette(&app, palette, Vec::new())?)
}

#[tauri::command]
pub fn colors_set_cycle(app: AppHandle, slots: Vec<u8>) -> Result<(), Error> {
    let mut palette = app.state::<Published<Palette>>().get();
    palette.set_cycle(&slots)?;
    Ok(apply_palette(
        &app,
        palette,
        vec![Command::SetTouchCycle { slots }],
    )?)
}

#[tauri::command]
pub fn colors_delete(app: AppHandle, slot: u8) -> Result<(), Error> {
    Ok(delete_color(&app, slot)?)
}

/// The share code of the colors, for the "Send" block.
#[tauri::command]
pub fn colors_share_code(colors: State<'_, Published<Palette>>) -> String {
    colors.get().share_code()
}

/// The colors of a pasted code, for the import preview; `null` when the
/// text holds none that reads.
#[tauri::command]
pub fn colors_read_code(text: String) -> Option<Palette> {
    colors::read_share_code(&text)
}

/// Replaces the colors with those of a pasted code.
#[tauri::command]
pub fn colors_import(app: AppHandle, text: String) -> Result<(), Error> {
    let shared = colors::read_share_code(&text).context("no share code")?;
    // As deletions, so that nothing keeps a slot that the code fills again.
    for color in app.state::<Published<Palette>>().get().custom {
        delete_color(&app, color.slot)?;
    }
    let commands = shared.definitions();
    Ok(apply_palette(&app, shared, commands)?)
}

/// The preview of the editor on the lamp: a chromaticity starts or follows
/// it, and `null` ends it, the lamp back to its state. Only with the preview
/// setting on and a lamp that the app drives.
#[tauri::command]
pub fn colors_preview(app: AppHandle, xy: Option<Xy>) -> Result<(), Error> {
    if xy.is_some_and(|xy| !xy.is_chromaticity()) {
        return Err(anyhow!("not a chromaticity").into());
    }
    if xy.is_none() || app.state::<Published<Settings>>().get().color_preview {
        control::input(&app, Input::Preview(xy));
    }
    Ok(())
}
