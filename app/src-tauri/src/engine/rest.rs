//! What is set now, on the dial while nobody turns it (the great review, 2026-12-22): a volume, a brightness, a light or a
//! MIDI value had only its icon and name there, and its number for the seconds of a turn. Volumes are looked at while such
//! a dial is to be seen, for the user changes them elsewhere, too; what cannot be asked is remembered from the last turn.

use std::collections::HashMap;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::actions::param_str;
use super::profile::{Binding, Look};
use super::volume::{self, Target};
use super::{Worker, brightness, exec, homeassistant};

/// A volume changed elsewhere is on the dial after this at the latest.
const EVERY: Duration = Duration::from_millis(600);

/// How much is set: 0..=1, and whether it is muted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub value: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Source {
    Volume(Target),
    Monitor(brightness::Which),
    MonitorVolume(brightness::Which),
    /// Home Assistant answers later ([`Worker::light_level`]).
    Light(String),
    /// Only a turn tells it.
    Kept,
}

/// Where the level of what this control turns can be read, if it has one. `front`: the program in front.
fn source(b: &Binding, front: &str) -> Option<Source> {
    let p = &b.params;
    Some(match b.action.as_str() {
        "core.volume" => match param_str(p, "target") {
            "app" => Source::Volume(Target::App(Some(param_str(p, "app").trim()).filter(|a| !a.is_empty())?.to_string())),
            "mic" => Source::Volume(Target::Mic),
            "front" => Source::Volume(Target::App(Some(front).filter(|f| !f.is_empty())?.to_string())),
            "" | "system" => Source::Volume(Target::System),
            // every other app has a level of its own; what plays is not known before a turn
            _ => Source::Kept,
        },
        "core.brightness" => Source::Monitor(brightness::Which::from_param(param_str(p, "monitor"))),
        "core.monitorVolume" => Source::MonitorVolume(brightness::Which::from_param(param_str(p, "monitor"))),
        "ha.brightness" => Source::Light(Some(param_str(p, "entity").trim()).filter(|e| !e.is_empty())?.to_string()),
        "obs.volume" | "streamlabs.volume" | "midi.cc" | "vjoy.axis" | "core.camera" | "core.lamp" => Source::Kept,
        _ => return None,
    })
}

/// Whether a control turns something that has a level, known or not.
pub(super) fn has_level(b: &Binding) -> bool {
    matches!(b.action.as_str(), "core.volume" | "core.brightness" | "core.monitorVolume" | "ha.brightness" | "obs.volume" | "streamlabs.volume" | "midi.cc" | "core.camera" | "core.lamp")
}

/// The same thing turned from another control has the same level.
fn key(b: &Binding, front: &str) -> String {
    match source(b, front) {
        Some(Source::Kept) | None => {
            format!(
                "{} {}",
                b.action,
                ["input", "port", "channel", "cc", "device", "axis", "target", "what", "camera", "lamp"].map(|k| b.params.get(k).map(ToString::to_string).unwrap_or_default()).join(" ")
            )
        }
        Some(s) => format!("{s:?}"),
    }
}

type Known = Arc<Mutex<HashMap<String, Level>>>;

#[derive(Default)]
pub struct Rest {
    tx: Option<Sender<Vec<(String, Source)>>>,
    wants: Vec<(String, Source)>,
    known: Known,
    /// What the dials were last drawn with.
    drawn: Vec<Option<Level>>,
}

fn read(s: &Source) -> Option<Level> {
    match s {
        Source::Volume(t) => Some(Level { value: volume::get(t).ok()?, muted: volume::is_muted(t).unwrap_or(false) }),
        Source::Monitor(w) => Some(Level { value: brightness::get(*w).ok()? / 100.0, muted: false }),
        #[cfg(windows)]
        Source::MonitorVolume(w) => Some(Level { value: super::monitor_volume::get(*w).ok()? / 100.0, muted: false }),
        _ => None,
    }
}

fn watch(rx: &std::sync::mpsc::Receiver<Vec<(String, Source)>>, known: &Known) {
    volume::init_thread();
    let mut wants: Vec<(String, Source)> = Vec::new();
    loop {
        // a monitor answers slowly and is believed after: asked once
        let again = wants.iter().any(|(_, s)| matches!(s, Source::Volume(_)));
        let mut fresh = false;
        match if again { rx.recv_timeout(EVERY) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
            Ok(next) => (wants, fresh) = (next, true),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        for (key, source) in wants.iter().filter(|(_, s)| fresh || matches!(s, Source::Volume(_))) {
            let now = read(source);
            let mut known = known.lock().unwrap_or_else(|e| e.into_inner());
            match now {
                Some(l) => drop(known.insert(key.clone(), l)),
                // a program that fell silent has no level any more
                None if again => drop(known.remove(key)),
                None => {}
            }
        }
    }
}

/// A test copy asks nothing of the user's computer: for the pictures of `scripts/ui/review-deck.mjs` it has a made-up level.
fn sample(b: &Binding) -> Option<Level> {
    if !exec::test_copy_holds(&b.action) {
        return None;
    }
    let value = std::env::var("HUBDECK_SAMPLE_LEVEL").ok()?.parse::<f32>().ok()?;
    Some(Level { value: value.clamp(0.0, 1.0), muted: false })
}

impl Rest {
    fn look(&mut self, wants: Vec<(String, Source)>) {
        if self.wants == wants {
            return;
        }
        self.wants.clone_from(&wants);
        let asks: Vec<_> = wants.into_iter().filter(|(_, s)| !matches!(s, Source::Kept | Source::Light(_))).collect();
        if asks.is_empty() && self.tx.is_none() {
            return;
        }
        let known = self.known.clone();
        let tx = self.tx.get_or_insert_with(|| {
            let (tx, rx) = channel();
            if let Err(e) = std::thread::Builder::new().name("levels at rest".into()).spawn(move || watch(&rx, &known)) {
                log::warn!("levels at rest: {e}");
            }
            tx
        });
        let _ = tx.send(asks);
    }

    fn of(&self, key: &str) -> Option<Level> {
        self.known.lock().unwrap_or_else(|e| e.into_inner()).get(key).copied()
    }

    fn keep(&self, key: String, value: f32) {
        self.known.lock().unwrap_or_else(|e| e.into_inner()).insert(key, Level { value: value.clamp(0.0, 1.0), muted: false });
    }
}

impl Worker {
    /// A turn told how much is set.
    /// `comes_back`: it was muted, at this level.
    pub(super) fn level_turned(&mut self, b: &Binding, value: f32, comes_back: Option<f32>) {
        if source(b, &self.executor.foreground).is_some() {
            let level = Level { value: comes_back.unwrap_or(value).clamp(0.0, 1.0), muted: comes_back.is_some() };
            self.rest.known.lock().unwrap_or_else(|e| e.into_inner()).insert(key(b, &self.executor.foreground), level);
            if b.action == "vjoy.axis" {
                // the keys that show where the axis stands
                self.live_dirty = true;
            }
        }
    }

    /// A joystick key or dial with the icon it came with says which button, axis or direction it is.
    pub(super) fn joystick_look(&self, b: &Binding, look: Look) -> Look {
        if !b.action.starts_with("vjoy.") || look.image.is_some() || !look.icon.as_deref().is_some_and(|i| ["gamepad-2", "joystick", "move", "move-horizontal"].contains(&i)) {
            return look;
        }
        let tone = super::render::color(look.icon_color.as_ref(), "#ffb178");
        let art = super::vjoy::drawing(&b.action, &b.params, &tone, self.level_at_rest(b).map(|l| l.value));
        Look { art, ..look }
    }

    /// Home Assistant said how bright a light is.
    pub(super) fn light_level(&mut self, entity: &str, value: f32) {
        self.rest.keep(format!("{:?}", Source::Light(entity.to_string())), value);
        self.dial_dirty = true;
    }

    /// Looks at what the dial of this page turns, while it is to be seen; with several hubs at what every dial turns.
    pub(super) fn pace_rest(&mut self) {
        let bindings: Vec<Binding> = {
            let dials = if self.several() { self.dial_ids() } else { vec!["dial".into()] };
            let s = self.lock();
            dials.iter().filter_map(|d| s.binding(d).cloned()).collect()
        };
        let seen = !(self.blanked || self.saving() || self.locked || self.arcade.is_some() || self.hush.on());
        // a test copy never asks for the user's own sound, monitors and lights
        let front = &self.executor.foreground;
        let wants: Vec<(String, Source)> = bindings.iter().filter(|b| seen && !exec::test_copy_holds(&b.action)).filter_map(|b| Some((key(b, front), source(b, front)?))).collect();
        for w in wants.iter().filter(|w| !self.rest.wants.contains(w)) {
            if let Source::Light(entity) = &w.1 {
                homeassistant::level(entity);
            }
        }
        self.rest.look(wants);
        let now: Vec<Option<Level>> = bindings.iter().map(|b| self.level_at_rest(b)).collect();
        // a hundredth is what the number shows
        let step = |l: &Vec<Option<Level>>| l.iter().map(|l| l.map(|l| ((l.value * 100.0).round() as i32, l.muted))).collect::<Vec<_>>();
        if step(&now) != step(&self.rest.drawn) {
            self.rest.drawn = now;
            self.dial_dirty = true;
        }
    }

    /// How much is set of what this control turns, when it is known.
    pub(super) fn level_at_rest(&self, b: &Binding) -> Option<Level> {
        if b.action == "core.deckBrightness" {
            return Some(Level { value: f32::from(self.lock().store.settings.screen_brightness) / 100.0, muted: false });
        }
        source(b, &self.executor.foreground)?;
        let known = self.rest.of(&key(b, &self.executor.foreground));
        // a joystick stands in the middle until something moves it
        known.or((b.action == "vjoy.axis").then_some(Level { value: 0.5, muted: false })).or_else(|| sample(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn b(action: &str, params: serde_json::Value) -> Binding {
        serde_json::from_value(json!({"action": action, "params": params})).unwrap()
    }

    #[test]
    fn what_has_a_level_is_known_by_what_it_turns() {
        assert_eq!(source(&b("core.volume", json!({"target": "system"})), ""), Some(Source::Volume(Target::System)));
        assert_eq!(source(&b("core.volume", json!({"target": "front"})), "a.exe"), Some(Source::Volume(Target::App("a.exe".into()))));
        assert_eq!(source(&b("core.volume", json!({"target": "front"})), ""), None, "no program in front");
        assert_eq!(source(&b("core.volume", json!({"target": "app", "app": " "})), ""), None, "none chosen yet");
        assert_eq!(source(&b("core.scroll", json!({})), ""), None);
        let cc = |n: i32, step: i32| key(&b("midi.cc", json!({"port": "x", "channel": 1, "cc": n, "step": step})), "");
        assert_eq!(cc(7, 2), cc(7, 5), "how far a detent goes is no other value");
        assert_ne!(cc(7, 2), cc(8, 2));
    }

    #[test]
    fn a_turn_is_remembered_and_stays_in_its_bounds() {
        let r = Rest::default();
        r.keep("k".into(), 1.4);
        assert_eq!((r.of("k"), r.of("other")), (Some(Level { value: 1.0, muted: false }), None));
    }
}
