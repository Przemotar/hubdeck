//! One text file with what a bug report needs: versions, system, modules, settings flags, plugins
//! and the end of the log. Private things stay out: no serial numbers (only their last 4 signs), no
//! tokens or passwords, no song titles.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::deck::DeckSnapshot;

const LOG_LINES: usize = 400;

fn mask(serial: &str) -> String {
    let n = serial.chars().count();
    format!("...{}", serial.chars().skip(n.saturating_sub(4)).collect::<String>())
}

/// Every serial number in a line shortened, wherever it stands: "connected keys MHKD15AA431251603100 (...)", "leds
/// base:MHBS01AA461251602661: ..." (the second kind got into reports whole until 2026-12-21).
fn without_serials(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for part in line.split_inclusive(|c: char| !c.is_ascii_alphanumeric()) {
        let word = part.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
        if word.len() >= 16 && word.starts_with("MH") {
            out.push_str(&mask(word));
            out.push_str(&part[word.len()..]);
        } else {
            out.push_str(part);
        }
    }
    out
}

/// Log lines worth sharing: drops what could be private.
pub fn scrub(line: &str) -> Option<String> {
    if line.contains("now playing:") {
        return None;
    }
    // serial numbers; web addresses (they can carry keys and name the user's machines); a word after "Bearer";
    // the home folder
    // (before the line is cut into words: an account's name can have a space in it, and a crash report carried one,
    // 2026-12-21)
    let line = without_serials(&without_home(line, dirs_home().as_deref()));
    let mut bearer = false;
    let words: Vec<String> = line
        .split(' ')
        .map(|w| {
            let out = if bearer {
                "(hidden)".to_string()
            } else if let Some(i) = w.find("://") {
                format!("{}://(address)", w[..i].trim_start_matches(|c: char| !c.is_ascii_alphanumeric()))
            } else {
                w.to_string()
            };
            bearer = w.eq_ignore_ascii_case("bearer");
            out
        })
        .collect();
    Some(words.join(" "))
}

/// The home folder as `~`, however it is written: `C:\Users\Me`, `C:/Users/Me`, `C:\\Users\\Me` (a path in quotes
/// is logged so), in any case on Windows.
fn without_home(line: &str, home: Option<&str>) -> String {
    let Some(home) = home else { return line.to_string() };
    let mut out = line.to_string();
    for way in [home.replace('\\', "\\\\"), home.to_string(), home.replace('\\', "/")] {
        // lower case only where it keeps every sign's place, so the found place is the same in both
        let same = |s: &str| if cfg!(windows) { s.to_ascii_lowercase() } else { s.to_string() };
        while let Some(i) = same(&out).find(&same(&way)) {
            out.replace_range(i..i + way.len(), "~");
        }
    }
    out
}

fn dirs_home() -> Option<String> {
    std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok().filter(|h| h.len() > 3)
}

/// Settings as the diagnostics show them: switches, numbers and short names stay; anything that
/// could be an address, a path, a key or a name of the user's becomes "(set)"; lists are counted.
pub fn settings_view(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), settings_view(v))).collect()),
        Value::Array(a) if a.iter().all(|x| x.is_string() && x.as_str().is_some_and(|s| s.len() <= 16 && !s.contains(['/', '\\', ':', '.']))) => v.clone(),
        Value::Array(a) => serde_json::json!(format!("({} items)", a.len())),
        Value::String(s) if s.is_empty() || (s.len() <= 16 && !s.contains(['/', '\\', ':', '@', '.'])) => v.clone(),
        Value::String(_) => serde_json::json!("(set)"),
        _ => v.clone(),
    }
}

/// A short version for the bug form on GitHub (owner's pick 2a, 2026-10-16): version, system,
/// modules and the last warnings and errors, scrubbed like the file, short enough for the form's
/// address; the person sees it in the form and can change it before sending.
pub fn brief(log_file: &Path, version: &str, deck: &DeckSnapshot, heard: &[String]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "HubDeck {version}, {} ({}, {})", sysinfo::System::long_os_version().unwrap_or_default(), std::env::consts::OS, std::env::consts::ARCH);
    let modules: Vec<String> = deck.modules.iter().map(|m| format!("{} {}", m.kind, m.firmware.as_deref().unwrap_or("?"))).collect();
    let _ = writeln!(out, "Modules: {}", if modules.is_empty() { "none".to_string() } else { modules.join(", ") });
    if !deck.unresponsive.is_empty() {
        let _ = writeln!(out, "Not responding: {}", deck.unresponsive.join(", "));
    }
    let _ = writeln!(out, "{}", input_line(heard, super::idle::system_idle()));
    let log = std::fs::read_to_string(log_file).unwrap_or_default();
    let problems: Vec<String> =
        log.lines().filter(|l| l.contains("][WARN][") || l.contains("][ERROR][") || l.contains("][mh_device::hub] disconnected ")).filter_map(scrub).map(|l| l.chars().take(220).collect()).collect();
    let kinds = each_once(&problems);
    let _ = writeln!(out, "Last warnings, errors and modules that went away ({} of {}), each once, {} lines in all:", kinds.len().min(BRIEF_LINES), kinds.len(), problems.len());
    for l in kinds.iter().skip(kinds.len().saturating_sub(BRIEF_LINES)) {
        let _ = writeln!(out, "{l}");
    }
    out
}

const BRIEF_LINES: usize = 20;

fn each_once(lines: &[String]) -> Vec<String> {
    let said = |l: &str| l.splitn(3, ']').nth(2).unwrap_or(l).to_string();
    let mut kinds: Vec<(String, &String, usize)> = Vec::new();
    for l in lines {
        let what = said(l);
        let before = kinds.iter().position(|k| k.0 == what).map_or(0, |i| kinds.remove(i).2);
        kinds.push((what, l, before + 1));
    }
    kinds.into_iter().map(|(_, l, n)| if n > 1 { format!("{l} ({n} times)") } else { l.clone() }).collect()
}

/// What the modules sent (`Deck::heard`) beside how long the computer has been idle: a module that
/// reports while nobody touches it keeps the idle time at zero and the screen on (#26).
fn input_line(heard: &[String], idle: Option<std::time::Duration>) -> String {
    let idle = idle.map_or("not known".to_string(), |d| format!("{:.1} s", d.as_secs_f32()));
    format!("Input reports since attached: {}; computer idle: {idle}", if heard.is_empty() { "none".to_string() } else { heard.join(", ") })
}

/// Several hubs, one a line; the name is the user's and stays out.
fn hub_lines(deck: &DeckSnapshot) -> String {
    // each one's pictures a second in the last ten seconds, and the pace its scene is held to
    let rates = super::scenes::rates();
    let line = |(i, h): (usize, &crate::deck::HubInfo)| {
        let state = if h.refused {
            "not used"
        } else if h.attached {
            "attached"
        } else {
            "not attached"
        };
        format!(
            "  hub {} {}: {state}, turn {}, sensor {:?}, {} modules left out{}{}\n",
            i + 1,
            h.id,
            h.turn,
            h.orientation,
            h.left_out,
            if h.same { ", the first hub's profile" } else { "" },
            rates.get(i).map(|(keys, dial, pace)| format!(", keys {keys:.1}/s, dial {dial:.1}/s, held to {pace}")).unwrap_or_default()
        )
    };
    deck.hubs.iter().enumerate().map(line).collect()
}

pub fn write(dir: &Path, log_file: &Path, version: &str, deck: &DeckSnapshot, heard: &[String], settings: &serde_json::Value, plugins: &[super::plugins::PluginInfo]) -> std::io::Result<PathBuf> {
    let mut out = String::new();
    let _ = writeln!(out, "HubDeck {version} diagnostics, {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    let _ = writeln!(out, "System: {} ({}, {})", sysinfo::System::long_os_version().unwrap_or_default(), std::env::consts::OS, std::env::consts::ARCH);
    let _ = writeln!(out, "\nModules (base turn {}, sensor {:?}, paused {}):", deck.turn, deck.orientation, deck.paused);
    for m in &deck.modules {
        let hub = m.hub.as_ref().map(|h| format!(" on {h}, controls from {}", m.first)).unwrap_or_default();
        let _ = writeln!(out, "  {:<8} serial {} firmware {} slot {}{hub}", m.kind, mask(&m.serial), m.firmware.as_deref().unwrap_or("?"), m.slot.as_deref().unwrap_or("?"));
    }
    out.push_str(&hub_lines(deck));
    if !deck.unresponsive.is_empty() {
        let _ = writeln!(out, "  not responding: {}", deck.unresponsive.join(", "));
    }
    let _ = writeln!(out, "  {}", input_line(heard, super::idle::system_idle()));
    let _ = writeln!(out, "\nSettings: {settings}");
    let _ = writeln!(out, "\nPlugins:");
    for p in plugins {
        let _ = writeln!(out, "  {} {} ({} actions): {}{}", p.id, p.version, p.actions, p.status, if p.connected { ", connected" } else { "" });
    }
    let _ = writeln!(out, "\nLast {LOG_LINES} log lines:");
    let log = std::fs::read_to_string(log_file).unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    for line in lines.iter().skip(lines.len().saturating_sub(LOG_LINES)) {
        if let Some(l) = scrub(line) {
            let _ = writeln!(out, "{l}");
        }
    }
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("hubdeck-diagnostics-{}.txt", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S")));
    std::fs::write(&path, out)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_said_again_stands_once_with_its_number() {
        let line = |time: &str, what: &str| format!("[2026-12-31][{time}][WARN][{what}");
        let lines = [line("12:00:00", "hub] gone"), line("12:00:01", "plugins] a stopped"), line("12:00:02", "hub] gone"), line("12:00:03", "media] once")];
        assert_eq!(each_once(&lines), [line("12:00:01", "plugins] a stopped"), format!("{} (2 times)", line("12:00:02", "hub] gone")), line("12:00:03", "media] once")]);
        let noisy: Vec<String> = std::iter::once(line("11:00:00", "hub] the cause")).chain((0..3000).map(|i| line(&format!("12:{:02}:{:02}", i / 60 % 60, i % 60), "usvg] noise"))).collect();
        assert!(each_once(&noisy)[0].contains("the cause"), "noise does not push it out");
    }

    #[test]
    fn the_home_folder_goes_even_with_a_space_in_the_name() {
        let home = Some("C:\\Users\\ANNA B");
        assert_eq!(without_home("autostart: on (C:\\Users\\ANNA B\\AppData\\hubdeck.exe)", home), "autostart: on (~\\AppData\\hubdeck.exe)");
        assert_eq!(without_home("open C:/Users/ANNA B/x and C:/Users/ANNA B/y", home), "open ~/x and ~/y");
        assert_eq!(without_home("open \"C:\\\\Users\\\\ANNA B\\\\x\"", home), "open \"~\\\\x\"");
        #[cfg(windows)]
        assert_eq!(without_home("c:\\users\\anna b\\x", home), "~\\x");
        assert_eq!(without_home("ż nothing here", home), "ż nothing here");
        assert_eq!(without_home("as it is", None), "as it is");
    }

    #[test]
    fn a_serial_number_goes_wherever_it_stands() {
        assert_eq!(scrub("leds base:MHBS01AA461251602661: HID error").unwrap(), "leds base:...2661: HID error");
        assert_eq!(scrub("dial pictures dial:MHDD01AA221251601891: write failed").unwrap(), "dial pictures dial:...1891: write failed");
        assert_eq!(scrub("connected keys MHKD15AA431251603100").unwrap(), "connected keys ...3100");
        assert_eq!(scrub("base:VIRTUAL0 ż MHz").unwrap(), "base:VIRTUAL0 ż MHz");
    }

    #[test]
    fn diagnostics_hide_addresses_keys_and_paths() {
        let l = scrub("GET https://api.example.com/x?key=abc failed: Bearer abc123 for MHKD15AA431251603100").unwrap();
        assert!(!l.contains("example.com") && !l.contains("abc123") && !l.contains("key=abc") && l.contains("...3100"), "{l}");
        let v = settings_view(
            &serde_json::json!({"language": "pl", "obsUrl": "ws://192.168.1.5:4455", "profilesDir": "/Users/me/Dropbox", "count": 3, "on": true, "spotifyClientId": "0123456789abcdef0123456789abcdef", "apps": [{"url": "http://x"}]}),
        );
        assert_eq!(v["language"], "pl");
        assert_eq!(v["obsUrl"], "(set)");
        assert_eq!(v["profilesDir"], "(set)");
        assert_eq!(v["spotifyClientId"], "(set)");
        assert_eq!(v["apps"], "(1 items)");
        assert_eq!(v["count"], 3);
    }

    #[test]
    fn the_brief_has_only_the_last_warnings_and_errors_scrubbed() {
        let dir = std::env::temp_dir().join(format!("hubdeck-brief-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("hubdeck.log");
        let mut text = String::from(
            "[2026-10-16][10:00:00][INFO][x] fine
",
        );
        for i in 0..30 {
            text += &format!(
                "[2026-10-16][10:00:{i:02}][WARN][x] keys MHKD15AA431251603100 dropped {i}
"
            );
        }
        text += "[2026-10-16][10:00:31][INFO][mh_device::hub] disconnected base MHBB15AA431251603100 (HID error: gone)\n[2026-10-16][10:00:31][INFO][mh_device::hub] connected base\n";
        std::fs::write(&log, text).unwrap();
        let b = brief(&log, "0.1.0", &DeckSnapshot::default(), &["base 240 (120 in the last minute)".into()]);
        assert!(b.contains("Input reports since attached: base 240 (120 in the last minute); computer idle: "), "{b}");
        assert!(b.contains("[mh_device::hub] disconnected base ...3100") && !b.contains("] connected base"), "{b}");
        assert!(b.starts_with("HubDeck 0.1.0") && b.contains("Modules: none") && b.contains("(20 of 31)"), "{b}");
        assert!(
            !b.contains("fine")
                && !b.contains("MHKD15AA431251603100")
                && b.contains("dropped 29")
                && !b.contains(
                    "dropped 9
"
                ),
            "{b}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn several_hubs_are_told_without_their_names() {
        let hub = |id: &str, attached| crate::deck::HubInfo {
            id: id.into(),
            name: Some("Anna's".into()),
            attached,
            refused: false,
            left_out: 0,
            same: false,
            orientation: Some("vertical"),
            turn: 180,
            turn_override: None,
        };
        let deck = DeckSnapshot { hubs: vec![hub("h-00000001", true), hub("h-00000002", false)], ..DeckSnapshot::default() };
        let text = hub_lines(&deck);
        assert!(text.contains("hub 1 h-00000001: attached, turn 180") && text.contains("hub 2 h-00000002: not attached") && !text.contains("Anna"), "{text}");
        assert!(hub_lines(&DeckSnapshot::default()).is_empty());
    }

    #[test]
    fn private_things_stay_out() {
        assert_eq!(scrub("connected keys MHKD15AA431251603100 (output report 320 B)").unwrap(), "connected keys ...3100 (output report 320 B)");
        assert!(scrub("[..][INFO] now playing: Artist - Song (playing, cover none)").is_none());
        assert_eq!(scrub("profile switched").unwrap(), "profile switched");
    }
}
