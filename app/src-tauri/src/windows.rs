// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The windows: the popup of the tray icon, and the main window, which opens on demand.

use std::fmt;
use std::time::{Duration, Instant};

use disled_protocol::Command;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::window::Color;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, Theme,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::control::{self, Input};
use crate::device::DeviceHandle;
use crate::firmware;
use crate::tray::TRAY_ID;

const POPUP: &str = "popup";
pub const MAIN: &str = "main";

pub(crate) const EVENT_PAGE: &str = "window-page";

/// A page of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Page {
    General,
    Colors,
    NewColor,
    Touch,
    Integrations,
    Catalog,
    Lamp,
}

/// The same name in the address of the window as in `EVENT_PAGE`.
impl fmt::Display for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(f)
    }
}

/// A click on the tray icon first takes the focus away from an open popup,
/// which hides it; the click itself must then not reopen it.
const REOPEN_GUARD: Duration = Duration::from_millis(300);

/// The width of the popup; its height follows its content.
const POPUP_WIDTH: f64 = 360.0;
/// Its height until the page has measured it.
const POPUP_HEIGHT: f64 = 480.0;
const MAIN_SIZE: (f64, f64) = (960.0, 680.0);
const MAIN_MIN_SIZE: (f64, f64) = (880.0, 600.0);
/// Room kept on the screen around a popup taller than the screen, whose
/// content then scrolls.
const SCREEN_MARGIN: f64 = 48.0;
/// The browser's shortcuts in WebView2, on Windows only: F5 and Ctrl+R
/// reload the page, Ctrl+P prints it, Ctrl+F searches it. Only `tauri dev`
/// keeps them, for its F5 and F12.
const BROWSER_SHORTCUTS: bool = cfg!(debug_assertions);

#[derive(Default)]
pub struct PopupState {
    hidden_at: Mutex<Option<Instant>>,
    page: Mutex<PopupPage>,
}

/// Until its page first tells its height, the popup is blank and too tall to show.
#[derive(Default)]
struct PopupPage {
    ready: bool,
    awaited: bool,
}

impl PopupPage {
    /// True when the popup can show at once.
    fn ask(&mut self) -> bool {
        self.awaited = !self.ready;
        self.ready
    }

    /// True when the popup was waiting for its page.
    fn tell(&mut self) -> bool {
        self.ready = true;
        std::mem::take(&mut self.awaited)
    }
}

fn popup(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(POPUP)
}

fn place(window: &WebviewWindow) -> tauri::Result<()> {
    // Twice when it comes from a screen of another scale, which changes its size.
    for _ in 0..2 {
        let popup = window.outer_size()?;
        match corner(window, popup)? {
            Some(corner) => window.set_position(corner)?,
            None => window.center()?,
        }
        if window.outer_size()? == popup {
            break;
        }
    }
    Ok(())
}

/// None for the middle of the screen, as on Linux, whose tray never tells its position.
fn corner(
    window: &WebviewWindow,
    popup: PhysicalSize<u32>,
) -> tauri::Result<Option<PhysicalPosition<i32>>> {
    if cfg!(target_os = "linux") {
        return Ok(None);
    }
    let icon = window
        .app_handle()
        .tray_by_id(TRAY_ID)
        .and_then(|tray| tray.rect().ok().flatten())
        .map(|icon| PhysicalRect::<i32, u32> {
            position: icon.position.to_physical(1.0),
            size: icon.size.to_physical(1.0),
        });
    let screen = match icon {
        Some(icon) => window.monitor_from_point(icon.position.x.into(), icon.position.y.into())?,
        None => None,
    };
    let Some(screen) = screen.or(window.primary_monitor()?) else {
        return Ok(None);
    };
    Ok(Some(above(icon, *screen.work_area(), popup)))
}

/// Centred above the tray icon, or in the corner where the tray sits, its top in sight.
fn above(
    icon: Option<PhysicalRect<i32, u32>>,
    area: PhysicalRect<i32, u32>,
    popup: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    let (width, height) = (popup.width as i32, popup.height as i32);
    let right = area.position.x + area.size.width as i32 - width;
    let bottom = area.position.y + area.size.height as i32 - height;
    let (x, y) = icon.map_or((right, bottom), |icon| {
        (
            icon.position.x + (icon.size.width as i32 - width) / 2,
            icon.position.y - height,
        )
    });
    PhysicalPosition::new(
        x.min(right).max(area.position.x),
        y.min(bottom).max(area.position.y),
    )
}

/// Waits for the page: shown from the setup, while macOS was still launching the app, the
/// panel did not appear on macOS 27.
pub fn show_popup(app: &AppHandle) {
    let Some(window) = popup(app) else { return };
    if !app.state::<PopupState>().page.lock().ask() {
        return;
    }
    #[cfg(target_os = "macos")]
    if panel::show(&window) {
        return;
    }
    if let Err(error) = place(&window) {
        log::warn!("place the popup: {error}");
    }
    if let Err(error) = window.show().and_then(|()| window.set_focus()) {
        log::warn!("show the popup: {error}");
    }
}

pub fn hide_popup(app: &AppHandle) {
    if let Some(window) = popup(app) {
        let _ = window.hide();
        *app.state::<PopupState>().hidden_at.lock() = Some(Instant::now());
    }
}

/// Creates the popup, hidden. It hides whenever it loses the focus, and
/// instead of closing on Alt+F4 or Cmd+W, since nothing would create it
/// again. On macOS it becomes a panel, so that it opens over an app in full
/// screen too; should that fail, it stays a plain window, which shows
/// everywhere else.
pub fn create_popup(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, POPUP, WebviewUrl::App("index.html".into()))
        .title("Disled")
        .inner_size(POPUP_WIDTH, POPUP_HEIGHT)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .browser_accelerator_keys(BROWSER_SHORTCUTS)
        // On Windows a page built focused takes the keyboard at once, even in
        // a hidden window, and the popup follows the focus of its page there:
        // the loss of that keyboard hid the popup that the launch had just
        // shown. Once shown, the window gets the focus and hands it to the
        // page. On macOS the page stays the first responder of the panel.
        .focused(!cfg!(target_os = "windows"))
        .build()?;
    paint(&window, window.theme()?);
    let (owner, painted) = (app.clone(), window.clone());
    window.on_window_event(move |event| match event {
        WindowEvent::ThemeChanged(theme) => paint(&painted, *theme),
        WindowEvent::Focused(false) => hide_popup(&owner),
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide_popup(&owner);
        }
        _ => {}
    });
    #[cfg(target_os = "macos")]
    panel::convert(&window);
    Ok(())
}

/// Fits the popup to its content, in logical pixels, up to the screen. Returns the
/// height it took; when it is shorter than the content, the content scrolls.
pub fn resize_popup(app: &AppHandle, height: f64) -> f64 {
    let Some(window) = popup(app) else {
        return height;
    };
    let screen = window
        .current_monitor()
        .ok()
        .flatten()
        .map(|monitor| f64::from(monitor.work_area().size.height) / monitor.scale_factor())
        .unwrap_or(f64::INFINITY);
    let height = height.min(screen - SCREEN_MARGIN).max(1.0);
    if let Err(error) = fit(&window, height) {
        log::warn!("resize the popup: {error:#}");
    }
    if app.state::<PopupState>().page.lock().tell() {
        show_popup(app);
    }
    height
}

fn fit(window: &WebviewWindow, height: f64) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    if panel::resize(window, POPUP_WIDTH, height) {
        return Ok(());
    }
    let shown = window.is_visible()?;
    #[cfg(target_os = "windows")]
    if shown {
        return refit(window, height);
    }
    window.set_size(LogicalSize::new(POPUP_WIDTH, height))?;
    if shown {
        place(window)?;
    }
    Ok(())
}

/// In one move: between two, the popup shows for a frame away from the taskbar.
#[cfg(target_os = "windows")]
fn refit(window: &WebviewWindow, height: f64) -> anyhow::Result<()> {
    use ::windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

    let (outer, inner) = (window.outer_size()?, window.inner_size()?);
    let height = (height * window.scale_factor()?).round() as u32;
    // With the borders, which Windows counts though nothing shows them.
    let popup = PhysicalSize::new(outer.width, outer.height - inner.height + height);
    let Some(corner) = corner(window, popup)? else {
        return Ok(());
    };
    // SAFETY: a call without pointers, on a window that Tauri keeps.
    unsafe {
        SetWindowPos(
            window.hwnd()?,
            None,
            corner.x,
            corner.y,
            popup.width as i32,
            popup.height as i32,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}

/// The background of Nuxt UI, until the page draws: white would flash in dark mode.
fn background(theme: Theme) -> Color {
    match theme {
        Theme::Dark => Color(0x18, 0x18, 0x1b, 0xff),
        _ => Color(0xff, 0xff, 0xff, 0xff),
    }
}

fn paint(window: &WebviewWindow, theme: Theme) {
    if let Err(error) = window.set_background_color(Some(background(theme))) {
        log::warn!("paint a window: {error}");
    }
}

pub fn toggle_popup(app: &AppHandle) {
    let Some(window) = popup(app) else { return };
    if window.is_visible().unwrap_or(false) {
        hide_popup(app);
        return;
    }
    let just_hidden = app
        .state::<PopupState>()
        .hidden_at
        .lock()
        .is_some_and(|hidden_at| hidden_at.elapsed() < REOPEN_GUARD);
    if !just_hidden {
        show_popup(app);
    }
}

pub fn open(app: &AppHandle, page: Page) {
    hide_popup(app);
    // A popup that still waits for its page would come over this window.
    app.state::<PopupState>().page.lock().awaited = false;
    let opened = match app.get_webview_window(MAIN) {
        Some(window) => window
            .unminimize()
            .and_then(|()| window.show())
            .and_then(|()| window.set_focus())
            .and_then(|()| app.emit_to(MAIN, EVENT_PAGE, page)),
        None => create_main(app, page),
    };
    if let Err(error) = opened {
        log::warn!("open the main window: {error}");
    }
}

/// Cancels first, so that no flash begins meanwhile. One under way keeps the app open.
pub fn quit(app: &AppHandle) {
    firmware::cancel(app);
    if firmware::flashing(app) {
        open(app, Page::Lamp);
    } else {
        app.exit(0);
    }
}

/// The app ends once the plugins stopped: a window on show would be frozen meanwhile.
pub fn hide_all(app: &AppHandle) {
    for window in app.webview_windows().into_values() {
        let _ = window.hide();
    }
}

/// The window gets no theme of its own, which would outlast a change of mode on Windows.
fn create_main(app: &AppHandle, page: Page) -> tauri::Result<()> {
    let theme = popup(app).map_or(Ok(Theme::Light), |popup| popup.theme())?;
    let address = WebviewUrl::App(format!("index.html#{page}").into());
    let window = WebviewWindowBuilder::new(app, MAIN, address)
        .title("Disled")
        .inner_size(MAIN_SIZE.0, MAIN_SIZE.1)
        .min_inner_size(MAIN_MIN_SIZE.0, MAIN_MIN_SIZE.1)
        .prevent_overflow()
        .background_color(background(theme))
        .browser_accelerator_keys(BROWSER_SHORTCUTS)
        .build()?;
    let (owner, painted) = (app.clone(), window.clone());
    window.on_window_event(move |event| match event {
        WindowEvent::ThemeChanged(theme) => paint(&painted, *theme),
        WindowEvent::Destroyed => main_closed(&owner),
        _ => {}
    });
    window.set_focus()
}

fn main_closed(app: &AppHandle) {
    control::input(app, Input::Preview(None));
    // A lamp streams until told to stop.
    app.state::<DeviceHandle>()
        .send(Command::SetTelemetry { period_ms: 0 });
    // Otherwise the update would keep waiting for a bootloader, and flash
    // the next one with no window to show it.
    firmware::cancel(app);
    firmware::dismiss(app);
}

/// The edges of a rectangle as AppKit counts them on macOS: in points, from
/// the bottom left corner of the main screen, upwards.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy)]
struct Edges {
    left: f64,
    right: f64,
    bottom: f64,
    top: f64,
}

/// A screen on macOS: the part that the menu bar and the Dock leave, and
/// whether the menu bar keeps its room there. It does not when it hides
/// itself, as over an app in full screen.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy)]
struct Screen {
    visible: Edges,
    menu_bar_kept: bool,
}

/// The top left corner of the popup on macOS: centred under the tray icon,
/// within the screen, and right under the menu bar where it keeps its room,
/// whatever the frame of the icon says: at launch, the new icon can still
/// sit a menu bar lower. Where the menu bar hides itself, against the bottom
/// of the icon, or of the screen when that is lower.
#[cfg(any(target_os = "macos", test))]
fn top_left_under(icon: Edges, screen: Screen, width: f64) -> (f64, f64) {
    let visible = screen.visible;
    let centred = (icon.left + icon.right - width) / 2.0;
    let x = centred.min(visible.right - width).max(visible.left);
    let y = if screen.menu_bar_kept {
        visible.top
    } else {
        icon.bottom.min(visible.top)
    };
    (x, y)
}

/// The top left corner of the popup on macOS, from the frame of the tray icon
/// and its screen, if any, and the screen in use. Under the icon when it sits
/// on a screen, or above it in the hidden menu bar of an app in full screen.
/// Otherwise in the top right corner, where the icons are: at launch, AppKit
/// has not placed the new icon yet, and its frame would put the popup under
/// the bottom of the screen.
#[cfg(any(target_os = "macos", test))]
fn panel_top_left(
    icon: Option<(Edges, Option<Screen>)>,
    in_use: Option<Screen>,
    width: f64,
) -> Option<(f64, f64)> {
    match (icon, in_use) {
        (Some((icon, Some(screen))), _) => Some(top_left_under(icon, screen, width)),
        (Some((icon, None)), Some(screen)) if icon.bottom >= screen.visible.top => {
            Some(top_left_under(icon, screen, width))
        }
        (_, screen) => screen.map(|screen| (screen.visible.right - width, screen.visible.top)),
    }
}

/// The popup as a panel on macOS. A plain window belongs to a single Space,
/// and macOS shows none over an app in full screen; giving it the keyboard
/// also activated the app, upon which macOS can switch to another Space. A
/// panel joins every Space, full screen ones included, and takes the keyboard
/// without activating the app. AppKit places and sizes it at once, in points
/// under the tray icon: tao would move it only once shown, at first from the
/// middle of the screen.
#[cfg(target_os = "macos")]
mod panel {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSScreen, NSWindow};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tauri::{Manager, WebviewWindow};
    use tauri_nspanel::{CollectionBehavior, Panel, StyleMask};

    use self::class::PopupPanel;
    use super::{Edges, Screen, panel_top_left};

    /// The class of the panel, in a module of its own: its macro imports
    /// AppKit names too.
    mod class {
        tauri_nspanel::tauri_panel! {
            panel!(PopupPanel {
                config: {
                    // A window without a title bar refuses the keyboard otherwise.
                    can_become_key_window: true
                }
            })
        }
    }

    /// Turns the popup into the panel, from the setup, on the main thread.
    pub fn convert(window: &WebviewWindow) {
        let panel = match PopupPanel::from_window(window) {
            Ok(panel) => panel,
            Err(error) => {
                log::warn!("make the popup a panel: {error}");
                return;
            }
        };
        // Should AppKit refuse it, the panel still shows, and a click in it
        // activates the app.
        let _ = panel.add_style_mask(StyleMask::empty().nonactivating_panel().into());
        panel.set_collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary()
                .into(),
        );
        window.app_handle().manage(panel);
    }

    /// Shows the panel under the tray icon, in front and with the keyboard,
    /// on the main thread that AppKit requires. False until the setup has
    /// made the panel, while a second launch can already ask for the popup.
    pub fn show(window: &WebviewWindow) -> bool {
        if window.try_state::<PopupPanel>().is_none() {
            return false;
        }
        let popup = window.clone();
        let _ = window.run_on_main_thread(move || {
            let (Some(panel), Some(mtm)) =
                (popup.try_state::<PopupPanel>(), MainThreadMarker::new())
            else {
                return;
            };
            // A hidden app shows none of its windows, after Cmd+H or the Hide
            // Others of another app. Activating it, as for a plain window,
            // would take the keyboard from the app in front.
            let app = NSApplication::sharedApplication(mtm);
            if app.isHidden() {
                app.unhideWithoutActivation();
            }
            place(panel.as_panel(), &popup, mtm);
            // In front before taking the keyboard, or it stays off the Space
            // of an app in full screen.
            panel.order_front_regardless();
            panel.make_key_window();
        });
        true
    }

    /// Gives the panel a new size, its top edge where it was, under the tray
    /// icon. False until the setup has made the panel.
    pub fn resize(window: &WebviewWindow, width: f64, height: f64) -> bool {
        if window.try_state::<PopupPanel>().is_none() {
            return false;
        }
        let popup = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Some(panel) = popup.try_state::<PopupPanel>() {
                let panel = panel.as_panel();
                let frame = panel.frame();
                let origin = NSPoint::new(frame.origin.x, frame.max().y - height);
                panel.setFrame_display(NSRect::new(origin, NSSize::new(width, height)), true);
            }
        });
        true
    }

    /// Puts the panel under the tray icon, or in the top right corner of the
    /// screen in use (panel_top_left).
    fn place(panel: &NSWindow, popup: &WebviewWindow, mtm: MainThreadMarker) {
        let width = panel.frame().size.width;
        let in_use = NSScreen::mainScreen(mtm)
            .map(|screen| self::screen((screen.frame(), screen.visibleFrame())));
        let icon = crate::tray::icon_frame(popup.app_handle())
            .map(|(icon, screen)| (edges(icon), screen.map(self::screen)));
        if let Some((x, y)) = panel_top_left(icon, in_use, width) {
            panel.setFrameTopLeftPoint(NSPoint::new(x, y));
        }
    }

    fn edges(rect: NSRect) -> Edges {
        Edges {
            left: rect.min().x,
            right: rect.max().x,
            bottom: rect.min().y,
            top: rect.max().y,
        }
    }

    /// A screen, from its frame and the part of it that the menu bar and the
    /// Dock leave.
    fn screen((frame, visible): (NSRect, NSRect)) -> Screen {
        Screen {
            visible: edges(visible),
            menu_bar_kept: visible.max().y < frame.max().y,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popup_opens_above_the_tray_icon_within_the_screen() {
        // A screen of 1920 × 1080 over a taskbar of 40 pixels.
        let area = PhysicalRect {
            position: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(1920, 1040),
        };
        let popup = PhysicalSize::new(360, 500);
        let icon = |x| {
            Some(PhysicalRect {
                position: PhysicalPosition::new(x, 1040),
                size: PhysicalSize::new(24, 40),
            })
        };
        for (icon, popup, corner) in [
            (icon(1000), popup, (832, 540)),
            (icon(1890), popup, (1560, 540)),
            (None, popup, (1560, 540)),
            // Taller than the screen, its top stays in sight.
            (icon(1000), PhysicalSize::new(360, 1200), (832, 0)),
        ] {
            assert_eq!(above(icon, area, popup), corner.into());
        }
    }

    /// A screen of 1512 × 982 points on macOS, under a menu bar of 37 points.
    const VISIBLE: Edges = Edges {
        left: 0.0,
        right: 1512.0,
        bottom: 0.0,
        top: 945.0,
    };
    const DESKTOP: Screen = Screen {
        visible: VISIBLE,
        menu_bar_kept: true,
    };

    fn icon(left: f64) -> Edges {
        Edges {
            left,
            right: left + 30.0,
            bottom: 945.0,
            top: 982.0,
        }
    }

    #[test]
    fn on_macos_the_popup_opens_under_the_tray_icon_within_its_screen() {
        let on_the_left = Screen {
            visible: Edges {
                left: -1512.0,
                right: 0.0,
                ..VISIBLE
            },
            ..DESKTOP
        };
        // At launch, the new icon can still sit a menu bar lower.
        let new = Edges {
            bottom: 908.0,
            top: 945.0,
            ..icon(1000.0)
        };
        for (icon, screen, corner) in [
            (icon(1000.0), DESKTOP, (835.0, 945.0)),
            (icon(1470.0), DESKTOP, (1152.0, 945.0)),
            (icon(-1505.0), on_the_left, (-1512.0, 945.0)),
            (new, DESKTOP, (835.0, 945.0)),
        ] {
            assert_eq!(top_left_under(icon, screen, POPUP_WIDTH), corner);
        }
    }

    #[test]
    fn on_macos_the_popup_opens_under_the_menu_bar_of_an_app_in_full_screen() {
        // A menu bar that hides itself leaves the whole screen; shown over
        // the app, it holds the icon.
        let whole = Screen {
            visible: Edges {
                top: 982.0,
                ..VISIBLE
            },
            menu_bar_kept: false,
        };
        let corner = (835.0, 945.0);
        assert_eq!(top_left_under(icon(1000.0), whole, POPUP_WIDTH), corner);
        // Hidden above the screen, the icon leaves the popup under the place
        // of the menu bar.
        let hidden = Edges {
            bottom: 982.0,
            top: 1019.0,
            ..icon(1000.0)
        };
        assert_eq!(top_left_under(hidden, DESKTOP, POPUP_WIDTH), corner);
    }

    #[test]
    fn on_macos_the_popup_takes_the_corner_until_the_icon_has_a_place() {
        let under = Some((835.0, 945.0));
        let corner = Some((1512.0 - POPUP_WIDTH, 945.0));
        // At launch, the new icon still has its first frame, at the bottom
        // of the screen and on none.
        let unplaced = Edges {
            left: 0.0,
            right: 30.0,
            bottom: 0.0,
            top: 37.0,
        };
        for (icon, place) in [
            (Some((icon(1000.0), Some(DESKTOP))), under),
            // Hidden above the screen, over an app in full screen.
            (Some((icon(1000.0), None)), under),
            (Some((unplaced, None)), corner),
            (None, corner),
        ] {
            assert_eq!(panel_top_left(icon, Some(DESKTOP), POPUP_WIDTH), place);
        }
    }
}
