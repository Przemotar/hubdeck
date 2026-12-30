//! "Arrange windows" (owner, 2026-12-22, "Monitor pod palcami"): the keys become the screen he works on, alive, and a press
//! on a place of it puts the window he works in there: a corner is a quarter, a side a half, the middle the whole screen,
//! two keys together everything between them. While the place is held the screen shows a frame where the window will come;
//! it moves when the key comes up. After a half the dial offers the next window for the other one.
//!
//! It is a sheet ([`super::sheet`]) that has one picture instead of places for things. The picture is put together from the
//! windows' thumbnails ([`super::wins::Scene`]); the screen itself is not recorded, and nothing of it is kept.

use std::fmt::Write as _;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use resvg::tiny_skia::{Pixmap, PremultipliedColorU8};
use serde_json::json;

use super::exec::{self, Feedback, InputEvent};
use super::peek::Outline;
use super::render::{PANEL_H, PANEL_W, PanelGeometry, Renderer};
use super::sheet::{self, Answer, Words};
use super::wins::{self, Aim, Monitor, Rect, Scene, Win};
use super::{Worker, faces};

pub const ACTION: &str = "core.arrange";

/// A window the dial went to is framed on the screen for so long.
const FRAMED: Duration = Duration::from_millis(1400);
/// The other half is offered for so long.
const OFFERED: Duration = Duration::from_secs(4);
/// A press this soon after the offer came was meant for what the dial showed before.
const MEANT_BEFORE: Duration = Duration::from_millis(250);

/// A part of a screen, in shares of what the taskbar leaves of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Zone {
    pub(super) const ALL: Zone = Zone { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

    /// In the screen's points. Two halves meet to the point.
    pub(super) fn on(self, (l, t, w, h): Rect) -> Rect {
        let at = |share: f32, of: i32| (share * of as f32).round() as i32;
        let (x, y) = (at(self.x, w), at(self.y, h));
        (l + x, t + y, at(self.x + self.w, w) - x, at(self.y + self.h, h) - y)
    }

    /// The side of the screen it keeps to, for a window that will not be as small ([`wins::place`]).
    pub(super) fn sides(self) -> (i8, i8) {
        let side = |from: f32, len: f32| match (from < 0.01, from + len > 0.99) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        };
        (side(self.x, self.w), side(self.y, self.h))
    }

    /// The other half, when it is one.
    fn beside(self) -> Option<Zone> {
        let half = |v: f32| (v - 0.5).abs() < 0.01;
        if half(self.w) && self.h > 0.99 {
            Some(Zone { x: 0.5 - self.x, ..self })
        } else if half(self.h) && self.w > 0.99 {
            Some(Zone { y: 0.5 - self.y, ..self })
        } else {
            None
        }
    }

    fn name(self, words: Words) -> &'static str {
        let (x, y) = self.sides();
        let half = |v: f32| (v - 0.5).abs() < 0.01;
        match (x, y) {
            (0, 0) if self.w > 0.99 && self.h > 0.99 => words.pick("whole screen", "cały ekran", "全画面"),
            (-1, 0) if half(self.w) => words.pick("left half", "lewa połowa", "左半分"),
            (1, 0) if half(self.w) => words.pick("right half", "prawa połowa", "右半分"),
            (0, -1) if half(self.h) => words.pick("top half", "górna połowa", "上半分"),
            (0, 1) if half(self.h) => words.pick("bottom half", "dolna połowa", "下半分"),
            (-1, -1) if half(self.w) && half(self.h) => words.pick("top left", "lewy górny róg", "左上"),
            (1, -1) if half(self.w) && half(self.h) => words.pick("top right", "prawy górny róg", "右上"),
            (-1, 1) if half(self.w) && half(self.h) => words.pick("bottom left", "lewy dolny róg", "左下"),
            (1, 1) if half(self.w) && half(self.h) => words.pick("bottom right", "prawy dolny róg", "右下"),
            _ => words.pick("between the two keys", "między klawiszami", "2 つのキーの間"),
        }
    }
}

/// What the key in this column and row of the deck, as one looks at it, stands for. A screen that stands upright is cut into
/// an upper and a lower half.
fn zone(col: usize, row: usize, cols: usize, rows: usize, tall: bool) -> Zone {
    // -1, 0, 1 along each way; the corner of five keys in a row is its last one, of three rows, too
    let side = |i: usize, n: usize| (i > n / 2) as i8 - (i < n / 2) as i8;
    let edge = |i: usize, n: usize| i == 0 || i == n - 1;
    let (x, y) = (side(col, cols), side(row, rows));
    let corner = if tall { x != 0 && y != 0 && edge(row, rows) && edge(col, cols) } else { x != 0 && y != 0 && edge(col, cols) };
    let (first, half) = (|s: i8| if s > 0 { 0.5 } else { 0.0 }, 0.5);
    match (corner, tall) {
        (true, _) => Zone { x: first(x), y: first(y), w: half, h: half },
        (false, false) if x != 0 => Zone { x: first(x), w: half, ..Zone::ALL },
        (false, true) if y != 0 => Zone { y: first(y), h: half, ..Zone::ALL },
        _ => Zone::ALL,
    }
}

/// Everything between two keys.
fn span(a: (usize, usize), b: (usize, usize), cols: usize, rows: usize) -> Zone {
    let along = |a: usize, b: usize, n: usize| (a.min(b) as f32 / n as f32, (a.abs_diff(b) + 1) as f32 / n as f32);
    let ((x, w), (y, h)) = (along(a.0, b.0, cols), along(a.1, b.1, rows));
    Zone { x, y, w, h }
}

/// A key's column and row as one looks at a deck whose pictures are turned by `rotation`, and how many of each there are.
fn seat(key: usize, rotation: i32) -> ((usize, usize), (usize, usize)) {
    let (cols, rows) = if rotation.rem_euclid(180) == 0 { (5, 3) } else { (3, 5) };
    let at = sheet::seats(rotation).iter().position(|k| *k == key).unwrap_or(0);
    ((at % cols, at / cols), (cols, rows))
}

/// Where the panel's point (x, y) lies on the picture as one looks at it.
fn upright(x: usize, y: usize, rotation: i32) -> (usize, usize) {
    match rotation.rem_euclid(360) {
        90 => (y, PANEL_W as usize - 1 - x),
        180 => (PANEL_W as usize - 1 - x, PANEL_H as usize - 1 - y),
        270 => (PANEL_H as usize - 1 - y, x),
        _ => (x, y),
    }
}

/// How large the panel is as one looks at it.
fn sight(rotation: i32) -> (usize, usize) {
    if rotation.rem_euclid(180) == 0 { (PANEL_W as usize, PANEL_H as usize) } else { (PANEL_H as usize, PANEL_W as usize) }
}

/// A window and the place it is to have.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub win: Win,
    zone: Zone,
    on: Monitor,
    /// The other windows of that screen, the one used last first.
    others: Vec<(Win, Rect)>,
}

pub struct Arrange {
    /// The one used last first.
    windows: Vec<(Win, Rect)>,
    at: usize,
    monitors: Vec<Monitor>,
    on: usize,
    /// The keys down, the first one first; two at most count.
    held: Vec<usize>,
    scene: Scene,
    outline: Option<Outline>,
    framed: Option<Instant>,
    /// Counts what changed beside the picture.
    changes: u64,
    top: Option<((i32, u64, u64, bool), Pixmap)>,
}

pub(super) fn screen_of(monitors: &[Monitor], (l, t, w, h): Rect) -> usize {
    let (x, y) = (l + w / 2, t + h / 2);
    monitors.iter().position(|m| x >= m.whole.0 && x < m.whole.0 + m.whole.2 && y >= m.whole.1 && y < m.whole.1 + m.whole.3).unwrap_or(0)
}

/// A test copy's windows, and the frames it shows, stay far off every screen.
fn aside((l, t, w, h): Rect) -> Rect {
    if exec::test_copy_holds(ACTION) { (l - 30000, t, w, h) } else { (l, t, w, h) }
}

impl Arrange {
    pub fn open() -> Self {
        let (windows, monitors) = (wins::laid_out(), wins::monitors());
        sheet::read_apps(windows.iter().map(|(w, _)| w.path.clone()).collect());
        let s = Self::of(windows, monitors);
        s.aim(0);
        s
    }

    fn of(windows: Vec<(Win, Rect)>, monitors: Vec<Monitor>) -> Self {
        let on = windows.first().map_or(0, |(_, r)| screen_of(&monitors, *r));
        Self { windows, at: 0, monitors, on, held: Vec::new(), scene: Scene::start(), outline: None, framed: None, changes: 0, top: None }
    }

    fn aim(&self, rotation: i32) {
        let (w, h) = sight(rotation);
        if let (Some(monitor), Some((win, _))) = (self.monitors.get(self.on), self.windows.get(self.at)) {
            self.scene.aim(Aim { monitor: *monitor, w, h, front: win.id });
        }
    }

    pub fn empty(&self) -> bool {
        self.windows.is_empty() || self.monitors.is_empty()
    }

    pub fn held(&self) -> bool {
        !self.held.is_empty()
    }

    pub fn press(&mut self, key: usize) {
        if !self.empty() && !self.held.contains(&key) {
            self.held.push(key);
            self.changes += 1;
        }
    }

    pub fn let_go(&mut self) {
        if self.held() {
            self.held.clear();
            self.changes += 1;
        }
    }

    /// The place the keys down stand for.
    fn wanted(&self, rotation: i32) -> Option<Zone> {
        let (first, (cols, rows)) = seat(*self.held.first()?, rotation);
        let tall = self.monitors.get(self.on).is_some_and(|m| m.free.3 > m.free.2);
        Some(match self.held.get(1) {
            Some(second) => span(first, seat(*second, rotation).0, cols, rows),
            None => zone(first.0, first.1, cols, rows, tall),
        })
    }

    /// The first key that comes up says it: of two, the other one is still down.
    pub fn release(&mut self, key: usize, rotation: i32) -> Option<Target> {
        let zone = self.wanted(rotation).filter(|_| self.held.contains(&key))?;
        self.held.clear();
        let (win, _) = self.windows.get(self.at)?.clone();
        let others = self.windows.iter().enumerate().filter(|(i, (_, r))| *i != self.at && screen_of(&self.monitors, *r) == self.on).map(|(_, w)| w.clone()).collect();
        Some(Target { win, zone, on: *self.monitors.get(self.on)?, others })
    }

    /// Another window; with a place held, another screen for it.
    pub fn turn(&mut self, by: i32, rotation: i32) -> bool {
        let step = |at: usize, n: usize| (at as i64 + i64::from(by.signum())).rem_euclid(n.max(1) as i64) as usize;
        if self.held() {
            if self.monitors.len() < 2 {
                return false;
            }
            self.on = step(self.on, self.monitors.len());
        } else {
            if self.windows.len() < 2 {
                return false;
            }
            self.at = step(self.at, self.windows.len());
            self.on = screen_of(&self.monitors, self.windows[self.at].1);
            self.framed = Some(Instant::now());
        }
        self.changes += 1;
        self.aim(rotation);
        true
    }

    /// The frame on the screen: where the window will come, or which one the dial is at.
    pub fn pace(&mut self, now: Instant, rotation: i32) {
        self.framed = self.framed.filter(|at| now.saturating_duration_since(*at) < FRAMED);
        let to = match (self.wanted(rotation), self.monitors.get(self.on), self.windows.get(self.at)) {
            (Some(z), Some(m), Some(_)) => Some((z.on(m.free), true)),
            (None, _, Some((_, r))) if self.framed.is_some() => Some((*r, false)),
            _ => None,
        };
        let Some((rect, strong)) = to else {
            self.outline = None;
            return;
        };
        let colour = self.colour();
        if self.outline.is_none() {
            self.outline = Outline::start();
        }
        if let Some(o) = &mut self.outline {
            o.at(aside(rect), &colour, strong);
        }
    }

    fn colour(&self) -> String {
        self.windows.get(self.at).map_or_else(|| "#8a93a3".into(), |(w, _)| sheet::app_of(w).colour)
    }

    fn title(&self) -> String {
        let all: Vec<Win> = self.windows.iter().map(|(w, _)| w.clone()).collect();
        if all.is_empty() { String::new() } else { sheet::title_of(&all, self.at) }
    }

    /// Another number when the keys are to be drawn again.
    pub fn version(&self) -> u64 {
        self.scene.version() + self.changes * 1_000_000
    }

    /// `keys`: how the keys' pictures are turned, `rotation`: the dial's.
    pub fn dial(&self, words: Words, keys: i32, rotation: i32) -> String {
        if self.empty() {
            return faces::moment("monitor", words.pick("No open windows", "Brak okien", "ウィンドウなし"), "", Some(words.pick("close", "zamknij", "閉じる")), None, 0.0, (0, 0), "#8a93a3", rotation);
        }
        let says = match self.wanted(keys) {
            Some(z) => z.name(words),
            None => words.pick("press a place", "wciśnij miejsce", "場所を押す"),
        };
        // several screens: which one the place is on
        let dots = if self.monitors.len() > 1 { (self.monitors.len(), self.on) } else { (0, 0) };
        faces::moment("app-window", &self.title(), says, Some(words.pick("cancel", "anuluj", "キャンセル")), None, 1.0, dots, &self.colour(), rotation)
    }

    /// The screen over the whole panel.
    pub fn paint(&mut self, renderer: &Renderer, panel: &mut Pixmap, geometry: &PanelGeometry, rotation: i32, words: Words, exit: Option<usize>) {
        self.aim(rotation);
        let (w, h) = sight(rotation);
        let live = self.scene.picture(w, h);
        // the picture may still be of the window or the screen before: its frame waits for it
        let fresh = live.as_ref().is_some_and(|(a, _)| self.monitors.get(self.on) == Some(&a.monitor));
        let of = (rotation, self.changes, sheet::apps_read(), fresh);
        if self.top.as_ref().is_none_or(|(was, _)| *was != of) {
            match renderer.pixmap(&self.over(geometry, rotation, words, fresh, exit)) {
                Ok(p) => self.top = Some((of, p)),
                Err(e) => return log::warn!("arrange: {e}"),
            }
        }
        let Some((_, top)) = &self.top else { return };
        let (over, wide) = (top.pixels(), top.width() as usize);
        let under = live.filter(|_| fresh).map(|(_, p)| p);
        let pixels = panel.pixels_mut();
        for py in 0..PANEL_H as usize {
            for px in 0..PANEL_W as usize {
                let (x, y) = upright(px, py, rotation);
                let i = y * w + x;
                let base = under.as_ref().map_or([10, 10, 12], |p| [p[i * 4], p[i * 4 + 1], p[i * 4 + 2]]);
                let o = over[y * wide + x];
                let keep = 255 - u32::from(o.alpha());
                let mix = |a: u8, b: u8| (u32::from(a) + u32::from(b) * keep / 255).min(255) as u8;
                if let Some(c) = PremultipliedColorU8::from_rgba(mix(o.red(), base[0]), mix(o.green(), base[1]), mix(o.blue(), base[2]), 255) {
                    pixels[py * PANEL_W as usize + px] = c;
                }
            }
        }
    }

    /// What lies over the picture: the other windows stand back, the place held is in the window's colour, and each key
    /// says which part of the screen it is.
    fn over(&self, geometry: &PanelGeometry, rotation: i32, words: Words, fresh: bool, exit: Option<usize>) -> String {
        let (w, h) = sight(rotation);
        let mut out = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#);
        let (Some(monitor), Some((_, lies))) = (self.monitors.get(self.on), self.windows.get(self.at)) else {
            let (x, y, kw, kh) = key_as_seen(geometry, sheet::seats(rotation)[0], rotation);
            out += &sheet::lines(words.pick("No open windows", "Brak otwartych okien", "開いているウィンドウなし"), x + kw / 2.0, y + kh / 2.0, 13.0, "#c9ced8", kw - 8.0);
            return out + "</svg>";
        };
        let colour = self.colour();
        let (px, py, pw, _) = wins::fitted(monitor.whole, w, h);
        let k = pw / monitor.whole.2.max(1) as f32;
        let place = |r: Rect| ((r.0 - monitor.whole.0) as f32 * k + px, (r.1 - monitor.whole.1) as f32 * k + py, r.2 as f32 * k, r.3 as f32 * k);
        let wanted = self.wanted(rotation);
        let ((x, y, ww, wh), (_, _, cw, ch)) = (place(*lies), (0.0, 0.0, w, h));
        let here = screen_of(&self.monitors, *lies) == self.on;
        if !fresh {
            // the picture comes in a moment: until then the windows are plain, each in its program's colour
            let (x, y, w, h) = place(monitor.whole);
            let _ = write!(out, r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#20303a"/>"##);
            for (win, r) in self.windows.iter().rev().filter(|(_, r)| screen_of(&self.monitors, *r) == self.on) {
                let (x, y, w, h) = place(*r);
                let _ = write!(out, r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{}" stroke="#0a0c11" stroke-width="2"/>"##, sheet::app_of(win).colour);
            }
        }
        if here {
            let _ = write!(out, r##"<path fill-rule="evenodd" fill="#05060a" fill-opacity=".5" d="M0 0H{cw}V{ch}H0ZM{x} {y}h{ww}v{wh}h{}Z"/>"##, -ww);
            let _ = write!(out, r##"<rect x="{x}" y="{y}" width="{ww}" height="{wh}" fill="none" stroke="{colour}" stroke-width="5"/>"##);
        }
        if let Some(z) = wanted {
            let (x, y, w, h) = place(z.on(monitor.free));
            let _ = write!(out, r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{colour}" fill-opacity=".62" stroke="#fff" stroke-width="4"/>"##);
        }
        let tall = monitor.free.3 > monitor.free.2;
        for key in 0..15 {
            let (x, y, kw, kh) = key_as_seen(geometry, key, rotation);
            if exit == Some(key) {
                // a deck without a dial: the key that opened it is the way out
                let _ = write!(out, r##"<rect x="{x}" y="{y}" width="{kw}" height="{kh}" fill="#0a0a0c"/>"##);
                out += &sheet::glyph("x", x + kw / 2.0, y + kh / 2.0, 34.0, "#ffffff");
                continue;
            }
            let ((col, row), (cols, rows)) = seat(key, rotation);
            let z = zone(col, row, cols, rows, tall);
            // on a deck that stands upright a wide screen leaves keys above and below it: their sign has the whole key
            let bare = y + kh < py || y > h as f32 - py;
            let (sw, sh) = if tall { (17.0, 26.0) } else { (30.0, 18.0) };
            let s = if bare { 1.7 } else { 1.0 };
            let (sw, sh) = (sw * s, sh * s);
            let (sx, sy) = if bare { (x + (kw - sw) / 2.0, y + (kh - sh) / 2.0) } else { (x + kw - sw - 8.0, y + 8.0) };
            let lit = self.held.contains(&key);
            let _ = write!(
                out,
                r##"<rect x="{}" y="{}" width="{}" height="{}" rx="5" fill="#0a0c11" fill-opacity=".86"/><rect x="{sx}" y="{sy}" width="{sw}" height="{sh}" rx="1.5" fill="#fff" fill-opacity=".26"/><rect x="{}" y="{}" width="{}" height="{}" rx="1.5" fill="{}"/>"##,
                sx - 4.0,
                sy - 4.0,
                sw + 8.0,
                sh + 8.0,
                sx + z.x * sw,
                sy + z.y * sh,
                z.w * sw,
                z.h * sh,
                if lit { "#ffffff" } else { colour.as_str() }
            );
            if lit {
                let _ = write!(out, r##"<rect x="{}" y="{}" width="{}" height="{}" rx="8" fill="none" stroke="#fff" stroke-width="5"/>"##, x + 2.5, y + 2.5, kw - 5.0, kh - 5.0);
            }
        }
        out + "</svg>"
    }
}

/// A key's window as one looks at it.
fn key_as_seen(geometry: &PanelGeometry, key: usize, rotation: i32) -> (f32, f32, f32, f32) {
    let (x, y, w, h) = geometry.key_rect(key);
    let (pw, ph) = (PANEL_W as f32, PANEL_H as f32);
    match rotation.rem_euclid(360) {
        90 => (y, pw - x - w, h, w),
        180 => (pw - x - w, ph - y - h, w, h),
        270 => (ph - y - h, x, h, w),
        _ => (x, y, w, h),
    }
}

/// The other half, offered on the dial.
pub struct Beside {
    windows: Vec<(Win, Rect)>,
    at: usize,
    to: Rect,
    sides: (i8, i8),
    /// The window that has the first half.
    first: isize,
    came: Instant,
    until: Instant,
    drawn: u32,
    outline: Option<Outline>,
}

impl Beside {
    /// None when there is no window for it, or it is filled already.
    fn of(t: &Target, now: Instant) -> Option<Self> {
        let z = t.zone.beside()?;
        let to = z.on(t.on.free);
        let near = |a: i32, b: i32| (a - b).abs() <= 8;
        let (_, r) = t.others.first()?;
        if near(r.0, to.0) && near(r.1, to.1) && near(r.2, to.2) && near(r.3, to.3) {
            return None;
        }
        Some(Self { windows: t.others.clone(), at: 0, to, sides: z.sides(), first: t.win.id, came: now, until: now + OFFERED, drawn: 0, outline: None })
    }

    fn turn(&mut self, by: i32, now: Instant) {
        self.at = (self.at as i64 + i64::from(by.signum())).rem_euclid(self.windows.len() as i64) as usize;
        self.until = now + OFFERED;
    }

    fn left(&self, now: Instant) -> f32 {
        self.until.saturating_duration_since(now).as_secs_f32() / OFFERED.as_secs_f32()
    }

    fn title(&self) -> String {
        let all: Vec<Win> = self.windows.iter().map(|(w, _)| w.clone()).collect();
        sheet::title_of(&all, self.at)
    }
}

/// What the last window put somewhere came to, for a test copy's walk: numbers only.
pub static LAST: Mutex<Option<serde_json::Value>> = Mutex::new(None);

/// Puts a window in its place on a thread of its own and brings it forward; `behind`: just under that one instead.
fn put(win: Win, to: Rect, sides: (i8, i8), whole: Option<Monitor>, behind: Option<isize>) -> Answer {
    let answer = Answer::default();
    let tell = answer.clone();
    let _ = std::thread::Builder::new().name("window to its place".into()).spawn(move || tell.say(settle(&win, to, sides, whole, behind)));
    answer
}

/// The same here and now; false: it did not let itself be moved.
pub(super) fn settle(win: &Win, to: Rect, sides: (i8, i8), whole: Option<Monitor>, behind: Option<isize>) -> bool {
    let test = exec::test_copy_holds(ACTION);
    let done = match whole {
        // a test copy's window would come on his screen
        Some(on) if !test => wins::maximise(win.id, on),
        _ => wins::place(win.id, aside(to), sides, behind),
    };
    if behind.is_none() && !test {
        wins::to_front(win.id);
    }
    if test {
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(json!({"asked": aside(to), "is": wins::frame(win.id), "done": done}));
    }
    if !done {
        log::info!("arrange: a window of {} did not take its place", win.exe);
    }
    done
}

impl Worker {
    pub(super) fn arrange_put(&mut self, t: Target) {
        let now = Instant::now();
        let whole = (t.zone == Zone::ALL).then_some(t.on);
        self.placed = Some(put(t.win.clone(), t.zone.on(t.on.free), t.zone.sides(), whole, None));
        let dial = self.deck.snapshot().modules.iter().any(|m| m.kind == "dial");
        self.beside = Beside::of(&t, now).filter(|_| dial);
        self.dial_dirty = true;
    }

    /// The dial while the other half is offered.
    pub(super) fn beside_input(&mut self, event: InputEvent) -> bool {
        let now = Instant::now();
        let Some(b) = &mut self.beside else { return false };
        match event {
            InputEvent::Turn(d) => b.turn(i32::from(d), now),
            InputEvent::Press(true) if now.saturating_duration_since(b.came) >= MEANT_BEFORE => {
                let (win, _) = b.windows[b.at].clone();
                self.placed = Some(put(win, b.to, b.sides, None, Some(b.first)));
                self.beside = None;
            }
            _ => {}
        }
        self.dial_dirty = true;
        true
    }

    pub(super) fn pace_beside(&mut self, now: Instant) {
        if let Some(done) = self.placed.as_ref().and_then(Answer::take) {
            self.placed = None;
            if !done {
                let says = Words::of(&self.lock().store.settings.language).pick("This window stays where it is", "To okno nie daje się przestawić", "このウィンドウは動かせません");
                self.feedback = Some((Feedback { value: None, caption: says.into() }, now));
                self.beside = None;
                self.dial_dirty = true;
            }
        }
        let taken = self.saving() || self.blanked || self.locked || self.arcade.is_some() || self.hush.on() || self.sheet.is_some();
        let Some(b) = &mut self.beside else { return };
        if taken || now >= b.until {
            self.beside = None;
            self.dial_dirty = true;
            return;
        }
        // the ring empties; twelve steps a second are smooth and cheap
        let step = (b.left(now) * OFFERED.as_secs_f32() * 12.0) as u32;
        if step != b.drawn {
            b.drawn = step;
            self.dial_dirty = true;
        }
        let colour = sheet::app_of(&b.windows[b.at].0).colour;
        if b.outline.is_none() {
            b.outline = Outline::start();
        }
        if let Some(o) = &mut b.outline {
            o.at(aside(b.to), &colour, false);
        }
    }

    pub(super) fn beside_svg(&self, rotation: i32) -> Option<String> {
        let b = self.beside.as_ref()?;
        let words = Words::of(&self.lock().store.settings.language);
        let colour = sheet::app_of(&b.windows[b.at].0).colour;
        let (says, verb) = (words.pick("on the other half?", "na drugą połowę?", "もう半分へ?"), words.pick("put it there", "postaw", "配置"));
        Some(faces::moment("app-window", &b.title(), says, Some(verb), None, b.left(Instant::now()), (0, 0), &colour, rotation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Rect = (0, 0, 2561, 1391);
    const SCREEN: Monitor = Monitor { whole: (0, 0, 2561, 1441), free: FREE };

    fn win(id: isize, r: Rect) -> (Win, Rect) {
        (Win { id, exe: format!("a{id}.exe"), path: format!("C:\\none\\a{id}.exe"), title: format!("w{id}"), minimised: false }, r)
    }

    fn all() -> Vec<(Win, Rect)> {
        vec![win(1, (100, 100, 900, 700)), win(2, (300, 200, 900, 700)), win(3, (2700, 100, 900, 700))]
    }

    #[test]
    fn a_corner_is_a_quarter_a_side_a_half_the_middle_all_of_it() {
        let names: Vec<&str> = (0..15)
            .map(|k| {
                let ((c, r), (cs, rs)) = seat(k, 0);
                zone(c, r, cs, rs, false).name(Words::English)
            })
            .collect();
        assert_eq!(names[..5], ["top left", "left half", "whole screen", "right half", "top right"]);
        assert_eq!(names[5..10], ["left half", "left half", "whole screen", "right half", "right half"]);
        assert_eq!(names[10..], ["bottom left", "left half", "whole screen", "right half", "bottom right"]);
        // turned upside down the key that is at the top left as one looks at it is another one
        let ((c, r), (cs, rs)) = seat(14, 180);
        assert_eq!(zone(c, r, cs, rs, false).name(Words::English), "top left");
        // a deck that stands upright: three across, five down
        for rotation in [90, 270] {
            let of = |col: usize, row: usize| (0..15).find(|k| seat(*k, rotation).0 == (col, row)).unwrap();
            let name = |col, row| {
                let ((c, r), (cs, rs)) = seat(of(col, row), rotation);
                zone(c, r, cs, rs, false).name(Words::English)
            };
            assert_eq!((name(0, 0), name(0, 2), name(1, 3), name(2, 4)), ("top left", "left half", "whole screen", "bottom right"));
        }
        // a screen that stands upright is cut across
        assert_eq!(
            (zone(1, 0, 5, 3, true).name(Words::English), zone(0, 1, 5, 3, true).name(Words::English), zone(4, 2, 5, 3, true).name(Words::English)),
            ("top half", "whole screen", "bottom right")
        );
    }

    #[test]
    fn halves_meet_to_the_point_and_stay_off_the_taskbar() {
        let (l, r) = (zone(0, 1, 5, 3, false), zone(4, 1, 5, 3, false));
        let (a, b) = (l.on(FREE), r.on(FREE));
        assert_eq!((a.0, a.0 + a.2, b.0 + b.2), (0, b.0, 2561));
        assert_eq!((a.1, a.3), (0, 1391));
        assert_eq!((l.beside(), r.beside()), (Some(r), Some(l)));
        assert_eq!((l.sides(), r.sides(), Zone::ALL.sides()), ((-1, 0), (1, 0), (0, 0)));
        assert!(Zone::ALL.beside().is_none() && zone(0, 0, 5, 3, false).beside().is_none());
        let (t, b) = (zone(2, 0, 5, 3, true), zone(2, 2, 5, 3, true));
        assert_eq!(t.beside(), Some(b));
    }

    #[test]
    fn two_keys_together_are_everything_between_them() {
        let mut a = Arrange::of(all(), vec![SCREEN]);
        a.press(6);
        a.press(13);
        assert_eq!(a.wanted(0), Some(Zone { x: 0.2, y: 1.0 / 3.0, w: 0.6, h: 2.0 / 3.0 }));
        let t = a.release(13, 0).unwrap();
        assert_eq!((t.win.id, t.zone.w), (1, 0.6));
        assert!(a.release(6, 0).is_none(), "the other one coming up says nothing more");
    }

    #[test]
    fn the_window_he_works_in_goes_there_when_the_key_comes_up() {
        let mut a = Arrange::of(all(), vec![SCREEN]);
        assert!(a.release(4, 0).is_none(), "the key that opened it comes up");
        a.press(6);
        assert!(a.held());
        let t = a.release(6, 0).unwrap();
        assert_eq!((t.win.id, t.zone.name(Words::Polish)), (1, "lewa połowa"));
        assert!(a.turn(1, 0));
        a.press(7);
        assert!(!a.turn(1, 0), "one screen: a turn while a place is held is for nothing");
        assert_eq!(a.release(7, 0).unwrap().win.id, 2);
    }

    #[test]
    fn with_two_screens_a_turn_takes_the_held_place_to_the_other() {
        let second = Monitor { whole: (2561, 0, 1920, 1080), free: (2561, 0, 1920, 1040) };
        let mut a = Arrange::of(all(), vec![SCREEN, second]);
        a.press(5);
        assert!(a.turn(1, 0));
        let t = a.release(5, 0).unwrap();
        assert_eq!((t.win.id, t.zone.on(t.on.free)), (1, (2561, 0, 960, 1040)));
        assert_eq!(t.others.iter().map(|(w, _)| w.id).collect::<Vec<_>>(), [3], "the ones that lie on that screen");
        a.turn(-1, 0);
        assert_eq!((a.at, a.on), (2, 1), "a window's own screen comes with it");
    }

    #[test]
    fn the_other_half_is_offered_unless_it_is_filled() {
        let now = Instant::now();
        let mut a = Arrange::of(all(), vec![SCREEN]);
        a.press(6);
        let t = a.release(6, 0).unwrap();
        let mut b = Beside::of(&t, now).unwrap();
        assert_eq!((b.windows[b.at].0.id, b.to, b.sides, b.first), (2, (1281, 0, 1280, 1391), (1, 0), 1));
        b.turn(1, now + Duration::from_secs(3));
        assert_eq!(b.windows[b.at].0.id, 3);
        assert!(b.left(now + Duration::from_secs(4)) > 0.7, "a turn gives it its time again");
        let filled = Target { others: vec![win(2, (1280, 0, 1284, 1391))], ..t.clone() };
        assert!(Beside::of(&filled, now).is_none());
        assert!(Beside::of(&Target { others: vec![], ..t.clone() }, now).is_none());
        assert!(Beside::of(&Target { zone: Zone::ALL, ..t }, now).is_none());
    }

    #[test]
    fn nothing_open_is_said_and_no_press_does_a_thing() {
        let mut a = Arrange::of(vec![], vec![SCREEN]);
        a.press(3);
        assert!(a.empty() && !a.held() && a.release(3, 0).is_none() && !a.turn(1, 0));
        assert!(a.dial(Words::English, 0, 0).contains("No open windows"));
        assert!(a.over(&PanelGeometry::default(), 0, Words::English, false, None).contains("windows"));
    }

    #[test]
    fn every_point_of_the_panel_has_its_own_of_the_picture() {
        for rotation in [0, 90, 180, 270] {
            let (w, h) = sight(rotation);
            let mut seen = vec![false; w * h];
            for y in 0..PANEL_H as usize {
                for x in 0..PANEL_W as usize {
                    let (u, v) = upright(x, y, rotation);
                    assert!(!std::mem::replace(&mut seen[v * w + u], true), "{rotation}: {x},{y}");
                }
            }
            // and a key's window goes the same way
            let g = PanelGeometry::default();
            let (kx, ky, kw, kh) = g.key_rect(3);
            let (sx, sy, sw, sh) = key_as_seen(&g, 3, rotation);
            let (u, v) = upright((kx + kw / 2.0) as usize, (ky + kh / 2.0) as usize, rotation);
            assert!((sx + sw / 2.0 - u as f32).abs() <= 2.0 && (sy + sh / 2.0 - v as f32).abs() <= 2.0, "{rotation}");
        }
    }
}
