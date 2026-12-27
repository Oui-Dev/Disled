// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The tray icon, in the menu bar on macOS and the notification area on
//! Windows: a square in the color of the lamp, the click that opens the
//! popup, and a menu for the color of the lamp.

use disled_protocol::Xy;
use parking_lot::Mutex;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::colors::{BUILT_IN, PLUGIN_SLOT, PREVIEW_SLOT, Palette, srgb_of};
use crate::control::{self, ControlStatus, Input, LampChoice};
use crate::device::{Generation, Presence};
use crate::firmware;
use crate::i18n::Locale;
use crate::lamp::Lamp;
use crate::published::Published;
use crate::windows::{self, Page};

pub const TRAY_ID: &str = "disled";
const SIZE: u32 = 32;
/// Half the side of the square, in pixels.
const HALF: f32 = 14.0;
/// Corner radius, over a quarter of the side, because smaller corners
/// vanish once the system shows this icon at 16 px.
const CORNER: f32 = 8.0;
const COLOR_ID: &str = "color-";

/// The built-in colors, by palette slot: the key of their default name, and
/// their color on screen, as the swatches of the popup (`app/src/utils/lamp.ts`).
pub(crate) const BUILT_IN_COLORS: [(&str, [u8; 3]); 4] = [
    ("green", [0x00, 0xf5, 0x7a]),
    ("orange", [0xff, 0x6f, 0x00]),
    ("red", [0xff, 0x00, 0x1c]),
    ("warm_white", [0xff, 0xad, 0x59]),
];

/// What the icon shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    /// No lamp, or one that the app cannot drive.
    Faint,
    Off,
    On([u8; 3]),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Swatch {
    slot: u8,
    name: String,
    rgb: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct View {
    locale: Locale,
    look: Look,
    /// What the lamp shows and why, for the header of the menu and the tooltip.
    text: String,
    colors: Vec<Swatch>,
    /// The slot on show, none while an integration drives the lamp.
    current: Option<u8>,
    on: bool,
}

impl View {
    /// None while the editor previews a color, which changes at every move.
    fn of(
        lamp: &Lamp,
        updating: bool,
        palette: &Palette,
        locale: Locale,
        control: &ControlStatus,
    ) -> Option<Self> {
        let Some(state) = &lamp.state else {
            return Some(Self {
                locale,
                look: Look::Faint,
                text: locale.t(&format!("tray.{}", absence(lamp, updating))),
                colors: Vec::new(),
                current: None,
                on: false,
            });
        };
        if state.on && state.color == PREVIEW_SLOT {
            return None;
        }
        let look = if state.on {
            Look::On(screen_color(state.color, state.xy))
        } else {
            Look::Off
        };
        Some(Self {
            locale,
            look,
            text: describe(state.on, state.color, palette, locale, control),
            colors: swatches(palette, locale),
            current: (state.on && control.mode.is_none()).then_some(state.color),
            on: state.on,
        })
    }

    fn same_items(&self, other: &Self) -> bool {
        self.locale == other.locale && self.colors == other.colors
    }

    fn tooltip(&self) -> String {
        self.locale.format("tray.tooltip", &[("name", &self.text)])
    }
}

fn absence(lamp: &Lamp, updating: bool) -> &'static str {
    match (lamp.connection.presence, lamp.connection.generation) {
        (Presence::Searching | Presence::NotFound | Presence::Refused, _) if updating => "updating",
        (_, Some(Generation::Older)) => "needsUpdate",
        (_, Some(Generation::Newer)) => "newer",
        (Presence::NotFound, _) => "noLamp",
        (Presence::Refused, _) => "refused",
        // Its first STATE is still to come.
        (Presence::Searching | Presence::Connected, _) => "searching",
    }
}

fn describe(
    on: bool,
    slot: u8,
    palette: &Palette,
    locale: Locale,
    control: &ControlStatus,
) -> String {
    let followed = control.mode.as_ref().and_then(|mode| {
        let mut offered = control.integrations.iter();
        offered.find(|integration| &integration.id == mode)
    });
    if !on {
        let off = locale.t("tray.off");
        return match followed {
            Some(integration) => {
                let follows = locale.format("tray.follows", &[("name", &integration.name)]);
                format!("{off} · {follows}")
            }
            None => off,
        };
    }
    let label = control.state.as_ref().map(|state| state.label.clone());
    let color = || {
        name_of(slot, palette, locale, label.as_deref())
            .unwrap_or_else(|| locale.t("tray.otherColor"))
    };
    match followed {
        Some(integration) => {
            let shows = label.clone().unwrap_or_else(color);
            format!("{shows} · {}", integration.name)
        }
        None if control.calls.imposed => format!("{} · {}", color(), locale.t("tray.inCall")),
        None => format!("{} · {}", color(), locale.t("tray.youChoose")),
    }
}

fn swatches(palette: &Palette, locale: Locale) -> Vec<Swatch> {
    let built_in = (0..BUILT_IN).map(|slot| (slot, Xy::NONE));
    let custom = palette.custom.iter().map(|color| (color.slot, color.xy));
    built_in
        .chain(custom)
        .filter_map(|(slot, xy)| {
            Some(Swatch {
                slot,
                name: name_of(slot, palette, locale, None)?,
                rgb: screen_color(slot, xy),
            })
        })
        .collect()
}

/// The default name of a built-in color in a language.
pub fn default_name(slot: u8, locale: Locale) -> Option<String> {
    let (key, _) = BUILT_IN_COLORS.get(usize::from(slot))?;
    Some(locale.t(&format!("lamp.colors.{key}")))
}

/// The name of a slot as the user sees it: the name the user gave a
/// built-in color, or its default one, the name of a custom color, and for a
/// color of a plugin itself the label of its state, `integration`. None for
/// any other slot.
pub fn name_of(
    slot: u8,
    palette: &Palette,
    locale: Locale,
    integration: Option<&str>,
) -> Option<String> {
    if usize::from(slot) < BUILT_IN_COLORS.len() {
        return palette.names[usize::from(slot)]
            .clone()
            .or_else(|| default_name(slot, locale));
    }
    if slot == PLUGIN_SLOT {
        return integration.map(str::to_owned);
    }
    palette
        .custom
        .iter()
        .find(|color| color.slot == slot)
        .map(|color| color.name.clone())
}

/// The color on screen of a slot whose light has the chromaticity `light`:
/// the swatch of a built-in color, as the popup shows it, and for any other
/// that chromaticity, as near as sRGB can.
fn screen_color(slot: u8, light: Xy) -> [u8; 3] {
    BUILT_IN_COLORS
        .get(usize::from(slot))
        .map_or_else(|| srgb_of(light), |(_, rgb)| *rgb)
}

/// Signed distance in pixels, negative inside, from a point to the edge of a
/// square centred on the origin, of half side `half` and corner radius `r`.
fn square_distance(dx: f32, dy: f32, half: f32, r: f32) -> f32 {
    let qx = dx.abs() - (half - r);
    let qy = dy.abs() - (half - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Coverage of a pixel, from 0 to 1, by the square shrunk by `inset`,
/// antialiased over one pixel.
fn square(dx: f32, dy: f32, inset: f32) -> f32 {
    let distance = square_distance(dx, dy, HALF - inset, (CORNER - inset).max(0.0));
    (0.5 - distance).clamp(0.0, 1.0)
}

/// `paint` gives the color and the opacity of a point, by its distance to the center.
fn draw(paint: impl Fn(f32, f32) -> ([u8; 3], f32)) -> Image<'static> {
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) / 2.0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let ([r, g, b], alpha) = paint(x as f32 - center, y as f32 - center);
            rgba.extend([r, g, b, (alpha * 255.0).round() as u8]);
        }
    }
    Image::new_owned(rgba, SIZE, SIZE)
}

fn icon(look: Look) -> Image<'static> {
    let strength = match look {
        Look::On(rgb) => return filled(rgb),
        Look::Off => 1.0,
        Look::Faint => 0.55,
    };
    draw(|dx, dy| {
        let ring = square(dx, dy, 0.0) * (1.0 - square(dx, dy, 2.5));
        ([0x9a, 0xa0, 0xa6], ring * strength)
    })
}

/// The rim, at 60 % brightness, keeps warm white visible on a light menu.
fn filled(rgb: [u8; 3]) -> Image<'static> {
    draw(|dx, dy| {
        let inner = square(dx, dy, 1.5);
        let shaded = rgb.map(|channel| {
            let rim = f32::from(channel) * 0.6;
            (rim + (f32::from(channel) - rim) * inner).round() as u8
        });
        (shaded, square(dx, dy, 0.0))
    })
}

/// The current color has a ring: a menu item with an icon takes no check mark.
fn swatch(rgb: [u8; 3], current: bool) -> Image<'static> {
    if !current {
        return filled(rgb);
    }
    draw(|dx, dy| {
        let ring = square(dx, dy, 0.0) * (1.0 - square(dx, dy, 3.0));
        (rgb, ring + square(dx, dy, 6.5))
    })
}

/// The items of the menu change in place: a new menu would close the one that is open.
struct Shown {
    view: View,
    header: MenuItem<Wry>,
    /// In the order of the colors of the view.
    colors: Vec<IconMenuItem<Wry>>,
    power: CheckMenuItem<Wry>,
}

#[derive(Default)]
pub struct TrayState(Mutex<Option<Shown>>);

/// In a menu, a single "&" marks the next letter as a key, and does not show.
fn plain(text: &str) -> String {
    text.replace('&', "&&")
}

fn menu(app: &AppHandle, view: View) -> tauri::Result<(Menu<Wry>, Shown)> {
    const NO_KEY: Option<&str> = None;
    let text = |id: &str| view.locale.t(&format!("tray.{id}"));
    let item = |id: &str| MenuItem::with_id(app, id, text(id), true, NO_KEY);
    let header = MenuItem::new(app, plain(&view.text), false, NO_KEY)?;
    let power = CheckMenuItem::with_id(app, "on", text("on"), true, view.on, NO_KEY)?;
    let colors = view
        .colors
        .iter()
        .map(|color| {
            let icon = swatch(color.rgb, view.current == Some(color.slot));
            let id = format!("{COLOR_ID}{}", color.slot);
            IconMenuItem::with_id(app, id, plain(&color.name), true, Some(icon), NO_KEY)
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    let separator = || PredefinedMenuItem::separator(app);
    let (after_colors, after_power, before_quit) = (separator()?, separator()?, separator()?);
    let (open, settings, quit) = (item("open")?, item("settings")?, item("quit")?);

    let mut items: Vec<&dyn IsMenuItem<Wry>> = vec![&header];
    if !colors.is_empty() {
        items.extend(colors.iter().map(|color| color as &dyn IsMenuItem<Wry>));
        items.extend([&after_colors as &dyn IsMenuItem<Wry>, &power]);
    }
    items.extend([
        &after_power as &dyn IsMenuItem<Wry>,
        &open,
        &settings,
        &before_quit,
        &quit,
    ]);
    let menu = Menu::with_items(app, &items)?;
    let shown = Shown {
        view,
        header,
        colors,
        power,
    };
    Ok((menu, shown))
}

/// Creates the icon and its menu. Linux has no click events, so the menu
/// gives access to the popup.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let Some(view) = view(app) else { return Ok(()) };
    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon(view.look))
        .tooltip(view.tooltip());
    let (menu, shown) = menu(app, view)?;
    *app.state::<TrayState>().0.lock() = Some(shown);
    builder
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                windows::toggle_popup(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "open" => windows::show_popup(app),
        "settings" => off_the_event_loop(app, |app| windows::open(app, Page::General)),
        "quit" => off_the_event_loop(app, windows::quit),
        "on" => switch(app),
        color => {
            let slot = color
                .strip_prefix(COLOR_ID)
                .and_then(|slot| slot.parse().ok());
            if slot.is_some() {
                control::input(app, Input::Choose(LampChoice { on: true, slot }));
            }
        }
    }
}

/// Creating a window in the event loop deadlocks WebView2 on Windows.
fn off_the_event_loop(app: &AppHandle, act: fn(&AppHandle)) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { act(&app) });
}

/// The system checks the item by itself at the click: it goes back to the lamp as it is.
fn switch(app: &AppHandle) {
    let Some(state) = app.state::<Published<Lamp>>().get().state else {
        return;
    };
    let shown = app.state::<TrayState>();
    let power = shown.0.lock().as_ref().map(|shown| shown.power.clone());
    if let Some(power) = power {
        let _ = power.set_checked(state.on);
    }
    let choice = LampChoice {
        on: !state.on,
        slot: None,
    };
    control::input(app, Input::Choose(choice));
}

/// The frame of the icon in the menu bar, then the frame of its screen and
/// the part of that screen that the menu bar and the Dock leave, in points as
/// AppKit counts them, for the popup that opens under the icon on macOS. On
/// the main thread. The screen is `None` while the icon is off every screen,
/// as in the hidden menu bar of an app in full screen.
#[cfg(target_os = "macos")]
pub fn icon_frame(
    app: &AppHandle,
) -> Option<(
    objc2_foundation::NSRect,
    Option<(objc2_foundation::NSRect, objc2_foundation::NSRect)>,
)> {
    app.tray_by_id(TRAY_ID)?
        .with_inner_tray_icon(|tray| {
            let mtm = objc2::MainThreadMarker::new()?;
            let window = tray.ns_status_item()?.button(mtm)?.window()?;
            let screen = window
                .screen()
                .map(|screen| (screen.frame(), screen.visibleFrame()));
            Some((window.frame(), screen))
        })
        .ok()
        .flatten()
}

fn view(app: &AppHandle) -> Option<View> {
    View::of(
        &app.state::<Published<Lamp>>().get(),
        firmware::running(app),
        &app.state::<Published<Palette>>().get(),
        app.state::<Published<Locale>>().get(),
        &app.state::<Published<ControlStatus>>().get(),
    )
}

/// Runs on the main thread, at every change of what it shows (`lamp::follow`).
pub fn update(app: &AppHandle) {
    let (Some(tray), Some(next)) = (app.tray_by_id(TRAY_ID), view(app)) else {
        return;
    };
    // Out of its lock while the system draws, which may deliver a click of the menu meanwhile.
    let state = app.state::<TrayState>();
    let Some(mut shown) = state.0.lock().take() else {
        return;
    };
    if shown.view != next
        && let Err(error) = shown.draw(app, &tray, next)
    {
        log::warn!("draw the tray: {error}");
    }
    *state.0.lock() = Some(shown);
}

impl Shown {
    fn draw(&mut self, app: &AppHandle, tray: &TrayIcon, next: View) -> tauri::Result<()> {
        if next.look != self.view.look {
            tray.set_icon(Some(icon(next.look)))?;
        }
        tray.set_tooltip(Some(next.tooltip()))?;
        if next.same_items(&self.view) {
            return self.change(next);
        }
        let (menu, items) = menu(app, next)?;
        *self = items;
        tray.set_menu(Some(menu))
    }

    fn change(&mut self, next: View) -> tauri::Result<()> {
        if next.text != self.view.text {
            self.header.set_text(plain(&next.text))?;
        }
        self.power.set_checked(next.on)?;
        for (color, item) in next.colors.iter().zip(&self.colors) {
            let marked = |view: &View| view.current == Some(color.slot);
            if marked(&next) != marked(&self.view) {
                item.set_icon(Some(swatch(color.rgb, marked(&next))))?;
            }
        }
        self.view = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use disled_protocol::{BrightnessMode, ChangeSource, State, TouchMode, UsbLink};
    use serde_json::json;

    use super::*;
    use crate::colors::LampColor;
    use crate::control::{Integration, IntegrationState};
    use crate::device::Connection;
    use crate::plugins::manifest::Icon;

    fn view(color: u8, control: &ControlStatus) -> Option<View> {
        let state = State {
            state_seq: 1,
            on: true,
            color,
            brightness_mode: BrightnessMode::Auto,
            manual_level: 50,
            applied_level: 40,
            link: UsbLink::Configured,
            source: ChangeSource::Host,
            touch_mode: TouchMode::Normal,
            xy: Xy { x: 16384, y: 7864 },
        };
        let lamp = Lamp {
            state: Some(state),
            ..Lamp::default()
        };
        let palette = Palette::from_value(&json!({
            "custom": [{ "slot": 4, "name": "Musique", "xy": { "x": 16384, "y": 7864 } }]
        }));
        View::of(&lamp, false, &palette, Locale::En, control)
    }

    #[test]
    fn the_menu_says_what_the_lamp_shows_and_why() {
        let manual = ControlStatus::default();
        let mut call = ControlStatus::default();
        call.calls.imposed = true;
        let followed = ControlStatus {
            mode: Some("timer".into()),
            state: Some(IntegrationState {
                label: "Pause".into(),
                color: LampColor::Slot(4),
                since: 0,
            }),
            integrations: vec![Integration {
                id: "timer".into(),
                name: "Timer".into(),
                icon: Icon::Timer,
                state: None,
                problem: None,
            }],
            ..ControlStatus::default()
        };
        let why = |key: &str| format!("Musique · {}", Locale::En.t(key));
        for (control, text, current) in [
            (&manual, why("tray.youChoose"), Some(4)),
            (&call, why("tray.inCall"), Some(4)),
            (&followed, "Pause · Timer".into(), None),
        ] {
            let view = view(4, control).expect("a view");
            assert_eq!((view.text, view.current), (text, current));
            let colors: Vec<u8> = view.colors.iter().map(|color| color.slot).collect();
            assert_eq!(colors, [0, 1, 2, 3, 4]);
        }
        assert_eq!(view(PREVIEW_SLOT, &manual), None);
    }

    #[test]
    fn the_menu_says_why_it_shows_no_lamp() {
        use Generation::{Newer, Older};
        use Presence::{Connected, NotFound, Refused};
        for (presence, generation, updating, key) in [
            (NotFound, None, false, "noLamp"),
            (NotFound, None, true, "updating"),
            (Refused, None, false, "refused"),
            (Connected, None, false, "searching"),
            (Connected, Some(Older), false, "needsUpdate"),
            (Connected, Some(Newer), false, "newer"),
        ] {
            let lamp = Lamp {
                connection: Connection {
                    presence,
                    generation,
                    ..Connection::default()
                },
                ..Lamp::default()
            };
            assert_eq!(absence(&lamp, updating), key);
        }
    }
}
