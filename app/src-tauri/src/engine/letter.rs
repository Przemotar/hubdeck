//! The author's card (owner, 2026-12-21): a letter from the person who makes HubDeck, with a place to
//! write back and a coffee for who wants to give one. First after a week with HubDeck and four days of use, then at
//! most once in three months, never again after "Don't show this again" or a press of the coffee, and never in the days after the
//! question about reports. Only in the window, never on the deck; the window keeps it back during a
//! call, a game, the tour. Settings > Help opens it at any time.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::insights::{days_between, endpoint, head, just_asked, today};

const FIRST_AFTER_DAYS: i64 = 7;
const DAYS_OF_USE: u32 = 4;
const AGAIN_AFTER_DAYS: i64 = 90;
const APART_DAYS: i64 = 5;
/// The server takes this much of a message, the details with it.
const LONGEST: usize = 4000;
const LONGEST_WORDS: usize = 2500;

/// `letter.json`
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct File {
    /// The day it was last shown.
    shown: Option<String>,
    /// "Don't show this again".
    never: bool,
    coffee: bool,
    days: u32,
    last_day: String,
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
    !file.never && !file.coffee && file.days >= DAYS_OF_USE && gone(since, FIRST_AFTER_DAYS) && file.shown.as_deref().is_none_or(|d| gone(d, AGAIN_AFTER_DAYS))
}

/// Whether the card may come up now, as far as days go; a build without a server never shows it.
#[tauri::command]
pub fn letter_due() -> bool {
    let file = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(_, f)| f.clone());
    endpoint().is_some() && file.is_some_and(|f| due(&f, &super::usage::since(), &today())) && !just_asked(APART_DAYS)
}

fn used_on(file: &mut File, day: &str) -> bool {
    let new = file.last_day != day && file.days < DAYS_OF_USE;
    if new {
        file.days += 1;
        file.last_day = day.into();
    }
    new
}

/// The deck was used: a press or a turn.
pub fn used() {
    let day = today();
    if STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(_, f)| f.last_day != day && f.days < DAYS_OF_USE) {
        change(|f| {
            used_on(f, &day);
        });
    }
}

#[tauri::command]
pub fn letter_coffee() {
    change(|f| f.coffee = true);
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

fn message(text: &str, details: Option<&str>) -> String {
    let text: String = text.trim().chars().take(if details.is_some() { LONGEST_WORDS } else { LONGEST }).collect();
    match details.map(|d| newest(d.trim(), LONGEST - text.chars().count() - 5)).filter(|d| !d.is_empty()) {
        Some(d) if !text.is_empty() => format!("{text}\n---\n{d}"),
        _ => text,
    }
}

fn newest(details: &str, most: usize) -> String {
    if details.chars().count() <= most {
        return details.to_string();
    }
    let lines: Vec<&str> = details.lines().collect();
    let log = lines.iter().position(|l| l.starts_with('[')).unwrap_or(lines.len());
    let head: String = lines[..log].join("\n").chars().take(most).collect();
    let mut left = most - head.chars().count();
    let fits = lines[log..].iter().rev().take_while(|l| {
        let long = l.chars().count() + 1;
        let fits = long <= left;
        left -= if fits { long } else { 0 };
        fits
    });
    let from = lines.len() - fits.count();
    std::iter::once(head.as_str()).chain(lines[from..].iter().copied()).collect::<Vec<_>>().join("\n")
}

/// What the person wrote, sent by their click: their words, their contact when they gave one, and
/// HubDeck's and the system's version.
#[tauri::command]
pub async fn letter_send(kind: String, text: String, contact: String, details: Option<String>) -> Result<(), String> {
    let url = endpoint().ok_or("this build has no server for messages")?;
    let text = message(&text, details.as_deref());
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
    fn it_comes_after_a_week_of_use_then_in_three_months_and_never_after_a_no_or_a_coffee() {
        let mut f = File::default();
        let since = "2026-12-01 10:00";
        assert!(!due(&f, since, "2026-12-08"), "a week, but not used");
        assert!(["2026-12-01", "2026-12-01", "2026-12-03", "2026-12-04"].map(|d| used_on(&mut f, d)) == [true, false, true, true]);
        assert!(!due(&f, since, "2026-12-08"), "three days of use");
        assert!(used_on(&mut f, "2026-12-07") && !used_on(&mut f, "2026-12-08"), "no more is counted than is needed");
        assert!(!due(&f, since, "2026-12-07"));
        assert!(due(&f, since, "2026-12-08"));
        let coffee = File { coffee: true, ..f.clone() };
        assert!(!due(&coffee, since, "2028-01-01"));
        f.shown = Some("2026-12-08".into());
        assert!(!due(&f, since, "2026-12-08"));
        assert!(!due(&f, since, "2027-03-07"));
        assert!(due(&f, since, "2027-03-08"));
        f.never = true;
        assert!(!due(&f, since, "2028-01-01"));
        assert!(!due(&File { days: 4, ..File::default() }, "", "2026-12-15"), "no day to count from");
    }

    #[test]
    fn a_clock_set_back_does_not_bring_it_early() {
        let f = File { shown: Some("2026-12-15".into()), days: 4, ..File::default() };
        assert!(!due(&f, "2026-01-01", "2026-12-01"));
    }

    #[test]
    fn a_message_with_its_details_fits_the_server() {
        let long = "ż".repeat(9000);
        assert_eq!(message(&long, None).chars().count(), LONGEST);
        assert!((LONGEST_WORDS..=LONGEST).contains(&message(&long, Some(&long)).chars().count()));
        assert_eq!(message(" hello ", Some("HubDeck 1.1.1")), "hello\n---\nHubDeck 1.1.1");
        assert_eq!(message("hello", None), "hello");
        assert_eq!(message("  ", Some("HubDeck 1.1.1")), "", "details alone are no message");
    }

    #[test]
    fn a_long_report_loses_its_oldest_lines_not_its_last() {
        let lines: Vec<String> = (0..40).map(|i| format!("[2026-12-31][12:38:{i:02}][WARN][hub] {}", "x".repeat(150))).collect();
        let report = format!("HubDeck 1.1.1\nModules: base, keys\nLast warnings:\n{}\n", lines.join("\n"));
        for words in ["short", &"w".repeat(2500)] {
            let sent = message(words, Some(&report));
            assert!(sent.chars().count() <= LONGEST);
            assert!(sent.contains("Modules: base, keys") && sent.ends_with(&lines[39]) && !sent.contains(&lines[0]), "{sent}");
            let kept: Vec<&str> = sent.lines().filter(|l| l.starts_with('[')).collect();
            assert_eq!(kept, lines[40 - kept.len()..], "whole lines, in order");
        }
        assert!(message("short", Some(&report)).lines().count() > message(&"w".repeat(2500), Some(&report)).lines().count());
    }
}
