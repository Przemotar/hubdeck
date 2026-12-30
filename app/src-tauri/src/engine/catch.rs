//! Knobs that catch the sound (owner, 2026-12-22, his pick): a program that plays takes a knob nobody set,
//! the knob's light goes on in the program's colour, a turn is its volume and a press mutes it. The program keeps that knob
//! while it plays and for a while after, and gets the same one again when it comes back; a knob is never taken from under a
//! hand. A control the user gave the volume of "What plays now" is one of these, too; every other setting of theirs stays.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::exec::Feedback;
use super::profile::{Binding, Look, Profile, app_stem};
use crossbeam_channel::Sender;

use super::{Msg, Worker, sheet, volume, wins};

/// The volume's target for a control that catches.
pub const TARGET: &str = "playing";
/// A program has to be heard this often before it gets a knob: a message's ping is over sooner.
const HEARD: u8 = 2;
/// Silent this long, its knob is free again: a song's end or a pause is no reason to go.
const KEEPS: Duration = Duration::from_secs(60);
/// The programs are asked for this often.
pub const EVERY: Duration = Duration::from_millis(1000);

/// A program with sound open, as the system says it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub path: String,
    /// It can be heard now, not only that its sound is open.
    pub loud: bool,
    /// None where asking for it would ask the user for a permission first (macOS).
    pub level: Option<f32>,
    pub muted: bool,
}

impl Sound {
    fn stem(&self) -> String {
        app_stem(&self.path)
    }
}

/// A control with the program it caught.
#[derive(Debug, Clone, PartialEq)]
pub struct Caught {
    pub path: String,
    pub muted: bool,
    /// Heard, or turned, last.
    seen: Instant,
}

#[derive(Default)]
pub struct Catch {
    by: HashMap<String, Caught>,
    /// Where a program was before, by its stem.
    home: HashMap<String, String>,
    heard: HashMap<String, u8>,
}

/// What changed for one control.
#[derive(Debug, PartialEq)]
pub enum Change {
    Took { control: String, level: Option<f32> },
    Level { control: String, level: Option<f32> },
    Free(String),
}

/// The controls that may catch, in their order: the knobs without a job when `free` is on, and those set to it.
pub fn takers(profile: Option<&Profile>, knobs: usize, free: bool) -> Vec<String> {
    let Some(p) = profile else { return Vec::new() };
    let set = |b: &Binding| b.action == "core.volume" && super::actions::param_str(&b.params, "target") == TARGET;
    let mut out: Vec<String> = (0..knobs).map(|i| format!("knobs.{i}")).filter(|c| p.controls.get(c).map_or(free, set)).collect();
    let mut others: Vec<String> = p.controls.iter().filter(|(c, b)| set(b) && !c.starts_with("knobs.") && !c.contains(['/', ':'])).map(|(c, _)| c.clone()).collect();
    others.sort();
    out.extend(others);
    out
}

/// The programs whose volume another control of the profile sets already.
pub fn taken(profile: Option<&Profile>) -> Vec<String> {
    let Some(p) = profile else { return Vec::new() };
    p.controls.values().filter(|b| b.action == "core.volume" && super::actions::param_str(&b.params, "target") == "app").map(|b| app_stem(super::actions::param_str(&b.params, "app"))).collect()
}

impl Catch {
    pub fn of(&self, control: &str) -> Option<&Caught> {
        self.by.get(control)
    }

    pub fn controls(&self) -> impl Iterator<Item = (&String, &Caught)> {
        self.by.iter()
    }

    /// The control was turned or pressed: it stays where it is.
    pub fn touched(&mut self, control: &str, now: Instant) {
        if let Some(c) = self.by.get_mut(control) {
            c.seen = now;
        }
    }

    /// What plays now, for the controls that may catch it.
    pub fn hears(&mut self, sounds: &[Sound], takers: &[String], taken: &[String], now: Instant) -> Vec<Change> {
        let mut out = Vec::new();
        let gone: Vec<String> =
            self.by.iter().filter(|(c, k)| !takers.contains(c) || taken.contains(&app_stem(&k.path)) || now.saturating_duration_since(k.seen) >= KEEPS).map(|(c, _)| c.clone()).collect();
        for c in gone {
            self.by.remove(&c);
            out.push(Change::Free(c));
        }
        self.heard.retain(|s, _| sounds.iter().any(|q| q.loud && q.stem() == *s));
        for s in sounds {
            let stem = s.stem();
            if stem.is_empty() || stem == "hubdeck" || taken.contains(&stem) {
                continue;
            }
            if let Some((control, k)) = self.by.iter_mut().find(|(_, k)| app_stem(&k.path) == stem) {
                // muted by its knob it is not heard any more, and the knob is what brings it back
                if s.loud || s.muted {
                    k.seen = now;
                }
                k.muted = s.muted;
                out.push(Change::Level { control: control.clone(), level: s.level });
                continue;
            }
            if !s.loud {
                continue;
            }
            let n = self.heard.entry(stem.clone()).or_insert(0);
            *n = n.saturating_add(1);
            if *n < HEARD {
                continue;
            }
            let free = |c: &&String| !self.by.contains_key(*c);
            let before = self.home.get(&stem).and_then(|h| takers.iter().filter(free).find(|c| *c == h));
            // a knob no program calls its own first, so the ones that come back find theirs
            let new = takers.iter().filter(free).find(|c| !self.home.values().any(|h| h == *c));
            let Some(control) = before.or(new).or_else(|| takers.iter().find(free)).cloned() else { continue };
            self.home.retain(|_, h| *h != control);
            self.home.insert(stem, control.clone());
            self.by.insert(control.clone(), Caught { path: s.path.clone(), muted: s.muted, seen: now });
            out.push(Change::Took { control, level: s.level });
        }
        out
    }
}

/// The job a caught knob has now: its program's volume, in its program's name and colour.
pub fn binding(caught: &Caught, name: &str, colour: &str, own: Option<&Binding>) -> Binding {
    let exe = caught.path.rsplit(['\\', '/']).next().unwrap_or(&caught.path);
    let step = own.and_then(|b| b.params.get("step").cloned()).unwrap_or(serde_json::json!(3));
    let led = if caught.muted { "#ff3b30" } else { colour };
    let look = Look { label: Some(name.into()), icon: Some("volume-2".into()), icon_color: Some(led.into()), led: Some(led.into()), led_level: !caught.muted, ..Look::default() };
    Binding {
        action: "core.volume".into(),
        params: serde_json::json!({"target": "app", "app": exe, "step": step}),
        look,
        accel: own.is_some_and(|b| b.accel),
        look_on: None,
        swap_turns: own.is_some_and(|b| b.swap_turns),
    }
}

/// Whether the deck has a control to catch with now: nothing is asked of the system otherwise.
static WANTED: AtomicBool = AtomicBool::new(false);

/// Asks what plays, on a thread of its own: it takes some ms.
pub fn watch(tx: Sender<Msg>) {
    let spawned = std::thread::Builder::new().name("what plays".into()).spawn(move || {
        volume::init_thread();
        loop {
            std::thread::sleep(EVERY);
            if WANTED.load(Ordering::Relaxed) && tx.send(Msg::Sounds(volume::heard())).is_err() {
                return;
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!("what plays: {e}");
    }
}

impl Worker {
    fn catch_takers(&self) -> (Vec<String>, Vec<String>) {
        let knobs = self.deck.snapshot().modules.iter().filter(|m| m.kind == "knobs").map(|m| usize::from(m.first) + 3).max().unwrap_or(0);
        let s = self.lock();
        let (free, mut all, mut has) = (s.store.settings.motion.catch, Vec::new(), Vec::new());
        for hub in 0..s.hubs() {
            let p = s.on_hub(hub);
            // each hub's own knobs, as its profile leaves them free
            all.extend(takers(p, knobs, free).into_iter().filter(|c| s.seats.at(c) == hub));
            has.extend(taken(p));
        }
        (all, has)
    }

    /// Once a second: whether there is anything to listen for, and what a profile left behind.
    pub(super) fn pace_catch(&mut self, now: Instant) {
        if now.saturating_duration_since(self.catch_checked) < EVERY {
            return;
        }
        self.catch_checked = now;
        let wanted = !self.catch_takers().0.is_empty();
        WANTED.store(wanted, Ordering::Relaxed);
        if !wanted && self.catch.controls().next().is_some() {
            self.on_sounds(&[], now);
        }
    }

    pub(super) fn on_sounds(&mut self, sounds: &[Sound], now: Instant) {
        let (takers, taken) = self.catch_takers();
        for change in self.catch.hears(sounds, &takers, &taken, now) {
            match change {
                Change::Took { control, level } => {
                    let Some(path) = self.catch.of(&control).map(|c| c.path.clone()) else { continue };
                    sheet::read_apps(vec![path.clone()]);
                    log::info!("{control} caught {}", app_stem(&path));
                    self.tip("catch");
                    self.levels.insert(control.clone(), level.unwrap_or(1.0));
                    if let Some(b) = self.caught(&control) {
                        self.feedback = Some((Feedback { value: level, caption: b.look.label.clone().unwrap_or_default() }, now));
                        self.feedback_look = Some(b.look);
                        self.dial_dirty = true;
                    }
                }
                Change::Level { control, level } => {
                    // what was asked before a turn is older than the turn
                    let turned = self.last_turn.get(&control).is_some_and(|at| now.saturating_duration_since(*at) < EVERY * 2);
                    if let Some(level) = level.filter(|_| !turned) {
                        self.levels.insert(control, level);
                    }
                }
                Change::Free(control) => {
                    log::info!("{control} is free again");
                    self.levels.remove(&control);
                }
            }
        }
        self.update_leds();
    }

    /// The job of a control that caught a program.
    pub(super) fn caught(&self, control: &str) -> Option<Binding> {
        let c = self.catch.of(control)?;
        let app = sheet::app_of(&wins::Win { exe: c.path.rsplit(['\\', '/']).next().unwrap_or("").into(), path: c.path.clone(), ..Default::default() });
        let own = self.lock().binding(control).cloned();
        Some(binding(c, &app.name, &app.colour, own.as_ref()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn plays(path: &str) -> Sound {
        Sound { path: path.into(), loud: true, level: Some(0.8), muted: false }
    }

    fn three() -> Vec<String> {
        (0..3).map(|i| format!("knobs.{i}")).collect()
    }

    /// Heard long enough to get a knob; the time after.
    fn settle(c: &mut Catch, sounds: &[Sound], from: Instant) -> Instant {
        c.hears(sounds, &three(), &[], from);
        c.hears(sounds, &three(), &[], from + EVERY);
        from + EVERY
    }

    fn on(c: &Catch, control: &str) -> Option<String> {
        c.of(control).map(|k| app_stem(&k.path))
    }

    #[test]
    fn a_program_that_plays_takes_a_free_knob_and_a_ping_does_not() {
        let (mut c, t) = (Catch::default(), Instant::now());
        assert!(c.hears(&[plays("C:\\S\\Spotify.exe")], &three(), &[], t).is_empty(), "heard once");
        c.hears(&[], &three(), &[], t + EVERY);
        assert!(c.hears(&[plays("C:\\S\\Spotify.exe")], &three(), &[], t + EVERY * 2).is_empty(), "a ping, and another");
        assert_eq!(c.hears(&[plays("C:\\S\\Spotify.exe")], &three(), &[], t + EVERY * 3), [Change::Took { control: "knobs.0".into(), level: Some(0.8) }]);
        assert_eq!(on(&c, "knobs.0").as_deref(), Some("spotify"));
    }

    #[test]
    fn it_keeps_its_knob_through_a_pause_and_gets_the_same_one_again() {
        let (mut c, t) = (Catch::default(), Instant::now());
        let (a, b) = (plays("a.exe"), plays("b.exe"));
        let t = settle(&mut c, &[a.clone(), b.clone()], t);
        assert_eq!((on(&c, "knobs.0").as_deref(), on(&c, "knobs.1").as_deref()), (Some("a"), Some("b")));
        // `a` is paused
        assert!(c.hears(std::slice::from_ref(&b), &three(), &[], t + KEEPS / 2).iter().all(|x| !matches!(x, Change::Free(_))));
        assert_eq!(c.hears(std::slice::from_ref(&b), &three(), &[], t + KEEPS)[0], Change::Free("knobs.0".into()));
        // another one takes the knob nobody had, not the one that was a's
        let t = settle(&mut c, &[b.clone(), plays("c.exe")], t + KEEPS);
        assert_eq!(on(&c, "knobs.2").as_deref(), Some("c"));
        settle(&mut c, &[b, plays("c.exe"), a], t);
        assert_eq!(on(&c, "knobs.0").as_deref(), Some("a"));
    }

    #[test]
    fn a_turned_or_muted_knob_stays_its_programs() {
        let (mut c, t) = (Catch::default(), Instant::now());
        let t = settle(&mut c, &[plays("a.exe")], t);
        c.touched("knobs.0", t + KEEPS - EVERY);
        assert!(c.hears(&[], &three(), &[], t + KEEPS).is_empty(), "turned a second ago");
        let muted = Sound { loud: false, muted: true, ..plays("a.exe") };
        let mut now = t + KEEPS;
        for _ in 0..200 {
            now += EVERY;
            assert!(!c.hears(std::slice::from_ref(&muted), &three(), &[], now).iter().any(|x| matches!(x, Change::Free(_))), "muted, only its knob brings it back");
        }
        assert!(c.of("knobs.0").is_some_and(|k| k.muted));
    }

    #[test]
    fn with_every_knob_taken_the_next_one_waits() {
        let (mut c, t) = (Catch::default(), Instant::now());
        let all: Vec<Sound> = ["a", "b", "c", "d"].map(|n| plays(&format!("{n}.exe"))).to_vec();
        let t = settle(&mut c, &all, t);
        assert_eq!(c.controls().count(), 3);
        assert_eq!(["knobs.0", "knobs.1", "knobs.2"].map(|k| on(&c, k).unwrap()), ["a", "b", "c"]);
        // `b` is over: its knob goes to the one that waited
        let left = [all[0].clone(), all[2].clone(), all[3].clone()];
        for s in 1..=61 {
            c.hears(&left, &three(), &[], t + EVERY * s);
        }
        assert_eq!(on(&c, "knobs.1").as_deref(), Some("d"));
    }

    #[test]
    fn his_own_knobs_are_never_taken_and_what_they_set_is_not_caught() {
        let volume = |params: serde_json::Value| Binding { action: "core.volume".into(), params, ..binding(&Caught { path: "x".into(), muted: false, seen: Instant::now() }, "", "#ffffff", None) };
        let mut p = Profile::new("mine");
        p.controls.insert("knobs.0".into(), volume(json!({"target": "app", "app": "Spotify.exe"})));
        p.controls.insert("knobs.2".into(), volume(json!({"target": "playing"})));
        p.controls.insert("dial".into(), volume(json!({"target": "playing"})));
        p.controls.insert("dial:hold".into(), volume(json!({"target": "playing"})));
        assert_eq!(takers(Some(&p), 3, true), ["knobs.1", "knobs.2", "dial"]);
        assert_eq!(takers(Some(&p), 3, false), ["knobs.2", "dial"], "switched off, only what he set to it");
        assert_eq!(takers(Some(&p), 0, true), ["dial"], "no knobs on the deck");
        let (mut c, t) = (Catch::default(), Instant::now());
        for i in 0..4 {
            c.hears(&[plays("C:\\S\\Spotify.exe"), plays("C:\\H\\hubdeck.exe")], &takers(Some(&p), 3, true), &taken(Some(&p)), t + EVERY * i);
        }
        assert_eq!(c.controls().count(), 0);
    }

    #[test]
    fn another_profile_frees_what_it_uses_itself() {
        let (mut c, t) = (Catch::default(), Instant::now());
        let t = settle(&mut c, &[plays("a.exe")], t);
        assert_eq!(c.hears(&[plays("a.exe")], &["knobs.1".to_string()], &[], t + EVERY)[0], Change::Free("knobs.0".into()));
        assert_eq!(on(&c, "knobs.1").as_deref(), Some("a"), "and it moves to one that is free there");
    }

    #[test]
    fn a_muted_one_is_red() {
        let k = |muted| Caught { path: "C:\\S\\Spotify.exe".into(), muted, seen: Instant::now() };
        let b = binding(&k(false), "Spotify", "#1db954", None);
        assert_eq!((b.params["app"].as_str(), b.look.led.as_deref(), b.look.led_level), (Some("Spotify.exe"), Some("#1db954"), true));
        let b = binding(&k(true), "Spotify", "#1db954", None);
        assert_eq!((b.look.led.as_deref(), b.look.led_level), (Some("#ff3b30"), false));
    }
}
