//! What a key shows can be stacked: a hold or a double press that has something to show puts it on the key (heakasr, issue #46;
//! owner, 2026-12-28: back to the first when the key comes up, "stays" as a choice, a double press switches it).
//!
//! Only what is there to be looked at can be shown ([`can_show`]). A hold that shows does not act as well: a look at the
//! computer's load must not open the Task Manager. A binding made before this existed, with a press that does something, goes
//! on doing it until its owner says otherwise.

use std::collections::HashMap;

use super::actions::{self, param_str};
use super::gestures::Gesture;
use super::profile::{Binding, Profile};

/// What a hold or a double press does with the key's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// Its action runs, the picture stays as it is.
    No,
    /// On the key for as long as it is held.
    Held,
    /// On the key until the same gesture again.
    Stays,
}

/// Whether this action is something to look at.
pub fn can_show(action: &str) -> bool {
    [actions::CLOCK, actions::MONITOR, actions::NOW_PLAYING, super::live::ACTION, super::states::ACTION].contains(&action)
}

/// What the binding of this gesture does with the picture.
pub fn shows(gesture: Gesture, b: &Binding) -> Shows {
    if gesture == Gesture::Tap || !can_show(&b.action) {
        return Shows::No;
    }
    // a double press has no end to go back at
    let looked_at = if gesture == Gesture::Hold { Shows::Held } else { Shows::Stays };
    match b.look.shows.as_deref() {
        Some("no") => Shows::No,
        Some("stays") => Shows::Stays,
        Some(_) => looked_at,
        // never said: a clock whose press does nothing had nothing else to do here
        None if b.action == actions::CLOCK && matches!(param_str(&b.params, "press"), "" | "none") => looked_at,
        None => Shows::No,
    }
}

/// Which keys show something else than their own now.
#[derive(Default)]
pub struct Stacked {
    /// The key held down to be looked at: its profile and its id with the page.
    held: Option<(String, String)>,
    /// Keys left at a gesture's picture, by profile and id.
    stays: HashMap<(String, String), Gesture>,
}

impl Stacked {
    /// A gesture came on the key `id`. True when it was for the picture, so nothing else is to run.
    pub fn fired(&mut self, p: &Profile, id: &str, gesture: Gesture) -> bool {
        if !id.rsplit('/').next().is_some_and(|c| c.starts_with("keys.")) {
            return false;
        }
        let Some(b) = p.controls.get(&format!("{id}{}", gesture.suffix())) else { return false };
        let key = (p.id.clone(), id.to_string());
        match shows(gesture, b) {
            Shows::No => return false,
            Shows::Held => self.held = Some(key),
            Shows::Stays => {
                if self.stays.get(&key) == Some(&gesture) {
                    self.stays.remove(&key);
                } else {
                    self.stays.insert(key, gesture);
                }
            }
        }
        true
    }

    /// The control (`keys.4`, on whatever page) came up, or its module came off. True when the picture goes back.
    pub fn let_go(&mut self, gone: impl Fn(&str) -> bool) -> bool {
        self.held.take_if(|(_, id)| gone(id.rsplit('/').next().unwrap_or(id))).is_some()
    }

    /// The id whose binding the key `id` shows now: its own, or its hold's or double press's.
    pub fn shown(&self, p: &Profile, id: &str) -> String {
        let is = |(profile, key): &(String, String)| *profile == p.id && key == id;
        // the binding may have been changed or taken away meanwhile
        let still = |gesture: Gesture, how: Shows| Some(format!("{id}{}", gesture.suffix())).filter(|full| p.controls.get(full).is_some_and(|b| shows(gesture, b) == how));
        let held = self.held.as_ref().filter(|k| is(k)).and_then(|_| still(Gesture::Hold, Shows::Held));
        held.or_else(|| self.stays.iter().find(|(k, _)| is(k)).and_then(|(_, g)| still(*g, Shows::Stays))).unwrap_or_else(|| id.to_string())
    }
}

/// The key's hold and double press that have something to show: what they show is read before it is asked for.
pub fn waiting<'a>(p: &'a Profile, id: &str) -> Vec<&'a Binding> {
    [Gesture::Hold, Gesture::Double].into_iter().filter_map(|g| p.controls.get(&format!("{id}{}", g.suffix())).filter(|b| shows(g, b) != Shows::No)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn profile(controls: serde_json::Value) -> Profile {
        serde_json::from_value(json!({"id": "p", "name": "P", "controls": controls})).unwrap()
    }

    fn heakasr(shows: serde_json::Value) -> Profile {
        profile(json!({
            "keys.4": {"action": "core.monitor", "params": {"metric": "cpuTemp"}},
            "keys.4:hold": {"action": "core.clock", "params": {"press": "none"}, "look": shows},
            "keys.4:double": {"action": "core.monitor", "params": {"metric": "gpuTemp", "press": "open"}, "look": {"shows": "stays"}},
        }))
    }

    #[test]
    fn a_held_key_shows_its_hold_and_goes_back() {
        let (p, mut s) = (heakasr(json!({})), Stacked::default());
        assert_eq!(s.shown(&p, "keys.4"), "keys.4");
        assert!(s.fired(&p, "keys.4", Gesture::Hold));
        assert_eq!(s.shown(&p, "keys.4"), "keys.4:hold");
        assert_eq!(s.shown(&p, "keys.5"), "keys.5", "only that key");
        assert!(!s.let_go(|c| c == "keys.5"), "another key came up");
        assert!(s.let_go(|c| c == "keys.4"));
        assert_eq!(s.shown(&p, "keys.4"), "keys.4");
    }

    #[test]
    fn what_stays_goes_at_the_same_gesture() {
        let (p, mut s) = (heakasr(json!({"shows": "stays"})), Stacked::default());
        assert!(s.fired(&p, "keys.4", Gesture::Hold));
        assert!(!s.let_go(|_| true));
        assert_eq!(s.shown(&p, "keys.4"), "keys.4:hold");
        assert!(s.fired(&p, "keys.4", Gesture::Double));
        assert_eq!(s.shown(&p, "keys.4"), "keys.4:double", "the newest one");
        assert!(s.fired(&p, "keys.4", Gesture::Double));
        assert_eq!(s.shown(&p, "keys.4"), "keys.4");
    }

    #[test]
    fn a_hold_lies_over_what_stays_and_a_page_has_its_own() {
        let (mut p, mut s) = (heakasr(json!({"shows": "held"})), Stacked::default());
        s.fired(&p, "keys.4", Gesture::Double);
        s.fired(&p, "keys.4", Gesture::Hold);
        assert_eq!(s.shown(&p, "keys.4"), "keys.4:hold");
        s.let_go(|c| c == "keys.4");
        assert_eq!(s.shown(&p, "keys.4"), "keys.4:double");
        assert_eq!(s.shown(&p, "two/keys.4"), "two/keys.4");
        // taken off the key while it showed
        p.controls.remove("keys.4:double");
        assert_eq!(s.shown(&p, "keys.4"), "keys.4");
        // another profile's key of the same number
        let other = Profile { id: "q".into(), ..heakasr(json!({})) };
        s.fired(&p, "keys.4", Gesture::Hold);
        assert_eq!(s.shown(&other, "keys.4"), "keys.4");
        // on a page: the module says only `keys.4`
        let paged = profile(json!({"two/keys.4:hold": {"action": "core.clock"}}));
        assert!(s.fired(&paged, "two/keys.4", Gesture::Hold) && s.shown(&paged, "two/keys.4") == "two/keys.4:hold" && s.let_go(|c| c == "keys.4"));
    }

    #[test]
    fn what_a_hold_did_before_it_still_does() {
        let hold = |action: &str, params: serde_json::Value, look: serde_json::Value| shows(Gesture::Hold, &serde_json::from_value(json!({"action": action, "params": params, "look": look})).unwrap());
        for (action, params) in
            [(actions::MONITOR, json!({"press": "open"})), (actions::NOW_PLAYING, json!({"press": "next"})), (actions::CLOCK, json!({"press": "stopwatchReset"})), ("core.live", json!({}))]
        {
            assert_eq!(hold(action, params, json!({})), Shows::No, "{action}: made before, and it does something");
        }
        assert_eq!(hold(actions::MONITOR, json!({"press": "open"}), json!({"shows": "held"})), Shows::Held);
        assert_eq!(hold(actions::CLOCK, json!({}), json!({"shows": "no"})), Shows::No);
        assert_eq!(hold("core.hotkey", json!({}), json!({"shows": "held"})), Shows::No, "nothing to look at");
        // a second keys module's key, by its own number
        let (second, mut s) = (profile(json!({"keys.17:hold": {"action": "core.clock"}})), Stacked::default());
        assert!(s.fired(&second, "keys.17", Gesture::Hold) && s.shown(&second, "keys.17") == "keys.17:hold" && s.shown(&second, "keys.2") == "keys.2");
        assert!(!s.let_go(|c| c == "keys.1") && s.let_go(|c| c == "keys.17"));
        // neither the dial nor a knob: a hold there keeps its job
        let dial = profile(json!({"dial:hold": {"action": "core.clock"}}));
        assert!(!Stacked::default().fired(&dial, "dial", Gesture::Hold));
    }
}
