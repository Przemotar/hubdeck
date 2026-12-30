//! A sheet: something laid out over all the keys for a moment, a press takes one of them and the keys come back
//! (owner, 2026-12-21, his yes on two pages of moving pictures): the open
//! windows ([`super::wins`]) and what was copied last ([`super::clips`]).
//!
//! Opened by a key, that key closes it again and shows so; opened by a knob or the dial, all fifteen keys are its
//! places. The dial turns to the next ones and its press closes. It is only on the main keys module.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use resvg::tiny_skia::{Pixmap, PremultipliedColorU8};
use serde_json::Value;

use super::actions::param_str;
use super::agents::{self, Fleet, State};
use super::arrange::{self, Arrange};
use super::clips::{self, Clip, Kind};
use super::peek::{self, Peek};
use super::render::{self, PANEL_H, PANEL_W, PanelGeometry, Renderer};
use super::wins::{self, SHOT_H, SHOT_W, Shots, Win};

/// The actions that open one.
pub const WINDOWS: &str = "core.windows";
pub const CLIPBOARD: &str = "core.clipboard";
/// The desk of AI agents: every Claude Code session on a key of its own (owner, 2026-12-22, his pick).
pub const DESK: &str = "claude.desk";

/// Left alone this long it closes by itself: whoever opened it has gone.
const FORGOTTEN: Duration = Duration::from_secs(30);
/// A key held for a look at its window may be held longer, but not for ever: its coming up can get lost.
const HELD_LOST: Duration = Duration::from_secs(120);
/// The keys take new pictures of moving windows at most this often.
const LIVE_EVERY: Duration = Duration::from_millis(120);

pub fn is(action: &str) -> bool {
    matches!(action, WINDOWS | CLIPBOARD | DESK | arrange::ACTION)
}

enum Items {
    Windows(Vec<Win>),
    Clips(Vec<Clip>),
    Agents(Vec<Agent>),
    /// The screen itself over all the keys ([`arrange`]).
    Screen(Box<Arrange>),
}

/// A session as its place shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    id: String,
    project: String,
    state: State,
    since: Instant,
}

/// The sessions, each at the place it has while it lives: one that ends leaves its place empty, so the others do not move
/// under his finger. More than the keys hold are laid out one after another.
pub fn agents_of(fleet: &Fleet) -> Vec<Agent> {
    let mut all: Vec<_> = fleet.all().collect();
    all.sort_by_key(|(_, s)| s.slot);
    // one key is the way out
    let gaps = all.last().is_some_and(|(_, s)| s.slot < 14);
    let mut laid = Vec::new();
    for (id, s) in all {
        while gaps && laid.len() < s.slot {
            laid.push(Agent { id: String::new(), project: String::new(), state: State::Ready, since: s.since });
        }
        laid.push(Agent { id: id.into(), project: s.project.clone(), state: s.state, since: s.since });
    }
    laid
}

/// What a press on a key meant.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    Close,
    /// Nothing lies there.
    Nothing,
    /// A place of the screen is held down.
    Held,
    /// The window goes there.
    Place(Box<arrange::Target>),
    Window(Win),
    Clip(u64),
    /// A session, by its id.
    Agent(String),
}

/// An app as its places show it.
#[derive(Clone)]
pub(super) struct App {
    pub name: String,
    pub icon: Option<String>,
    pub colour: String,
}

/// Names and icons, read beside the engine (an icon takes some ms from the program's file) and kept for the next time.
static APPS: Mutex<Option<HashMap<String, App>>> = Mutex::new(None);
static APPS_READ: AtomicU64 = AtomicU64::new(0);
/// How many are being read now.
static APPS_LEFT: AtomicU64 = AtomicU64::new(0);
/// Icons just read go on the keys together, this often: each time every place's words are drawn anew on the engine's
/// thread, and one time for each app made the first opening stumble (2026-12-22: 10 pictures in its first second, 20 after).
const ICONS_EVERY: Duration = Duration::from_millis(300);

pub struct Sheet {
    /// The control that opened it.
    pub by: String,
    /// The key that opened it, which closes it.
    exit: Option<usize>,
    items: Items,
    /// The first one shown.
    first: usize,
    /// How its pictures lie on the keys, as last drawn.
    rotation: i32,
    shots: Option<Shots>,
    words: Words,
    touched: Instant,
    /// What was last drawn: another number of any of these is another picture.
    seen: (u64, u64, u64),
    /// Counts the changes of the sessions.
    news: u64,
    opened: Instant,
    drawn_at: Instant,
    /// The apps read as far as the keys show them, and since when.
    apps: (u64, Instant),
    /// Counts the pictures.
    frame: u64,
    /// The words, strips and icons of the places shown, drawn once for what they are of.
    top: Option<(Top, Pixmap)>,
    /// The key down on a window, and since when; its window over the screen once it is held.
    down: Option<(usize, Instant)>,
    peek: Option<Peek>,
    peeked: bool,
}

/// How the deck lies, the first place, the apps read so far, which places have a picture (their icon stands aside), and
/// the sessions' beat.
type Top = (i32, usize, u64, u16, u64);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Words {
    English,
    Polish,
    Japanese,
}

impl Words {
    pub fn of(language: &str) -> Self {
        match language.get(..2) {
            Some("pl") => Words::Polish,
            Some("ja") => Words::Japanese,
            _ => Words::English,
        }
    }

    /// The window's language now, where the settings are not at hand.
    pub(super) fn now() -> Self {
        Self::of(super::localize::language())
    }

    pub(super) fn pick<'a>(self, en: &'a str, pl: &'a str, ja: &'a str) -> &'a str {
        match self {
            Words::English => en,
            Words::Polish => pl,
            Words::Japanese => ja,
        }
    }

    /// The system kept another window in front.
    pub fn refused(self) -> &'static str {
        self.pick("Look at the taskbar", "Zobacz na pasku zadań", "タスクバーを確認")
    }
}

/// The apps named in a param: a list, or one name.
pub(super) fn named(params: &Value, key: &str) -> Vec<String> {
    match params.get(key) {
        Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).map(stem).collect(),
        Some(Value::String(one)) => one.split(',').map(stem).collect(),
        _ => Vec::new(),
    }
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect()
}

/// `C:\x\Chrome.exe` as `chrome`.
fn stem(exe: &str) -> String {
    let file = exe.trim().rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    file.trim_end_matches(".exe").trim_end_matches(".app").to_string()
}

/// The windows the action's settings let in: never those of the apps kept off, and only the chosen ones when it says so.
fn let_in(all: Vec<Win>, params: &Value) -> Vec<Win> {
    let never = named(params, "never");
    let only = (param_str(params, "show") == "chosen").then(|| named(params, "apps"));
    all.into_iter()
        .filter(|w| {
            let app = stem(&w.exe);
            !never.contains(&app) && only.as_ref().is_none_or(|o| o.contains(&app))
        })
        .collect()
}

/// The keys in the order one reads them, with the deck turned: `rotation` is how the pictures are turned on them.
pub(super) fn seats(rotation: i32) -> [usize; 15] {
    let mut keys: [usize; 15] = std::array::from_fn(|i| i);
    let (dx, dy): (i32, i32) = match rotation.rem_euclid(360) {
        90 => (0, 1),
        180 => (-1, 0),
        270 => (0, -1),
        _ => (1, 0),
    };
    // to the right as one reads, then down: down is right turned by a quarter
    keys.sort_by_key(|k| {
        let (x, y) = ((k % 5) as i32, (k / 5) as i32);
        (x * -dy + y * dx, x * dx + y * dy)
    });
    keys
}

impl Sheet {
    /// `key`: the main keys module's key that opened it.
    pub fn open(action: &str, params: &Value, by: &str, key: Option<usize>, language: &str) -> Self {
        let items = match action {
            CLIPBOARD => Items::Clips(clips::all()),
            arrange::ACTION => Items::Screen(Box::new(Arrange::open())),
            _ => Items::Windows(let_in(wins::list(), params)),
        };
        let live = param_str(params, "pictures") != "names";
        Self::with(items, live, by, key, language)
    }

    fn with(items: Items, live: bool, by: &str, key: Option<usize>, language: &str) -> Self {
        let now = Instant::now();
        let shots = match &items {
            Items::Windows(w) => {
                read_apps(w.iter().map(|w| w.path.clone()).collect());
                (live && !w.is_empty()).then(Shots::start)
            }
            Items::Clips(_) | Items::Agents(_) | Items::Screen(_) => None,
        };
        let s = Self {
            by: by.to_string(),
            exit: key.filter(|k| *k < 15),
            items,
            first: 0,
            rotation: 0,
            shots,
            words: Words::of(language),
            touched: now,
            seen: (0, 0, 0),
            news: 0,
            opened: now,
            drawn_at: now,
            apps: (APPS_READ.load(Ordering::Relaxed), now),
            frame: 0,
            top: None,
            down: None,
            peek: None,
            peeked: false,
        };
        s.ask_shots();
        s
    }

    fn len(&self) -> usize {
        match &self.items {
            Items::Windows(w) => w.len(),
            Items::Clips(c) => c.len(),
            Items::Agents(a) => a.len(),
            Items::Screen(_) => 0,
        }
    }

    /// Places for things: one key is the way out when a key opened it.
    fn room(&self) -> usize {
        15 - usize::from(self.exit.is_some())
    }

    fn shown(&self) -> std::ops::Range<usize> {
        self.first..(self.first + self.room()).min(self.len())
    }

    /// The pictures wanted now: of the places shown, and nothing else.
    fn ask_shots(&self) {
        if let (Some(shots), Items::Windows(w)) = (&self.shots, &self.items) {
            shots.show(w[self.shown()].iter().map(|w| wins::View::whole(w.id)).collect());
        }
    }

    /// Which thing lies on a key.
    fn on_key(&self, key: usize) -> Option<usize> {
        let place = seats(self.rotation).into_iter().filter(|k| Some(*k) != self.exit).position(|k| k == key)?;
        Some(self.first + place).filter(|i| *i < self.len())
    }

    pub fn press(&mut self, key: usize) -> Pick {
        self.touched = Instant::now();
        if self.exit == Some(key) {
            return Pick::Close;
        }
        if let Items::Screen(a) = &mut self.items {
            a.press(key);
            return Pick::Held;
        }
        match (self.on_key(key), &self.items) {
            // whether it is a press or a look is known when it comes up
            (Some(_), Items::Windows(_)) => {
                if self.down.is_none() {
                    self.down = Some((key, self.touched));
                }
                Pick::Nothing
            }
            (Some(i), Items::Clips(c)) => Pick::Clip(c[i].id),
            (Some(i), Items::Agents(a)) if !a[i].id.is_empty() => Pick::Agent(a[i].id.clone()),
            (None, _) | (_, Items::Agents(_) | Items::Screen(_)) => Pick::Nothing,
        }
    }

    /// A key came up: the window of a short press, nothing after a look at one.
    pub fn release(&mut self, key: usize) -> Pick {
        if let Items::Screen(a) = &mut self.items {
            return a.release(key, self.rotation).map_or(Pick::Nothing, |t| Pick::Place(Box::new(t)));
        }
        if self.down.take_if(|(k, _)| *k == key).is_none() {
            return Pick::Nothing;
        }
        self.touched = Instant::now();
        self.peek = None;
        if std::mem::take(&mut self.peeked) {
            return Pick::Nothing;
        }
        match (self.on_key(key), &self.items) {
            (Some(i), Items::Windows(w)) => Pick::Window(w[i].clone()),
            _ => Pick::Nothing,
        }
    }

    /// The modules changed: a key that came off under a finger never says that it came up, and its window lay over the screen
    /// for two minutes (his keys drop off USB for 2 s now and then).
    pub fn let_go(&mut self) {
        (self.down, self.peek, self.peeked) = (None, None, false);
        if let Items::Screen(a) = &mut self.items {
            a.let_go();
        }
    }

    /// Held long enough, the key's window is shown on the screen. True when that began now.
    pub fn look(&mut self, now: Instant, unseen: bool) -> bool {
        if let Items::Screen(a) = &mut self.items {
            a.pace(now, self.rotation);
            return false;
        }
        let Some((key, since)) = self.down.filter(|(_, since)| peek::possible() && !self.peeked && now.saturating_duration_since(*since) >= peek::AFTER) else { return false };
        let Some(win) = self.on_key(key).and_then(|i| if let Items::Windows(w) = &self.items { w.get(i).cloned() } else { None }) else { return false };
        log::debug!("a look at a window after {} ms", now.saturating_duration_since(since).as_millis());
        self.peeked = true;
        self.peek = Peek::show(&win, &app_of(&win).colour, unseen);
        true
    }

    /// The key held for a look, and its window's name and colour.
    pub fn looked_at(&self) -> Option<(usize, String, String)> {
        let (key, _) = self.down.filter(|_| self.peeked)?;
        let Items::Windows(all) = &self.items else { return None };
        let i = self.on_key(key)?;
        Some((key, title_of(all, i), app_of(&all[i]).colour))
    }

    /// The dial: a page on or back. True when another page is shown.
    pub fn turn(&mut self, by: i32) -> bool {
        self.touched = Instant::now();
        if let Items::Screen(a) = &mut self.items {
            return a.turn(by, self.rotation);
        }
        if self.down.is_some() {
            return false; // the windows stay under the finger that holds one
        }
        let last = self.len().saturating_sub(1) / self.room() * self.room();
        let to = if by > 0 { (self.first + self.room()).min(last) } else { self.first.saturating_sub(self.room()) };
        let moved = to != self.first;
        self.first = to;
        if moved {
            self.ask_shots();
        }
        moved
    }

    pub fn one_page(&self) -> bool {
        self.len() <= self.room()
    }

    /// The desk stays until it is closed: it is there to be watched.
    pub fn stays(&self) -> bool {
        matches!(self.items, Items::Agents(_))
    }

    /// The sessions as they are now.
    pub fn agents(&mut self, now: Vec<Agent>) {
        if let Items::Agents(a) = &mut self.items
            && *a != now
        {
            *a = now;
            self.news += 1;
            self.first = self.first.min(self.len().saturating_sub(1) / self.room() * self.room());
        }
    }

    /// Another number when the sessions' places are to be drawn anew: something changed, a minute went by, or one that
    /// needs him blinks.
    fn beat(&self) -> u64 {
        let Items::Agents(a) = &self.items else { return 0 };
        let on = self.opened.elapsed();
        let blinks = a.iter().any(|a| a.state == State::Permission);
        self.news * 1_000_000 + on.as_secs() / 60 * 2 + if blinks { (on.as_millis() / agents::PULSE.as_millis()) as u64 % 2 } else { 0 }
    }

    pub fn forgotten(&self, now: Instant) -> bool {
        if self.stays() {
            return false;
        }
        now.saturating_duration_since(self.touched) > if self.down.is_some() || matches!(&self.items, Items::Screen(a) if a.held()) { HELD_LOST } else { FORGOTTEN }
    }

    /// Whether what it shows changed: a new picture of a window, an app's icon that was read.
    pub fn changed(&mut self, now: Instant) -> bool {
        let read = APPS_READ.load(Ordering::Relaxed);
        if read != self.apps.0 && (APPS_LEFT.load(Ordering::Relaxed) == 0 || now.saturating_duration_since(self.apps.1) >= ICONS_EVERY) {
            self.apps = (read, now);
        }
        now.saturating_duration_since(self.drawn_at) >= LIVE_EVERY && self.now_seen() != self.seen
    }

    fn now_seen(&self) -> (u64, u64, u64) {
        let own = match &self.items {
            Items::Screen(a) => a.version(),
            _ => self.shots.as_ref().map_or_else(|| self.beat(), Shots::version),
        };
        (own, self.apps.0, self.first as u64)
    }

    /// The page it shows, for the change of page across the keys.
    pub fn page(&self) -> String {
        format!("\u{1}sheet {} {}", self.by, self.first)
    }

    /// Another text when the keys are to be drawn again.
    pub fn sign(&mut self) -> String {
        let now = self.now_seen();
        if now != self.seen || self.frame == 0 {
            self.seen = now;
            self.frame += 1;
            self.drawn_at = Instant::now();
        }
        format!("<!--sheet {} {}-->", self.page(), self.frame)
    }

    /// The dial while it is open, turned as the deck lies.
    pub fn dial_svg(&self, rotation: i32) -> String {
        match &self.items {
            // the keys may lie another way than the dial; the places are the keys' own
            Items::Screen(a) => a.dial(self.words, self.rotation, rotation),
            _ => render::dial_body_svg(&self.dial(), rotation),
        }
    }

    pub fn dial(&self) -> String {
        if let Some((_, name, colour)) = self.looked_at() {
            let mut out = String::from(r##"<rect width="240" height="240" fill="#15171c"/>"##);
            let _ = write!(out, r##"<circle cx="120" cy="120" r="112" fill="none" stroke="{colour}" stroke-width="9"/>"##);
            out += &glyph("eye", 120.0, 70.0, 50.0, &colour);
            let (rows, size) = render::fit(&name, 32.0, 19.0, 182.0, true);
            for (i, row) in rows.iter().enumerate() {
                out += &words(120.0, 136.0 + (i as f32 - (rows.len() as f32 - 1.0) / 2.0) * size * 1.12, size, "#ffffff", 700, "middle", row);
            }
            let (rows, size) = render::fit(self.words.pick("let go to go back", "puść, żeby wrócić", "離すと戻る"), 19.0, 14.0, 150.0, false);
            return out + &words(120.0, 188.0, size, "#c9ced8", 500, "middle", &rows[0]);
        }
        let (icon, name) = match &self.items {
            Items::Windows(_) => ("app-window", self.words.pick("Windows", "Okna", "ウィンドウ")),
            Items::Clips(_) => ("clipboard-list", self.words.pick("Clipboard", "Schowek", "クリップボード")),
            Items::Agents(a) => return self.desk_dial(a),
            Items::Screen(_) => ("monitor", ""),
        };
        let (n, shown) = (self.len(), self.shown());
        let (main, below) = if n == 0 {
            (name.to_string(), self.words.pick("nothing yet", "pusto", "まだありません").to_string())
        } else {
            let of = match self.words {
                Words::English => format!("of {n}"),
                Words::Polish => format!("z {n}"),
                Words::Japanese => format!("/ {n}"),
            };
            (if shown.len() == 1 { format!("{}", shown.end) } else { format!("{}–{}", shown.start + 1, shown.end) }, format!("{of} · {name}"))
        };
        let mut out = String::from(r##"<rect width="240" height="240" fill="#15171c"/>"##);
        out += &glyph(icon, 120.0, 72.0, 54.0, "#ffffff");
        let (rows, size) = render::fit(&main, 46.0, 24.0, 176.0, false);
        out += &words(120.0, 148.0, size, "#ffffff", 700, "middle", &rows[0]);
        let (rows, size) = render::fit(&below, 21.0, 15.0, 160.0, false);
        out += &words(120.0, 180.0, size, "#ffc46a", 500, "middle", &rows[0]);
        if n > self.room() {
            // where among all of them
            let at = |i: usize| -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::TAU;
            let p = |a: f32| (120.0 + 112.0 * a.cos(), 120.0 + 112.0 * a.sin());
            let ((x1, y1), (x2, y2)) = (p(at(shown.start)), p(at(shown.end) - 0.001));
            let large = i32::from(shown.len() * 2 > n);
            let _ = write!(
                out,
                r##"<circle cx="120" cy="120" r="112" fill="none" stroke="#fff" stroke-opacity=".15" stroke-width="9"/><path d="M{x1} {y1}A112 112 0 {large} 1 {x2} {y2}" fill="none" stroke="#ffa01e" stroke-width="9" stroke-linecap="round"/>"##
            );
        }
        out
    }

    /// Its keys over the panel's picture.
    pub fn paint(&mut self, renderer: &Renderer, panel: &mut Pixmap, geometry: &PanelGeometry, rotation: i32) {
        let rotation = rotation.rem_euclid(360);
        self.rotation = rotation;
        if let Items::Screen(a) = &mut self.items {
            return a.paint(renderer, panel, geometry, rotation, self.words, self.exit);
        }
        // a key's picture as one looks at it: the window of a key is 79 x 75, on a deck turned by a quarter 75 x 79
        let (tw, th) = if rotation % 180 == 0 { (79usize, 75usize) } else { (75, 79) };
        let have = self.shown().enumerate().filter(|(_, i)| self.shot(*i).is_some()).fold(0u16, |m, (slot, _)| m | 1 << slot);
        let of = (rotation, self.first, self.apps.0, have, self.beat());
        if self.top.as_ref().is_none_or(|(was, _)| *was != of) {
            match renderer.pixmap(&self.tops(tw as f32, th as f32)) {
                Ok(p) => self.top = Some((of, p)),
                Err(e) => {
                    log::warn!("sheet: {e}");
                    return;
                }
            }
        }
        let Some((_, top)) = &self.top else { return };
        let mut tile = vec![[0u8; 3]; tw * th];
        for (slot, key) in seats(rotation).into_iter().filter(|k| Some(*k) != self.exit).chain(self.exit).enumerate() {
            tile.fill([10, 10, 12]);
            let item = Some(self.first + slot).filter(|i| slot < self.room() && *i < self.len());
            if let Some(i) = item {
                self.under(i, &mut tile, tw, th);
            }
            over(&mut tile, tw, th, top, slot);
            lay(panel, &tile, tw, th, geometry.key_rect(key), rotation);
        }
    }

    /// The live picture of thing `i`, when it is a window that has one.
    fn shot(&self, i: usize) -> Option<wins::Shot> {
        match &self.items {
            Items::Windows(w) => self.shots.as_ref()?.of(&wins::View::whole(w[i].id)),
            Items::Clips(_) | Items::Agents(_) | Items::Screen(_) => None,
        }
    }

    /// The picture part of a place: the window, or the copied picture.
    fn under(&self, i: usize, tile: &mut [[u8; 3]], tw: usize, th: usize) {
        match &self.items {
            Items::Windows(_) => {
                if let Some(shot) = self.shot(i) {
                    fill(tile, tw, th - STRIP + 1, &shot, SHOT_W, SHOT_H);
                }
            }
            Items::Clips(c) => {
                if let Kind::Picture(p) = &c[i].kind {
                    fill(tile, tw, th, p, clips::THUMB_W, clips::THUMB_H);
                }
            }
            Items::Agents(_) | Items::Screen(_) => {}
        }
    }

    /// Everything drawn over the pictures, the places beside each other: words, strips, icons, the way out last.
    fn tops(&self, w: f32, h: f32) -> String {
        let mut out = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{h}" viewBox="0 0 {} {h}">"#, w * 15.0, w * 15.0);
        for (slot, i) in self.shown().enumerate() {
            let _ = write!(out, r#"<svg x="{}" y="0" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#, slot as f32 * w);
            out += &match &self.items {
                Items::Windows(all) => self.window_top(all, i, w, h),
                Items::Clips(all) => clip_top(&all[i], w, h),
                Items::Agents(all) => self.agent_top(&all[i], w, h),
                Items::Screen(_) => String::new(),
            };
            out += "</svg>";
        }
        if self.len() == 0 {
            // nothing to lay out: said on the first place too, a deck may have no dial
            let says = match &self.items {
                Items::Windows(_) => self.words.pick("No open windows", "Brak otwartych okien", "開いているウィンドウなし"),
                Items::Clips(_) => self.words.pick("Copy something", "Skopiuj coś", "何かコピー"),
                Items::Agents(_) if !agents::connected() => self.words.pick("Connect Claude Code in Services", "Połącz Claude Code w Usługach", "サービスで Claude Code を接続"),
                Items::Agents(_) => self.words.pick("No sessions now", "Teraz brak sesji", "セッションなし"),
                Items::Screen(_) => "",
            };
            out += &lines(says, w / 2.0, h / 2.0, 13.0, "#c9ced8", w - 8.0);
        }
        if self.exit.is_some() {
            let _ = write!(out, r#"<svg x="{}" y="0" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#, 14.0 * w);
            out += &glyph("x", w / 2.0, h / 2.0 - 7.0, 32.0, "#ffffff");
            out += &words(w / 2.0, h - 10.0, 13.0, "#c9ced8", 600, "middle", self.words.pick("Close", "Zamknij", "閉じる"));
            out += "</svg>";
        }
        out + "</svg>"
    }

    /// The desk on the dial: how many wait, how many work.
    fn desk_dial(&self, all: &[Agent]) -> String {
        let count = |f: fn(State) -> bool| all.iter().filter(|a| !a.id.is_empty() && f(a.state)).count();
        let (waits, works) = (count(State::waits), count(|s| s == State::Working));
        let tone = if waits > 0 { "#ff9a3d" } else { "#37d67a" };
        let main = if waits > 0 { format!("{} {waits}", self.words.pick("Waiting:", "Czeka:", "待機:")) } else { self.words.pick("Nothing waits", "Nic nie czeka", "待機なし").to_string() };
        let mut out = String::from(r##"<rect width="240" height="240" fill="#15171c"/>"##);
        let _ = write!(out, r##"<circle cx="120" cy="120" r="112" fill="none" stroke="{tone}" stroke-width="9"/>"##);
        out += &glyph("bot", 120.0, 72.0, 54.0, tone);
        let (rows, size) = render::fit(&main, 36.0, 22.0, 184.0, false);
        out += &words(120.0, 146.0, size, "#ffffff", 700, "middle", &rows[0]);
        out + &words(120.0, 178.0, 20.0, "#c9ced8", 500, "middle", &format!("{} {works}", self.words.pick("working:", "pracuje:", "作業中:")))
    }

    fn agent_top(&self, a: &Agent, w: f32, h: f32) -> String {
        if a.id.is_empty() {
            return String::new(); // the place of a session that ended
        }
        let blink = a.state == State::Permission && self.beat() % 2 == 1;
        let (icon, says) = match a.state {
            State::Ready => ("check", self.words.pick("ready", "gotowa", "準備完了")),
            State::Working => ("bot", self.words.pick("working", "pracuje", "作業中")),
            State::Permission => ("bell", self.words.pick("asks you", "pyta Ciebie", "確認待ち")),
            State::YourTurn => ("message-square", self.words.pick("your turn", "Twoja kolej", "あなたの番")),
        };
        let mut out = format!(r#"<rect width="{w}" height="{h}" fill="{}"/>"#, if blink { agents::PULSE_ALT } else { a.state.color() });
        out += &glyph(icon, w / 2.0, 16.0, 21.0, "#ffffff");
        out += &wrap(&a.project.replace(['-', '_'], " "), w - 6.0, 2, |s| render::text_width(s, 13.0))
            .iter()
            .enumerate()
            .map(|(i, r)| words(w / 2.0, 41.0 + i as f32 * 13.5, 13.0, "#ffffff", 700, "middle", r))
            .collect::<String>();
        let minutes = a.since.elapsed().as_secs() / 60;
        let last = if a.state.waits() && minutes > 0 { format!("{says} {minutes}′") } else { says.to_string() };
        let (rows, size) = render::fit(&last, 11.5, 9.5, w - 5.0, false);
        out + &words(w / 2.0, h - 5.0, size, "#ffffff", 500, "middle", &rows[0])
    }

    fn window_top(&self, all: &[Win], i: usize, w: f32, h: f32) -> String {
        let win = &all[i];
        let app = app_of(win);
        let strip = STRIP as f32;
        let mut out = String::new();
        // the icon stands in for a window without a picture
        if self.shot(i).is_none() {
            let (x, y) = (w / 2.0, (h - strip) / 2.0);
            let _ = write!(out, r##"<rect width="{w}" height="{h}" fill="#1b1d23"/>"##);
            out += &match &app.icon {
                Some(uri) => format!(r#"<image href="{uri}" x="{}" y="{}" width="36" height="36"/>"#, x - 18.0, y - 18.0),
                None => glyph("app-window", x, y, 32.0, "#ffffff"),
            };
        }
        let _ = write!(out, r#"<rect y="{}" width="{w}" height="{strip}" fill="{}"/>"#, h - strip, app.colour);
        let title = title_of(all, i);
        let (rows, size) = render::fit(&title, 13.5, 11.5, w - 7.0, false);
        out + &words(w / 2.0, h - strip / 2.0 + size * 0.35, size, ink(&app.colour), 700, "middle", &rows[0])
    }

    /// The desk: the sessions of now, and [`Sheet::agents`] keeps them so.
    pub fn desk(agents: Vec<Agent>, by: &str, key: Option<usize>, language: &str) -> Self {
        Self::with(Items::Agents(agents), false, by, key, language)
    }

    #[cfg(test)]
    pub fn of_windows(windows: Vec<Win>, by: &str, key: Option<usize>, language: &str) -> Self {
        Self::with(Items::Windows(windows), false, by, key, language)
    }
}

/// What a window's place is called: its app, and two of one app are told apart by what is in them.
pub(super) fn title_of(all: &[Win], i: usize) -> String {
    let (win, app) = (&all[i], app_of(&all[i]));
    let several = all.iter().filter(|o| stem(&o.exe) == stem(&win.exe)).count() > 1;
    if several { inside(&win.title, &app.name) } else { app.name }
}

/// The strip with a window's name.
const STRIP: usize = 20;

/// What a window is about, without its app's name at the end: "main.rs - Visual Studio Code" is "main.rs".
fn inside(title: &str, app: &str) -> String {
    let title = title.trim();
    for dash in [" - ", " — ", " – ", " | "] {
        if let Some((what, last)) = title.rsplit_once(dash) {
            let (last, app) = (last.to_lowercase(), app.to_lowercase());
            if !what.trim().is_empty() && !app.is_empty() && (last.contains(&app) || app.contains(&last)) {
                return what.trim().to_string();
            }
        }
    }
    if title.is_empty() { app.to_string() } else { title.to_string() }
}

pub(super) fn app_of(win: &Win) -> App {
    let kept = APPS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|a| a.get(&win.path).cloned());
    kept.unwrap_or_else(|| {
        let s = stem(&win.exe);
        let mut letters = s.chars();
        let name = letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or(s);
        App { name, icon: None, colour: "#8a93a3".into() }
    })
}

/// Reads the names and icons not known yet, beside the engine.
pub(super) fn read_apps(mut paths: Vec<String>) {
    paths.sort();
    paths.dedup();
    paths.retain(|p| !p.is_empty() && !APPS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|a| a.contains_key(p)));
    if paths.is_empty() {
        return;
    }
    let n = paths.len() as u64;
    APPS_LEFT.fetch_add(n, Ordering::Relaxed);
    let spawned = std::thread::Builder::new().name("window icons".into()).spawn(move || {
        for path in paths {
            let icon = super::apps::icon(&path);
            let colour = icon.as_deref().and_then(colour_of).unwrap_or_else(|| "#8a93a3".into());
            let s = stem(&path);
            let name = super::apps::friendly_name(&path).filter(|n| !n.trim().is_empty()).unwrap_or(s);
            APPS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(path, App { name: super::apps::key_label(&name), icon, colour });
            APPS_READ.fetch_add(1, Ordering::Relaxed);
            APPS_LEFT.fetch_sub(1, Ordering::Relaxed);
        }
    });
    if spawned.is_err() {
        APPS_LEFT.fetch_sub(n, Ordering::Relaxed);
    }
}

/// Another number when a name and icon was read.
pub(super) fn apps_read() -> u64 {
    APPS_READ.load(Ordering::Relaxed)
}

/// The names and icons of the windows open now, read before a key asks for them: the first opening is then as quick as the next.
pub fn warm() {
    let _ = std::thread::Builder::new().name("window list".into()).spawn(|| {
        wins::warm();
        read_apps(wins::list().into_iter().map(|w| w.path).collect());
    });
}

/// The colour an app is known by: the strongest of its icon's.
pub(super) fn colour_of(uri: &str) -> Option<String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(uri.split_once("base64,")?.1).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    // twelve hues; each pixel counts by how colourful it is
    let mut hues = [([0f32; 3], 0f32); 12];
    let (mut grey, mut greys) = (0f32, 0f32);
    for p in img.pixels().filter(|p| p.0[3] > 128) {
        let c = [p.0[0], p.0[1], p.0[2]].map(f32::from);
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let s = hi - lo;
        grey += (hi + lo) / 2.0;
        greys += 1.0;
        if s < 40.0 {
            continue;
        }
        let hue = if hi == c[0] {
            (c[1] - c[2]) / s
        } else if hi == c[1] {
            2.0 + (c[2] - c[0]) / s
        } else {
            4.0 + (c[0] - c[1]) / s
        };
        let h = &mut hues[((hue.rem_euclid(6.0) * 2.0) as usize).min(11)];
        for (sum, v) in h.0.iter_mut().zip(c) {
            *sum += v * s;
        }
        h.1 += s;
    }
    let best = hues.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    // a grey or black app: a light grey that its name reads on
    if best.1 < greys * 6.0 {
        let g = (grey / greys.max(1.0)).clamp(150.0, 215.0) as u8;
        return Some(format!("#{g:02x}{g:02x}{:02x}", g.saturating_add(8)));
    }
    let c = best.0.map(|v| v / best.1);
    // never so dark that the strip is lost on a black key
    let up = (120.0 / c[0].max(c[1]).max(c[2]).max(1.0)).max(1.0);
    let [r, g, b] = c.map(|v| (v * up).min(255.0) as u8);
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

/// Black or white, whichever reads better on a colour.
pub(super) fn ink(colour: &str) -> &'static str {
    let v = u32::from_str_radix(colour.trim_start_matches('#'), 16).unwrap_or(0);
    let lin = |c: u32| ((c & 255) as f32 / 255.0).powf(2.2);
    if 0.2126 * lin(v >> 16) + 0.7152 * lin(v >> 8) + 0.0722 * lin(v) > 0.19 { "#0c0a08" } else { "#ffffff" }
}

pub(super) fn words(x: f32, y: f32, size: f32, fill: &str, weight: u32, anchor: &str, content: &str) -> String {
    format!(r#"<text x="{x}" y="{y}" font-family="{}" font-weight="{weight}" font-size="{size}" fill="{fill}" text-anchor="{anchor}">{}</text>"#, render::font_family(), render::escape(content))
}

/// One of HubDeck's line icons, its middle at x, y.
pub(super) fn glyph(name: &str, x: f32, y: f32, size: f32, colour: &str) -> String {
    let Some(svg) = render::icon_svg(name) else { return String::new() };
    let body = svg.find('>').and_then(|_| svg.split_once("<svg")).and_then(|(_, r)| r.split_once('>')).map_or("", |(_, r)| r.trim_end().trim_end_matches("</svg>"));
    let (left, up, k) = (x - size / 2.0, y - size / 2.0, size / 24.0);
    format!(r#"<g transform="translate({left} {up}) scale({k})" fill="none" stroke="{colour}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">{body}</g>"#)
}

/// A few centred lines about the middle x, y.
pub(super) fn lines(text: &str, x: f32, y: f32, size: f32, fill: &str, room: f32) -> String {
    let rows = wrap(text, room, 4, |s| render::text_width(s, size));
    let top = y - (rows.len() as f32 - 1.0) * size * 0.6 + size * 0.35;
    rows.iter().enumerate().map(|(i, r)| words(x, top + i as f32 * size * 1.2, size, fill, 600, "middle", r)).collect()
}

/// A text's beginning in up to `most` lines no wider than `room`; a word too long for one is cut.
fn wrap(text: &str, room: f32, most: usize, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    'text: for line in text.lines() {
        let mut row = String::new();
        for word in line.split_whitespace() {
            let longer = if row.is_empty() { word.to_string() } else { format!("{row} {word}") };
            if width(&longer) <= room {
                row = longer;
                continue;
            }
            if !row.is_empty() {
                rows.push(std::mem::take(&mut row));
                if rows.len() == most {
                    break 'text;
                }
            }
            // letter by letter for what is wider than a key
            for c in word.chars() {
                if width(&format!("{row}{c}")) > room && !row.is_empty() {
                    rows.push(std::mem::take(&mut row));
                    if rows.len() == most {
                        break 'text;
                    }
                }
                row.push(c);
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
        if rows.len() >= most {
            break;
        }
    }
    rows.truncate(most);
    rows
}

/// A copied thing's place, without its picture.
fn clip_top(clip: &Clip, w: f32, h: f32) -> String {
    let label = |text: &str, fill: &str| {
        let (rows, size) = render::fit(text, 13.0, 10.5, w - 6.0, false);
        words(w / 2.0, h - 9.0, size, fill, 600, "middle", &rows[0])
    };
    let ground = |c: &str| format!(r#"<rect width="{w}" height="{h}" fill="{c}"/>"#);
    let left = |rows: &[String], size: f32, step: f32, fill: &str, family: &str| {
        rows.iter().enumerate().fold(String::new(), |mut out, (i, r)| {
            let _ = write!(
                out,
                r#"<text x="6" y="{}" xml:space="preserve" font-family="{family}" font-weight="600" font-size="{size}" fill="{fill}">{}</text>"#,
                18.0 + i as f32 * step,
                render::escape(r)
            );
            out
        })
    };
    match &clip.kind {
        Kind::Picture(_) => String::new(),
        Kind::Colour(c) => ground(c) + &label(c, ink(c)),
        Kind::Link(to) => ground("#123a5e") + &glyph("link", w / 2.0, h / 2.0 - 11.0, 30.0, "#9fd4ff") + &label(to, "#ffffff"),
        Kind::Files(name, more) => {
            let name = if *more == 0 { name.clone() } else { format!("{name} +{more}") };
            ground("#3a2f14") + &glyph(if *more == 0 { "file-text" } else { "folder" }, w / 2.0, h / 2.0 - 11.0, 32.0, "#ffd166") + &label(&name, "#ffffff")
        }
        Kind::Code => {
            // every letter of a fixed-width face is 0.6 em wide
            const SIZE: f32 = 12.0;
            ground("#1b2230") + &left(&wrap(&clip.start, w - 9.0, 5, |s| s.chars().count() as f32 * SIZE * 0.6), SIZE, 13.5, "#a6e08a", "Cascadia Mono, Consolas, Menlo, DejaVu Sans Mono, monospace")
        }
        Kind::Text => ground("#f3efe6") + &left(&wrap(&clip.start, w - 11.0, 4, |s| render::text_width(s, 14.5)), 14.5, 16.0, "#1c1812", &render::font_family()),
    }
}

/// A picture over the top `h` rows of a place, cropped to its shape, its points mixed where they fall between.
fn fill(tile: &mut [[u8; 3]], tw: usize, h: usize, from: &[u8], fw: usize, fh: usize) {
    let k = (fw as f32 / tw as f32).min(fh as f32 / h as f32);
    let (left, up) = ((fw as f32 - tw as f32 * k) / 2.0, (fh as f32 - h as f32 * k) / 2.0);
    let px = |x: usize, y: usize, c: usize| f32::from(from[(y.min(fh - 1) * fw + x.min(fw - 1)) * 4 + c]);
    for y in 0..h {
        for x in 0..tw {
            let (sx, sy) = ((left + (x as f32 + 0.5) * k - 0.5).max(0.0), (up + (y as f32 + 0.5) * k - 0.5).max(0.0));
            let (x0, y0, u, v) = (sx as usize, sy as usize, sx.fract(), sy.fract());
            tile[y * tw + x] = std::array::from_fn(|c| {
                let row = |y: usize| px(x0, y, c) * (1.0 - u) + px(x0 + 1, y, c) * u;
                (row(y0) * (1.0 - v) + row(y0 + 1) * v + 0.5) as u8
            });
        }
    }
}

/// The words and icons of place `slot` over its picture.
pub(super) fn over(tile: &mut [[u8; 3]], tw: usize, th: usize, top: &Pixmap, slot: usize) {
    let wide = top.width() as usize;
    for y in 0..th.min(top.height() as usize) {
        for x in 0..tw {
            let p = top.pixels()[y * wide + slot * tw + x];
            if p.alpha() == 0 {
                continue;
            }
            let keep = 255 - u32::from(p.alpha());
            let t = &mut tile[y * tw + x];
            for (c, v) in t.iter_mut().zip([p.red(), p.green(), p.blue()]) {
                *c = (u32::from(v) + u32::from(*c) * keep / 255).min(255) as u8;
            }
        }
    }
}

/// A place onto its key, turned as the deck lies. It goes a little past the key's window on each side, so a panel that
/// sits a pixel off shows no black line.
pub(super) fn lay(panel: &mut Pixmap, tile: &[[u8; 3]], tw: usize, th: usize, (x, y, w, h): (f32, f32, f32, f32), rotation: i32) {
    const PAST: i32 = 3;
    let (x, y, w, h) = (x.round() as i32, y.round() as i32, (w.round() as i32).max(1), (h.round() as i32).max(1));
    let pixels = panel.pixels_mut();
    for py in (y - PAST).max(0)..(y + h + PAST).min(PANEL_H as i32) {
        for px in (x - PAST).max(0)..(x + w + PAST).min(PANEL_W as i32) {
            let (kx, ky) = ((px - x).clamp(0, w - 1) as usize, (py - y).clamp(0, h - 1) as usize);
            // where on the upright place this point of the key is
            let (kw, kh) = (w as usize, h as usize);
            let (u, v, uw, vh) = match rotation {
                90 => (ky, kw - 1 - kx, kh, kw),
                180 => (kw - 1 - kx, kh - 1 - ky, kw, kh),
                270 => (kh - 1 - ky, kx, kh, kw),
                _ => (kx, ky, kw, kh),
            };
            let [r, g, b] = tile[(v * th / vh) * tw + u * tw / uw];
            if let Some(c) = PremultipliedColorU8::from_rgba(r, g, b, 255) {
                pixels[(py * PANEL_W as i32 + px) as usize] = c;
            }
        }
    }
}

/// What a press on a window came to, said by the thread that asked the system.
#[derive(Default, Clone)]
pub struct Answer(Arc<Mutex<Option<bool>>>, Arc<AtomicBool>);

impl Answer {
    pub fn take(&self) -> Option<bool> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    /// There was no such window any more.
    pub fn gone(&self) -> bool {
        self.1.load(Ordering::Relaxed)
    }

    pub(super) fn say(&self, done: bool) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(done);
    }
}

/// Brings the window forward on a thread of its own: it may take a third of a second.
pub fn bring(win: Win) -> Answer {
    let answer = Answer::default();
    let tell = answer.clone();
    let _ = std::thread::Builder::new().name("window to front".into()).spawn(move || {
        // macOS and Linux open the program again
        tell.1.store(win.id != 0 && !wins::alive(win.id), Ordering::Relaxed);
        let done = !tell.gone() && wins::choose(&win);
        *tell.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(done);
    });
    answer
}

/// Brings the window `find` picks forward once it is there: a file just opened gets its window some time later. Nothing is
/// said when none comes within a few seconds.
pub fn bring_soon(find: impl Fn(&[Win]) -> Option<Win> + Send + 'static) -> Answer {
    let answer = Answer::default();
    let tell = answer.clone();
    let _ = std::thread::Builder::new().name("window to front".into()).spawn(move || {
        let from = Instant::now();
        let mut came = true;
        while from.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(200));
            if let Some(win) = find(&wins::list()) {
                came = wins::choose(&win);
                break;
            }
        }
        *tell.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(came);
    });
    answer
}

/// Puts the copied thing back and pastes it where he types, on a thread of its own: the deck never waits for another
/// program that holds the clipboard.
pub fn paste(id: u64) -> Answer {
    let answer = Answer::default();
    let tell = answer.clone();
    let _ = std::thread::Builder::new().name("paste".into()).spawn(move || {
        if let Err(e) = clips::put_back(id) {
            log::warn!("clipboard: {e}");
            tell.say(false);
            return;
        }
        let keys = if cfg!(target_os = "macos") { "Cmd+V" } else { "Ctrl+V" };
        let key = super::profile::Binding { action: "core.hotkey".into(), params: serde_json::json!({"keys": keys}), look: Default::default(), accel: false, look_on: None, swap_turns: false };
        if let Err(e) = super::exec::Executor::default().run(&key, super::exec::InputEvent::Press(true)) {
            log::warn!("paste: {e}");
        }
    });
    answer
}

/// Whether some profile has this action (the clipboard's is listened to only then), on a control or in a step of one.
pub fn wanted<'a>(action: &str, mut profiles: impl Iterator<Item = &'a super::profile::Profile>) -> bool {
    fn within(v: &Value, action: &str) -> bool {
        match v {
            Value::Array(a) => a.iter().any(|v| within(v, action)),
            Value::Object(o) => o.get("action").and_then(Value::as_str) == Some(action) || o.values().any(|v| within(v, action)),
            _ => false,
        }
    }
    profiles.any(|p| p.controls.values().any(|b| b.action == action || within(&b.params, action)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn win(id: isize, exe: &str, title: &str) -> Win {
        Win { id, exe: exe.into(), path: format!("C:\\none\\{exe}"), title: title.into(), minimised: false }
    }

    fn many(n: usize) -> Vec<Win> {
        (0..n).map(|i| win(i as isize + 1, "a.exe", &format!("window {i}"))).collect()
    }

    fn picked(s: &mut Sheet, key: usize) -> isize {
        assert_eq!(s.press(key), Pick::Nothing, "a window is picked when the key comes up");
        match s.release(key) {
            Pick::Window(w) => w.id,
            other => panic!("key {key}: {other:?}"),
        }
    }

    #[test]
    fn the_dial_goes_through_all_of_them_and_stops_at_the_ends() {
        let mut s = Sheet::of_windows(many(37), "dial", None, "en");
        assert_eq!((picked(&mut s, 0), picked(&mut s, 14)), (1, 15));
        assert!(!s.turn(-1));
        assert!(s.turn(1));
        assert_eq!((picked(&mut s, 0), picked(&mut s, 14)), (16, 30));
        assert!(s.dial().contains("16–30") && s.dial().contains("of 37"));
        assert!(s.turn(1) && !s.turn(1));
        assert_eq!(picked(&mut s, 6), 37);
        assert_eq!(s.press(7), Pick::Nothing);
        assert!(s.turn(-1) && s.turn(-1) && !s.turn(-1));
        // as many as fit: no second page
        let mut full = Sheet::of_windows(many(15), "dial", None, "pl");
        assert!(!full.turn(1) && full.dial().contains("z 15"));
    }

    #[test]
    fn the_key_that_opened_it_closes_it_and_the_others_keep_all_the_windows() {
        let mut s = Sheet::of_windows(many(20), "keys.4", Some(4), "en");
        assert_eq!(s.press(4), Pick::Close);
        assert_eq!((picked(&mut s, 3), picked(&mut s, 5), picked(&mut s, 14)), (4, 5, 14));
        assert!(s.turn(1));
        assert_eq!((picked(&mut s, 0), picked(&mut s, 6)), (15, 20));
    }

    #[test]
    fn a_session_that_ends_leaves_its_place_and_the_others_stay() {
        let agent = |id: &str| Agent { id: id.into(), project: id.into(), state: State::Working, since: Instant::now() };
        let mut s = Sheet::desk(vec![agent("one"), Agent { id: String::new(), project: String::new(), state: State::Ready, since: Instant::now() }, agent("three")], "keys.14", Some(14), "en");
        assert_eq!((s.press(0), s.press(1), s.press(2)), (Pick::Agent("one".into()), Pick::Nothing, Pick::Agent("three".into())));
        assert!(s.dial().contains("working: 2"), "an empty place is nobody");
    }

    #[test]
    fn a_held_key_is_a_look_and_no_press() {
        let mut s = Sheet::of_windows(many(20), "keys.4", Some(4), "en");
        assert_eq!(s.release(4), Pick::Nothing, "the key that opened it comes up over the sheet");
        s.press(0);
        let now = Instant::now();
        assert!(!s.look(now, true) && s.looked_at().is_none(), "not yet");
        assert_eq!(s.look(now + peek::AFTER, true), peek::possible());
        if peek::possible() {
            assert!(!s.look(now + peek::AFTER * 2, true), "once");
            assert_eq!(s.looked_at().map(|(k, name, _)| (k, name)), Some((0, "window 0".into())));
            assert!(s.dial().contains("let go"));
            assert!(!s.turn(1), "the windows stay under the finger");
            assert!(!s.forgotten(now + Duration::from_secs(60)) && s.forgotten(now + Duration::from_secs(130)));
            assert_eq!(s.press(1), Pick::Nothing, "a second finger");
            assert_eq!(s.release(1), Pick::Nothing);
            assert_eq!(s.release(0), Pick::Nothing, "let go: nothing is brought forward");
            assert!(s.looked_at().is_none());
        }
        assert_eq!(picked(&mut s, 0), 1, "and a short press is one again");
    }

    #[test]
    fn the_desk_shows_every_session_and_stays() {
        let (mut fleet, now) = (Fleet::default(), Instant::now());
        let hook = |id: &str, hook: &str| json!({"session": id, "hook": hook, "cwd": format!("C:\\w\\{id}")});
        for id in ["one", "two", "three"] {
            fleet.report(&hook(id, "UserPromptSubmit"), now);
        }
        let mut s = Sheet::desk(agents_of(&fleet), "keys.14", Some(14), "pl");
        assert!(s.dial().contains("Nic nie czeka") && s.dial().contains("pracuje: 3"));
        assert_eq!(s.press(1), Pick::Agent("two".into()));
        let before = s.beat() / 1_000_000;
        fleet.report(&hook("two", "Stop"), now);
        s.agents(agents_of(&fleet));
        assert!(s.beat() / 1_000_000 == before + 1 && s.dial().contains("Czeka: 1"));
        s.agents(agents_of(&fleet));
        assert_eq!(s.beat() / 1_000_000, before + 1, "nothing new");
        // one ends: its place stays empty, the others do not move under his finger
        fleet.report(&hook("one", "SessionEnd"), now);
        s.agents(agents_of(&fleet));
        assert_eq!((s.press(0), s.press(1)), (Pick::Nothing, Pick::Agent("two".into())));
        assert!(!s.forgotten(now + Duration::from_secs(3600)) && s.press(14) == Pick::Close);
    }

    #[test]
    fn a_turned_deck_is_read_as_one_looks_at_it() {
        assert_eq!(seats(0), std::array::from_fn(|i| i));
        assert_eq!(seats(180), std::array::from_fn(|i| 14 - i));
        // pictures turned by a quarter to the right: what is right on the module is up for him
        let by = seats(90);
        assert_eq!((by[0], by[1], by[2], by[3], by[14]), (4, 9, 14, 3, 10));
        let by = seats(270);
        assert_eq!((by[0], by[1], by[2], by[3], by[14]), (10, 5, 0, 11, 4));
        for r in [0, 90, 180, 270] {
            let mut all = seats(r);
            all.sort_unstable();
            assert_eq!(all, std::array::from_fn(|i| i), "{r}");
        }
    }

    #[test]
    fn apps_kept_off_never_show_and_chosen_ones_alone_when_asked() {
        let all = || vec![win(1, "chrome.exe", "a"), win(2, "KeePass.exe", "b"), win(3, "Code.exe", "c")];
        let ids = |p: Value| let_in(all(), &p).iter().map(|w| w.id).collect::<Vec<_>>();
        assert_eq!(ids(json!({})), [1, 2, 3]);
        assert_eq!(ids(json!({"never": ["keepass.exe"]})), [1, 3]);
        assert_eq!(ids(json!({"never": "C:\\Apps\\KeePass.EXE, code"})), [1]);
        assert_eq!(ids(json!({"show": "chosen", "apps": ["chrome", "KeePass"], "never": ["keepass.exe"]})), [1], "kept off counts for more");
        assert_eq!(ids(json!({"show": "all", "apps": ["chrome"]})), [1, 2, 3], "the list waits until it is asked for");
        assert!(ids(json!({"show": "chosen"})).is_empty());
    }

    #[test]
    fn windows_of_one_app_are_told_apart_by_their_titles() {
        assert_eq!(inside("main.rs - Visual Studio Code", "Visual Studio Code"), "main.rs");
        assert_eq!(inside("Inbox — Mozilla Firefox", "Firefox"), "Inbox");
        assert_eq!(inside("a - b", "Chrome"), "a - b");
        assert_eq!(inside(" ", "Chrome"), "Chrome");
        assert_eq!(stem("C:\\x\\Google Chrome.EXE"), "google chrome");
    }

    #[test]
    fn it_closes_by_itself_when_left_alone() {
        let mut s = Sheet::of_windows(many(3), "keys.0", Some(0), "en");
        let now = Instant::now();
        assert!(!s.forgotten(now + Duration::from_secs(20)));
        assert!(s.forgotten(now + Duration::from_secs(31)));
        s.touched = now + Duration::from_secs(25);
        assert!(!s.forgotten(now + Duration::from_secs(31)));
    }

    #[test]
    fn the_clipboard_is_listened_to_only_for_its_action() {
        let profile = |controls: Value| -> super::super::profile::Profile { serde_json::from_value(json!({"id": "p", "name": "p", "controls": controls})).unwrap() };
        let wants = |p: Value| wanted(CLIPBOARD, [profile(p)].iter());
        assert!(!wants(json!({"keys.0": {"action": "core.windows"}})));
        assert!(wants(json!({"keys.0": {"action": "core.clipboard"}})));
        assert!(wants(json!({"keys.0:hold": {"action": "core.multi", "params": {"steps": [{"action": "core.clipboard"}]}}})));
        assert!(!wants(json!({"keys.0": {"action": "core.text", "params": {"text": "core.clipboard"}}})));
    }

    #[test]
    fn a_text_is_broken_where_it_can_be() {
        let w = |s: &str| s.chars().count() as f32;
        assert_eq!(wrap("one two three", 7.0, 4, w), ["one two", "three"]);
        assert_eq!(wrap("abcdefghij kl", 4.0, 2, w), ["abcd", "efgh"]);
        assert_eq!(wrap("a\nb\nc", 9.0, 2, w), ["a", "b"]);
        assert!(wrap("", 9.0, 2, w).is_empty());
    }

    #[test]
    fn a_place_lands_on_its_key_the_right_way_up() {
        // red above, blue below
        for (rotation, tw, th) in [(0, 79, 75), (90, 75, 79), (180, 79, 75), (270, 75, 79)] {
            let tile: Vec<[u8; 3]> = (0..tw * th).map(|i| if i / tw < th / 2 { [255, 0, 0] } else { [0, 0, 255] }).collect();
            let mut p = Pixmap::new(PANEL_W, PANEL_H).unwrap();
            lay(&mut p, &tile, tw, th, PanelGeometry::default().key_rect(7), rotation);
            let at = |x: i32, y: i32| p.pixel((239 + x) as u32, (136 + y) as u32).unwrap();
            // the way up of a picture turned to the right by 90 is to the right
            let (ux, uy) = match rotation {
                90 => (25, 0),
                180 => (0, 25),
                270 => (-25, 0),
                _ => (0, -25),
            };
            assert_eq!((at(ux, uy).red(), at(-ux, -uy).blue()), (255, 255), "{rotation}");
        }
    }

    /// Pictures of the sheets to look at, made of this test's own windows and texts:
    /// `cargo test -p hubdeck --lib sheet_pictures -- --ignored --nocapture`, then `logs/sheets/`.
    #[test]
    #[ignore]
    fn sheet_pictures() {
        let _one = clips::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../logs/sheets");
        std::fs::create_dir_all(&dir).unwrap();
        let renderer = Renderer::default();
        let save = |s: &mut Sheet, rotation: i32, name: &str| {
            let mut p = Pixmap::new(PANEL_W, PANEL_H).unwrap();
            p.fill(resvg::tiny_skia::Color::BLACK);
            s.sign();
            let first = Instant::now();
            s.paint(&renderer, &mut p, &PanelGeometry::default(), rotation);
            let (first, again) = (first.elapsed(), Instant::now());
            for _ in 0..20 {
                s.paint(&renderer, &mut p, &PanelGeometry::default(), rotation);
            }
            let jpeg = render::encode_panel(&p, &PanelGeometry::default(), render::KEY_QUALITY).unwrap();
            eprintln!("{name}: first {:.1} ms, then {:.2} ms, {} KB", first.as_secs_f64() * 1e3, again.elapsed().as_secs_f64() * 50.0, jpeg.len() / 1024);
            p.save_png(dir.join(format!("{name}.png"))).unwrap();
            renderer.pixmap(&render::dial_body_svg(&s.dial(), rotation)).unwrap().save_png(dir.join(format!("{name}-dial.png"))).unwrap();
        };
        clips::forget();
        let photo = image::RgbaImage::from_fn(640, 480, |x, y| {
            let d = ((x as f32 - 420.0).hypot(y as f32 - 170.0) / 90.0).min(1.0);
            if d < 1.0 {
                image::Rgba([255, 214, 120, 255])
            } else if y > 330 {
                image::Rgba([24, 20, 48, 255])
            } else {
                image::Rgba([40, 70 + (y / 4) as u8, 150, 255])
            }
        });
        clips::tests::copied(&[
            "Zamów kawę",
            "FV 12/2026",
            "#19c79a",
            "Jan Nowak",
            "https://youtu.be/orion",
            "fn main() {\n    run();\n}",
            "4 812,50 zł",
            "Dzięki, widzimy się o 15:30!",
            "日本語のテキストをコピー",
        ]);
        clips::tests::copied_picture(&photo);
        clips::tests::copied(&["#e0662a", "https://docs.rs/wgpu/latest", "npm run build", "ul. Kwiatowa 14, 30-001 Kraków"]);
        let clip = |key| Sheet::open(CLIPBOARD, &json!({}), "keys.14", key, "pl");
        save(&mut clip(Some(14)), 0, "clipboard");
        save(&mut clip(Some(14)), 90, "clipboard-turned");
        clips::forget();
        save(&mut clip(None), 0, "clipboard-empty");
        // programs every Windows has, for their real icons; no window of anybody's
        let root = std::env::var("WINDIR").unwrap_or_default();
        let have = [
            ("explorer.exe", "Downloads"),
            ("notepad.exe", "list.txt - Notepad"),
            ("regedit.exe", "Registry"),
            ("System32\\mspaint.exe", "map.png - Paint"),
            ("System32\\cmd.exe", "build"),
            ("System32\\cmd.exe", "server"),
            ("System32\\charmap.exe", "Characters"),
            ("System32\\mstsc.exe", "Office"),
        ];
        let wins: Vec<Win> = have
            .iter()
            .cycle()
            .take(20)
            .enumerate()
            .map(|(i, (p, t))| Win { id: i as isize + 1, exe: p.rsplit('\\').next().unwrap().into(), path: format!("{root}\\{p}"), title: (*t).into(), minimised: false })
            .collect();
        let mut s = Sheet::of_windows(wins, "keys.14", Some(14), "en");
        std::thread::sleep(Duration::from_secs(3));
        save(&mut s, 0, "windows-names");
        s.turn(1);
        save(&mut s, 0, "windows-names-2");
        #[cfg(windows)]
        {
            let made = own::windows();
            let mine: Vec<Win> = wins::everything().into_iter().filter(|w| made.contains(&w.id)).collect();
            assert_eq!(mine.len(), made.len());
            let mut s = Sheet::with(Items::Windows(mine), true, "dial", None, "en");
            std::thread::sleep(Duration::from_secs(2));
            save(&mut s, 0, "windows-live");
            let (from, at) = (s.shots.as_ref().unwrap().version(), Instant::now());
            std::thread::sleep(Duration::from_secs(4));
            let rate = (s.shots.as_ref().unwrap().version() - from) as f32 / at.elapsed().as_secs_f32();
            eprintln!("a window that changes ten times a second: {rate:.1} new pictures a second");
            assert!(rate > 3.0, "the pictures are alive");
            save(&mut s, 0, "windows-live-later");
        }
    }

    /// Windows of this test's own, off every screen. The system paints none there, so each is given its picture
    /// (a layered window); the second one gets another every tenth of a second.
    /// `cargo test -p hubdeck a_look_is_drawn -- --ignored`: our own test window looked at, far off the screens, read back.
    #[test]
    #[ignore = "needs a desktop"]
    #[cfg(windows)]
    fn a_look_is_drawn() {
        let of = |id: isize| Win { id, ..Win::default() };
        let all = own::windows();
        let peek = Peek::show(&of(all[1]), "#ff8040", true);
        std::thread::sleep(Duration::from_millis(400));
        let (w, h, px) = wins::corner(windows::core::w!("HubDeckWindowPeek")).expect("a picture");
        let _ = std::fs::create_dir_all("../../logs/peek");
        image::save_buffer("../../logs/peek/corner.png", &px, w, h, image::ColorType::Rgba8).unwrap();
        // the window's lines of text and its ground, not black
        let count = |f: fn(&[u8; 4]) -> bool| px.as_chunks::<4>().0.iter().filter(|p| f(p)).count();
        assert!(count(|p| p[0] > 200) > 1000 && count(|p| p[..3] == [0; 3]) < px.len() / 40, "the window is to be seen");
        drop(peek);
        std::thread::sleep(Duration::from_millis(300));
        assert!(wins::corner(windows::core::w!("HubDeckWindowPeek")).is_none(), "and gone");
    }

    #[cfg(windows)]
    mod own {
        use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
        use windows::Win32::Graphics::Gdi::{AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject};
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::w;

        const W: i32 = 1100;
        const H: i32 = 700;

        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            // SAFETY: a test window's own message.
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }

        /// Lines of "text" on a coloured ground, `t` lines down.
        fn give(hwnd: HWND, n: usize, t: usize) {
            // SAFETY: GDI objects of this call, let go at its end; the bitmap's bits are W x H x 4 bytes.
            unsafe {
                let dc = CreateCompatibleDC(None);
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: W, biHeight: -H, biPlanes: 1, biBitCount: 32, ..Default::default() },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
                let old = SelectObject(dc, bitmap.into());
                let px = std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), (W * H) as usize);
                for (i, p) in px.iter_mut().enumerate() {
                    let (x, y) = (i % W as usize, i / W as usize);
                    let row = y / 50 + t;
                    let ink = y % 50 > 14 && y % 50 < 36 && x > 40 && x < 200 + (row * 137 + n * 90) % 500;
                    *p = if ink { [90 + (row % 12 * 12) as u8, 120 + n as u8 * 20, 240, 255] } else { [70, 40, 30 + n as u8 * 30, 255] };
                }
                let (size, zero) = (SIZE { cx: W, cy: H }, POINT::default());
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: 1, ..Default::default() };
                UpdateLayeredWindow(hwnd, None, None, Some(&size), Some(dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA).unwrap();
                SelectObject(dc, old);
                let _ = DeleteObject(bitmap.into());
                let _ = DeleteDC(dc);
            }
        }

        /// The last one is minimised.
        pub fn windows() -> Vec<isize> {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                // SAFETY: windows of this thread, gone with it.
                unsafe {
                    let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("HubDeckSheetTest"), ..Default::default() };
                    RegisterClassW(&class);
                    let mut made = Vec::new();
                    for n in 0..5 {
                        let title = windows::core::HSTRING::from(format!("Test window {}", n + 1));
                        let h = CreateWindowExW(
                            WS_EX_NOACTIVATE | WS_EX_APPWINDOW | WS_EX_LAYERED,
                            class.lpszClassName,
                            &title,
                            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
                            -20000,
                            -20000,
                            W,
                            H,
                            None,
                            None,
                            None,
                            None,
                        )
                        .unwrap();
                        give(h, n, 0);
                        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                        made.push(h);
                    }
                    let mut msg = MSG::default();
                    let mut tx = Some(tx);
                    for t in 0..usize::MAX {
                        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                            DispatchMessageW(&msg);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        give(made[1], 1, t);
                        if t == 5 {
                            let _ = ShowWindow(made[4], SW_SHOWMINNOACTIVE);
                            let _ = tx.take().unwrap().send(made.iter().map(|h| h.0 as isize).collect());
                        }
                    }
                }
            });
            rx.recv().unwrap()
        }
    }
}
