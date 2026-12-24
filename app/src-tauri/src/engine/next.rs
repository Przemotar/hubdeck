//! The deck knows what is next (owner, 2026-12-22, "Wie, co teraz"; the calmest of the three ways on his page): when
//! something happens after which the user mostly presses the same key, that key of theirs lights up at its edge. Nothing
//! moves, no key gets another job, and what was never pressed after something is never offered.
//!
//! It learns by counting, no model: something happens (a call begins, a program comes to the front, a link is copied, one
//! comes back to the computer, a key is pressed), and which key was pressed first in the half minute after. Kept on this
//! computer alone (`next.json`): names of programs and places of keys with a count each, the kind of action each place
//! had then and a short hash of its settings (never the settings themselves), no titles, no texts, no times.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::clips::{self, Kind};
use super::profile::Binding;
use super::{Worker, control_id};

/// A key pressed this soon after something happened belongs to it.
const AFTER: Duration = Duration::from_secs(30);
/// The key is lit this long, or until any key is pressed.
pub const LIT: Duration = Duration::from_secs(20);
/// Offered when it was so this often, and at least every second time.
const SURE: u32 = 3;
/// Older times count for less: everything is halved here, so a new habit wins over an old one within weeks.
const FULL: u32 = 24;
/// What was learnt is written at most this often.
const SAVE_EVERY: Duration = Duration::from_secs(60);
/// Kinds of happenings kept a profile; the rarest go first.
const MOST: usize = 200;

/// Something that happened.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Call,
    Link,
    /// Back at the computer after a while, by the hour.
    Back(u32),
    Front(String),
    Pressed(String),
}

impl Event {
    fn name(&self) -> String {
        match self {
            Event::Call => "call".into(),
            Event::Link => "link".into(),
            Event::Back(hour) => format!("back:{}", ["night", "morning", "day", "evening"][(hour % 24 / 6) as usize]),
            Event::Front(exe) => format!("app:{}", super::profile::app_stem(exe)),
            Event::Pressed(control) => format!("key:{control}"),
        }
    }
}

/// How often it happened, and what was pressed after.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Seen {
    times: u32,
    then: BTreeMap<String, u32>,
    /// Place -> what was on it ([`mark`]): a habit is of an action, not of a place. Files written before have none.
    on: BTreeMap<String, String>,
}

/// A key to be seen: its place (`two/keys.5`) and the mark of what is on it.
type Place = (String, String);

/// An action and its settings, short enough to keep: the same key doing another thing has another mark. A hash that
/// stays the same from one build to the next, as it is written to the disk.
fn mark(b: &Binding) -> String {
    let hash = Sha256::digest(b.params.to_string().as_bytes());
    format!("{}#{:02x}{:02x}{:02x}{:02x}", b.action, hash[0], hash[1], hash[2], hash[3])
}

impl Seen {
    /// The key among `shown` that mostly followed, out of `times` this happened.
    fn best(&self, shown: &[Place], times: u32) -> Option<String> {
        let same = |c: &String| shown.iter().any(|(place, now)| place == c && self.on.get(c).is_none_or(|was| was == now));
        self.then.iter().filter(|(c, _)| same(c)).max_by_key(|(_, n)| **n).filter(|(_, n)| **n >= SURE && **n * 2 >= times).map(|(c, _)| c.clone())
    }
}

/// Profile -> what happened -> what followed.
type Learnt = BTreeMap<String, BTreeMap<String, Seen>>;

pub struct Next {
    file: Option<PathBuf>,
    learnt: Learnt,
    /// What happened lately and no key answered yet: profile, name, when.
    open: Vec<(String, String, Instant)>,
    /// The key lit now, and since when.
    lit: Option<(String, Instant)>,
    dirty: bool,
    saved: Instant,
    /// How the light was drawn last, and the newest copied thing seen.
    drawn: Option<u8>,
    clip: u64,
}

impl Next {
    pub fn new(file: Option<PathBuf>) -> Self {
        let learnt = file.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file, learnt, open: Vec::new(), lit: None, dirty: false, saved: Instant::now(), drawn: None, clip: 0 }
    }

    /// Something happened. `shown`: the keys to be seen now; `mic`: the one of them that mutes the microphone, which a
    /// call is offered before anything is learnt.
    fn happened(&mut self, event: &Event, profile: &str, shown: &[Place], mic: Option<&str>, now: Instant) {
        let name = event.name();
        let seen = self.learnt.entry(profile.into()).or_default().entry(name.clone()).or_default();
        // what followed the times before this one
        let best = seen.best(shown, seen.times);
        let best = best.or_else(|| mic.filter(|_| *event == Event::Call && seen.times < SURE).map(str::to_string));
        seen.times += 1;
        if seen.times > FULL {
            seen.times /= 2;
            seen.then.retain(|_, n| {
                *n /= 2;
                *n > 0
            });
            seen.on.retain(|c, _| seen.then.contains_key(c));
        }
        self.open.retain(|(_, n, at)| *n != name && now.saturating_duration_since(*at) < AFTER);
        self.open.push((profile.into(), name, now));
        self.dirty = true;
        if best.is_some() {
            self.lit = best.map(|c| (c, now));
        }
    }

    /// Another page came: what mostly follows the key just pressed may be on it, and was not to be seen when the key
    /// went down. Nothing is counted again.
    fn page_came(&mut self, profile: &str, shown: &[Place], now: Instant) {
        let pressed = self.open.iter().rev().find(|(p, n, at)| p == profile && n.starts_with("key:") && now.saturating_duration_since(*at) < AFTER);
        let seen = pressed.and_then(|(p, n, _)| self.learnt.get(p)?.get(n));
        // this time is counted already
        if let Some(best) = seen.and_then(|s| s.best(shown, s.times.saturating_sub(1))) {
            self.lit = Some((best, now));
        }
    }

    /// The key at `control` does what `mark` says: counts of what was there before are dropped, so another action
    /// starts from nothing; a count from a file without marks is taken to be this one's.
    fn now_on(&mut self, control: &str, profile: &str, mark: &str) {
        for seen in self.learnt.get_mut(profile).into_iter().flat_map(BTreeMap::values_mut) {
            if !seen.then.contains_key(control) {
                continue;
            }
            match seen.on.get(control) {
                Some(was) if was == mark => continue,
                Some(_) => {
                    seen.then.remove(control);
                    seen.on.remove(control);
                }
                None => {
                    seen.on.insert(control.into(), mark.into());
                }
            }
            self.dirty = true;
        }
    }

    /// A key was pressed: it is what followed all that happened just before, and the light goes out. `mark`: of what is
    /// on it, none when the place has no action of its own for a plain press.
    fn pressed(&mut self, control: &str, mark: Option<&str>, profile: &str, now: Instant) {
        self.lit = None;
        if let Some(mark) = mark {
            self.now_on(control, profile, mark);
        }
        for (p, name, at) in std::mem::take(&mut self.open) {
            // the same key again is no next step (volume, next song)
            if p != profile || now.saturating_duration_since(at) >= AFTER || name == format!("key:{control}") {
                continue;
            }
            if let Some(seen) = self.learnt.get_mut(&p).and_then(|l| l.get_mut(&name)) {
                *seen.then.entry(control.into()).or_default() += 1;
                if let Some(mark) = mark {
                    seen.on.insert(control.into(), mark.into());
                }
                self.dirty = true;
            }
        }
    }

    /// The key lit now, and for how long already.
    pub fn lit(&self, now: Instant) -> Option<(&str, Duration)> {
        let (control, since) = self.lit.as_ref()?;
        let on = now.saturating_duration_since(*since);
        (on < LIT).then_some((control.as_str(), on))
    }

    /// Lit no more: its time is over, or another page or profile came. True when it was.
    pub fn out(&mut self, now: Instant, shown: impl Fn(&str) -> bool) -> bool {
        self.lit.take_if(|(c, since)| now.saturating_duration_since(*since) >= LIT || !shown(c)).is_some()
    }

    pub fn save(&mut self, now: Instant) {
        if !self.dirty || now.saturating_duration_since(self.saved) < SAVE_EVERY {
            return;
        }
        (self.dirty, self.saved) = (false, now);
        for l in self.learnt.values_mut() {
            while l.len() > MOST {
                let Some(rarest) = l.iter().min_by_key(|(_, s)| s.times).map(|(n, _)| n.clone()) else { break };
                l.remove(&rarest);
            }
        }
        if let (Some(file), Ok(bytes)) = (&self.file, serde_json::to_vec(&self.learnt))
            && let Err(e) = super::profile::write_atomic(file, &bytes)
        {
            log::warn!("saving what is next: {e}");
        }
    }

    /// All that was learnt is gone, from the disk too.
    pub fn forget(&mut self) {
        self.learnt.clear();
        self.open.clear();
        self.lit = None;
        self.dirty = false;
        if let Some(file) = &self.file {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// How bright the key's edge is `on` after it was lit, 0..=1: three slow breaths, then it stands until its time is over.
pub fn glow(on: Duration) -> f32 {
    const BREATH: f32 = 1.6;
    let t = on.as_secs_f32();
    if t < BREATH * 3.0 { 0.35 + 0.65 * (0.5 - 0.5 * (t / BREATH * std::f32::consts::TAU).cos()) } else { 0.35 }
}

/// A light round a key, over the panel's picture: strongest at the key's edge, gone `WIDE` points inside it.
pub fn paint(px: &mut [u8], width: usize, (x, y, w, h): (f32, f32, f32, f32), strength: f32) {
    const WIDE: f32 = 9.0;
    const TONE: [f32; 3] = [111.0, 227.0, 255.0];
    let height = px.len() / 4 / width.max(1);
    let (x1, y1) = (((x + w).ceil() as usize).min(width), ((y + h).ceil() as usize).min(height));
    for row in y.floor().max(0.0) as usize..y1 {
        for col in x.floor().max(0.0) as usize..x1 {
            let (cx, cy) = (col as f32 + 0.5, row as f32 + 0.5);
            let edge = (cx - x).min(x + w - cx).min(cy - y).min(y + h - cy).max(0.0);
            if edge >= WIDE {
                continue;
            }
            let k = strength * if edge < 3.0 { 1.0 } else { (1.0 - (edge - 3.0) / (WIDE - 3.0)).powi(2) * 0.6 };
            let at = (row * width + col) * 4;
            for (v, tone) in px[at..at + 3].iter_mut().zip(TONE) {
                *v = (f32::from(*v) + (tone - f32::from(*v)) * k) as u8;
            }
        }
    }
}

impl Worker {
    /// Something happened after which a key may be next.
    pub(super) fn next_after(&mut self, event: &Event) {
        let now = Instant::now();
        let Some((profile, shown, mic)) = self.next_view() else { return };
        self.next.happened(event, &profile, &shown, mic.as_deref(), now);
        self.log_lit(now);
    }

    /// The page on the deck is another one now.
    pub(super) fn next_page_came(&mut self) {
        let now = Instant::now();
        let Some((profile, shown, _)) = self.next_view() else { return };
        self.next.page_came(&profile, &shown, now);
        self.log_lit(now);
    }

    /// The profile, the keys to be seen and the one that mutes the microphone; none while nothing is to be learnt.
    fn next_view(&self) -> Option<(String, Vec<Place>, Option<String>)> {
        let keys = self.keys_on_deck();
        let s = self.lock();
        // a draft that is tried and the tour are not the user's days
        let p = s.active_profile().filter(|_| s.store.settings.motion.next && s.trying.is_none() && !s.tour_dry_run)?;
        let shown: Vec<Place> = (0..keys).map(|i| control_id(s.page.as_deref(), &format!("keys.{i}"))).filter_map(|c| p.controls.get(&c).map(|b| (c, mark(b)))).collect();
        let mic = shown.iter().find(|(c, _)| p.controls.get(c).is_some_and(|b| b.action == "core.mic")).map(|(c, _)| c.clone());
        Some((p.id.clone(), shown, mic))
    }

    fn log_lit(&self, now: Instant) {
        if let Some((c, _)) = self.next.lit(now) {
            log::info!("next: {c} is lit");
            self.tip("next");
        }
    }

    /// A key of the deck was pressed.
    pub(super) fn next_pressed(&mut self, id: &str) {
        let (profile, mark) = {
            let s = self.lock();
            (s.active.clone().unwrap_or_default(), s.active_profile().and_then(|p| p.controls.get(id)).map(mark))
        };
        self.next.pressed(id, mark.as_deref(), &profile, Instant::now());
        self.next_after(&Event::Pressed(id.into()));
    }

    /// The light breathes, goes out, and what was learnt is written now and then.
    pub(super) fn pace_next(&mut self, now: Instant) {
        // a copied link is known only with the "Clipboard" action on a profile: nothing is read for this alone
        if let Some(c) = clips::newest().filter(|c| c.0 != self.next.clip) {
            self.next.clip = c.0;
            if matches!(c.1, Kind::Link(_)) {
                self.next_after(&Event::Link);
            }
        }
        let shown: Vec<String> = if self.next.lit.is_some() {
            let page = self.lock().page.clone();
            (0..self.keys_on_deck()).map(|i| control_id(page.as_deref(), &format!("keys.{i}"))).collect()
        } else {
            Vec::new()
        };
        self.next.out(now, |c| shown.iter().any(|s| s == c));
        let drawn = self.next.lit(now).map(|(_, on)| step(on));
        if drawn != self.next.drawn {
            self.next.drawn = drawn;
            self.redraw_keys();
        }
        self.next.save(now);
    }

    /// The key of a panel that is lit, and how bright. `first`: the panel's first key.
    pub(super) fn next_key(&self, page: Option<&str>, first: usize) -> Option<(usize, u8)> {
        let (control, on) = self.next.lit(Instant::now())?;
        (0..15).find(|i| control_id(page, &format!("keys.{}", first + i)) == control).map(|i| (i, step(on)))
    }
}

/// The light in twelve steps: another one is another picture.
fn step(on: Duration) -> u8 {
    (glow(on) * 12.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    fn keys() -> Vec<Place> {
        (0..15).map(|i| (format!("keys.{i}"), "a".to_string())).collect()
    }

    fn on(n: &Next, t: Instant) -> Option<String> {
        n.lit(t).map(|(c, _)| c.to_string())
    }

    /// It happened, and `then` was pressed five seconds later. What was lit in between.
    fn once(n: &mut Next, e: &Event, then: Option<&str>, t: &mut Instant) -> Option<String> {
        *t += MIN;
        n.happened(e, "p", &keys(), None, *t);
        let was = on(n, *t);
        if let Some(c) = then {
            n.pressed(c, Some("a"), "p", *t + Duration::from_secs(5));
        }
        was
    }

    #[test]
    fn a_key_is_lit_after_it_was_pressed_so_three_times() {
        let (mut n, mut t) = (Next::new(None), Instant::now());
        let e = Event::Front("C:\\B\\Blender.exe".into());
        assert_eq!([0; 4].map(|_| once(&mut n, &e, Some("keys.4"), &mut t)), [None, None, None, Some("keys.4".into())]);
        assert_eq!(on(&n, t + Duration::from_secs(6)), None, "pressed, it goes out");
        assert_eq!(once(&mut n, &Event::Front("other.exe".into()), None, &mut t), None, "another program is another matter");
    }

    #[test]
    fn what_is_not_a_habit_is_not_offered() {
        let (mut n, mut t) = (Next::new(None), Instant::now());
        for i in 0..12 {
            once(&mut n, &Event::Link, (i % 3 == 0).then_some("keys.1"), &mut t);
        }
        assert_eq!(once(&mut n, &Event::Link, None, &mut t), None, "one time in three is no habit");
        // pressed too late, it does not belong to it
        for _ in 0..5 {
            once(&mut n, &Event::Call, None, &mut t);
            n.pressed("keys.2", Some("a"), "p", t + AFTER);
        }
        assert_eq!(once(&mut n, &Event::Call, None, &mut t), None);
    }

    #[test]
    fn it_forgets_an_old_habit_for_a_new_one() {
        let (mut n, mut t) = (Next::new(None), Instant::now());
        for _ in 0..20 {
            once(&mut n, &Event::Back(8), Some("keys.1"), &mut t);
        }
        assert_eq!(once(&mut n, &Event::Back(9), None, &mut t).as_deref(), Some("keys.1"), "the same part of the day");
        assert_eq!(once(&mut n, &Event::Back(20), None, &mut t), None, "not the evening");
        let changed = (1..60).find(|_| once(&mut n, &Event::Back(8), Some("keys.7"), &mut t).as_deref() == Some("keys.7"));
        assert!(changed.is_some_and(|d| d < 30), "{changed:?} days");
    }

    #[test]
    fn a_call_offers_the_microphone_until_it_knows_better() {
        let (mut n, t) = (Next::new(None), Instant::now());
        n.happened(&Event::Call, "p", &keys(), Some("keys.9"), t);
        assert_eq!(on(&n, t).as_deref(), Some("keys.9"));
        assert_eq!(on(&n, t + LIT), None, "its time is over");
        let mut t = t;
        for _ in 0..4 {
            t += MIN;
            n.happened(&Event::Call, "p", &keys(), Some("keys.9"), t);
            n.pressed("keys.3", Some("a"), "p", t + Duration::from_secs(1));
        }
        n.happened(&Event::Call, "p", &keys(), Some("keys.9"), t + MIN);
        assert_eq!(on(&n, t + MIN).as_deref(), Some("keys.3"));
    }

    #[test]
    fn only_a_key_to_be_seen_and_never_the_same_one_twice() {
        let (mut n, mut t) = (Next::new(None), Instant::now());
        for _ in 0..5 {
            once(&mut n, &Event::Link, Some("two/keys.1"), &mut t);
        }
        assert_eq!(once(&mut n, &Event::Link, None, &mut t), None, "it is on another page");
        for _ in 0..6 {
            once(&mut n, &Event::Pressed("keys.5".into()), Some("keys.5"), &mut t);
        }
        assert_eq!(once(&mut n, &Event::Pressed("keys.5".into()), None, &mut t), None);
        // lit, and the page changes
        n.happened(&Event::Call, "p", &keys(), Some("keys.9"), t + MIN);
        assert!(!n.out(t + MIN, |_| true) && n.out(t + MIN, |_| false) && !n.out(t + MIN, |_| false));
    }

    #[test]
    fn what_it_learnt_is_there_after_a_restart_and_can_be_forgotten() {
        let file = std::env::temp_dir().join(format!("hubdeck-next-{}.json", uuid::Uuid::new_v4()));
        let (mut n, mut t) = (Next::new(Some(file.clone())), Instant::now());
        for _ in 0..4 {
            once(&mut n, &Event::Front("C:\\Users\\Anna\\Secret\\Paint.exe".into()), Some("keys.4"), &mut t);
        }
        n.save(t + MIN);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("app:paint") && !text.contains("Anna"), "{text}");
        let mut n = Next::new(Some(file.clone()));
        assert_eq!(once(&mut n, &Event::Front("paint.exe".into()), None, &mut t).as_deref(), Some("keys.4"));
        n.forget();
        assert!(!file.exists() && once(&mut n, &Event::Front("paint.exe".into()), None, &mut t).is_none());
    }

    #[test]
    fn another_action_on_the_key_is_another_habit() {
        let (mut n, mut t) = (Next::new(None), Instant::now());
        for _ in 0..5 {
            once(&mut n, &Event::Link, Some("keys.4"), &mut t);
        }
        let mut other = keys();
        other[4].1 = "b".into();
        t += MIN;
        n.happened(&Event::Link, "p", &other, None, t);
        assert_eq!(on(&n, t), None, "the key does another thing now");
        // its first press with the new action: the old count is not added to
        n.pressed("keys.4", Some("b"), "p", t);
        assert_eq!(n.learnt["p"]["link"].then["keys.4"], 1);
        t += MIN;
        n.happened(&Event::Link, "p", &other, None, t);
        assert_eq!(on(&n, t), None);
        let binding = |action: &str, keys: &str| Binding { action: action.into(), params: serde_json::json!({"keys": keys}), look: Default::default(), accel: false, look_on: None, swap_turns: false };
        let first = mark(&binding("core.hotkey", "F1"));
        assert!(first.starts_with("core.hotkey#") && first == mark(&binding("core.hotkey", "F1")) && first != mark(&binding("core.hotkey", "F2")));
    }

    #[test]
    fn a_file_without_marks_takes_them_at_the_next_press() {
        let file = std::env::temp_dir().join(format!("hubdeck-next-{}.json", uuid::Uuid::new_v4()));
        std::fs::write(&file, br#"{"p":{"link":{"times":5,"then":{"keys.4":5}},"call":{"times":5,"then":{"keys.4":5}}}}"#).unwrap();
        let (mut n, mut t) = (Next::new(Some(file.clone())), Instant::now());
        let _ = std::fs::remove_file(&file);
        assert_eq!(once(&mut n, &Event::Link, None, &mut t).as_deref(), Some("keys.4"));
        n.pressed("keys.4", Some("a"), "p", t + AFTER);
        assert_eq!((n.learnt["p"]["link"].on["keys.4"].as_str(), n.learnt["p"]["call"].on["keys.4"].as_str()), ("a", "a"), "after whatever it was learnt");
    }

    #[test]
    fn the_usual_key_of_the_page_that_comes_is_lit() {
        let (mut n, mut t) = (Next::new(None), Instant::now());
        let turn = Event::Pressed("keys.14".into());
        let second: Vec<Place> = vec![("two/keys.1".into(), "a".into())];
        for _ in 0..3 {
            t += MIN;
            n.happened(&turn, "p", &keys(), None, t);
            n.page_came("p", &second, t);
            assert_eq!(on(&n, t), None, "not yet a habit");
            n.pressed("two/keys.1", Some("a"), "p", t + Duration::from_secs(2));
        }
        t += MIN;
        n.happened(&turn, "p", &keys(), None, t);
        assert_eq!(on(&n, t), None, "it is not to be seen yet");
        n.page_came("p", &second, t);
        assert_eq!(on(&n, t).as_deref(), Some("two/keys.1"));
        assert_eq!(n.learnt["p"]["key:keys.14"].times, 4, "a page is no new time");
    }

    #[test]
    fn the_light_is_at_the_keys_edge_and_its_middle_stays() {
        let mut px = vec![20u8; 100 * 100 * 4];
        paint(&mut px, 100, (10.0, 10.0, 79.0, 75.0), 1.0);
        let at = |x: usize, y: usize| px[(y * 100 + x) * 4 + 2];
        assert!(at(11, 40) > 240 && at(50, 48) == 20 && at(5, 40) == 20);
        assert!(glow(Duration::from_millis(800)) > 0.99 && (5..20).all(|s| step(Duration::from_secs(s)) == step(Duration::from_secs(5))));
    }
}
