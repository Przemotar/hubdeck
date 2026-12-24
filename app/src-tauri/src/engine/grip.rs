//! A key held down lends the dial its one thing: turn, and only that changes; let go, and all is as before (owner,
//! 2026-12-22, his picks "hold and turn" and "go back for the song"). Such a key acts when it comes up, for only then is it known
//! that the press was not for turning; a key with a hold or a double press of its own is left alone.

use std::time::{Duration, Instant};

use super::actions::param_str;
use super::profile::Binding;

/// Held this long without a turn, the dial already says what it would change.
pub const SHOWS_AFTER: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, PartialEq)]
pub enum Lends {
    /// The songs that played: the like key.
    Songs,
    /// The volume of the program this key opens.
    Volume(String),
    /// The brightness of a Home Assistant light.
    Light(String),
}

/// What a key with this action lends, if anything. `named`: the program file of an app a key names instead of its path.
pub fn lends(b: &Binding, named: impl Fn(&str) -> Option<String>) -> Option<Lends> {
    match b.action.as_str() {
        "spotify.like" => Some(Lends::Songs),
        "core.launch" => {
            // a program, not a page, a document or a folder: those make no sound of their own, nor does Explorer
            let program = |path: &str| {
                let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
                let lower = file.to_ascii_lowercase();
                ((lower.ends_with(".exe") || lower.ends_with(".app")) && lower != "explorer.exe").then(|| file.to_string())
            };
            let target = param_str(&b.params, "target").trim();
            let name = !target.is_empty() && !target.contains(['\\', '/', ':']);
            program(target).or_else(|| named(target).filter(|_| name).and_then(|t| program(&t))).map(Lends::Volume)
        }
        "ha.toggle" => Some(param_str(&b.params, "entity")).filter(|e| e.starts_with("light.")).map(|e| Lends::Light(e.to_string())),
        _ => None,
    }
}

/// What the key's coming up means.
#[derive(Debug, PartialEq)]
pub enum Up {
    /// A press like any other: the key's own action runs.
    Tap,
    /// It was turned: for songs, the one chosen gets its heart; else nothing more.
    Done(Lends),
}

#[derive(Debug)]
pub struct Grip {
    pub control: String,
    pub lends: Lends,
    since: Instant,
    turned: bool,
}

impl Grip {
    pub fn new(control: &str, lends: Lends, now: Instant) -> Self {
        Self { control: control.into(), lends, since: now, turned: false }
    }

    /// The dial is this key's now: it was turned, or the key is held long enough to say what a turn would do.
    pub fn shows(&self, now: Instant) -> bool {
        self.turned || now.saturating_duration_since(self.since) >= SHOWS_AFTER
    }

    pub fn turn(&mut self) {
        self.turned = true;
    }

    /// Held for long and never turned is no tap: he looked and let it be. A song the dial has shown gets its heart, and one
    /// that has it keeps it: the key's own press is a switch and took it away (found 2026-12-22).
    pub fn up(self, now: Instant) -> Up {
        if self.shows(now) { Up::Done(self.lends) } else { Up::Tap }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key(action: &str, params: serde_json::Value) -> Option<Lends> {
        let named = |n: &str| (n == "Blender 4.5").then(|| "C:\\Blender\\blender.exe".to_string());
        lends(&serde_json::from_value(json!({"action": action, "params": params})).unwrap(), named)
    }

    #[test]
    fn only_a_key_with_one_thing_to_turn_lends_it() {
        assert_eq!(key("core.launch", json!({"target": "C:\\Apps\\Spotify.exe"})), Some(Lends::Volume("Spotify.exe".into())));
        assert_eq!(key("core.launch", json!({"target": "Blender 4.5"})), Some(Lends::Volume("blender.exe".into())));
        for quiet in ["https://example.com", "C:\\WINDOWS\\explorer.exe", "D:\\Films", "D:\\a.pdf", ""] {
            assert_eq!(key("core.launch", json!({"target": quiet})), None, "{quiet}");
        }
        assert_eq!(key("ha.toggle", json!({"entity": "light.desk"})), Some(Lends::Light("light.desk".into())));
        assert_eq!(key("ha.toggle", json!({"entity": "switch.fan"})), None);
        assert_eq!((key("spotify.like", json!({})), key("core.hotkey", json!({}))), (Some(Lends::Songs), None));
    }

    #[test]
    fn a_short_press_is_the_keys_own_and_a_turned_one_is_not() {
        let t = Instant::now();
        let after = |ms| t + Duration::from_millis(ms);
        let volume = || Grip::new("keys.3", Lends::Volume("a.exe".into()), t);
        assert_eq!(volume().up(after(120)), Up::Tap);
        let mut turned = volume();
        turned.turn();
        assert!(turned.shows(after(1)), "a turn at once is meant");
        assert_eq!(turned.up(after(120)), Up::Done(Lends::Volume("a.exe".into())));
        assert_eq!(volume().up(after(900)), Up::Done(Lends::Volume("a.exe".into())), "held to look: the program does not start");
        // the like key held and not turned is about the song the dial shows: never the switch a press is
        assert_eq!(Grip::new("keys.5", Lends::Songs, t).up(after(900)), Up::Done(Lends::Songs));
        assert_eq!(Grip::new("keys.5", Lends::Songs, t).up(after(200)), Up::Tap);
    }
}
