//! Picking a part of the screen for a "Live cut-out" ([`super::cutout`]): one window of ours over each monitor, see-through,
//! on which the user draws a box with the mouse over any window. The box belongs to the window under where it began.
//!
//! It opens only from the button in the key's editor (`cut_pick`) and from a press on such a key that shows nothing yet
//! ([`from_deck`]; the owner pressed it and read "Pick a part first", 2026-12-22: "o co chodzi?"). Esc, the right button, Cancel, a minute and a half
//! without a box, or a page that does not come up within some seconds take the windows away again: nothing of ours may
//! stay over the user's screen. A test copy has one pretended monitor far off the screens, over its own window.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tauri::async_runtime::Sender;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::cutout::Spec;
use super::wins::{self, Win};

/// Left, top, width, height in the screen's own points.
type Place = (i32, i32, i32, i32);

struct Picking {
    tell: Sender<Option<Spec>>,
    /// Each window's label and its monitor.
    screens: Vec<(String, Place)>,
    /// The windows open when it began, the front one first.
    under: Vec<(Win, Place)>,
    ready: HashSet<String>,
}

static NOW: Mutex<Option<Picking>> = Mutex::new(None);

fn now() -> std::sync::MutexGuard<'static, Option<Picking>> {
    NOW.lock().unwrap_or_else(|e| e.into_inner())
}

/// Takes the one place for a picking before anything is waited for: a second press within that wait is not to start
/// another, which would take the first one's windows away. False: one is there.
fn reserve(slot: &mut Option<Picking>, tell: Sender<Option<Spec>>) -> bool {
    if slot.is_some() {
        return false;
    }
    *slot = Some(Picking { tell, screens: Vec::new(), under: Vec::new(), ready: HashSet::new() });
    true
}

/// The box `at` drawn over a window lying at `frame`, in shares of that window; what is outside it is left out.
fn share(at: Place, frame: Place) -> Option<(f32, f32, f32, f32)> {
    let (left, top) = (at.0.max(frame.0), at.1.max(frame.1));
    let (right, bottom) = ((at.0 + at.2).min(frame.0 + frame.2), (at.1 + at.3).min(frame.1 + frame.3));
    if right - left < 6 || bottom - top < 6 || frame.2 < 1 || frame.3 < 1 {
        return None;
    }
    let (w, h) = (frame.2 as f32, frame.3 as f32);
    Some(((left - frame.0) as f32 / w, (top - frame.1) as f32 / h, (right - left) as f32 / w, (bottom - top) as f32 / h))
}

/// One window under the picker, as its page draws it: beside the monitor's corner.
#[derive(Serialize)]
pub struct Under {
    app: String,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn close(app: &AppHandle, spec: Option<Spec>) {
    let Some(p) = now().take() else { return };
    for (label, _) in &p.screens {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.destroy();
        }
    }
    let _ = p.tell.try_send(spec);
}

/// Lets the user draw a box on the screen; what it is of, or null when they changed their mind.
#[tauri::command]
pub async fn cut_pick(app: AppHandle) -> Result<Option<Spec>, String> {
    pick(app, false).await
}

/// The key `control` (with its page) of `profile` was pressed and has no part yet: the box is drawn at once and goes on it.
pub fn from_deck(app: &AppHandle, profile: String, control: String) {
    if now().is_some() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match pick(app.clone(), true).await {
            Ok(Some(spec)) => {
                let engine = app.state::<super::Engine>();
                let saved = {
                    let mut s = engine.lock();
                    // the key may have got another job meanwhile
                    let p = s.store.profiles.get(&profile).cloned().and_then(|mut p| {
                        let b = p.controls.get_mut(&control).filter(|b| b.action == super::cutout::ACTION)?;
                        if !b.params.is_object() {
                            b.params = json!({});
                        }
                        b.params["window"] = json!(spec);
                        Some(p)
                    });
                    p.map(|p| s.store.save_profile(p))
                };
                match saved {
                    Some(Ok(_)) => engine.changed(),
                    Some(Err(e)) => log::warn!("cut-out: not saved: {e}"),
                    None => {}
                }
            }
            Ok(None) => {}
            Err(e) => log::info!("cut-out: {e}"),
        }
    });
}

/// `deck`: begun on the deck, HubDeck's window stays as it is.
async fn pick(app: AppHandle, deck: bool) -> Result<Option<Spec>, String> {
    if !cfg!(windows) {
        return Err("not on this system yet".into());
    }
    let (tell, mut told) = tauri::async_runtime::channel(1);
    if !reserve(&mut now(), tell) {
        return Err("already picking".into());
    }
    let test = crate::automation::get().is_some();
    let main = app.get_webview_window("main").filter(|_| !deck);
    // HubDeck's own window would lie over what they want
    if let Some(m) = main.as_ref().filter(|_| !test) {
        let _ = m.minimize();
    }
    let under = tauri::async_runtime::spawn_blocking(move || {
        if !test {
            std::thread::sleep(Duration::from_millis(280)); // until it is down
        }
        let under = wins::frames(test);
        super::sheet::read_apps(under.iter().map(|(w, _)| w.path.clone()).collect());
        under
    })
    .await
    .map_err(|e| {
        close(&app, None);
        e.to_string()
    })?;
    let screens: Vec<Place> = if test {
        under.iter().find(|(w, _)| w.title == "HubDeck").map(|(_, p)| *p).into_iter().collect()
    } else {
        app.available_monitors()
            .map_err(|e| {
                close(&app, None);
                e.to_string()
            })?
            .iter()
            .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
            .collect()
    };
    let screens: Vec<(String, Place)> = screens.into_iter().enumerate().map(|(i, p)| (format!("cut-{i}"), p)).collect();
    if let Some(p) = now().as_mut() {
        p.screens = screens.clone();
        p.under = under;
    }
    let mut opened = !screens.is_empty();
    for (label, at) in &screens {
        if let Err(e) = open(&app, label, *at, test) {
            log::warn!("cut-out: the picker's window: {e}");
            opened = false;
        }
    }
    let picked = if opened {
        let watch = app.clone();
        std::thread::spawn(move || {
            for second in 0..90 {
                std::thread::sleep(Duration::from_secs(1));
                let Some(late) = now().as_ref().map(|p| p.ready.len() < p.screens.len()) else { return };
                if second == 6 && late {
                    log::warn!("cut-out: the picker's page did not come up");
                    break;
                }
            }
            close(&watch, None);
        });
        told.recv().await.flatten()
    } else {
        close(&app, None);
        None
    };
    if let Some(m) = main.filter(|_| !test) {
        let _ = m.unminimize();
        let _ = m.set_focus();
    }
    if opened { Ok(picked) } else { Err("the picker did not open".into()) }
}

/// Built unseen; it is shown when its page has drawn ([`cut_ready`]).
fn open(app: &AppHandle, label: &str, at: Place, test: bool) -> tauri::Result<()> {
    let w = tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App("cut.html".into()))
        .title("HubDeck: pick a part of the screen")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(!test)
        .focused(false)
        .visible(false)
        .build()?;
    lie(&w, at)
}

fn lie(w: &WebviewWindow, (x, y, width, height): Place) -> tauri::Result<()> {
    // twice: a window that comes to a monitor of another scale is given another size by the system
    for _ in 0..2 {
        w.set_position(tauri::PhysicalPosition::new(x, y))?;
        w.set_size(tauri::PhysicalSize::new(width as u32, height as u32))?;
    }
    Ok(())
}

/// Where the picker's page really begins on the screen: what is drawn on it is counted from there, not from where its
/// window was asked to lie.
fn corner(window: &WebviewWindow) -> Option<(i32, i32)> {
    window.inner_position().ok().map(|p| (p.x, p.y))
}

/// What the picker's page draws: the windows on its monitor, and its words. Asked again once it lies in its place.
#[tauri::command]
pub fn cut_screen(app: AppHandle, window: WebviewWindow) -> Value {
    let language = app.try_state::<super::Engine>().map(|e| e.lock().store.settings.language.clone()).unwrap_or_default();
    let guard = now();
    let Some(p) = guard.as_ref() else { return json!({ "under": [] }) };
    let Some((x, y)) = corner(&window).filter(|_| p.screens.iter().any(|(l, _)| l == window.label())) else { return json!({ "under": [] }) };
    let under: Vec<Under> = p.under.iter().map(|(w, f)| Under { app: super::sheet::app_of(w).name, x: f.0 - x, y: f.1 - y, w: f.2, h: f.3 }).collect();
    json!({ "under": under, "language": language })
}

#[tauri::command]
pub fn cut_ready(window: WebviewWindow) {
    let label = window.label().to_string();
    let Some(at) = now().as_mut().and_then(|p| {
        p.ready.insert(label.clone());
        p.screens.iter().find(|(l, _)| *l == label).map(|(_, at)| *at)
    }) else {
        return;
    };
    if crate::automation::get().is_some() {
        crate::automation::show_off_screen(&window);
        let _ = lie(&window, at);
        return;
    }
    let _ = window.show();
    let _ = lie(&window, at);
    // the keyboard (Esc) belongs to the one the mouse is on
    if window.cursor_position().is_ok_and(|c| (at.0..at.0 + at.2).contains(&(c.x as i32)) && (at.1..at.1 + at.3).contains(&(c.y as i32))) {
        let _ = window.set_focus();
    }
}

/// A box drawn on the window `index` of [`cut_screen`]'s list; in the screen's points, beside the monitor's corner.
#[tauri::command]
pub fn cut_done(app: AppHandle, window: WebviewWindow, index: usize, x: f64, y: f64, w: f64, h: f64) {
    let screen = corner(&window);
    let spec = now().as_ref().and_then(|p| {
        let screen = screen.filter(|_| p.screens.iter().any(|(l, _)| l == window.label()))?;
        let (win, frame) = p.under.get(index)?;
        let (x, y, w, h) = share((screen.0 + x.round() as i32, screen.1 + y.round() as i32, w.round() as i32, h.round() as i32), *frame)?;
        Some((Spec { exe: win.exe.clone(), path: win.path.clone(), title: win.title.clone(), x, y, w, h }, win.id))
    });
    // a box too small to be one: they go on
    if let Some((spec, id)) = spec {
        super::cutout::remember(&spec, id);
        close(&app, Some(spec));
    }
}

#[tauri::command]
pub fn cut_cancel(app: AppHandle) {
    close(&app, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_ask_while_one_is_starting_does_nothing() {
        let mut slot = None;
        let (first, mut told) = tauri::async_runtime::channel(1);
        let (second, _) = tauri::async_runtime::channel(1);
        assert!(reserve(&mut slot, first));
        assert!(!reserve(&mut slot, second));
        // the first one's answer still has its way
        slot.unwrap().tell.try_send(None).unwrap();
        assert!(matches!(told.try_recv(), Ok(None)));
    }

    #[test]
    fn a_box_is_kept_in_shares_of_its_window() {
        // a window on a monitor left of the main one
        let frame = (-1920, 100, 1000, 500);
        assert_eq!(share((-1820, 150, 200, 100), frame), Some((0.1, 0.1, 0.2, 0.2)));
        // drawn past its edge: only what is on it
        assert_eq!(share((-1020, 550, 400, 400), frame), Some((0.9, 0.9, 0.1, 0.1)));
        assert_eq!(share((-2020, 0, 5000, 5000), frame), Some((0.0, 0.0, 1.0, 1.0)));
        assert_eq!(share((-1820, 150, 3, 100), frame), None, "a click is no box");
        assert_eq!(share((500, 150, 100, 100), frame), None, "beside the window");
    }
}
