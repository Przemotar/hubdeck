//! An empty key held down keeps the place the user is at (owner, 2026-12-25, like a station
//! on a car radio): the page, the folder or the program in front (`place.rs`). A light goes round the key while it is held; when
//! it is closed the key has its icon, its name and its job, and a press leads back there. Let go before, nothing is kept.
//!
//! Only a key without any job of its own can do this, so nothing the user set is ever written over, and only his hand does it.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::exec::InputEvent;
use super::opening::{Edge, GREEN};
use super::place::{self, Not};
use super::profile::{Binding, Profile};
use super::sheet::Words;
use super::{Engine, Worker, control_id, faces, leds};
use tauri::Manager;

/// Held this long it is no press.
const SHOWS_AFTER: Duration = Duration::from_millis(250);
/// And this long, the place is kept.
const KEPT_AFTER: Duration = Duration::from_millis(1200);
/// A place that takes longer to be read than the key was held is waited for.
const READ_WITHIN: Duration = Duration::from_millis(3000);
/// How long the dial says what became of it.
const SAID_FOR: Duration = Duration::from_millis(2600);
const TONE: &str = "#8fe08a";

/// What was read, with the key it makes.
struct Read {
    label: String,
    icon: &'static str,
    binding: Binding,
}
type Found = Arc<Mutex<Option<Result<Read, Not>>>>;

struct Down {
    control: String,
    id: String,
    since: Instant,
    found: Option<Found>,
    /// It is over while the key is still down: kept, or there was nothing to keep.
    over: bool,
}

impl Down {
    fn share(&self, now: Instant) -> f32 {
        let from = now.saturating_duration_since(self.since).saturating_sub(SHOWS_AFTER);
        (from.as_secs_f32() / (KEPT_AFTER - SHOWS_AFTER).as_secs_f32()).clamp(0.0, 1.0)
    }

    fn shows(&self, now: Instant) -> bool {
        !self.over && now.saturating_duration_since(self.since) >= SHOWS_AFTER
    }
}

/// What the dial says for a moment.
#[derive(Debug, Clone, PartialEq)]
enum Said {
    Kept {
        label: String,
        icon: &'static str,
    },
    /// A short press: what a long one does.
    Hold,
    Nothing(Not),
}

#[derive(Default)]
pub struct Keep {
    down: Option<Down>,
    said: Option<(Said, Instant)>,
    /// How far the deck's edge was lit last, in eighths.
    edge: u8,
}

/// Whether a key of this profile has nothing at all: no job, no look, nothing for a hold or two presses, no picture across the
/// keys that it is a part of.
fn is_empty(p: &Profile, id: &str) -> bool {
    p.panel.is_none() && !p.controls.contains_key(id) && !["hold", "double"].iter().any(|g| p.controls.contains_key(&format!("{id}:{g}")))
}

impl Worker {
    /// A press on an empty key, and its end. True: it was all of the touch.
    pub(super) fn keep_input(&mut self, control: &str, id: &str, event: InputEvent) -> bool {
        // another press: what was said is read
        if matches!(event, InputEvent::Press(true)) && self.keep.said.take().is_some() {
            self.keep_changed();
        }
        match event {
            InputEvent::Press(true) if self.keep.down.is_none() && control.starts_with("keys.") && self.may_keep(id) => {
                self.keep.down = Some(Down { control: control.into(), id: id.into(), since: Instant::now(), found: None, over: false });
                true
            }
            InputEvent::Press(false) => {
                let Some(down) = self.keep.down.take_if(|d| d.control == control) else { return false };
                if !down.over && !down.shows(Instant::now()) {
                    self.keep.said = Some((Said::Hold, Instant::now()));
                }
                self.keep_changed();
                true
            }
            _ => false,
        }
    }

    fn may_keep(&self, id: &str) -> bool {
        if self.plugin_panel.is_some() || self.plugin_looks.contains_key(id) || self.keys_taken() {
            return false;
        }
        let s = self.lock();
        // a draft that is tried, one of several compared and the tour are not his deck yet
        let his = s.trying.is_none() && s.draft_compare.is_none() && !s.tour_dry_run && s.store.settings.motion.keep;
        his && s.at(id).is_some_and(|p| !s.store.settings.drafts.contains(&p.id) && is_empty(p, id))
    }

    /// The light goes round; when it is closed, the place is kept.
    pub(super) fn pace_keep(&mut self, now: Instant) {
        if self.keep.said.take_if(|(_, at)| now.saturating_duration_since(*at) >= SAID_FOR).is_some() {
            self.keep_changed();
        }
        // something else took the keys: nobody will say that this one came up
        if self.keep.down.is_some() && self.keys_taken() {
            self.keep.down = None;
            self.keep_changed();
        }
        let Some(d) = &mut self.keep.down else { return };
        if !d.shows(now) {
            return;
        }
        let Some(found) = d.found.clone() else {
            let found = Found::default();
            d.found = Some(found.clone());
            let _ = std::thread::Builder::new().name("place".into()).spawn(move || {
                let read = place::here().map(|p| Read { label: p.label(), icon: p.icon(), binding: p.binding() });
                *found.lock().unwrap_or_else(|e| e.into_inner()) = Some(read);
            });
            self.keep_changed();
            return;
        };
        let edge = (d.share(now) * 8.0) as u8;
        if edge != self.keep.edge {
            self.keep.edge = edge;
            self.update_leds();
        }
        self.dial_dirty = true;
        let held = now.saturating_duration_since(self.keep.down.as_ref().map_or(now, |d| d.since));
        if held < KEPT_AFTER {
            return;
        }
        let read = found.lock().unwrap_or_else(|e| e.into_inner()).take();
        let said = match read {
            Some(Ok(read)) => self.keep_it(read),
            Some(Err(not)) => Said::Nothing(not),
            None if held < READ_WITHIN => return,
            None => Said::Nothing(Not::Nowhere),
        };
        if let Some(d) = &mut self.keep.down {
            d.over = true;
        }
        self.keep.said = Some((said, now));
        self.keep_changed();
    }

    /// Writes the key into the profile he looks at.
    fn keep_it(&mut self, read: Read) -> Said {
        let Some(id) = self.keep.down.as_ref().map(|d| d.id.clone()) else { return Said::Nothing(Not::Nowhere) };
        // looked at once more: the window may have given the key a job meanwhile
        if !self.may_keep(&id) {
            return Said::Nothing(Not::Nowhere);
        }
        let saved = {
            let mut s = self.lock();
            // the file, not what the hub wears: that has the deck's numbers
            let (profile, own) = s.place(&id);
            let Some(mut p) = s.store.profiles.get(&profile).cloned() else { return Said::Nothing(Not::Nowhere) };
            let place = format!("{profile}|{own}");
            p.controls.insert(own, read.binding);
            s.store.save_profile(p).map(|()| place)
        };
        match saved {
            Ok(place) => {
                // names of pages are the user's: not in the log
                log::info!("{place}: keeps the place in front ({})", read.icon);
                self.keep_flash(&place);
                self.app.state::<Engine>().changed();
                Said::Kept { label: read.label, icon: read.icon }
            }
            Err(e) => {
                log::warn!("keeping a place: {e}");
                Said::Nothing(Not::Nowhere)
            }
        }
    }

    /// The key's module came off: nobody will say that it came up.
    pub(super) fn keep_lost(&mut self, attached: impl Fn(&str) -> bool) {
        if self.keep.down.take_if(|d| !attached(&d.control)).is_some() {
            self.keep_changed();
        }
    }

    fn keep_changed(&mut self) {
        self.keep.edge = 0;
        self.dial_dirty = true;
        self.redraw_keys();
        self.update_leds();
    }

    pub(super) fn keep_moves(&self) -> bool {
        self.keep.down.as_ref().is_some_and(|d| d.shows(Instant::now()))
    }

    pub(super) fn keep_seen(&self) -> serde_json::Value {
        let now = Instant::now();
        serde_json::json!({
            "share": self.keep.down.as_ref().filter(|d| d.shows(now)).map(|d| d.share(now)),
            "said": self.keep.said.as_ref().map(|(s, _)| match s { Said::Kept { label, .. } => format!("kept: {label}"), Said::Hold => "hold".into(), Said::Nothing(n) => format!("nothing: {n:?}") }),
        })
    }

    /// The held key on the panel whose first key is `first`, and its light.
    pub(super) fn keep_edge_of(&self, page: Option<&str>, first: usize) -> Option<(usize, Edge)> {
        let now = Instant::now();
        let d = self.keep.down.as_ref().filter(|d| d.shows(now))?;
        (0..15).find(|i| control_id(page, &format!("keys.{}", first + i)) == d.id).map(|i| (i, Edge::Filled(d.share(now))))
    }

    /// The deck's edge fills with the key's light.
    pub(super) fn keep_edge(&self, brightness: u8) -> Option<leds::Lights> {
        let d = self.keep.down.as_ref().filter(|d| d.shows(Instant::now()))?;
        let k = (0.15 + 0.85 * d.share(Instant::now())) * f32::from(brightness.min(100)) / 100.0;
        Some(leds::Lights::solid(vec![GREEN.map(|c| (c * k) as u8)]))
    }

    pub(super) fn keep_svg(&self, rotation: i32) -> Option<String> {
        let words = Words::of(&self.lock().store.settings.language);
        let card = |icon: &str, title: &str, sub: &str, ring: f32, tone: &str| Some(faces::moment(icon, title, sub, None, None, ring, (0, 0), tone, rotation));
        let now = Instant::now();
        if let Some(d) = self.keep.down.as_ref().filter(|d| d.shows(now)) {
            let found = d.found.as_ref().and_then(|f| f.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|r| r.as_ref().ok()).map(|r| (r.icon, r.label.clone())));
            let (icon, title) = found.unwrap_or(("bookmark", words.pick("This place", "To miejsce", "この場所").into()));
            return card(icon, &title, words.pick("keep holding", "trzymaj jeszcze", "そのまま長押し"), d.share(now), TONE);
        }
        match &self.keep.said.as_ref()?.0 {
            Said::Kept { label, icon } => card(icon, label, words.pick("kept on this key", "zapamiętane", "このキーに保存"), 1.0, TONE),
            Said::Hold => card("bookmark", words.pick("Empty key", "Pusty klawisz", "空のキー"), words.pick("hold: keep this place", "przytrzymaj: zapamięta", "長押しで場所を保存"), 0.0, TONE),
            Said::Nothing(Not::Ourselves) => {
                card("bookmark", words.pick("This is HubDeck", "To jest HubDeck", "HubDeck です"), words.pick("open something first", "najpierw coś otwórz", "先に何か開いてください"), 0.0, "#8a93a3")
            }
            Said::Nothing(Not::Nowhere) => card(
                "bookmark",
                words.pick("Nothing in front", "Nic nie jest otwarte", "何も開いていません"),
                words.pick("open something first", "najpierw coś otwórz", "先に何か開いてください"),
                0.0,
                "#8a93a3",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_key_with_nothing_on_it_is_empty() {
        let bind = |action: &str| -> Binding { serde_json::from_value(json!({"action": action, "params": {}, "look": {"label": "x"}})).unwrap() };
        let mut p = Profile::new("P");
        p.controls.insert("keys.1".into(), bind("core.clock"));
        p.controls.insert("keys.2".into(), bind(""));
        p.controls.insert("keys.3:hold".into(), bind("core.clock"));
        p.controls.insert("two/keys.4".into(), bind("core.clock"));
        let empty: Vec<bool> = ["keys.0", "keys.1", "keys.2", "keys.3", "keys.4", "two/keys.4", "two/keys.1"].iter().map(|id| is_empty(&p, id)).collect();
        assert_eq!(empty, [true, false, false, false, true, false, true], "a label alone is his, too");
        p.panel = Some(super::super::profile::PanelContent::Clock);
        assert!(!is_empty(&p, "keys.0"), "a picture lies over all the keys");
    }

    #[test]
    fn the_light_closes_when_the_place_is_kept() {
        let t = Instant::now();
        let d = Down { control: "keys.3".into(), id: "keys.3".into(), since: t, found: None, over: false };
        let at = |ms| t + Duration::from_millis(ms);
        assert!(!d.shows(at(200)) && d.shows(at(250)));
        assert_eq!((d.share(at(100)), d.share(at(1200)), d.share(at(2000))), (0.0, 1.0, 1.0));
        assert!((d.share(at(725)) - 0.5).abs() < 0.01);
    }
}
