//! What moves across the whole deck: a change of page or profile, and a new song's cover (owner, 2026-12-21, his
//! picks on a page of moving pictures: the cards, the song's moment). The keys' two pictures are
//! put together here in plain Rust, so it works the same on every system and without a graphics card; the engine
//! gives the pictures, asks for the lights and keeps the pace. Nothing waits for it: a press acts at once.

use std::time::{Duration, Instant};

use mh_protocol::report::{LedMode, Rgb};
use serde::{Deserialize, Serialize};

use super::leds::{Led, Lights};
use super::render::{PANEL_H, PANEL_W, PanelGeometry};

const W: usize = PANEL_W as usize;
const H: usize = PANEL_H as usize;
const BYTES: usize = W * H * 4;
/// The middle key: where a change begins that no key asked for.
const MIDDLE: usize = 7;

/// JPEG quality of the pictures in between: each stands for about 60 ms, and 4:4:4 as every other.
pub const QUALITY: u8 = 90;

/// Look > Motion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// A change of page or profile moves.
    pub page: bool,
    /// `cards`, `wave` or `into`.
    pub kind: String,
    /// Percent of the usual speed, 50..=200.
    pub speed: u16,
    /// Its light goes on over the knobs, the dial and the edge.
    pub around: bool,
    /// A new song's cover takes the keys for a moment.
    pub song: bool,
    pub song_seconds: u8,
    /// Knobs and edge keep the cover's colours until the song ends.
    pub song_colours: bool,
    /// What plays in a browser or any other program counts, too, not in a music program alone.
    pub song_any: bool,
    /// A key held down lends the dial its one thing (`grip.rs`).
    pub hold: bool,
    /// A knob without a job takes the volume of a program that plays (`catch.rs`).
    pub catch: bool,
    /// The key that is mostly pressed next lights up (`next.rs`).
    pub next: bool,
    /// An empty key held down keeps the place the user is at (`keep.rs`).
    pub keep: bool,
    /// What takes the dial while it matters.
    pub moments: super::moments::Settings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            page: true,
            kind: "cards".into(),
            speed: 100,
            around: true,
            song: true,
            song_seconds: 3,
            song_colours: true,
            song_any: false,
            hold: true,
            catch: true,
            next: true,
            keep: true,
            moments: Default::default(),
        }
    }
}

impl Settings {
    /// As the window sends them, held to what there is.
    pub fn checked(mut self) -> Self {
        if !["cards", "wave", "into"].contains(&self.kind.as_str()) {
            self.kind = "cards".into();
        }
        self.speed = self.speed.clamp(50, 200);
        self.song_seconds = self.song_seconds.clamp(2, 8);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Cards,
    Wave,
    Into,
}

/// Seconds a change takes at the usual speed (the cards from a corner to the farthest key).
const TURN: f32 = 0.6;
/// The cover's way out from its key, and its way back as cards.
const GROW: f32 = 0.5;
/// After the change's start its light passes each knob, the dial and the edge; how long it is on each, seconds.
const KNOBS_AT: f32 = 0.22;
const KNOB_APART: f32 = 0.07;
const DIAL_AT: f32 = 0.44;
const EDGE_AT: f32 = 0.58;
const PASS: f32 = 0.17;
/// A cover that comes this late after its song's start is still shown.
const LATE_COVER: Duration = Duration::from_secs(8);

struct Turn {
    old: Vec<u8>,
    at: Instant,
    key: usize,
    kind: Kind,
}

struct Song {
    at: Instant,
    key: usize,
    /// Drawn at the first picture that needs it.
    cover: Option<Vec<u8>>,
}

/// What keeps a cover off the keys.
#[derive(Debug, Clone, Copy, Default)]
pub struct Around {
    pub call: bool,
    pub game: bool,
    pub saver: bool,
    pub dark: bool,
    /// A question on the keys, the calibration, a look being tried, the tour's light.
    pub busy: bool,
}

impl Around {
    pub fn quiet(&self) -> bool {
        self.call || self.game || self.saver || self.dark || self.busy
    }
}

/// What the keys show in this picture.
#[derive(Debug, PartialEq)]
pub enum Shown {
    /// The keys' own picture, as it was given.
    Keys,
    /// A picture on the way.
    Moving,
    /// The cover, standing still.
    Cover,
}

#[derive(Default)]
pub struct Stage {
    pub settings: Settings,
    turn: Option<Turn>,
    song: Option<Song>,
    /// The page drawn last.
    here: Option<(String, Option<String>)>,
    /// The key pressed last.
    pressed: Option<(usize, Instant)>,
    /// When the light set out.
    light: Option<Instant>,
    track: Option<String>,
    /// A song has begun and its cover is awaited since then.
    awaits: Option<Instant>,
    /// The song whose colours the lights wear.
    wears: Option<String>,
}

impl Stage {
    fn speed(&self) -> f32 {
        f32::from(self.settings.speed) / 100.0
    }

    pub fn press(&mut self, key: usize, now: Instant) {
        self.pressed = Some((key % 15, now));
    }

    fn key(&self, now: Instant, within: Duration) -> Option<usize> {
        self.pressed.filter(|(_, at)| now.duration_since(*at) < within).map(|(k, _)| k)
    }

    /// The keys are about to show `here`. Another page or profile than before: the change begins from `old`, what the
    /// deck shows now. `still`: it is not to move now (dark screens, the screensaver, nothing to begin from).
    pub fn arrive(&mut self, here: (String, Option<String>), old: Option<&Vec<u8>>, still: bool, now: Instant) {
        if self.here.as_ref() == Some(&here) {
            return;
        }
        let first = self.here.replace(here).is_none();
        self.turn = None;
        let Some(old) = old.filter(|o| self.settings.page && !still && !first && o.len() == BYTES) else { return };
        let kind = match self.settings.kind.as_str() {
            "wave" => Kind::Wave,
            "into" => Kind::Into,
            _ => Kind::Cards,
        };
        self.turn = Some(Turn { old: old.clone(), at: now, key: self.key(now, Duration::from_millis(1500)).unwrap_or(MIDDLE), kind });
        self.light = self.settings.around.then_some(now);
    }

    /// The player says what plays. True when a new song's cover is to be shown now.
    pub fn plays(&mut self, track: Option<&str>, playing: bool, cover: bool, just_started: bool, now: Instant) -> bool {
        if self.track.as_deref() != track {
            self.track = track.map(str::to_string);
            // what played before HubDeck started is no new song
            self.awaits = track.filter(|_| !just_started).map(|_| now);
            self.wears = None;
            self.song = None;
        }
        if self.awaits.is_some_and(|at| now.duration_since(at) > LATE_COVER) {
            self.awaits = None;
        }
        if self.awaits.is_none() || !playing || !cover {
            return false;
        }
        self.awaits = None;
        self.settings.song
    }

    /// The cover sets out: from the key that asked for the song, else from `player`, the key that shows it.
    pub fn sing(&mut self, player: Option<usize>, now: Instant) {
        let key = self.key(now, Duration::from_secs(4)).or(player).unwrap_or(MIDDLE);
        self.song = Some(Song { at: now, key, cover: None });
        self.wears = self.track.clone();
    }

    /// A press while the cover is up: it is gone at once. True when there was one.
    pub fn hide_song(&mut self) -> bool {
        self.song.take().is_some()
    }

    pub fn singing(&self) -> bool {
        self.song.is_some()
    }

    /// Whether the lights wear the cover's colours now.
    pub fn colours(&self, playing: bool) -> bool {
        self.settings.song && (self.song.is_some() || self.settings.song_colours && playing && self.wears.is_some() && self.wears == self.track)
    }

    /// Whether the keys need new pictures; what is over is let go.
    pub fn moving(&mut self, now: Instant) -> bool {
        let speed = self.speed();
        if self.turn.as_ref().is_some_and(|t| now.duration_since(t.at).as_secs_f32() * speed >= TURN) {
            self.turn = None;
        }
        if self.song.as_ref().is_some_and(|s| now.duration_since(s.at).as_secs_f32() >= f32::from(self.settings.song_seconds) + TURN) {
            self.song = None;
        }
        self.turn.is_some() || self.song.is_some()
    }

    /// Whether the cover still has to be drawn, for the way the panel lies.
    pub fn wants_cover(&self) -> bool {
        self.song.as_ref().is_some_and(|s| s.cover.is_none())
    }

    /// The cover over the whole panel; None: it could not be drawn, the keys stay.
    pub fn cover(&mut self, picture: Option<Vec<u8>>) {
        match (picture.filter(|p| p.len() == BYTES), &mut self.song) {
            (Some(p), Some(s)) => s.cover = Some(p),
            _ => self.song = None,
        }
    }

    /// The keys' new picture `px` made into what is to be seen at `now`. `upright`: the panel's own rows run across
    /// for who looks at it, so the cards turn about a standing axis.
    pub fn draw(&self, px: &mut [u8], geometry: &PanelGeometry, upright: bool, now: Instant) -> Shown {
        if px.len() != BYTES {
            return Shown::Keys;
        }
        let mut shown = Shown::Keys;
        if let Some(t) = &self.turn {
            let e = now.duration_since(t.at).as_secs_f32() * self.speed();
            let new = px.to_vec();
            match t.kind {
                Kind::Cards => cards(px, &t.old, &new, geometry, t.key, e, upright),
                Kind::Wave => wave(px, &t.old, &new, geometry, t.key, e),
                Kind::Into => into(px, &t.old, &new, geometry, t.key, e),
            }
            shown = Shown::Moving;
        }
        if let Some((s, cover)) = self.song.as_ref().and_then(|s| s.cover.as_ref().map(|c| (s, c))) {
            let e = now.duration_since(s.at).as_secs_f32();
            let back = e - f32::from(self.settings.song_seconds);
            if back >= 0.0 {
                let keys = px.to_vec();
                cards(px, cover, &keys, geometry, MIDDLE, back, upright);
                shown = Shown::Moving;
            } else if e < GROW {
                spill(px, cover, geometry, s.key, e);
                shown = Shown::Moving;
            } else {
                px.copy_from_slice(cover);
                shown = Shown::Cover;
            }
        }
        shown
    }

    /// Whether the light is still on its way over the rest of the deck.
    pub fn lit(&mut self, now: Instant) -> bool {
        if self.light.is_some_and(|at| now.duration_since(at).as_secs_f32() * self.speed() > EDGE_AT + PASS) {
            self.light = None;
        }
        self.light.is_some()
    }

    fn passes(&self, at: f32, now: Instant) -> f32 {
        let Some(since) = self.light else { return 0.0 };
        let k = 1.0 - (now.duration_since(since).as_secs_f32() * self.speed() - at).abs() / PASS;
        // in sixths: fewer reports for what the eye takes as one glow
        (k.clamp(0.0, 1.0) * 6.0).ceil() / 6.0
    }

    /// How white the dial is as the light passes, 0..1.
    pub fn on_dial(&self, now: Instant) -> f32 {
        self.passes(DIAL_AT, now) * 0.6
    }

    /// The light on a module's lamps as it passes: those that are lit and hold still.
    pub fn on_lamps(&self, kind: &str, lights: &mut Lights, now: Instant) {
        for (i, led) in lights.leds.iter_mut().enumerate().filter(|(_, l)| l.mode == LedMode::Static && l.rgb != [0, 0, 0]) {
            let white = if kind == "base" { self.passes(EDGE_AT, now) } else { self.passes(KNOBS_AT + KNOB_APART * i as f32, now) };
            led.rgb = led.rgb.map(|c| (f32::from(c) + (255.0 - f32::from(c)) * white).round() as u8);
        }
    }
}

/// Knobs and edge in the cover's three colours, at the lights' own brightness (percent). Lamps the user keeps dark
/// stay dark, those with a colour of their `own` keep it; those that follow the music go on doing it.
pub fn wear(kind: &str, lights: &mut Option<Lights>, count: usize, colours: [[f32; 3]; 3], brightness: u8, own: impl Fn(usize) -> bool) {
    if !["knobs", "base"].contains(&kind) {
        return;
    }
    let bright = f32::from(brightness.min(100)) / 100.0;
    let of = |i: usize| -> Rgb { colours[i % 3].map(|c| (c.clamp(0.0, 1.0) * bright * 255.0).round() as u8) };
    let lamps = lights.get_or_insert_with(|| Lights { leds: vec![Led::solid([255, 255, 255]); count], speed: None });
    for (i, led) in lamps.leds.iter_mut().enumerate().filter(|(i, l)| !own(*i) && (l.mode != LedMode::Static || l.rgb != [0, 0, 0])) {
        *led = Led { pulse: led.pulse, ..Led::solid(of(i)) };
    }
}

// ---------------------------------------------------------------- the pictures

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn middle(g: &PanelGeometry, i: usize) -> (f32, f32) {
    let (x, y, w, h) = g.key_rect(i);
    (x + w / 2.0, y + h / 2.0)
}

/// A key's window in whole pixels, held to the panel, `more` pixels wider on every side.
fn window(g: &PanelGeometry, i: usize, more: f32) -> (usize, usize, usize, usize) {
    let (x, y, w, h) = g.key_rect(i);
    let hold = |v: f32, to: usize| v.round().clamp(0.0, to as f32) as usize;
    (hold(x - more, W), hold(y - more, H), hold(x + w + more, W), hold(y + h + more, H))
}

fn whiter(p: [u8; 4], by: f32) -> [u8; 4] {
    let up = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * by) as u8;
    [up(p[0]), up(p[1]), up(p[2]), 255]
}

fn at(px: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * W + x) * 4;
    [px[i], px[i + 1], px[i + 2], 255]
}

fn put(px: &mut [u8], x: usize, y: usize, p: [u8; 4]) {
    let i = (y * W + x) * 4;
    px[i..i + 4].copy_from_slice(&p);
}

/// Between two pixels along one row or column, at `v` between `lo` and `hi`.
fn between(px: &[u8], along_x: bool, v: f32, lo: usize, hi: usize, other: usize) -> [u8; 4] {
    let v = v.clamp(lo as f32, (hi - 1) as f32);
    let (a, k) = (v as usize, v.fract());
    let get = |i: usize| if along_x { at(px, i, other) } else { at(px, other, i) };
    let (p, q) = (get(a), get((a + 1).min(hi - 1)));
    let mix = |i: usize| (f32::from(p[i]) + (f32::from(q[i]) - f32::from(p[i])) * k) as u8;
    [mix(0), mix(1), mix(2), 255]
}

/// Each key turns over like a card, the ones farther from `from` later; `e` seconds since the start.
fn cards(out: &mut [u8], a: &[u8], b: &[u8], g: &PanelGeometry, from: usize, e: f32, upright: bool) {
    let (fx, fy) = middle(g, from);
    out.copy_from_slice(b);
    for i in 0..15 {
        let (mx, my) = middle(g, i);
        let q = ((e - (mx - fx).hypot(my - fy) / 1500.0) / 0.3).clamp(0.0, 1.0);
        if q >= 1.0 {
            continue;
        }
        // the margin under the frame goes with the key: a panel a pixel off never shows the other picture
        let (x0, y0, x1, y1) = window(g, i, 6.0);
        if q <= 0.0 {
            for y in y0..y1 {
                let r = (y * W + x0) * 4..(y * W + x1) * 4;
                out[r.clone()].copy_from_slice(&a[r]);
            }
            continue;
        }
        let s = (q * std::f32::consts::PI).cos();
        let (src, narrow) = (if s > 0.0 { a } else { b }, s.abs().max(0.02));
        let shine = 0.5 * (1.0 - narrow);
        // `across`: the axis the card gets narrow along; the other one draws in by a few pixels, as if it tipped back
        let ((lo, hi), (top, end)) = if upright { ((x0, x1), (y0, y1)) } else { ((y0, y1), (x0, x1)) };
        let (mid, up) = if upright { (mx, my) } else { (my, mx) };
        let half = (hi - lo) as f32 / 2.0 * narrow;
        let tall = 1.0 - 0.08 * (1.0 - narrow);
        for o in top..end {
            let from_o = up + (o as f32 + 0.5 - up) / tall - 0.5;
            let inside = from_o >= top as f32 && from_o <= (end - 1) as f32;
            for v in lo..hi {
                let d = v as f32 + 0.5 - mid;
                let p = if inside && d.abs() <= half { whiter(between(src, upright, mid + d / narrow - 0.5, lo, hi, (from_o.round() as usize).min(end - 1)), shine) } else { [0, 0, 0, 255] };
                if upright { put(out, v, o, p) } else { put(out, o, v, p) }
            }
        }
    }
}

/// The new picture opens in a ring from the pressed key, a bright front before it.
fn ring(out: &mut [u8], a: &[u8], b: &[u8], g: &PanelGeometry, from: usize, r: f32, light: f32) {
    let (fx, fy) = middle(g, from);
    for y in 0..H {
        for x in 0..W {
            let d = (x as f32 + 0.5 - fx).hypot(y as f32 + 0.5 - fy);
            let p = at(if d < r { b } else { a }, x, y);
            let front = (1.0 - (d - r).abs() / 15.0).max(0.0) * 0.6 + (1.0 - (d - r + 30.0).abs() / 9.0).max(0.0) * 0.25;
            put(out, x, y, if front > 0.0 { whiter(p, front * light) } else { p });
        }
    }
}

fn wave(out: &mut [u8], a: &[u8], b: &[u8], g: &PanelGeometry, from: usize, e: f32) {
    ring(out, a, b, g, from, 10.0 + ease(e / (TURN - 0.05)) * 540.0, (1.0 - e / 0.7).clamp(0.0, 1.0));
}

/// The cover runs out over the keys.
fn spill(px: &mut [u8], cover: &[u8], g: &PanelGeometry, from: usize, e: f32) {
    let keys = px.to_vec();
    ring(px, &keys, cover, g, from, 8.0 + ease(e / GROW) * 540.0, (1.0 - e / GROW).clamp(0.0, 1.0));
}

/// The pressed key grows until it is the whole deck; the old picture comes nearer and goes dark behind it.
fn into(out: &mut [u8], a: &[u8], b: &[u8], g: &PanelGeometry, from: usize, e: f32) {
    let q = ease(e / (TURN - 0.05));
    let (kx, ky, kw, kh) = g.key_rect(from);
    let (fx, fy) = middle(g, from);
    let to = |from: f32, to: f32| from + (to - from) * q;
    let (x0, y0, w, h) = (to(kx, 0.0), to(ky, 0.0), to(kw, W as f32), to(kh, H as f32));
    let (near, dark, frame) = (1.0 + 0.7 * q, 1.0 - 0.7 * q, 0.9 * (1.0 - q));
    for y in 0..H {
        for x in 0..W {
            let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
            let (iu, iv) = ((u - x0) / w, (v - y0) / h);
            let p = if (0.0..1.0).contains(&iu) && (0.0..1.0).contains(&iv) {
                let p = at(b, ((iu * W as f32) as usize).min(W - 1), ((iv * H as f32) as usize).min(H - 1));
                let edge = (u - x0).min(v - y0).min(x0 + w - u).min(y0 + h - v);
                if edge < 5.0 { whiter(p, frame) } else { p }
            } else {
                let (su, sv) = (fx + (u - fx) / near, fy + (v - fy) / near);
                let p = at(a, (su.max(0.0) as usize).min(W - 1), (sv.max(0.0) as usize).min(H - 1));
                [(f32::from(p[0]) * dark) as u8, (f32::from(p[1]) * dark) as u8, (f32::from(p[2]) * dark) as u8, 255]
            };
            put(out, x, y, p);
        }
    }
}

/// `white` of the way to white, the whole picture: the light on the dial.
pub fn veil(px: &mut [u8], white: f32) {
    for p in px.as_chunks_mut::<4>().0 {
        *p = whiter(*p, white);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [200, 20, 20, 255];
    const BLUE: [u8; 4] = [20, 20, 200, 255];

    fn full(c: [u8; 4]) -> Vec<u8> {
        c.repeat(W * H)
    }
    fn here(page: &str) -> (String, Option<String>) {
        ("p".into(), Some(page.into()))
    }
    fn after(at: Instant, ms: u64) -> Instant {
        at + Duration::from_millis(ms)
    }
    fn on_key(px: &[u8], i: usize) -> [u8; 4] {
        let (x, y) = middle(&PanelGeometry::default(), i);
        at(px, x as usize, y as usize)
    }

    fn turning(kind: &str, key: usize) -> (Stage, Instant) {
        let t = Instant::now();
        let mut s = Stage { settings: Settings { kind: kind.into(), ..Settings::default() }, ..Stage::default() };
        s.arrive(here("a"), None, false, t);
        s.press(key, t);
        s.arrive(here("b"), Some(&full(RED)), false, t);
        (s, t)
    }

    #[test]
    fn a_change_goes_from_the_old_picture_to_the_new_one_from_the_pressed_key() {
        let g = PanelGeometry::default();
        for kind in ["cards", "wave", "into"] {
            let (mut s, t) = turning(kind, 0);
            assert!(s.moving(t), "{kind}");
            let mut px = full(BLUE);
            assert_eq!(s.draw(&mut px, &g, true, t), Shown::Moving);
            assert_eq!(on_key(&px, 14), RED, "{kind}: the farthest key is still the old one");
            // near the end the pressed key has long been the new one
            let mut px = full(BLUE);
            s.draw(&mut px, &g, true, after(t, 480));
            let near = on_key(&px, 0);
            assert!(near[2] > near[0], "{kind}: {near:?}");
            assert!(!s.moving(after(t, 601)), "{kind} ends");
            let mut px = full(BLUE);
            assert_eq!(s.draw(&mut px, &g, true, after(t, 601)), Shown::Keys);
            assert_eq!(px, full(BLUE), "{kind}: then the keys' own picture, untouched");
        }
    }

    #[test]
    fn cards_turn_later_the_farther_they_are() {
        let (s, t) = turning("cards", 0);
        let mut px = full(BLUE);
        // half a turn on the pressed key: seen from its side, a thin light line; the far corner has not begun
        s.draw(&mut px, &PanelGeometry::default(), true, after(t, 150));
        let (x, y, x1, _) = window(&PanelGeometry::default(), 0, 0.0);
        assert_eq!(at(&px, x + 4, y + 30), [0, 0, 0, 255]);
        assert_eq!(at(&px, x1 - 4, y + 30), [0, 0, 0, 255]);
        assert_eq!(on_key(&px, 14), RED);
        // on a panel that stands, the same card gets thin the other way
        let mut px = full(BLUE);
        s.draw(&mut px, &PanelGeometry::default(), false, after(t, 150));
        assert_eq!(at(&px, x + 40, y + 4), [0, 0, 0, 255]);
    }

    #[test]
    fn faster_is_over_sooner_and_off_does_not_move() {
        let (mut s, t) = turning("cards", 0);
        s.settings.speed = 200;
        assert!(!s.moving(after(t, 310)));
        let mut s = Stage { settings: Settings { page: false, ..Settings::default() }, ..Stage::default() };
        s.arrive(here("a"), None, false, t);
        s.arrive(here("b"), Some(&full(RED)), false, t);
        assert!(!s.moving(t) && !s.lit(t));
        // the first picture after a start, and one behind dark screens, just stand there
        let mut s = Stage::default();
        s.arrive(here("a"), Some(&full(RED)), false, t);
        assert!(!s.moving(t));
        s.arrive(here("b"), Some(&full(RED)), true, t);
        assert!(!s.moving(t));
    }

    #[test]
    fn a_new_song_is_shown_once_and_only_when_it_plays_with_a_cover() {
        let t = Instant::now();
        let mut s = Stage::default();
        assert!(!s.plays(Some("x"), true, true, true, t), "it played before HubDeck started");
        assert!(!s.plays(Some("y"), true, false, false, t), "no cover yet");
        assert!(s.plays(Some("y"), true, true, false, after(t, 900)), "its cover came a little later");
        assert!(!s.plays(Some("y"), true, true, false, after(t, 1500)), "once");
        assert!(!s.plays(Some("z"), false, true, false, t), "paused");
        assert!(!s.plays(Some("z"), true, true, false, after(t, 9000)), "started much later: no surprise");
        s.settings.song = false;
        assert!(!s.plays(Some("w"), true, true, false, t));
    }

    #[test]
    fn the_cover_spills_stands_and_gives_the_keys_back() {
        let g = PanelGeometry::default();
        let t = Instant::now();
        let mut s = Stage::default();
        s.plays(Some("x"), true, true, false, t);
        s.sing(Some(4), t);
        assert!(s.wants_cover());
        s.cover(Some(full(RED)));
        let look = |s: &Stage, ms: u64| {
            let mut px = full(BLUE);
            let shown = s.draw(&mut px, &g, true, after(t, ms));
            (shown, px)
        };
        let (shown, px) = look(&s, 120);
        assert_eq!((shown, on_key(&px, 10)), (Shown::Moving, BLUE), "it has not reached the far corner");
        let (shown, px) = look(&s, 1500);
        assert_eq!(shown, Shown::Cover);
        assert_eq!(px, full(RED));
        assert_eq!(look(&s, 3100).0, Shown::Moving);
        assert!(!s.moving(after(t, 3601)));
        // a press: gone at once, the keys' own picture in the next one
        s.sing(None, t);
        s.cover(Some(full(RED)));
        assert!(s.hide_song() && !s.hide_song());
        assert_eq!(look(&s, 1500), (Shown::Keys, full(BLUE)));
    }

    #[test]
    fn nothing_covers_the_keys_at_a_bad_time() {
        assert!(!Around::default().quiet());
        let bad = [
            Around { call: true, ..Default::default() },
            Around { game: true, ..Default::default() },
            Around { saver: true, ..Default::default() },
            Around { dark: true, ..Default::default() },
            Around { busy: true, ..Default::default() },
        ];
        assert!(bad.iter().all(Around::quiet));
    }

    #[test]
    fn the_lights_wear_the_song_until_it_ends() {
        let t = Instant::now();
        let mut s = Stage::default();
        s.plays(Some("x"), true, true, false, t);
        assert!(!s.colours(true), "its cover was not shown (a call): no colours either");
        s.sing(None, t);
        s.hide_song();
        assert!(s.colours(true) && !s.colours(false));
        s.settings.song_colours = false;
        assert!(!s.colours(true));
        s.settings.song_colours = true;
        s.plays(Some("y"), true, false, false, t);
        assert!(!s.colours(true), "another song");

        let c = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut knobs = Some(Lights { leds: vec![Led::solid([9, 9, 9]), Led::solid([0, 0, 0]), Led::music([9, 9, 9])], speed: None });
        wear("knobs", &mut knobs, 3, c, 50, |_| false);
        let l = knobs.unwrap().leds;
        assert_eq!((l[0].rgb, l[1].rgb, l[2].rgb, l[2].pulse), ([128, 0, 0], [0, 0, 0], [0, 0, 128], true));
        let mut edge = Some(Lights { leds: vec![Led::new([0, 0, 0], LedMode::Rainbow)], speed: None });
        wear("base", &mut edge, 1, c, 100, |_| false);
        assert_eq!(edge.unwrap().leds, vec![Led::solid([255, 0, 0])], "a rainbow gives way");
        let mut faders = None;
        wear("faders", &mut faders, 5, c, 100, |_| false);
        // the middle knob has a colour of its own
        let mut mixed = Some(Lights { leds: vec![Led::solid([10, 20, 30]); 3], speed: None });
        wear("knobs", &mut mixed, 3, c, 100, |i| i == 1);
        let is: Vec<bool> = mixed.expect("lights").leds.iter().map(|l| l.rgb == [10, 20, 30]).collect();
        assert_eq!(is, [false, true, false]);
        assert_eq!(faders, None, "they show their levels");
    }

    #[test]
    fn the_light_passes_the_knobs_then_the_dial_then_the_edge() {
        let (mut s, t) = turning("cards", 0);
        let lamp = |s: &Stage, kind: &str, i: usize, ms: u64| {
            let mut l = Lights { leds: vec![Led::solid([10, 10, 10]); 3], speed: None };
            s.on_lamps(kind, &mut l, after(t, ms));
            l.leds[i].rgb[0]
        };
        assert_eq!(lamp(&s, "knobs", 0, 220), 255);
        assert!(lamp(&s, "knobs", 2, 220) < lamp(&s, "knobs", 2, 360));
        assert_eq!((lamp(&s, "base", 0, 220), lamp(&s, "base", 0, 580)), (10, 255));
        assert!(s.on_dial(after(t, 440)) > 0.5 && s.on_dial(after(t, 100)) == 0.0);
        assert!(s.lit(after(t, 700)) && !s.lit(after(t, 800)));
        s.settings.around = false;
        s.arrive(here("c"), Some(&full(RED)), false, t);
        assert!(s.moving(t) && s.light.is_none());
    }

    #[test]
    fn odd_settings_are_held_to_what_there_is() {
        let s = Settings { kind: "x".into(), speed: 900, song_seconds: 0, ..Settings::default() }.checked();
        assert_eq!((s.kind.as_str(), s.speed, s.song_seconds), ("cards", 200, 2));
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(old, Settings::default());
    }

    /// The pictures to look at and what they cost: `cargo test --release motion_sheet -- --ignored --nocapture`.
    /// `logs/motion/a.png` and `b.png` (480x272) are the two pages when they are there.
    #[test]
    #[ignore = "writes pictures"]
    fn motion_sheet() {
        use crate::engine::render::{KEY_QUALITY, encode_panel};
        use resvg::tiny_skia::{IntSize, Pixmap};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../logs/motion");
        std::fs::create_dir_all(&dir).unwrap();
        let g = PanelGeometry::default();
        let load = |n: &str, c| image::open(dir.join(n)).map(|i| i.resize_exact(480, 272, image::imageops::FilterType::Triangle).to_rgba8().into_raw()).unwrap_or_else(|_| full(c));
        let (a, b, cover) = (load("a.png", RED), load("b.png", BLUE), load("cover.png", [230, 180, 40, 255]));
        let mut rows: Vec<Vec<Vec<u8>>> = Vec::new();
        let mut line = |name: &str, steps: &[u64], draw: &dyn Fn(u64, &mut [u8]) -> Shown| {
            let (mut kb, mut ms, mut row) = (Vec::new(), Vec::new(), Vec::new());
            for s in steps {
                let mut px = b.clone();
                let at = Instant::now();
                let shown = draw(*s, &mut px);
                let drawn = at.elapsed().as_secs_f32() * 1000.0;
                let q = if shown == Shown::Moving { QUALITY } else { KEY_QUALITY };
                let pm = Pixmap::from_vec(px.clone(), IntSize::from_wh(480, 272).unwrap()).unwrap();
                kb.push(encode_panel(&pm, &g, q).unwrap().len() / 1024);
                ms.push((drawn, at.elapsed().as_secs_f32() * 1000.0));
                row.push(px);
            }
            println!("{name}: KB {kb:?}, ms put together / with the JPEG {ms:.1?}");
            rows.push(row);
        };
        let whole = Pixmap::from_vec(a.clone(), IntSize::from_wh(480, 272).unwrap()).unwrap();
        println!(
            "a page standing still: {} KB at {KEY_QUALITY}, {} KB at {QUALITY}",
            encode_panel(&whole, &g, KEY_QUALITY).unwrap().len() / 1024,
            encode_panel(&whole, &g, QUALITY).unwrap().len() / 1024
        );
        for kind in ["cards", "wave", "into"] {
            let (mut s, t) = turning(kind, 5);
            s.turn.as_mut().unwrap().old = a.clone();
            line(kind, &[60, 120, 180, 240, 330, 450], &|ms, px| s.draw(px, &g, true, after(t, ms)));
        }
        let t = Instant::now();
        let mut s = Stage::default();
        s.sing(Some(9), t);
        s.cover(Some(cover));
        line("song", &[100, 220, 340, 1500, 3120, 3300], &|ms, px| s.draw(px, &g, true, after(t, ms)));
        // as the keys show them: only the windows
        let mut sheet = image::RgbaImage::from_pixel(6 * 490, rows.len() as u32 * 285, image::Rgba([14, 14, 18, 255]));
        for (r, row) in rows.iter().enumerate() {
            for (c, px) in row.iter().enumerate() {
                for i in 0..15 {
                    let (x0, y0, x1, y1) = window(&g, i, 0.0);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            sheet.put_pixel((c * 490 + x) as u32, (r * 285 + y) as u32, image::Rgba(at(px, x, y)));
                        }
                    }
                }
            }
        }
        sheet.save(dir.join("sheet.png")).unwrap();
    }
}
