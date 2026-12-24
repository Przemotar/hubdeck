//! The author's card (owner, 2026-12-21): a letter from the person who makes HubDeck, with a place to
//! write back and a coffee for who wants to give one. First after two weeks with HubDeck, then at
//! most once in three months, never again after "Don't show this again", and never in the week of the
//! question about reports. Only in the window, never on the deck; the window keeps it back during a
//! call, a game, the tour. Settings > Help opens it at any time.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::insights::{days_between, endpoint, head, just_asked, today};

const FIRST_AFTER_DAYS: i64 = 14;
const AGAIN_AFTER_DAYS: i64 = 90;
/// Not in the same week as the question about reports.
const APART_DAYS: i64 = 7;
const LONGEST: usize = 4000;

/// `letter.json`
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct File {
    /// The day it was last shown.
    shown: Option<String>,
    /// "Don't show this again".
    never: bool,
}

static STATE: Mutex<Option<(PathBuf, File)>> = Mutex::new(None);

pub fn init(data_dir: &Path) {
    let path = data_dir.join("letter.json");
    let file = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some((path, file));
}

fn change(f: impl FnOnce(&mut File)) {
    if let Some((path, file)) = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        f(file);
        if let Ok(bytes) = serde_json::to_vec_pretty(file)
            && let Err(e) = super::profile::write_atomic(path, &bytes)
        {
            log::warn!("letter.json: {e}");
        }
    }
}

fn due(file: &File, since: &str, today: &str) -> bool {
    let gone = |from: &str, days: i64| days_between(from, today).is_some_and(|d| d >= days);
    !file.never && gone(since, FIRST_AFTER_DAYS) && file.shown.as_deref().is_none_or(|d| gone(d, AGAIN_AFTER_DAYS))
}

/// Whether the card may come up now, as far as days go; a build without a server never shows it.
#[tauri::command]
pub fn letter_due() -> bool {
    let file = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(_, f)| f.clone());
    endpoint().is_some() && file.is_some_and(|f| due(&f, &super::usage::since(), &today())) && !just_asked(APART_DAYS)
}

/// It is on the screen now: the three months start.
#[tauri::command]
pub fn letter_shown() {
    change(|f| f.shown = Some(today()));
}

#[tauri::command]
pub fn letter_never() {
    change(|f| f.never = true);
}

/// What the person wrote, sent by their click: their words, their contact when they gave one, and
/// HubDeck's and the system's version.
#[tauri::command]
pub async fn letter_send(kind: String, text: String, contact: String) -> Result<(), String> {
    let url = endpoint().ok_or("this build has no server for messages")?;
    let text: String = text.trim().chars().take(LONGEST).collect();
    if text.is_empty() {
        return Err("nothing written".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut body = head();
        body["kind"] = json!(kind);
        body["text"] = json!(text);
        body["contact"] = json!(contact.trim());
        let agent: ureq::Agent = super::calls::builder().timeout_global(Some(Duration::from_secs(15))).build().into();
        agent.post(format!("{url}/v1/feedback")).send_json(&body).map(|_| ()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_after_two_weeks_then_in_three_months_and_never_after_a_no() {
        let mut f = File::default();
        let since = "2026-12-01 10:00";
        assert!(!due(&f, since, "2026-12-14"));
        assert!(due(&f, since, "2026-12-15"));
        f.shown = Some("2026-12-15".into());
        assert!(!due(&f, since, "2026-12-15"));
        assert!(!due(&f, since, "2027-03-14"));
        assert!(due(&f, since, "2027-03-15"));
        f.never = true;
        assert!(!due(&f, since, "2028-01-01"));
        assert!(!due(&File::default(), "", "2026-12-15"), "no day to count from");
    }

    #[test]
    fn a_clock_set_back_does_not_bring_it_early() {
        let f = File { shown: Some("2026-12-15".into()), never: false };
        assert!(!due(&f, "2026-01-01", "2026-12-01"));
    }
}
