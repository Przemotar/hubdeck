//! A change of the deck, always the same way whoever makes it (the window's ready things, the first minutes, Claude): it is on the
//! deck at once, on trial, and the user says Keep, Another way or Undo (the owner's design of 2026-12-23). The user's own profile
//! is touched only by Keep, and what it was before stays on a list to go back to.
//!
//! On trial a change is a hidden copy of the profile (a draft whose id starts with `trial-`): what the user does to it meanwhile,
//! by hand, is kept with it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Engine;
use super::profile::{Profile, Store};

const FILE: &str = "changes.json";
/// Earlier versions kept, the newest first.
const KEPT: usize = 30;
const TRIAL: &str = "trial-";

/// One way to make the change: what it is called on the bar, and the whole profile with it.
#[derive(Debug, Clone, Deserialize)]
pub struct Way {
    pub name: String,
    pub profile: Profile,
}

/// What is on trial now.
#[derive(Debug, Clone)]
pub struct Trial {
    /// The profile it changes; None: a new one.
    target: Option<String>,
    ways: Vec<Way>,
    at: usize,
    /// The hidden copy on the deck.
    id: String,
}

/// The trial as the window shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub name: String,
    pub at: usize,
    pub of: usize,
    /// The profile it changes, by its id; None: a new one.
    pub target: Option<String>,
}

/// A change that was kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub id: String,
    pub name: String,
    /// When, in seconds since 1970.
    pub at: i64,
    pub profile: String,
    /// What the profile was before; None: it was not there.
    pub before: Option<Profile>,
}

impl Trial {
    /// Whether `profile` is its hidden copy.
    pub fn is(&self, profile: &str) -> bool {
        self.id == profile
    }

    pub fn shown(&self) -> Shown {
        Shown { name: self.ways[self.at].name.clone(), at: self.at, of: self.ways.len(), target: self.target.clone() }
    }
}

fn path(data: &Path) -> PathBuf {
    data.join(FILE)
}

/// The kept changes, the newest first. A file that cannot be read is no list, never an error on the way to the deck.
pub fn list(data: &Path) -> Vec<Kept> {
    std::fs::read(path(data)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn note(data: &Path, kept: Kept) -> std::io::Result<()> {
    let mut all = list(data);
    all.insert(0, kept);
    all.truncate(KEPT);
    super::profile::write_atomic(&path(data), &serde_json::to_vec(&all)?)
}

/// Puts the way that is current into the store as the hidden copy.
fn put(store: &mut Store, t: &Trial) -> Result<(), String> {
    let way = &t.ways[t.at];
    let mut copy = way.profile.clone();
    copy.id.clone_from(&t.id);
    if !store.settings.drafts.contains(&t.id) {
        store.settings.drafts.push(t.id.clone());
        store.save_settings().map_err(|e| e.to_string())?;
    }
    store.save_profile(copy).map_err(|e| e.to_string())
}

/// Ends the trial in the store: kept, the copy becomes the profile (its id, its name and its programs stay the user's); else it goes.
/// Returns the profile now on the deck and the list's new line.
fn end(store: &mut Store, t: &Trial, keep: bool) -> Result<Option<Kept>, String> {
    // what the user did to the copy meanwhile is in it
    let copy = store.profiles.get(&t.id).cloned();
    store.delete_profile(&t.id).map_err(|e| e.to_string())?;
    store.settings.drafts.retain(|d| *d != t.id);
    store.save_settings().map_err(|e| e.to_string())?;
    let Some(mut now) = copy.filter(|_| keep) else { return Ok(None) };
    let before = t.target.as_ref().and_then(|id| store.profiles.get(id)).cloned();
    match &before {
        Some(old) => {
            now.id.clone_from(&old.id);
            now.name.clone_from(&old.name);
            now.apps.clone_from(&old.apps);
        }
        None => now.id = uuid::Uuid::new_v4().to_string(),
    }
    let profile = now.id.clone();
    store.save_profile(now).map_err(|e| e.to_string())?;
    Ok(Some(Kept { id: uuid::Uuid::new_v4().to_string(), name: t.ways[t.at].name.clone(), at: chrono::Utc::now().timestamp(), profile, before }))
}

/// Goes back to what a profile was before the change `id`; the way there is a change of its own, so it can be undone, too.
fn back(store: &mut Store, all: &[Kept], id: &str) -> Result<Kept, String> {
    let k = all.iter().find(|k| k.id == id).ok_or("this version is not on the list any more")?;
    let now = store.profiles.get(&k.profile).cloned();
    match &k.before {
        Some(before) => {
            let mut before = before.clone();
            if let Some(now) = &now {
                // renamed or given another program since: that was no part of the change
                before.name.clone_from(&now.name);
                before.apps.clone_from(&now.apps);
            }
            store.save_profile(before).map_err(|e| e.to_string())?;
        }
        None => {
            if store.profiles.len() <= 1 {
                return Err("keep at least one profile".into());
            }
            store.delete_profile(&k.profile).map_err(|e| e.to_string())?;
        }
    }
    Ok(Kept { id: uuid::Uuid::new_v4().to_string(), name: k.name.clone(), at: chrono::Utc::now().timestamp(), profile: k.profile.clone(), before: now })
}

/// Copies left by a HubDeck that stopped in the middle of a trial: the deck starts with what the user had.
pub fn sweep(store: &mut Store) {
    let left: Vec<String> = store.profiles.keys().filter(|id| id.starts_with(TRIAL)).cloned().collect();
    for id in &left {
        if let Err(e) = store.delete_profile(id) {
            log::warn!("a trial left behind: {e}");
        }
    }
    if store.settings.trying.as_deref().is_some_and(|t| t.starts_with(TRIAL)) {
        store.settings.trying = None;
    }
    if !left.is_empty()
        && let Err(e) = store.save_settings()
    {
        log::warn!("settings: {e}");
    }
}

impl Engine {
    /// A change goes on the deck, on trial. One that was on trial before is let go.
    pub fn change_try(&self, target: Option<String>, ways: Vec<Way>) -> Result<Shown, String> {
        if ways.is_empty() {
            return Err("nothing to try".into());
        }
        self.change_end(false)?;
        // on the hub of the profile it changes; a new one's on the hub the window shows
        let mut ways = ways;
        {
            let s = self.lock();
            let hub = match target.as_ref().and_then(|id| s.store.profiles.get(id)) {
                Some(p) => p.hub.clone(),
                None => s.hub_id(s.window()),
            };
            ways.iter_mut().for_each(|w| w.profile.hub.clone_from(&hub));
        }
        let t = Trial { target, ways, at: 0, id: format!("{TRIAL}{}", uuid::Uuid::new_v4()) };
        self.show_change(t)
    }

    /// The next way of the same change.
    pub fn change_other(&self) -> Result<Shown, String> {
        let mut t = self.lock().change.clone().ok_or("nothing is on trial")?;
        t.at = (t.at + 1) % t.ways.len();
        self.show_change(t)
    }

    fn show_change(&self, t: Trial) -> Result<Shown, String> {
        let shown = t.shown();
        let id = t.id.clone();
        let page = {
            let mut s = self.lock();
            put(&mut s.store, &t)?;
            s.change = Some(t);
            let hub = s.hub_worn(&id)?;
            (hub, s.of(hub).page.clone())
        };
        self.try_profile(Some(&id))?;
        self.stay_on(page);
        Ok(shown)
    }

    /// The page the user was on: a change of one of its keys must be seen.
    fn stay_on(&self, (hub, page): (usize, Option<String>)) {
        let there = {
            let s = self.lock();
            page.filter(|p| s.on_hub(hub).is_some_and(|a| a.pages.iter().any(|x| x.id == *p)))
        };
        if let Some(page) = there {
            self.lock().of_mut(hub).page = Some(page);
            self.changed();
        }
    }

    /// Keep it, or go back to what was there.
    pub fn change_end(&self, keep: bool) -> Result<(), String> {
        let (t, page) = {
            let mut s = self.lock();
            let Some(t) = s.change.take() else { return Ok(()) };
            let hub = s.trying.as_ref().map_or(0, |x| x.hub);
            (t, (hub, s.of(hub).page.clone()))
        };
        // the try ends first: what showed before it comes back; not when something else has the deck by now
        if self.lock().trying.as_ref().is_some_and(|x| x.profile == t.id) {
            self.try_profile(None)?;
        }
        let kept = end(&mut self.lock().store, &t, keep)?;
        if let Some(kept) = kept {
            let profile = kept.profile.clone();
            note(&self.data_dir, kept).map_err(|e| e.to_string())?;
            self.activate(&profile)?;
        }
        self.changed();
        self.stay_on(page);
        Ok(())
    }

    pub fn change_back(&self, id: &str) -> Result<(), String> {
        self.change_end(false)?;
        let all = list(&self.data_dir);
        let kept = back(&mut self.lock().store, &all, id)?;
        let profile = kept.profile.clone();
        note(&self.data_dir, kept).map_err(|e| e.to_string())?;
        if self.lock().store.profiles.contains_key(&profile) {
            self.activate(&profile)?;
        }
        self.changed();
        Ok(())
    }
}

/// A line of the list for the window: without the profile it keeps.
#[derive(Debug, Serialize)]
pub struct Line {
    id: String,
    name: String,
    at: i64,
    profile: String,
}

#[tauri::command]
pub fn change_try(engine: tauri::State<'_, Engine>, target: Option<String>, ways: Vec<Way>) -> Result<Shown, String> {
    engine.change_try(target, ways)
}

#[tauri::command]
pub fn change_other(engine: tauri::State<'_, Engine>) -> Result<Shown, String> {
    engine.change_other()
}

#[tauri::command]
pub fn change_end(engine: tauri::State<'_, Engine>, keep: bool) -> Result<(), String> {
    engine.change_end(keep)
}

#[tauri::command]
pub fn change_back(engine: tauri::State<'_, Engine>, id: String) -> Result<(), String> {
    engine.change_back(&id)
}

#[tauri::command]
pub fn changes(engine: tauri::State<'_, Engine>) -> Vec<Line> {
    list(engine.data_dir()).into_iter().map(|k| Line { id: k.id, name: k.name, at: k.at, profile: k.profile }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> (PathBuf, Store) {
        let dir = std::env::temp_dir().join(format!("hubdeck-changes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("profiles")).unwrap();
        let mut store = Store::load(&dir);
        for id in store.profiles.keys().cloned().collect::<Vec<_>>() {
            store.delete_profile(&id).unwrap();
        }
        let mut p = Profile::new("Mine");
        p.id = "mine".into();
        p.apps = vec!["a.exe".into()];
        store.save_profile(p).unwrap();
        (dir, store)
    }

    fn way(store: &Store, name: &str, edge: &str) -> Way {
        let mut profile = store.profiles["mine"].clone();
        profile.edge = Some(edge.into());
        profile.name = "Another name".into();
        Way { name: name.into(), profile }
    }

    fn trial(target: Option<&str>, ways: Vec<Way>) -> Trial {
        Trial { target: target.map(Into::into), ways, at: 0, id: format!("{TRIAL}1") }
    }

    #[test]
    fn a_change_touches_the_profile_only_when_kept() {
        let (dir, mut s) = store("keep");
        let mut t = trial(Some("mine"), vec![way(&s, "Red", "#ff0000"), way(&s, "Blue", "#0000ff")]);
        put(&mut s, &t).unwrap();
        assert!(s.profiles["mine"].edge.is_none() && s.settings.drafts.contains(&t.id));
        t.at = 1;
        put(&mut s, &t).unwrap();
        assert_eq!((t.shown().name.as_str(), t.shown().at, t.shown().of), ("Blue", 1, 2));
        // let go: nothing stays
        assert!(end(&mut s, &t, false).unwrap().is_none());
        assert!(s.profiles.len() == 1 && s.profiles["mine"].edge.is_none() && s.settings.drafts.is_empty());
        // kept, with what the user did by hand meanwhile; the name and the programs stay theirs
        put(&mut s, &t).unwrap();
        s.profiles.get_mut(&t.id).unwrap().color = Some("#123456".into());
        let kept = end(&mut s, &t, true).unwrap().unwrap();
        let mine = &s.profiles["mine"];
        assert_eq!((mine.edge.as_deref(), mine.color.as_deref(), mine.name.as_str(), mine.apps.len()), (Some("#0000ff"), Some("#123456"), "Mine", 1));
        assert!(s.profiles.len() == 1 && kept.before.is_some_and(|b| b.edge.is_none()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_earlier_version_comes_back_and_that_can_be_undone() {
        let (dir, mut s) = store("back");
        let t = trial(Some("mine"), vec![way(&s, "Red", "#ff0000")]);
        put(&mut s, &t).unwrap();
        note(&dir, end(&mut s, &t, true).unwrap().unwrap()).unwrap();
        s.profiles.get_mut("mine").unwrap().name = "Renamed".into();
        let first = list(&dir)[0].id.clone();
        note(&dir, back(&mut s, &list(&dir), &first).unwrap()).unwrap();
        assert!(s.profiles["mine"].edge.is_none() && s.profiles["mine"].name == "Renamed");
        let again = list(&dir)[0].id.clone();
        back(&mut s, &list(&dir), &again).unwrap();
        assert_eq!(s.profiles["mine"].edge.as_deref(), Some("#ff0000"));
        assert!(back(&mut s, &list(&dir), "no such").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_profile_goes_again_when_undone_but_never_the_last_one() {
        let (dir, mut s) = store("new");
        let t = trial(None, vec![way(&s, "For films", "#00ff00")]);
        put(&mut s, &t).unwrap();
        let kept = end(&mut s, &t, true).unwrap().unwrap();
        assert!(s.profiles.len() == 2 && kept.before.is_none() && s.profiles[&kept.profile].name == "Another name");
        let all = vec![kept.clone()];
        back(&mut s, &all, &kept.id).unwrap();
        assert_eq!(s.profiles.len(), 1);
        let last = Kept { profile: "mine".into(), ..kept };
        assert!(back(&mut s, std::slice::from_ref(&last), &last.id).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_trial_left_by_a_stop_is_swept() {
        let (dir, mut s) = store("sweep");
        let t = trial(Some("mine"), vec![way(&s, "Red", "#ff0000")]);
        put(&mut s, &t).unwrap();
        s.settings.trying = Some(t.id.clone());
        sweep(&mut s);
        assert!(s.profiles.len() == 1 && s.settings.trying.is_none() && s.settings.drafts.is_empty());
        for i in 0..40 {
            note(&dir, Kept { id: i.to_string(), name: String::new(), at: i, profile: "mine".into(), before: None }).unwrap();
        }
        assert!(list(&dir).len() == KEPT && list(&dir)[0].id == "39");
        let _ = std::fs::remove_dir_all(dir);
    }
}
