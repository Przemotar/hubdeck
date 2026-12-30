//! Tray icon: the app keeps running with the window closed. The menu opens the window, switches
//! profiles, pauses the deck, turns autostart on or off, opens the log folder and quits.

use std::sync::Mutex;

use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::OpenerExt as _;

use crate::deck::Deck;
use crate::engine::Engine;

const TRAY_ID: &str = "main";

/// What the menu shows; the menu is rebuilt only when this changes.
static SHOWN: Mutex<String> = Mutex::new(String::new());

#[cfg(target_os = "macos")]
const AUTOSTART_TEXT: &str = "Open at login";
#[cfg(not(target_os = "macos"))]
const AUTOSTART_TEXT: &str = "Start with Windows";

/// Show the settings window, creating it if it was closed (a closed window frees its web view,
/// ~300 MB, so HubDeck in the tray stays small).
/// Each hide of the main window gets a number; showing it again makes the pending free a no-op.
static HIDDEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// The main window is hidden by its X (the engine sends it no pictures meanwhile).
static HIDDEN_NOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the main window was hidden by its X and not shown again.
pub fn main_hidden() -> bool {
    HIDDEN_NOW.load(std::sync::atomic::Ordering::SeqCst)
}

/// When the main window was last asked whether it is seen (ms of this run, 0 = ask), and what it said.
static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Whether the main window is open on the screen (one hidden by its X counts as closed: `is_visible` stayed true for it on the
/// test copy). Asking the window goes through the main thread and waits for it, so the answer holds for half a second; the engine
/// asked for every picture. Opening and hiding it counts at once.
pub fn main_open(app: &AppHandle) -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    if main_hidden() {
        return false;
    }
    // even: seen, odd: not
    let now = (START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1) * 2;
    let was = SEEN.load(SeqCst);
    if was != 0 && now.saturating_sub(was) < 1000 {
        return was.is_multiple_of(2);
    }
    let open = app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false));
    // shown while it was asked: the next picture asks again
    let _ = SEEN.compare_exchange(was, now + u64::from(!open), SeqCst, SeqCst);
    open
}

/// How long a closed window keeps what was open in it before its web view is freed.
const KEEP_HIDDEN: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// The window's X: hide it, so coming back soon finds it as it was, and free the web view (about
/// 400 MB) only after `KEEP_HIDDEN` (owner's pick 1a, 2026-10-22; until then it was destroyed at once).
pub fn hide_main(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let _ = w.hide();
    HIDDEN_NOW.store(true, std::sync::atomic::Ordering::SeqCst);
    log::info!("window: hidden by its X (kept {} min)", KEEP_HIDDEN.as_secs() / 60);
    let this_hide = HIDDEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        // a walk on the test copy shortens the wait (HUBDECK_KEEP_HIDDEN_SECS)
        let keep = std::env::var("HUBDECK_KEEP_HIDDEN_SECS").ok().and_then(|v| v.parse().ok()).map(std::time::Duration::from_secs).unwrap_or(KEEP_HIDDEN);
        std::thread::sleep(keep);
        if HIDDEN.load(std::sync::atomic::Ordering::SeqCst) != this_hide {
            return; // shown (or hidden again) meanwhile: `show_main` counts up
        }
        let main = app.clone();
        let sent = app.run_on_main_thread(move || match main.get_webview_window("main") {
            Some(w) => {
                log::info!("window: freed after {} s hidden", keep.as_secs());
                if let Err(e) = w.destroy() {
                    log::warn!("window: cannot free it: {e}");
                }
            }
            None => log::info!("window: already gone"),
        });
        if let Err(e) = sent {
            log::warn!("window: cannot free it: {e}");
        }
    });
}

/// macOS: HubDeck with its icon in the Dock or only in the menu bar (#32). Without the icon there is no
/// app menu either; the window opens from the menu bar. Elsewhere there is no such icon.
pub fn dock(app: &AppHandle, hide: bool) {
    #[cfg(target_os = "macos")]
    {
        let policy = if hide { tauri::ActivationPolicy::Accessory } else { tauri::ActivationPolicy::Regular };
        if let Err(e) = app.set_activation_policy(policy) {
            log::warn!("Dock icon: {e}");
        }
        // the change takes the window behind the other apps: it was open, so it comes back
        if app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false)) {
            show_main(app);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, hide);
}

pub fn show_main(app: &AppHandle) {
    HIDDEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    HIDDEN_NOW.store(false, std::sync::atomic::Ordering::SeqCst);
    let window = match app.get_webview_window("main") {
        Some(w) => Some(w),
        None => app.config().app.windows.iter().find(|w| w.label == "main").and_then(|cfg| match tauri::WebviewWindowBuilder::from_config(app, cfg).and_then(|b| b.build()) {
            Ok(w) => Some(w),
            Err(e) => {
                log::warn!("cannot open the window: {e}");
                None
            }
        }),
    };
    if let Some(w) = window {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        SEEN.store(0, std::sync::atomic::Ordering::SeqCst);
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let mut builder =
        TrayIconBuilder::with_id(TRAY_ID).tooltip("HubDeck").show_menu_on_left_click(false).on_menu_event(|app, event| on_menu(app, event.id().as_ref())).on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    refresh(app);
    Ok(())
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "open" | "update" => show_main(app),
        "games" => {
            if let Some(engine) = app.try_state::<Engine>() {
                engine.lock().games_request = Some(true);
            }
        }
        "pause" => {
            let deck = app.state::<Deck>();
            deck.set_paused(!deck.is_paused());
        }
        "autostart" => {
            let manager = app.autolaunch();
            let result = if manager.is_enabled().unwrap_or(false) { manager.disable() } else { manager.enable() };
            if let Err(e) = result {
                log::warn!("autostart: {e}");
            }
        }
        "diagnostics" => {
            if let Err(e) = save_diagnostics(app) {
                log::warn!("diagnostics: {e}");
            }
        }
        "logs" => {
            if let Ok(dir) = app.path().app_log_dir() {
                let _ = std::fs::create_dir_all(&dir);
                if let Err(e) = app.opener().open_path(dir.to_string_lossy(), None::<&str>) {
                    log::warn!("open log folder: {e}");
                }
            }
        }
        "pin" => {
            if let Some(engine) = app.try_state::<Engine>() {
                let pinned = engine.lock().store.settings.pinned;
                if let Err(e) = engine.set_pinned(!pinned) {
                    log::warn!("tray: {e}");
                }
            }
        }
        "quit" => {
            // the windows of his desks are not left in the taskbar with nothing to bring them back
            if let Some(engine) = app.try_state::<Engine>() {
                engine.desks_back();
            }
            app.exit(0);
        }
        other => {
            if let Some(profile) = other.strip_prefix("profile:")
                && let Some(engine) = app.try_state::<Engine>()
                && let Err(e) = engine.activate(profile)
            {
                log::warn!("tray: {e}");
            }
        }
    }
    refresh(app);
}

/// "Save diagnostics" from the window (Settings > Help and feedback), the same as the tray item.
#[tauri::command]
pub fn diagnostics_save(app: AppHandle) -> Result<(), String> {
    save_diagnostics(&app)
}

/// The short diagnostics for the bug form (Report a problem).
#[tauri::command]
pub fn diagnostics_brief(app: AppHandle) -> Result<String, String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    Ok(crate::engine::diagnostics::brief(&dir.join("hubdeck.log"), &app.package_info().version.to_string(), &app.state::<Deck>().snapshot(), &app.state::<Deck>().heard()))
}

/// Write the diagnostics file into the log folder and show it.
fn save_diagnostics(app: &AppHandle) -> Result<(), String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    let engine = app.try_state::<Engine>().ok_or("engine not running")?;
    let settings = {
        let s = engine.lock();
        // addresses, paths, keys and names of the user's: only whether they are set
        crate::engine::diagnostics::settings_view(&serde_json::to_value(&s.store.settings).unwrap_or_default())
    };
    let deck = app.state::<Deck>().snapshot();
    let path =
        crate::engine::diagnostics::write(&dir, &dir.join("hubdeck.log"), &app.package_info().version.to_string(), &deck, &app.state::<Deck>().heard(), &settings, &crate::engine::plugins::list())
            .map_err(|e| e.to_string())?;
    if crate::automation::blocks_opening(&path.to_string_lossy()) {
        return Ok(());
    }
    app.opener().reveal_item_in_dir(&path).map_err(|e| e.to_string())
}

/// A test copy keeps its "starts with the system" here, never in the system (it would start the
/// test build at the next login).
static TEST_AUTOSTART: Mutex<bool> = Mutex::new(false);

/// Whether HubDeck starts with the system; Settings > General and the tray show the same switch.
#[tauri::command]
pub fn autostart_get(app: AppHandle) -> bool {
    if crate::automation::get().is_some() {
        return *TEST_AUTOSTART.lock().unwrap_or_else(|e| e.into_inner());
    }
    app.autolaunch().is_enabled().unwrap_or(false)
}

/// Turns starting with the system on or off; returns what the system says now.
#[tauri::command]
pub fn autostart_set(app: AppHandle, on: bool) -> Result<bool, String> {
    if crate::automation::get().is_some() {
        *TEST_AUTOSTART.lock().unwrap_or_else(|e| e.into_inner()) = on;
        return Ok(on);
    }
    let manager = app.autolaunch();
    if on { manager.enable() } else { manager.disable() }.map_err(|e| e.to_string())?;
    log::info!("autostart: {} (from the window)", if on { "on" } else { "off" });
    refresh(&app);
    Ok(manager.is_enabled().unwrap_or(false))
}

/// Rebuild the menu and tooltip if the profiles, the active one, pause or autostart changed.
pub fn refresh(app: &AppHandle) {
    if app.tray_by_id(TRAY_ID).is_none() {
        return;
    }
    let Some(engine) = app.try_state::<Engine>() else { return };
    let state = engine.lock().state();
    let paused = app.state::<Deck>().is_paused();
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let profiles: Vec<String> = state.profiles.iter().map(|p| format!("{}={}", p.id, p.name)).collect();
    let update = crate::update::available_version();
    let shown: Vec<_> = state.hubs.iter().map(|h| &h.active).collect();
    let signature = format!("{profiles:?}|{shown:?}|{:?}|{paused}|{autostart}|{}|{update:?}", state.active, state.pinned);
    {
        let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
        if *shown == signature {
            return;
        }
        *shown = signature;
    }
    // the menu can be changed on the main thread only. Posted there, not waited for: a thread that waited here while it held a lock
    // the main thread wanted stood for good, and the window with it (2026-12-23, the end of the first minutes)
    let main = app.clone();
    let _ = app.run_on_main_thread(move || show(&main, &state, paused, autostart, update));
}

/// Puts the menu and the tooltip on the tray; on the main thread.
fn show(app: &AppHandle, state: &crate::engine::EngineState, paused: bool, autostart: bool, update: Option<String>) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };
    let active_name = state.profiles.iter().find(|p| Some(&p.id) == state.active.as_ref()).map(|p| p.name.clone()).unwrap_or_default();
    let build = || -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
        let mut profiles = SubmenuBuilder::new(app, "Profile");
        for p in &state.profiles {
            let item = CheckMenuItemBuilder::with_id(format!("profile:{}", p.id), &p.name)
                .checked(state.active.as_deref() == Some(p.id.as_str()) || state.hubs.iter().any(|h| h.active.as_ref() == Some(&p.id)))
                .build(app)?;
            profiles = profiles.item(&item);
        }
        let pause = CheckMenuItemBuilder::with_id("pause", "Pause deck").checked(paused).build(app)?;
        let pin = CheckMenuItemBuilder::with_id("pin", "Pin this profile (no automatic switching)").checked(state.pinned).build(app)?;
        let autostart = CheckMenuItemBuilder::with_id("autostart", AUTOSTART_TEXT).checked(autostart).build(app)?;
        let mut menu = MenuBuilder::new(app);
        // a newer version found: first in the menu; it opens the window, whose banner installs it
        if let Some(v) = &update {
            menu = menu.text("update", format!("Update to HubDeck {v}...")).separator();
        }
        let mut menu = menu.text("open", "Open HubDeck");
        if crate::engine::games::GAMES_ENABLED {
            menu = menu.text("games", "Play games on the deck");
        }
        menu.separator()
            .item(&profiles.build()?)
            .item(&pin)
            .item(&pause)
            .separator()
            .item(&autostart)
            .text("logs", "Open log folder")
            .text("diagnostics", "Save diagnostics for a bug report")
            .separator()
            .text("quit", "Quit")
            .build()
    };
    match build() {
        Ok(menu) => {
            let _ = tray.set_menu(Some(menu));
        }
        Err(e) => log::warn!("tray menu: {e}"),
    }
    let tooltip = match (paused, active_name.is_empty()) {
        (true, _) => "HubDeck · paused".to_string(),
        (false, true) => "HubDeck".to_string(),
        (false, false) => format!("HubDeck · {active_name}"),
    };
    let _ = tray.set_tooltip(Some(tooltip));
}
