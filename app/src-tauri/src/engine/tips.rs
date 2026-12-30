//! The question at the right moment (the owner's design of 2026-12-23, stage 4 of `private/reports/2026-12-23-tworzenie-decku`):
//! something the deck does by itself worked for the first time, so "Change something" asks once whether it should go on doing it.
//! Nothing pops up and nothing is said on the deck: the question waits in the window for the next look at it.
//!
//! Brakes: one question a day, none during a call or a game, never about what the user switched by hand, never twice.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::Emitter;

use super::motion::Settings;
use super::{Engine, Worker};

/// What does things by itself, by its name on the window's list (`WhatCan.tsx`).
const KNOWN: [&str; 6] = ["shot", "call", "download", "next", "catch", "song"];
/// Told to the window when there is something to ask.
pub const EVENT: &str = "tips://met";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct File {
    /// What worked already, the oldest first.
    met: Vec<String>,
    /// What the user said, or switched by hand.
    said: BTreeMap<String, bool>,
    /// The day of the last question, and which it was.
    asked: Option<(String, String)>,
}

impl File {
    fn meet(&mut self, id: &str) -> bool {
        let new = KNOWN.contains(&id) && !self.said.contains_key(id) && !self.met.iter().any(|m| m == id);
        if new {
            self.met.push(id.into());
        }
        new
    }

    /// The question for `today`: the same one until it is answered, then none until tomorrow.
    fn ask(&mut self, today: &str) -> Option<String> {
        if let Some((day, id)) = &self.asked
            && day == today
        {
            return Some(id.clone()).filter(|id| !self.said.contains_key(id));
        }
        let id = self.met.iter().find(|id| !self.said.contains_key(*id)).cloned()?;
        self.asked = Some((today.into(), id.clone()));
        Some(id)
    }
}

/// Whether it is switched on, and its switch.
fn switch<'a>(m: &'a mut Settings, id: &str) -> Option<&'a mut bool> {
    Some(match id {
        "shot" => &mut m.moments.shot,
        "call" => &mut m.moments.call,
        "download" => &mut m.moments.download,
        "next" => &mut m.next,
        "catch" => &mut m.catch,
        "song" => &mut m.song,
        _ => return None,
    })
}

static PLACE: OnceLock<PathBuf> = OnceLock::new();
/// Read once: a key that lights up asks for it many times a day.
static NOW: Mutex<Option<File>> = Mutex::new(None);

pub fn init(data_dir: &std::path::Path) {
    let _ = PLACE.set(data_dir.join("tips.json"));
}

/// Works on the file; written when `work` says that it changed.
fn with<T>(work: impl FnOnce(&mut File) -> (T, bool)) -> T {
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    let file = now.get_or_insert_with(|| PLACE.get().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    let (out, changed) = work(file);
    if changed
        && let (Some(path), Ok(bytes)) = (PLACE.get(), serde_json::to_vec(file))
        && let Err(e) = super::profile::write_atomic(path, &bytes)
    {
        log::warn!("tips: {e}");
    }
    out
}

/// A call is on: nothing is asked.
static CALL: AtomicBool = AtomicBool::new(false);

pub fn call(on: bool) {
    CALL.store(on, Ordering::Relaxed);
}

impl Worker {
    /// It worked just now; the first time the window hears of it. A draft that is tried and the tour are not the user's days.
    pub(super) fn tip(&self, id: &str) {
        let shown = {
            let s = self.lock();
            s.trying.is_some() || s.tour_dry_run
        };
        if !shown
            && with(|f| {
                let new = f.meet(id);
                (new, new)
            })
        {
            let _ = self.app.emit(EVENT, ());
        }
    }
}

/// The user changed switches by hand: about those there is nothing to ask any more.
pub fn switched(before: &Settings, after: &Settings) {
    let (mut a, mut b) = (before.clone(), after.clone());
    let by_hand: Vec<(&str, bool)> = KNOWN.iter().filter_map(|id| Some((*id, *switch(&mut a, id)?, *switch(&mut b, id)?))).filter(|(_, was, is)| was != is).map(|(id, _, is)| (id, is)).collect();
    if !by_hand.is_empty() {
        with(|f| {
            f.said.extend(by_hand.iter().map(|(id, is)| (id.to_string(), *is)));
            ((), true)
        });
    }
}

/// What to ask now, if anything.
#[tauri::command]
pub fn tip_get(engine: tauri::State<'_, Engine>) -> Option<String> {
    let busy = {
        let s = engine.lock();
        let front = s.foreground.clone();
        CALL.load(Ordering::Relaxed) || s.trying.is_some() || (!front.is_empty() && super::starter::is_game(&front, ""))
    };
    if busy {
        return None;
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    with(|f| {
        let before = f.asked.clone();
        let id = f.ask(&today);
        let changed = f.asked != before;
        (id, changed)
    })
}

/// Keep doing it, or stop.
#[tauri::command]
pub fn tip_answer(engine: tauri::State<'_, Engine>, id: String, keep: bool) -> Result<(), String> {
    if !keep {
        let mut motion = {
            let s = engine.lock();
            s.store.settings.motion_on(s.window())
        };
        *switch(&mut motion, &id).ok_or("unknown tip")? = false;
        super::commands::motion_set(engine, motion, None)?;
    }
    with(|f| {
        f.said.insert(id, keep);
        ((), true)
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_once_and_about_one_thing_a_day() {
        let mut f = File::default();
        assert!(f.ask("2026-12-23").is_none(), "nothing has worked yet");
        assert!(f.meet("shot") && !f.meet("shot") && f.meet("next") && !f.meet("no such"));
        assert_eq!(f.ask("2026-12-23").as_deref(), Some("shot"));
        assert_eq!(f.ask("2026-12-23").as_deref(), Some("shot"), "until it is answered");
        f.said.insert("shot".into(), true);
        assert!(f.ask("2026-12-23").is_none(), "one a day");
        assert_eq!(f.ask("2026-12-24").as_deref(), Some("next"));
        // left without an answer it is there the next day, too
        assert_eq!(f.ask("2026-12-25").as_deref(), Some("next"));
        f.said.insert("next".into(), false);
        assert!(f.ask("2026-12-26").is_none() && !f.meet("shot"));
    }

    #[test]
    fn every_known_one_has_its_switch() {
        let mut m = Settings::default();
        for id in KNOWN {
            *switch(&mut m, id).unwrap() = false;
        }
        assert!(!m.next && !m.catch && !m.song && !m.moments.shot && !m.moments.call && !m.moments.download);
        assert!(switch(&mut m, "page").is_none());
    }
}
