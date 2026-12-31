//! The app's side of its two windows, the full app and the quick panel by the
//! clock. `screens` finds the monitors and reads their settings, `change`
//! writes one; the rest is the tray icon and where the panel goes.

mod wallpaper;

use dimple_core::desk::{Change, Desk, Screen};
use dimple_core::presets;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Every setting the monitors answer for (see `Desk::screens`).
// `(async)` runs it off the main thread: reading takes a second or more and
// would freeze the window otherwise.
#[tauri::command(async)]
fn screens(desk: State<Mutex<Desk>>, fresh: bool) -> Vec<Screen> {
    desk.lock().unwrap().screens(fresh)
}

/// Change one setting on one monitor (see `Desk::change`).
#[tauri::command(async)]
fn change(desk: State<Mutex<Desk>>, number: usize, name: String, value: u32, confirmed: bool) -> Result<Change, String> {
    desk.lock().unwrap().change(number, &name, value, confirmed)
}

/// The brightnesses saved for Day, Evening and Night: by preset, then by model id.
#[tauri::command(async)]
fn saved_presets() -> presets::Saved {
    presets::saved()
}

#[tauri::command(async)]
fn save_preset(name: String, levels: BTreeMap<String, u32>) -> Result<presets::Saved, String> {
    // both windows can get here at once, when they first start
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    presets::save(&name, &levels)
}

/// The tray icon on the desktop, in real pixels.
#[derive(Default, Clone, Copy)]
struct Icon {
    middle: f64,
    top: f64,
    bottom: f64,
}

/// Where the quick panel belongs: the the tray icon it was opened
/// from. `hidden` is when it last closed, so that the click on the icon that
/// closed it (by taking the focus) doesn't open it straight away again.
#[derive(Default)]
struct Panel {
    anchor: Icon,
    hidden: Option<Instant>,
}

/// Room around the panel's card for its shadow, in the page's pixels. Matches
/// the padding on `body.panel` in src/style.css.
const PANEL_WIDTH: f64 = 428.0;

/// Put the panel beside the tray icon, `height` page pixels tall, inside the
/// part of that screen the taskbar leaves free.
fn place_panel(app: &AppHandle, height: f64) -> tauri::Result<()> {
    let anchor = app.state::<Mutex<Panel>>().lock().unwrap().anchor;
    let Some(panel) = app.get_webview_window("panel") else { return Ok(()) };
    let Some(screen) = app.monitor_from_point(anchor.middle, anchor.top)?.or(app.primary_monitor()?) else {
        return Ok(());
    };
    let scale = screen.scale_factor();
    let area = screen.work_area();
    let (left, top) = (area.position.x as f64, area.position.y as f64);
    let (right, bottom) = (left + area.size.width as f64, top + area.size.height as f64);
    let width = PANEL_WIDTH * scale;
    let x = (anchor.middle - width / 2.0).min(right - width).max(left);

    // Above the icon, or below it when the taskbar is at the top. Going by the
    // icon as well as the free area keeps clear of a taskbar that hides itself,
    // which takes no room but is out while its icon is clicked.
    let (y, height) = if anchor.top < (top + bottom) / 2.0 {
        let y = top.max(anchor.bottom);
        (y, (height * scale).min(bottom - y))
    } else {
        let floor = bottom.min(anchor.top);
        let height = (height * scale).min(floor - top);
        (floor - height, height)
    };
    panel.set_position(PhysicalPosition::new(x, y))?;
    panel.set_size(PhysicalSize::new(width, height))?;
    Ok(())
}

fn hide_panel(app: &AppHandle) {
    if let Some(panel) = app.get_webview_window("panel") {
        let _ = panel.hide();
    }
    app.state::<Mutex<Panel>>().lock().unwrap().hidden = Some(Instant::now());
}

/// A click on the tray icon.
fn toggle_panel(app: &AppHandle, at: Icon) {
    let Some(panel) = app.get_webview_window("panel") else { return };
    if panel.is_visible().unwrap_or(false) {
        return hide_panel(app);
    }
    {
        let state = app.state::<Mutex<Panel>>();
        let mut state = state.lock().unwrap();
        if state.hidden.is_some_and(|t| t.elapsed() < Duration::from_millis(350)) {
            return;
        }
        state.anchor = at;
    }
    let scale = panel.scale_factor().unwrap_or(1.0);
    let height = panel.inner_size().map(|s| s.height as f64 / scale).unwrap_or(640.0);
    let _ = place_panel(app, height);
    let _ = panel.show();
    let _ = panel.set_focus();
    let _ = app.emit_to("panel", "opened", ());
}

fn show_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
        let _ = app.emit_to("main", "opened", ());
    }
}

/// The panel's page says how tall it is, now and whenever that changes.
#[tauri::command]
fn fit_panel(app: AppHandle, height: f64) -> Result<(), String> {
    place_panel(&app, height).map_err(|e| e.to_string())
}

#[tauri::command]
fn close_panel(app: AppHandle) {
    hide_panel(&app);
}

#[tauri::command]
fn open_full(app: AppHandle) {
    hide_panel(&app);
    show_main(&app);
}

/// The desktop in small, for an accent colour that goes with it.
#[tauri::command(async)]
fn wallpaper_pixels() -> Result<Vec<u8>, String> {
    wallpaper::pixels().ok_or_else(|| "Windows didn't show the wallpaper.".to_string())
}

/// The icon by the clock: a click opens the quick panel, a right click a menu.
fn add_tray(app: &tauri::App) -> tauri::Result<()> {
    let starts = app.autolaunch().is_enabled().unwrap_or(false);
    let open = MenuItem::with_id(app, "open", "Open the full app", true, None::<&str>)?;
    let start = CheckMenuItem::with_id(app, "start", "Start with Windows", true, starts, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Dimple", true, None::<&str>)?;
    let line = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &start, &line, &quit])?;

    let mut tray = TrayIconBuilder::with_id("dimple").tooltip("Dimple").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(move |app, event| match event.id().as_ref() {
        "open" => show_main(app),
        "start" => {
            let auto = app.autolaunch();
            let on = auto.is_enabled().unwrap_or(false);
            let _ = if on { auto.disable() } else { auto.enable() };
            let _ = start.set_checked(auto.is_enabled().unwrap_or(false));
        }
        "quit" => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } = event {
            let (at, size) = (rect.position.to_physical::<f64>(1.0), rect.size.to_physical::<f64>(1.0));
            let icon = Icon { middle: at.x + size.width / 2.0, top: at.y, bottom: at.y + size.height };
            toggle_panel(tray.app_handle(), icon);
        }
    })
    .build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        // Starting Dimple again brings up the one that is already running.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--tray"])))
        .manage(Mutex::new(Desk::default()))
        .manage(Mutex::new(Panel::default()))
        .setup(|app| {
            add_tray(app)?;
            // Started with Windows: only the icon, no window.
            if !std::env::args().any(|a| a == "--tray") {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| match (window.label(), event) {
            ("panel", WindowEvent::Focused(false)) => hide_panel(window.app_handle()),
            // Closing the full window keeps the icon; Quit is in its menu.
            ("main", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![screens, change, saved_presets, save_preset, fit_panel, close_panel, open_full, wallpaper_pixels])
        .run(tauri::generate_context!())
        .expect("Dimple could not start");
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Reads this PC's real monitors and prints what the window would get.
    /// It changes nothing. Run it with:
    /// cargo test -p dimple live_screens -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_screens() {
        // twice, as the app does when it reads again
        let mut desk = Desk::default();
        desk.screens(true);
        for screen in desk.screens(true) {
            println!(
                "{} {} ({}) {}x{} at {},{}",
                screen.number, screen.name, screen.id, screen.width, screen.height, screen.x, screen.y
            );
            for c in &screen.controls {
                let choices: Vec<&str> = c.choices.iter().map(|x| x.name.as_str()).collect();
                println!(
                    "   {:<10} {:<16} {:<13} value {:<4} max {:<4} {}{}{}",
                    c.name,
                    c.title,
                    c.group,
                    c.value,
                    c.max,
                    choices.join(" "),
                    if c.caution.is_some() { "  [asks first]" } else { "" },
                    if c.unproven { "  [unproven]" } else { "" },
                );
            }
        }
    }
}
