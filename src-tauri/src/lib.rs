//! The app's side of its two windows, the full app and the quick panel by the
//! clock. `screens` finds the monitors and reads their settings, `change`
//! writes one; the rest is the tray icon and where the panel goes.

mod wallpaper;

use dimple_core::Outcome;
use dimple_core::ddc::{self, Monitor};
use dimple_core::settings::{self, Listed, Setting};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// The monitors as last found, kept so a change doesn't look for them again.
/// It sits in a Mutex (a lock): only one command talks to a monitor at a
/// time, which DDC/CI needs anyway.
#[derive(Default)]
struct Desk {
    monitors: Vec<Monitor>,
    /// A standard monitor's own list of codes and values, by model id.
    /// Asking for it takes a second or two, so it's asked once.
    lists: HashMap<String, Vec<Listed>>,
    /// Every setting a model has answered for, and what it said last.
    heard: HashMap<(String, u8), ddc::Value>,
    /// What the last read found, for the second window to start from.
    last: Option<Vec<Screen>>,
}

// `Serialize` lets Tauri hand these to the page as JSON.
#[derive(Serialize, Clone)]
struct Screen {
    number: usize,
    name: String,
    id: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    controls: Vec<Control>,
}

#[derive(Serialize, Clone)]
struct Control {
    name: &'static str,
    title: &'static str,
    group: &'static str,
    hint: &'static str,
    value: u32,
    /// The top of a number's range; 0 for a choice.
    max: u32,
    /// Empty for a number.
    choices: Vec<Choice>,
    /// Set when changing it could lock you out; the page must ask first.
    caution: Option<&'static str>,
    unproven: bool,
}

#[derive(Serialize, Clone)]
struct Choice {
    value: u32,
    name: String,
}

/// What the monitor reports after a change, and whether that is what was sent.
#[derive(Serialize, Clone)]
struct Change {
    value: u32,
    kept: bool,
}

/// Every setting the monitors answer for. `fresh` finds and reads them again;
/// without it the last read will do, if there is one.
// `(async)` runs it off the main thread: reading takes a second or more and
// would freeze the window otherwise.
#[tauri::command(async)]
fn screens(desk: State<Mutex<Desk>>, fresh: bool) -> Vec<Screen> {
    let mut desk = desk.lock().unwrap();
    if !fresh && let Some(last) = &desk.last {
        return last.clone();
    }
    let found = read_screens(&mut desk);
    desk.last = Some(found.clone());
    found
}

fn read_screens(desk: &mut Desk) -> Vec<Screen> {
    desk.monitors = ddc::all();
    // Borrow the two fields separately: one is read while the other is filled.
    let Desk { monitors, lists, heard, .. } = desk;

    let mut found = Vec::new();
    for m in monitors.iter() {
        let table = settings::for_model(&m.id);
        // Read first; only a monitor that answers is worth asking for its list.
        let read = read_all(table, |s| m.get(s.code, 2), |s| heard.get(&(m.id.clone(), s.code)).copied());
        for (s, v) in &read {
            heard.insert((m.id.clone(), s.code), *v);
        }
        if !read.is_empty() && settings::is_standard(&m.id) && !lists.contains_key(&m.id) {
            // Kept only once it has come through, so a missed one is asked for again.
            let list = (0..3).find_map(|_| {
                sleep(BREATH);
                m.capabilities().map(|text| settings::listed(&text)).filter(|list| !list.is_empty())
            });
            if let Some(list) = list {
                lists.insert(m.id.clone(), list);
            }
        }
        let listed = lists.get(&m.id);

        let controls = read
            .into_iter()
            .filter_map(|(s, v)| {
                let is_choice = !s.choices.is_empty();
                // A choice's value is its low byte; some monitors put more above it.
                let value = if is_choice { v.current & 0xFF } else { v.current };
                if made_up(s, listed, value) {
                    return None;
                }
                Some(Control {
                    name: s.name,
                    title: s.title,
                    group: s.group,
                    hint: s.hint,
                    value,
                    max: if is_choice { 0 } else { v.max },
                    choices: choices_for(s, listed),
                    caution: settings::risk(&m.id, s.code),
                    unproven: s.unproven,
                })
            })
            .collect();

        found.push(Screen {
            number: m.number,
            name: m.name.clone(),
            id: m.id.clone(),
            x: m.x,
            y: m.y,
            width: m.width,
            height: m.height,
            controls,
        });
    }
    found
}

/// Between two questions, or a monitor may skip one or repeat its last answer.
const BREATH: Duration = Duration::from_millis(40);

/// Read a monitor's settings, allowing for one that drops an answer now and
/// then: what it missed is asked for once more, and a setting it has answered
/// for before (`heard`) keeps its last value rather than vanish.
fn read_all(
    table: &'static [Setting],
    ask: impl Fn(&Setting) -> Option<ddc::Value>,
    heard: impl Fn(&Setting) -> Option<ddc::Value>,
) -> Vec<(&'static Setting, ddc::Value)> {
    let paced = |s: &Setting| {
        sleep(BREATH);
        ask(s)
    };
    let mut answers: Vec<Option<ddc::Value>> = Vec::new();
    for s in table {
        // Three misses and nothing else: it isn't listening at all.
        if answers.len() == 3 && answers.iter().all(Option::is_none) {
            return Vec::new();
        }
        answers.push(paced(s));
    }
    for (s, answer) in table.iter().zip(&mut answers) {
        // A choice with no name may be a slip as well.
        let odd = |v: &ddc::Value| !s.choices.is_empty() && !s.choices.iter().any(|(c, _)| *c == v.current & 0xFF);
        if answer.as_ref().is_none_or(odd) {
            *answer = paced(s).or(*answer).or_else(|| heard(s));
        }
    }
    table.iter().zip(answers).filter_map(|(s, v)| Some((s, v?))).collect()
}

/// A setting's choices: the ones the monitor itself lists when it lists any,
/// else every one in the table. Only values with a name: a bare number tells
/// nobody anything, and `change` would refuse it anyway.
fn choices_for(setting: &Setting, listed: Option<&Vec<Listed>>) -> Vec<Choice> {
    let own = listed.and_then(|list| list.iter().find(|l| l.code == setting.code)).map(|l| &l.values);
    let named = |only_own: bool| -> Vec<Choice> {
        setting
            .choices
            .iter()
            .filter(|(value, _)| !only_own || own.is_some_and(|own| own.iter().any(|v| *v as u32 == *value)))
            .map(|(value, name)| Choice { value: *value, name: name.to_string() })
            .collect()
    };
    let mine = named(true);
    if mine.is_empty() { named(false) } else { mine }
}

/// Some monitors answer for settings they don't have, with a number that means
/// nothing. True when a choice's value has no name and the monitor's own list
/// leaves the setting out.
fn made_up(setting: &Setting, listed: Option<&Vec<Listed>>, value: u32) -> bool {
    !setting.choices.is_empty()
        && !setting.choices.iter().any(|(v, _)| *v == value)
        && listed.is_some_and(|list| !list.is_empty() && !list.iter().any(|l| l.code == setting.code))
}

/// Change one setting on one monitor, then say what the monitor reports.
/// `confirmed` must be true for a setting that carries a caution.
#[tauri::command(async)]
fn change(
    desk: State<Mutex<Desk>>,
    number: usize,
    name: String,
    value: u32,
    confirmed: bool,
) -> Result<Change, String> {
    let desk = desk.lock().unwrap();
    let m = desk
        .monitors
        .iter()
        .find(|m| m.number == number)
        .ok_or("That monitor is no longer there. Read the screens again.")?;
    let setting = settings::by_name(settings::for_model(&m.id), &name)
        .ok_or_else(|| format!("{} has no setting called {name}.", m.name))?;
    let before = m
        .get(setting.code, 3)
        .ok_or_else(|| format!("{} gave no answer for {}.", m.name, setting.title))?;

    if let Some(why) = dimple_core::refusal(m, setting.code, setting.title, Some(before)) {
        return Err(why);
    }
    // Only values the setting allows: inside a number's range, or one of the choices.
    let is_choice = !setting.choices.is_empty();
    if is_choice && !setting.choices.iter().any(|(v, _)| *v == value) {
        return Err(format!("{value} is not one of the choices for {}.", setting.title));
    }
    if !is_choice && before.max > 0 && value > before.max {
        return Err(format!("{} goes from 0 to {}.", setting.title, before.max));
    }
    if settings::risk(&m.id, setting.code).is_some() && !confirmed {
        return Err(format!("Changing {} needs a yes first.", setting.title));
    }

    match dimple_core::write(m, setting.code, value)? {
        Outcome::Kept => Ok(Change { value, kept: true }),
        Outcome::Reports(other) => Ok(Change {
            value: if is_choice { other & 0xFF } else { other },
            kept: false,
        }),
        Outcome::Unread => Err(format!(
            "{} took the change to {} but gave no answer afterwards.",
            m.name, setting.title
        )),
    }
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
        .invoke_handler(tauri::generate_handler![screens, change, fit_panel, close_panel, open_full, wallpaper_pixels])
        .run(tauri::generate_context!())
        .expect("Dimple could not start");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_dropped_answer_does_not_lose_the_setting() {
        let value = |current| Some(ddc::Value { current, max: 100 });
        let asked = RefCell::new(HashMap::<&str, u32>::new());
        let ask = |s: &Setting| {
            let mut asked = asked.borrow_mut();
            let times = asked.entry(s.name).or_default();
            *times += 1;
            match (s.name, *times) {
                ("green", 1) | ("mute", _) | ("volume", _) => None, // green slips once, the others stay silent
                ("input", 1) => value(9),                           // a slip that a second question clears up
                ("input", _) => value(17),
                ("power", _) => value(9), // means nothing, however often it is asked
                _ => value(1),
            }
        };
        let heard = |s: &Setting| if s.name == "volume" { value(33) } else { None };
        let read: HashMap<&str, u32> = read_all(settings::SETTINGS, ask, heard).into_iter().map(|(s, v)| (s.name, v.current)).collect();
        assert_eq!(read["green"], 1);
        assert_eq!(read["input"], 17);
        assert_eq!(read["volume"], 33);
        assert_eq!(read["power"], 9);
        assert!(!read.contains_key("mute"));
        // a monitor that says nothing is given up on, whatever it said before
        assert!(read_all(settings::SETTINGS, |_| None, |_| value(1)).is_empty());
    }

    #[test]
    fn numbers_without_a_name_are_not_choices() {
        let (input, power) = (settings::by_name(settings::SETTINGS, "input").unwrap(), settings::by_name(settings::SETTINGS, "power").unwrap());
        let listed = settings::listed("vcp(10 60(0F 11 09))");
        let names: Vec<String> = choices_for(input, Some(&listed)).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["dp1", "hdmi1"]);
        // power isn't on this monitor's list and 9 is no power state: leave it out
        assert!(made_up(power, Some(&listed), 9));
        // a value with a name, a listed setting or no list at all: keep it
        assert!(!made_up(power, Some(&listed), 1));
        assert!(!made_up(input, Some(&listed), 9));
        assert!(!made_up(power, None, 9));
        assert!(!made_up(power, Some(&Vec::new()), 9));
        assert_eq!(choices_for(power, None).len(), 5);
    }

    /// Reads this PC's real monitors and prints what the window would get.
    /// It changes nothing. Run it with:
    /// cargo test -p dimple live_screens -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_screens() {
        // twice, as the app does when it reads again
        let mut desk = Desk::default();
        read_screens(&mut desk);
        for screen in read_screens(&mut desk) {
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
