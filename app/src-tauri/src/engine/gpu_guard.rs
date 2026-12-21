//! What the graphics card's driver went down on. A driver can end the whole program while it opens the card or
//! compiles a scene (a user's Intel card, 2026-12-20: HubDeck ended 10 s after every start, when the scenes are
//! compiled ahead, and after three times the guard gave up). So the work with the driver is noted in a file while it
//! runs. A note found at the next start is a strike: with one, nothing is compiled ahead any more (the scenes compile
//! when they are picked); what has two is left alone. A new version of HubDeck starts with no strikes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

const FILE: &str = "gpu-trouble.json";
/// The work of opening the card, beside the names of the programs.
pub const CARD: &str = "the card";
const REFUSED_AT: u32 = 2;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Trouble {
    version: String,
    /// With the driver now.
    running: Vec<String>,
    strikes: BTreeMap<String, u32>,
}

impl Trouble {
    /// What the last run left, as this start takes it: what was still running gets a strike.
    fn next(mut self, version: &str) -> Self {
        if self.version != version {
            return Trouble { version: version.into(), ..Trouble::default() };
        }
        for name in std::mem::take(&mut self.running) {
            *self.strikes.entry(name).or_default() += 1;
        }
        self
    }

    fn refused(&self, name: &str) -> bool {
        self.strikes.get(name).is_some_and(|n| *n >= REFUSED_AT)
    }
}

static NOW: Mutex<Option<(PathBuf, Trouble)>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&Path, &mut Trouble) -> T) -> Option<T> {
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    now.as_mut().map(|(path, t)| f(path, t))
}

/// Nothing running and no strikes: no file.
fn save(path: &Path, t: &Trouble) {
    let done = if t.running.is_empty() && t.strikes.is_empty() {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        serde_json::to_vec(t).map_err(std::io::Error::other).and_then(|b| std::fs::write(path, b))
    };
    if let Err(e) = done {
        log::warn!("the graphics notes were not saved: {e}");
    }
}

/// Before the first work with the card (a test without it notes nothing).
pub fn start(dir: &Path) {
    let path = dir.join(FILE);
    let left: Trouble = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let t = left.next(env!("CARGO_PKG_VERSION"));
    if !t.strikes.is_empty() {
        let names: Vec<String> = t.strikes.iter().map(|(n, s)| format!("{n} ({s})")).collect();
        log::warn!("living deck: HubDeck ended while the graphics driver worked on {}; nothing is compiled ahead, twice is left alone", names.join(", "));
    }
    save(&path, &t);
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((path, t));
}

/// HubDeck ends on purpose: what the driver still works on is no fault of its.
pub fn stop() {
    with(|path, t| {
        t.running.clear();
        save(path, t);
    });
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The driver ended HubDeck before in this version.
pub fn shaky() -> bool {
    with(|_, t| !t.strikes.is_empty()).unwrap_or(false)
}

pub fn refused(name: &str) -> bool {
    with(|_, t| t.refused(name)).unwrap_or(false)
}

/// The driver works on `name` until the note is dropped.
pub fn note(name: &str) -> Note {
    with(|path, t| {
        t.running.push(name.to_string());
        save(path, t);
    });
    if dies(name) {
        std::process::abort();
    }
    Note(name.to_string())
}

pub struct Note(String);

impl Drop for Note {
    fn drop(&mut self) {
        with(|path, t| {
            if let Some(i) = t.running.iter().position(|n| *n == self.0) {
                t.running.remove(i);
            }
            save(path, t);
        });
    }
}

/// A test copy can act as a driver that ends the program (`HUBDECK_GPU_DIES=<name>`, with `HUBDECK_AUTOMATION`):
/// `scripts/ui/gpu-dies.mjs`.
fn dies(name: &str) -> bool {
    std::env::var_os("HUBDECK_AUTOMATION").is_some() && std::env::var("HUBDECK_GPU_DIES").is_ok_and(|n| n == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_ended_the_program_twice_is_left_alone() {
        let new = Trouble::default().next("1");
        assert!(new.strikes.is_empty() && !new.refused("aurora"));
        let once = Trouble { running: vec!["aurora".into()], ..new }.next("1");
        assert!(once.running.is_empty() && !once.refused("aurora") && !once.strikes.is_empty());
        // a start that goes well keeps it, so nothing is compiled ahead
        assert_eq!(once.clone().next("1"), once);
        let twice = Trouble { running: vec!["aurora".into(), "lava".into()], ..once }.next("1");
        assert!(twice.refused("aurora") && !twice.refused("lava"));
        assert!(twice.next("2").strikes.is_empty(), "a new version tries again");
    }
}
