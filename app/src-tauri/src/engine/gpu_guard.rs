use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

const FILE: &str = "gpu-trouble.json";
pub const CARD: &str = "the card";
const LEFT_ALONE_AT: usize = 2;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Trouble {
    version: String,
    running: Vec<String>,
    ends: Vec<String>,
}

impl Trouble {
    fn next(mut self, version: &str) -> Self {
        if self.version != version {
            return Trouble { version: version.into(), ..Trouble::default() };
        }
        if !self.running.is_empty() {
            self.ends.push(std::mem::take(&mut self.running).join(", "));
        }
        self
    }

    fn left_alone(&self) -> bool {
        self.ends.len() >= LEFT_ALONE_AT
    }
}

static NOW: Mutex<Option<(PathBuf, Trouble)>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&Path, &mut Trouble) -> T) -> Option<T> {
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    now.as_mut().map(|(path, t)| f(path, t))
}

fn save(path: &Path, t: &Trouble) {
    let done = if t.running.is_empty() && t.ends.is_empty() {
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

pub fn start(dir: &Path) {
    let path = dir.join(FILE);
    let left: Trouble = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let t = left.next(env!("CARGO_PKG_VERSION"));
    if !t.ends.is_empty() {
        let now = if t.left_alone() { "the graphics card is left alone until the next version" } else { "nothing is compiled ahead" };
        log::warn!("living deck: HubDeck ended while the graphics driver worked on {}; {now}", t.ends.join(", then on "));
    }
    save(&path, &t);
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((path, t));
}

pub fn stop() {
    with(|path, t| {
        t.running.clear();
        save(path, t);
    });
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn shaky() -> bool {
    with(|_, t| !t.ends.is_empty()).unwrap_or(false)
}

pub fn left_alone() -> bool {
    with(|_, t| t.left_alone()).unwrap_or(false)
}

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

fn dies(name: &str) -> bool {
    std::env::var_os("HUBDECK_AUTOMATION").is_some() && std::env::var("HUBDECK_GPU_DIES").is_ok_and(|n| n == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended_on(names: &[&str], t: Trouble) -> Trouble {
        Trouble { running: names.iter().map(|n| n.to_string()).collect(), ..t }.next("1")
    }

    #[test]
    fn the_card_is_left_alone_after_two_ends_whichever_scenes_they_were() {
        let new = Trouble::default().next("1");
        assert!(new.ends.is_empty() && !new.left_alone());
        let once = ended_on(&["midnightriver"], new.clone());
        assert!(once.running.is_empty() && !once.ends.is_empty() && !once.left_alone());
        assert_eq!(once.clone().next("1"), once, "a start that goes well keeps it, so nothing is compiled ahead");
        assert!(ended_on(&["tokyorain"], once.clone()).left_alone(), "another scene");
        assert!(ended_on(&["midnightriver"], once.clone()).left_alone(), "the same scene");
        assert!(ended_on(&[CARD], once.clone()).left_alone(), "the card itself");
        assert!(ended_on(&["tokyorain"], once).next("2").ends.is_empty(), "a new version tries again");
        assert!(!ended_on(&["midnightriver", "tokyorain"], new).left_alone(), "two scenes at once are one end");
    }
}
