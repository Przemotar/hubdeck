//! What moves on each hub: one [`Scene`] a hub, one with one hub. And how fast they go while several move at once: all of them
//! are drawn by the engine's one thread, so on a computer where that is too much the hub used last keeps its full pace and the
//! others go slower ([`Rule`]). The quality of the pictures is never touched for it.

use std::borrow::Cow;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{CANVAS_EVERY, KEYS_MOVING_EVERY, Screen, Worker, canvas, dialscene, hubs, motion, pictures_waiting};
use crate::deck::{ModuleInfo, dial_id};

/// The living deck, the change of page, the dial's scene and the screensaver of one hub.
pub(super) struct Scene {
    /// The living deck's effects of the profile on this hub (`canvas.rs`), kept between frames.
    pub canvas: Option<canvas::Canvas>,
    /// It was just made: it moves once, also where the scene stands, or there would be nothing of it to see.
    pub canvas_made: bool,
    /// Pictures the canvas drew (each one is new, so it always goes out).
    pub canvas_frame: u64,
    /// The profile and page the canvas last drew: a new page of the same profile turns the cards.
    pub canvas_page: Option<(String, Option<String>)>,
    /// When the canvas for the effects asked for could not be made.
    pub no_canvas: Option<Instant>,
    /// The last press the lights answer, while they still do ([`super::leds::answer`]).
    pub answered: Option<Instant>,
    /// A moving key panel has a frame not drawn yet (USB was busy or it came too soon).
    pub keys_waiting: bool,
    pub keys_moved: Instant,
    /// What moves across the keys: a change of page, a new song's cover (`motion.rs`).
    pub motion: motion::Stage,
    /// Counts its pictures: each is a new one to send.
    pub motion_frame: u64,
    /// The keys moved, the light was on its way at the last look: what stands after them is drawn once more.
    pub motion_was: (bool, bool),
    pub motion_lights: Instant,
    /// The keys as last drawn on the way to a page: another change of page goes on from there.
    pub panel_moving: Option<Vec<u8>>,
    /// The preset's scene behind the dial's face (`dialscene.rs`), and when its next picture is due.
    pub dial_scene: Option<dialscene::DialScene>,
    pub dial_scene_next: Option<Instant>,
    /// Its dials are to be drawn, and when one was last.
    pub dial_due: bool,
    pub last_dial: Instant,
    /// The screensaver runs (idle minutes passed; the first touch ends it), and which.
    pub saver_on: bool,
    pub saver_running: String,
    /// The edge follows the music (knobs and faders join it by their switch); its color and brightness of the last step, for the
    /// dial's ring.
    pub music_edge: bool,
    pub music_glow: Option<(String, f32)>,
    /// How far it is slowed: a place in [`STEPS`].
    pub step: usize,
    pub touched: Option<Instant>,
    /// Its keys' and its dial's pictures since the rule's last look, and the time they took.
    pictures: [u32; 2],
    spent: Duration,
    /// Pictures of its keys and its dial since the log's last line.
    keys_drawn: u32,
    dial_drawn: u32,
}

impl Scene {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            canvas: None,
            canvas_made: false,
            canvas_frame: 0,
            canvas_page: None,
            no_canvas: None,
            answered: None,
            keys_waiting: false,
            keys_moved: now,
            motion: motion::Stage::default(),
            motion_frame: 0,
            motion_was: (false, false),
            motion_lights: now,
            panel_moving: None,
            dial_scene: None,
            dial_scene_next: None,
            dial_due: true,
            last_dial: now.checked_sub(super::DIAL_FRAME).unwrap_or(now),
            saver_on: false,
            saver_running: String::new(),
            music_edge: false,
            music_glow: None,
            step: 0,
            touched: None,
            pictures: [0; 2],
            spent: Duration::ZERO,
            keys_drawn: 0,
            dial_drawn: 0,
        }
    }

    /// Its scene has a picture to draw now and then: it counts for the rule.
    fn moves(&self) -> bool {
        self.canvas.as_ref().is_some_and(canvas::Canvas::busy) || self.dial_scene.is_some()
    }

    /// Its scene waits while the others move: keys, values and clocks go on.
    pub fn stands(&self) -> bool {
        STEPS[self.step] == 0
    }

    /// How far apart its moving pictures go.
    pub fn every(&self) -> Duration {
        match STEPS[self.step] {
            // (a value on a scene that stands is still drawn, soon)
            0 => Duration::from_millis(1000 / 12),
            24 => CANVAS_EVERY,
            n => Duration::from_micros(1_000_000 / u64::from(n)),
        }
    }

    pub fn dial_every(&self) -> Duration {
        if self.step == 0 { dialscene::EVERY } else { self.every() }
    }

    /// A picture of it was drawn in `took`.
    pub fn drew(&mut self, dial: bool, took: Duration) {
        self.pictures[usize::from(dial)] += 1;
        self.keys_drawn += u32::from(!dial);
        self.dial_drawn += u32::from(dial);
        self.spent += took;
    }
}

// ---------- the rule when it does not fit: every number of it is here ----------

/// Pictures a second a scene may go at, the full pace first; the last: it stands.
pub(super) const STEPS: [u8; 4] = [24, 16, 12, 0];
/// The engine's thread is looked at this often.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// Busier than this, the hub used longest ago goes a step slower.
const TOO_MUCH: f32 = 0.70;
/// Busier than this with every other hub at the slowest pace, that hub's scene stands.
const FAR_TOO_MUCH: f32 = 0.90;
/// A step up when it would stay under this,
const ROOM: f32 = 0.60;
/// for so long; longer after a step up that did not hold.
const CALM: Duration = Duration::from_secs(5);
const LONGEST: Duration = Duration::from_secs(60);
/// A step up held this long: the next one waits as long as the first.
const HELD: Duration = Duration::from_secs(20);

/// One hub, as the rule sees it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Load {
    moves: bool,
    touched: Option<Instant>,
    /// Seconds the engine's thread needs for one picture of its keys, its dial's with it.
    cost: f32,
    step: usize,
}

#[derive(Default)]
pub(super) struct Rule {
    hubs: Vec<Load>,
    since: Option<Instant>,
    /// What the engine's thread worked since then.
    pub busy: Duration,
    calm: Option<Instant>,
    wait: Option<Duration>,
    rose: Option<Instant>,
}

impl Rule {
    /// The hubs' steps after a time in which the thread was busy for `busy` of it (0..=1).
    fn look(&mut self, busy: f32, now: Instant) {
        let hubs = &mut self.hubs;
        // of the ones that move, the one used last first
        let mut order: Vec<usize> = (0..hubs.len()).filter(|h| hubs[*h].moves).collect();
        order.sort_by_key(|h| (std::cmp::Reverse(hubs[*h].touched), *h));
        for (h, hub) in hubs.iter_mut().enumerate() {
            if order.first() == Some(&h) || !order.contains(&h) {
                hub.step = 0;
            }
        }
        let others = order.get(1..).unwrap_or_default();
        if others.is_empty() {
            (self.calm, self.rose, self.wait) = (None, None, None);
            return;
        }
        if self.rose.is_some_and(|at| now.saturating_duration_since(at) >= HELD) {
            (self.rose, self.wait) = (None, None);
        }
        let slowest = STEPS.len() - 1;
        if busy > TOO_MUCH {
            self.calm = None;
            if self.rose.take().is_some() {
                self.wait = Some((self.wait.unwrap_or(CALM) * 2).min(LONGEST));
            }
            // the one used longest ago first, and down to the slowest pace before the next one is asked
            let slower = others.iter().rev().find(|h| hubs[**h].step + 1 < slowest).or_else(|| others.iter().rev().filter(|_| busy > FAR_TOO_MUCH).find(|h| hubs[**h].step < slowest));
            if let Some(h) = slower {
                hubs[*h].step += 1;
            }
            return;
        }
        let Some(h) = others.iter().copied().find(|h| hubs[*h].step > 0) else {
            self.calm = None;
            return;
        };
        let hub = &mut hubs[h];
        let more = f32::from(STEPS[hub.step - 1]) - f32::from(STEPS[hub.step]);
        if busy + hub.cost * more > ROOM {
            self.calm = None;
        } else if now.saturating_duration_since(*self.calm.get_or_insert(now)) >= self.wait.unwrap_or(CALM) {
            hub.step -= 1;
            (self.calm, self.rose) = (None, Some(now));
        }
    }
}

/// Each hub's pictures a second in the last ten seconds, of its keys and its dial, and its pace: for Diagnostics.
static RATES: Mutex<Vec<(f32, f32, u8)>> = Mutex::new(Vec::new());

pub fn rates() -> Vec<(f32, f32, u8)> {
    RATES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

impl Worker {
    pub(super) fn several(&self) -> bool {
        self.scenes.len() > 1
    }

    /// The hubs and their modules changed: whose control each number is now, and a scene for every hub that is there.
    pub(super) fn seat_hubs(&mut self) {
        let deck = self.deck.snapshot();
        let count = {
            let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            // (one the settings know already gets its profiles first: `Engine::hubs_known`)
            let hubs = &s.store.settings.hubs;
            let seats = hubs::Seats::of(&deck.modules, &hubs[..hubs.len().min(s.hubs())]);
            if *s.seats != seats {
                s.store.laid.take();
                s.seats = std::sync::Arc::new(seats);
            }
            self.seats = s.seats.clone();
            s.hubs()
        };
        self.scenes.truncate(count);
        self.scenes.resize_with(count, Scene::new);
        for (h, scene) in self.scenes.iter_mut().enumerate().filter(|_| count > 1) {
            // taken off: its scene goes, and the time it was drawn in
            if !self.seats.any_on(h) && scene.moves() {
                *scene = Scene { touched: scene.touched, ..Scene::new() };
            }
        }
        self.touched = self.touched.min(count - 1);
    }

    /// The hub a module is on.
    pub(super) fn hub_of(&self, m: &ModuleInfo) -> usize {
        self.seats.hub_of(&m.id)
    }

    /// The first number of the keys module hub `hub`'s preset and sheets are on.
    pub(super) fn main_first(&self, hub: usize) -> usize {
        let deck = self.deck.snapshot();
        deck.modules.iter().filter(|m| m.kind == "keys" && self.hub_of(m) == hub).map(|m| usize::from(m.first)).min().unwrap_or(0)
    }

    /// The first number of the keys module what is asked of the person is on: the first one, whatever hub has it.
    pub(super) fn asked_first(&self) -> usize {
        if !self.several() {
            return 0;
        }
        self.deck.snapshot().modules.iter().filter(|m| m.kind == "keys").map(|m| usize::from(m.first)).min().unwrap_or(0)
    }

    /// The numbers of hub `hub`'s keys; with one hub every number up to the last module's.
    pub(super) fn keys_of(&self, hub: usize) -> impl Iterator<Item = usize> + use<> {
        let (several, seats) = (self.several(), self.seats.clone());
        (0..self.keys_on_deck()).filter(move |k| !several || seats.key_on(*k) == Some(hub))
    }

    /// The dial that says what is the person's, a call or a break: the first one there is.
    pub(super) fn main_dial(&self) -> Cow<'static, str> {
        if !self.several() {
            return "dial".into();
        }
        let deck = self.deck.snapshot();
        deck.modules.iter().filter(|m| m.kind == "dial").map(|m| m.first).min().map_or("dial".into(), |f| dial_id(f as u8).into())
    }

    /// The dial that says what is done on hub `hub`: its own, or the first one there is.
    pub(super) fn dial_by(&self, hub: usize) -> Cow<'static, str> {
        if !self.several() {
            return "dial".into();
        }
        let deck = self.deck.snapshot();
        let own = deck.modules.iter().filter(|m| m.kind == "dial" && self.hub_of(m) == hub).map(|m| m.first).min();
        own.map_or_else(|| self.main_dial(), |f| dial_id(f as u8).into())
    }

    /// Whether `control` is the dial that says what his hand does now: with one hub any (`dial`, `dial.1`).
    pub(super) fn by_hand(&self, control: &str) -> bool {
        control.starts_with("dial") && (!self.several() || control == self.dial_by(self.touched))
    }

    /// What a hub shows: its profile under the deck's numbers, and its page.
    pub(super) fn worn(&self, hub: usize) -> (Option<std::sync::Arc<super::Profile>>, Option<String>) {
        let mut s = self.lock();
        (s.profile_now(hub), s.of(hub).page.clone())
    }

    /// Any screensaver runs.
    pub(super) fn saving(&self) -> bool {
        self.scenes.iter().any(|s| s.saver_on)
    }

    /// Whether a picture still waits to go out to hub `hub`'s keys; one hub never waits for another's.
    pub(super) fn keys_wait(&self, hub: usize) -> bool {
        let several = self.several();
        pictures_waiting(Screen::Keys, |group| !several || self.seats.key_on(group * 15) == Some(hub))
    }

    /// How far apart hub `hub`'s moving key pictures go: the living deck's pace while its canvas runs.
    pub(super) fn keys_every(&self, hub: usize) -> Duration {
        let s = &self.scenes[hub];
        if s.canvas.is_some() || s.motion_was.0 { s.every() } else { KEYS_MOVING_EVERY }
    }

    /// Hub `hub` was used: it goes at its full pace from now on.
    pub(super) fn use_hub(&mut self, hub: usize) {
        self.touched = hub;
        if self.several() {
            self.draw_with(hub);
            let scene = &mut self.scenes[hub];
            scene.touched = Some(Instant::now());
            if scene.step != 0 {
                scene.step = 0;
                self.tell_paces();
            }
        }
    }

    /// Two or more scenes at once: whether the engine's thread keeps up, and who goes slower.
    pub(super) fn pace_scenes(&mut self, now: Instant) {
        if !self.several() {
            return;
        }
        let since = *self.rule.since.get_or_insert(now);
        let time = now.saturating_duration_since(since);
        if time < LOOK_EVERY {
            return;
        }
        let busy = std::mem::take(&mut self.rule.busy).as_secs_f32() / time.as_secs_f32();
        self.rule.since = Some(now);
        let still = self.blanked || self.arcade.is_some() || self.hush.on();
        self.rule.hubs.resize_with(self.scenes.len(), Load::default);
        for (s, load) in self.scenes.iter_mut().zip(&mut self.rule.hubs) {
            let ([keys, dial], spent) = (std::mem::take(&mut s.pictures), std::mem::take(&mut s.spent));
            // one that stood keeps the cost it had
            if keys.max(dial) >= 4 {
                load.cost = spent.as_secs_f32() / keys.max(dial) as f32;
            }
            (load.moves, load.touched, load.step) = (s.moves() && !still, s.touched, s.step);
        }
        let before: Vec<usize> = self.scenes.iter().map(|s| s.step).collect();
        self.rule.look(busy, now);
        for (h, (s, load)) in self.scenes.iter_mut().zip(&self.rule.hubs).enumerate() {
            if load.step != before[h] {
                log::info!("scenes: hub {} at {} pictures a second (the engine {:.0} % busy, {:.1} ms a picture of it)", h + 1, STEPS[load.step], busy * 100.0, load.cost * 1000.0);
                if load.step > before[h] {
                    super::insights::note_step("hub.slowed");
                }
            }
            s.step = load.step;
        }
        self.tell_paces();
    }

    /// The window says how fast each hub's scene goes, when that changed.
    fn tell_paces(&self) {
        let slowed: Vec<Option<u8>> = self.scenes.iter().map(|s| (s.step > 0).then(|| STEPS[s.step])).collect();
        let state = {
            let mut s = self.lock();
            if s.slowed == slowed {
                return;
            }
            s.slowed = slowed;
            s.state()
        };
        super::publish_state(&self.app, state);
    }

    /// Every ten seconds, with several hubs: each one's pictures, for the log and Diagnostics.
    pub(super) fn note_rates(&mut self, secs: f32) {
        if !self.several() {
            return;
        }
        let rates: Vec<(f32, f32, u8)> = self.scenes.iter_mut().map(|s| (std::mem::take(&mut s.keys_drawn) as f32 / secs, std::mem::take(&mut s.dial_drawn) as f32 / secs, STEPS[s.step])).collect();
        let moving = self.scenes.iter().filter(|s| s.moves()).count();
        if rates.iter().any(|(keys, dial, _)| keys + dial >= 3.0) {
            let each: Vec<String> = rates.iter().enumerate().map(|(h, (keys, dial, pace))| format!("hub {}: keys {keys:.1}/s, dial {dial:.1}/s, held to {pace}", h + 1)).collect();
            log::info!("hubs: {moving} scenes move; {}", each.join("; "));
        }
        *RATES.lock().unwrap_or_else(|e| e.into_inner()) = rates;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `seconds` of the rule with these costs (seconds a picture), the thread busy for `rest` of its time with other things; the
    /// pace of each hub at the end, and how often one changed. The hubs were used one after another, the last one last.
    fn run(rule: &mut Rule, from: Instant, seconds: u64, rest: f32, costs: impl Fn(u64) -> Vec<f32>) -> (Vec<u8>, usize) {
        let mut changes = 0;
        for tick in 1..=seconds / 2 {
            let costs = costs(tick * 2);
            rule.hubs.resize_with(costs.len(), Load::default);
            for (h, (hub, cost)) in rule.hubs.iter_mut().zip(&costs).enumerate() {
                (hub.moves, hub.cost) = (*cost > 0.0, *cost);
                hub.touched.get_or_insert(from + Duration::from_millis(h as u64));
            }
            let busy = rest + rule.hubs.iter().map(|h| h.cost * f32::from(STEPS[h.step])).sum::<f32>();
            let before: Vec<usize> = rule.hubs.iter().map(|h| h.step).collect();
            rule.look(busy.min(1.0), from + Duration::from_secs(tick * 2));
            changes += rule.hubs.iter().zip(before).filter(|(h, b)| h.step != *b).count();
        }
        (rule.hubs.iter().map(|h| STEPS[h.step]).collect(), changes)
    }

    #[test]
    fn one_scene_is_never_slowed() {
        let mut rule = Rule::default();
        assert_eq!(run(&mut rule, Instant::now(), 60, 0.5, |_| vec![0.03]), (vec![24], 0));
        assert_eq!(run(&mut rule, Instant::now(), 60, 0.5, |_| vec![0.03, 0.0, 0.0]).0, [24, 24, 24], "hubs that stand still are none that move");
    }

    #[test]
    fn two_scenes_of_the_owners_deck_keep_their_pace() {
        // his log: 9.3 ms for the keys' and the dial's picture together, 3 % for the rest
        assert_eq!(run(&mut Rule::default(), Instant::now(), 300, 0.03, |_| vec![0.0093, 0.0093]), (vec![24, 24], 0));
    }

    #[test]
    fn the_hub_used_last_keeps_its_pace_and_the_one_used_longest_ago_goes_slower_first() {
        let start = Instant::now();
        let mut rule = Rule::default();
        assert_eq!(run(&mut rule, start, 2, 0.03, |_| vec![0.0105; 3]).0, [16, 24, 24]);
        // heavier: down to 12, then the next one
        let mut rule = Rule::default();
        assert_eq!(run(&mut rule, start, 4, 0.03, |_| vec![0.016; 3]).0, [12, 24, 24]);
        assert_eq!(run(&mut rule, start, 6, 0.03, |_| vec![0.016; 3]).0[2], 24);
        assert!(rule.hubs[1].step > 0);
        // the first one is used: it goes at the full pace again (`Worker::use_hub`), and the third makes way
        (rule.hubs[0].touched, rule.hubs[0].step) = (Some(start + Duration::from_secs(60)), 0);
        assert_eq!(run(&mut rule, start, 40, 0.03, |_| vec![0.016; 3]).0[0], 24);
    }

    #[test]
    fn a_scene_stands_only_when_every_other_is_at_the_slowest() {
        let (paces, _) = run(&mut Rule::default(), Instant::now(), 60, 0.05, |_| vec![0.02; 3]);
        assert_eq!(paces, [0, 12, 24]);
        // two heavy ones fit once the other is slow: none stands
        assert_eq!(run(&mut Rule::default(), Instant::now(), 60, 0.03, |_| vec![0.02; 2]).0, [12, 24]);
    }

    #[test]
    fn it_goes_up_again_when_there_is_room_for_it() {
        let start = Instant::now();
        let mut rule = Rule::default();
        // two minutes of heavy scenes, then light ones
        let (paces, _) = run(&mut rule, start, 300, 0.03, |t| vec![if t < 120 { 0.025 } else { 0.007 }; 3]);
        assert_eq!(paces, [24, 24, 24]);
    }

    #[test]
    fn at_the_edge_it_does_not_swing() {
        // five minutes of scenes whose cost breathes round what fits
        let (_, changes) = run(&mut Rule::default(), Instant::now(), 300, 0.03, |t| vec![0.0098 + 0.002 * (t as f32 * 0.05).sin(); 3]);
        assert!(changes <= 30, "{changes} changes in five minutes");
    }
}
