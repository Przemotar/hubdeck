//! The key says what is going on (owner's pick, 2026-12-25): a light runs round the key of a program
//! that takes its time to open, until its window is there; a second press meanwhile opens nothing twice. When something did
//! not work, the dial says why for a moment, beside the red corner the key has had since October.
//!
//! What never lies: the short green light comes only when the window was seen. A program that hides beside the clock and has
//! no window gets none; its light goes out once the program is done working. A program that opens within half a second shows
//! nothing at all.

use std::time::{Duration, Instant};

use super::actions::param_str;
use super::profile::Binding;
use super::sheet::Words;
use super::wins::Win;
use super::{Worker, control_id, faces, images, installed, leds, sheet, wins};

/// Opened within this, a program needs no light.
const SHOWS_AFTER: Duration = Duration::from_millis(500);
/// How long the dial says what opens; the key goes on saying it.
const DIAL_FOR: Duration = Duration::from_millis(2500);
/// The green light when the window came.
const CAME_FOR: Duration = Duration::from_millis(700);
/// How long the dial says why something did not work.
const TROUBLE_FOR: Duration = Duration::from_secs(4);
/// A service answers this late at most to a key pressed: its trouble is that key's.
const LATE: Duration = Duration::from_secs(8);
/// Once round the key.
const ROUND: f32 = 1.35;
pub const GREEN: [f32; 3] = [143.0, 224.0, 138.0];
const RED: &str = "#ff6b5e";

/// A key whose program opens.
struct One {
    /// `profile|control`, as the red corner's.
    place: String,
    target: String,
    since: Instant,
    came: Option<Instant>,
    tone: [f32; 3],
    icon: String,
    name: String,
}

impl One {
    fn runs(&self, now: Instant) -> bool {
        self.came.is_none() && now.saturating_duration_since(self.since) >= SHOWS_AFTER
    }
}

struct Trouble {
    name: String,
    icon: String,
    why: String,
    at: Instant,
}

#[derive(Default)]
pub struct Openings {
    list: Vec<One>,
    trouble: Option<Trouble>,
    /// The key pressed last, what it does and when: a service that fails says so later, by its own name.
    pressed: Option<(String, Binding, Instant)>,
    /// The dial was one of these at the last look.
    on_dial: bool,
}

impl Openings {
    /// A press on a key that opens `target`. False: it is opening already.
    fn begin(&mut self, one: One) -> bool {
        if self.list.iter().any(|o| o.came.is_none() && o.place == one.place && o.target == one.target) {
            return false;
        }
        self.list.retain(|o| o.place != one.place);
        self.list.push(one);
        true
    }

    /// It is over: its window came, or it did not. The green light is for one whose light he saw.
    fn end(&mut self, place: &str, target: &str, came: bool, now: Instant) {
        if let Some(o) = self.list.iter_mut().find(|o| o.came.is_none() && o.place == place && o.target == target) {
            if came && o.runs(now) {
                o.came = Some(now);
            } else {
                self.list.retain(|o| o.place != place || o.came.is_some());
            }
        }
    }

    /// What is over goes. True while something moves on a key.
    fn tick(&mut self, now: Instant) -> bool {
        self.list.retain(|o| o.came.is_none_or(|at| now.saturating_duration_since(at) < CAME_FOR));
        self.trouble.take_if(|t| now.saturating_duration_since(t.at) >= TROUBLE_FOR);
        self.list.iter().any(|o| o.came.is_some() || o.runs(now))
    }

    fn said(&self, now: Instant) -> Option<&One> {
        self.list.iter().rfind(|o| o.runs(now) && now.saturating_duration_since(o.since) < SHOWS_AFTER + DIAL_FOR)
    }
}

/// A light at a key's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge {
    /// Its head is at this share of the way round.
    Runs(f32),
    /// The way round is lit up to here.
    Filled(f32),
    /// All of it, this strong.
    Whole(f32),
}

impl Edge {
    /// How bright the light is at `at` of the way round, 0..=1.
    fn at(self, at: f32) -> f32 {
        const TAIL: f32 = 0.42;
        match self {
            Edge::Runs(head) => {
                let behind = (head - at).rem_euclid(1.0);
                let tail = if behind < TAIL { (1.0 - behind / TAIL).powf(1.5) } else { 0.0 };
                // the head is round, not cut off; the way it goes is faintly there
                let front = ((behind - 0.975) / 0.025).max(0.0);
                tail.max(front).max(0.14)
            }
            Edge::Filled(to) => {
                if to >= 1.0 {
                    1.0
                } else {
                    ((to - at) / 0.012 + 0.5).clamp(0.0, 1.0).max(0.14)
                }
            }
            Edge::Whole(k) => k,
        }
    }
}

/// How far round a rectangle a point lies, from its top left corner to the right, 0..1. `u`, `v`: from the middle, -1..=1.
fn round(u: f32, v: f32) -> f32 {
    let (a, b) = (u.abs().max(1e-4), v.abs().max(1e-4));
    let side = if b >= a {
        if v < 0.0 { (u / b + 1.0) / 2.0 } else { 2.0 + (1.0 - u / b) / 2.0 }
    } else if u > 0.0 {
        1.0 + (v / a + 1.0) / 2.0
    } else {
        3.0 + (1.0 - v / a) / 2.0
    };
    (side / 4.0).rem_euclid(1.0)
}

/// Lays a light over a key of the panel's picture: a line along the key's round edge and a soft glow inside it. `turned`: how
/// the deck lies, so that the way round begins at the corner that is top left for him.
pub fn paint(px: &mut [u8], width: usize, (x, y, w, h): (f32, f32, f32, f32), light: Edge, tone: [f32; 3], turned: i32) {
    const CORNER: f32 = 11.0;
    const LINE: f32 = 3.4;
    const GLOW: f32 = 11.0;
    let height = px.len() / 4 / width.max(1);
    let (x1, y1) = (((x + w).ceil().max(0.0) as usize).min(width), ((y + h).ceil().max(0.0) as usize).min(height));
    let from = turned.rem_euclid(360) as f32 / 360.0;
    for row in y.floor().max(0.0) as usize..y1 {
        for col in x.floor().max(0.0) as usize..x1 {
            let (dx, dy) = (col as f32 + 0.5 - x - w / 2.0, row as f32 + 0.5 - y - h / 2.0);
            // how deep inside the round rectangle
            let (qx, qy) = (dx.abs() - w / 2.0 + CORNER, dy.abs() - h / 2.0 + CORNER);
            let deep = CORNER - (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0));
            if deep <= 0.0 || deep >= LINE + GLOW {
                continue;
            }
            let k = light.at((round(dx / (w / 2.0), dy / (h / 2.0)) - from).rem_euclid(1.0));
            let line = deep.min(1.0) * (LINE + 0.5 - deep).clamp(0.0, 1.0);
            let glow = (1.0 - (deep - LINE).max(0.0) / GLOW).powi(2) * 0.42 * deep.min(1.0);
            let a = (k * line.max(glow)).clamp(0.0, 1.0);
            // the brightest of it is nearly white, as a light is
            let white = (k - 0.75).max(0.0) * 1.6 * line;
            let at = (row * width + col) * 4;
            for (v, tone) in px[at..at + 3].iter_mut().zip(tone) {
                let to = tone + (255.0 - tone) * white;
                *v = (f32::from(*v) + (to - f32::from(*v)) * a) as u8;
            }
        }
    }
}

/// What a walk says of the next programs to open, for a test copy opens none: how long it takes, and how it ends.
static REHEARSED: std::sync::Mutex<Option<Rehearsal>> = std::sync::Mutex::new(None);

#[derive(Debug, Clone)]
pub struct Rehearsal {
    pub ms: u64,
    pub came: bool,
    pub error: Option<String>,
}

/// `POST /api/test/opening`.
pub fn rehearse(r: Option<Rehearsal>) {
    *REHEARSED.lock().unwrap_or_else(|e| e.into_inner()) = r;
}

pub fn rehearsed() -> bool {
    REHEARSED.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// What the keys and the dial say of it now, for a walk.
static SEEN: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);

pub fn seen() -> serde_json::Value {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or(serde_json::Value::Null)
}

/// What a key opens, as far as it is known before it opened.
#[derive(Debug, Clone, Default, PartialEq)]
struct Family {
    /// The program's file, in small letters; empty: not known (a page, a document, a link).
    file: String,
    /// The folder of its own that it runs from: starters and helpers beside it are its, too.
    dir: String,
    game: bool,
}

impl Family {
    fn of(action: &str, params: &serde_json::Value) -> Self {
        if action == "core.game" {
            let target = param_str(params, "game").trim();
            let dir = installed::cached_items().into_iter().find(|i| i.target.eq_ignore_ascii_case(target)).map(|i| i.dir.to_lowercase()).unwrap_or_default();
            return Self { file: String::new(), dir, game: true };
        }
        let target = param_str(params, "target").trim().trim_matches('"');
        let moved = super::apps::moved(target);
        let target = moved.as_deref().unwrap_or(target);
        let program = |t: &str| t.contains(['\\', '/']) && [".exe", ".app"].iter().any(|e| t.to_lowercase().ends_with(e)) && !t.contains("://");
        let file = if program(target) {
            Some(target.to_string())
        } else {
            let items = installed::cached_items();
            items
                .iter()
                .find(|i| i.target.eq_ignore_ascii_case(target))
                .cloned()
                .or_else(|| (!target.contains(['\\', '/', ':'])).then(|| installed::item_named(target)).flatten())
                .map(|i| i.exe)
                .filter(|e| program(e))
        };
        file.map(|f| Self::at(&f)).unwrap_or_default()
    }

    fn at(file: &str) -> Self {
        let file = file.to_lowercase();
        // on a Mac the program is the folder; the Explorer and small programs of Windows live among all the others
        let dir = if file.ends_with(".app") { file.clone() } else { file.rsplit_once(['\\', '/']).map(|(d, _)| d.to_string()).unwrap_or_default() };
        let shared = ["windows", "system32", "syswow64", "program files", "program files (x86)", "desktop", "downloads", "bin", "tools", "programs", "applications"];
        let own = dir.rsplit(['\\', '/']).next().is_some_and(|last| !shared.contains(&last) && !last.ends_with(':'));
        Self { file, dir: if own { dir } else { String::new() }, game: false }
    }

    fn known(&self) -> bool {
        !self.file.is_empty() || !self.dir.is_empty()
    }

    fn has(&self, path: &str) -> bool {
        let path = path.to_lowercase();
        !self.file.is_empty() && path == self.file || !self.dir.is_empty() && path.strip_prefix(&self.dir).is_some_and(|rest| rest.is_empty() || rest.starts_with(['\\', '/']))
    }
}

/// The windows there are, and the one in front.
#[derive(Debug, Clone, Default, PartialEq)]
struct View {
    front: Option<Win>,
    all: Vec<Win>,
}

impl View {
    fn now() -> Self {
        let all = wins::everything();
        Self { front: wins::in_front(&all), all }
    }

    fn has(&self, w: &Win) -> bool {
        self.all.iter().any(|o| o.id == w.id && o.path == w.path && (w.id != 0 || o.title == w.title))
    }
}

/// Whether the window he waits for is there. A program that was in front already has only been asked once more.
fn came(family: &Family, before: &View, now: &View) -> bool {
    let changed = now.front != before.front;
    let new = |w: &&Win| !before.has(w);
    if family.known() {
        let ours = |w: &Win| family.has(&w.path);
        // a starter gives way to a program elsewhere: its new window in front is the one
        return now.front.as_ref().is_some_and(ours) || now.all.iter().filter(new).any(ours) || !family.game && changed && now.front.as_ref().filter(new).is_some();
    }
    // a game whose folder is not known: its store's own windows come first, so only what takes the front counts
    if family.game {
        return changed && now.front.as_ref().filter(new).is_some();
    }
    changed && now.front.is_some() || now.all.iter().any(|w| new(&w))
}

/// How long nothing may happen before the light goes out: a program that works on goes on being waited for.
fn patience(family: &Family) -> Duration {
    Duration::from_secs(match family {
        f if f.game => 30,
        f if f.known() => 4,
        _ => 6,
    })
}
/// And in the end it is enough.
const ENOUGH: Duration = Duration::from_secs(75);
/// A program that took this much of the processor in a second is at work.
const WORKS_MS: u64 = 40;

/// Waits for the window. True: it came. On a thread of its own.
fn watch(family: &Family, before: &View) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let began = Instant::now();
    let (mut busy, mut looked, mut spent) = (began, began, 0u64);
    let mut system = System::new();
    loop {
        if came(family, before, &View::now()) {
            return true;
        }
        let now = Instant::now();
        if now - busy > patience(family) || now - began > ENOUGH {
            return false;
        }
        if family.known() && now - looked >= Duration::from_secs(1) {
            looked = now;
            system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu().with_exe(UpdateKind::OnlyIfNotSet));
            let all: u64 = system.processes().values().filter(|p| p.exe().is_some_and(|e| family.has(&e.to_string_lossy()))).map(|p| p.accumulated_cpu_time()).sum();
            if all >= spent + WORKS_MS {
                busy = now;
            }
            spent = all;
        }
        std::thread::sleep(Duration::from_millis(if now - began < Duration::from_secs(4) { 100 } else { 250 }));
    }
}

/// Opens it and waits for its window; `tell` hears how it opened, then whether the window came.
pub fn run(action: &str, params: &serde_json::Value, tell: impl Fn(Result<(), String>)) -> bool {
    let rehearsal = REHEARSED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(r) = rehearsal {
        std::thread::sleep(Duration::from_millis(r.ms));
        let good = r.error.is_none();
        tell(r.error.map_or(Ok(()), Err));
        return good && r.came;
    }
    let before = View::now();
    match super::exec::open(action, params) {
        Ok(there) => {
            tell(Ok(()));
            there || watch(&Family::of(action, params), &before)
        }
        Err(e) => {
            tell(Err(e));
            false
        }
    }
}

/// Why it did not work, in a few words for the dial; the window has the whole message.
pub fn why(message: &str, words: Words) -> String {
    let low = message.to_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| low.contains(w));
    let system = |codes: &[u32]| codes.iter().any(|c| crate::system::says(*c).is_some_and(|m| message.contains(&m)));
    if has(&["not saved: "]) {
        words.pick("The clip is not saved", "Klip się nie zapisał", "クリップは保存されていません").into()
    } else if has(&["no open window", "no window in front"]) {
        words.pick("Its window is not there", "Nie ma tego okna", "ウィンドウがありません").into()
    } else if has(&["this camera has no"]) {
        words.pick("This camera has no such setting", "Ta kamera tego nie ma", "このカメラにはありません").into()
    } else if system(&[2, 3]) || has(&["no such file", "does not exist", "not found on this"]) {
        words.pick("It is not there any more", "Nie ma już tego na dysku", "見つかりません").into()
    } else if system(&[5]) || has(&["permission denied"]) {
        words.pick("The system said no", "System na to nie pozwala", "許可されていません").into()
    } else if system(&[1155]) {
        words.pick("No program opens it", "Żaden program tego nie otwiera", "開くアプリがありません").into()
    } else if system(&[1223]) {
        words.pick("Cancelled", "Anulowane", "キャンセルしました").into()
    } else if system(&[51, 53, 64, 67, 1231, 1232]) {
        words.pick("The network folder does not answer", "Folder sieciowy nie odpowiada", "ネットワークが応答しません").into()
    } else if has(&[
        "timeout",
        "timed out",
        "connection refused",
        "connection failed",
        "os error 10061",
        "os error 10060",
        "no route",
        "dns",
        "host unreachable",
        "not connected",
        "not answer",
        "is not running",
        "error sending request",
        "connection reset",
        "failed to lookup",
    ]) {
        words.pick("It does not answer", "Nie odpowiada", "応答がありません").into()
    } else if has(&["set a target", "pick a", "pick the ", "set the ", "set an ", "first", "round button", "there is no folder", "whole path", "sign-in", "connect twitch"]) {
        words.pick(SET_UP.0, SET_UP.1, SET_UP.2).into()
    } else if let Some((_, code)) = low.split_once(" answered ") {
        let code: String = code.chars().take_while(char::is_ascii_digit).collect();
        format!("{} {code}", words.pick("It answered", "Odpowiedź:", "応答:"))
    } else {
        // `cannot open "x": the system's words`
        let said = message.split_once("\": ").map_or(message, |(_, m)| m).trim().trim_end_matches('.');
        if said.chars().count() > 60 { said.chars().take(58).collect::<String>().trim_end().to_string() + "…" } else { said.into() }
    }
}

const SET_UP: (&str, &str, &str) = ("Set it up in the window", "Ustaw to w oknie HubDecka", "ウィンドウで設定してください");

/// The same for the window, which cannot send anyone to the window.
pub fn why_in_window(message: &str, words: Words) -> String {
    let said = why(message, words);
    if said == words.pick(SET_UP.0, SET_UP.1, SET_UP.2) {
        words.pick("Something in it is not set yet", "Coś w nim nie jest jeszcze ustawione", "まだ設定されていない項目があります").into()
    } else {
        said
    }
}

/// The service a trouble comes from, by the beginning of its actions.
fn service(source: &str) -> Option<&'static str> {
    Some(match source {
        "Home Assistant" => "ha.",
        "OBS" => "obs.",
        "Spotify" => "spotify.",
        "Streamlabs" => "streamlabs.",
        "Twitch" => "twitch.",
        "Sound" => "core.sound",
        "Monitor input" => "core.monitorInput",
        _ => return None,
    })
}

fn is_key(place: &str) -> bool {
    place.rsplit(['/', '|']).next().is_some_and(|c| c.starts_with("keys."))
}

/// A key's own words, else the last part of what it opens.
pub(super) fn name_of(b: &Binding) -> String {
    let label = b.look.label.as_deref().map(|l| l.replace('\n', " ").trim().to_string()).filter(|l| !l.is_empty() && !l.contains('{'));
    label.unwrap_or_else(|| {
        let target = ["target", "game", "command", "url", "entity"].iter().map(|k| param_str(&b.params, k)).find(|v| !v.is_empty()).unwrap_or("");
        target.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(target).trim_end_matches(".exe").to_string()
    })
}

fn icon_of(b: &Binding, or: &str) -> String {
    b.look.icon.clone().filter(|i| super::render::icon_body(i).is_some()).unwrap_or_else(|| or.into())
}

fn rgb(hex: &str) -> [f32; 3] {
    leds::parse_hex(hex).unwrap_or([142, 203, 255]).map(f32::from)
}

/// The light's colour: the key's icon's, its picture's, or a quiet blue.
fn tone_of(b: &Binding) -> [f32; 3] {
    let picture = || b.look.image.as_deref().and_then(images::uri).and_then(|u| sheet::colour_of(&u));
    let own = b.look.icon_color.clone().filter(|_| b.look.image.is_none());
    let c = rgb(&own.or_else(picture).unwrap_or_else(|| "#8ecbff".into()));
    // a dark one would not be seen
    let up = (190.0 / c.iter().copied().fold(1.0, f32::max)).max(1.0);
    c.map(|v| (v * up).min(255.0))
}

impl Worker {
    /// A key that opens something went down. False: it is opening already, this press is for nothing.
    pub(super) fn opening_begins(&mut self, place: &str, binding: &Binding) -> bool {
        if !is_key(place) {
            return true;
        }
        let target = param_str(&binding.params, if binding.action == "core.game" { "game" } else { "target" }).to_string();
        let one = One { place: place.into(), target, since: Instant::now(), came: None, tone: tone_of(binding), icon: icon_of(binding, "app-window"), name: name_of(binding) };
        let new = self.openings.begin(one);
        if !new {
            log::info!("{place}: it opens already, a second press changes nothing");
        }
        new
    }

    /// The key of `place` shines green once.
    pub(super) fn keep_flash(&mut self, place: &str) {
        let now = Instant::now();
        self.openings.list.retain(|o| o.place != place);
        self.openings.list.push(One { place: place.into(), target: String::new(), since: now, came: Some(now), tone: GREEN, icon: String::new(), name: String::new() });
    }

    pub(super) fn opening_ends(&mut self, place: &str, target: &str, came: bool) {
        self.openings.end(place, target, came, Instant::now());
        self.opening_changed();
    }

    /// A key was pressed: what a service says of trouble soon after is about it.
    pub(super) fn opening_pressed(&mut self, place: &str, binding: &Binding) {
        // a new press: what was wrong before is over
        if self.openings.trouble.take().is_some() {
            self.opening_changed();
        }
        self.openings.pressed = is_key(place).then(|| (place.into(), binding.clone(), Instant::now()));
    }

    /// It did not work: the dial says why. `place`: the key's, as the red corner's.
    pub(super) fn trouble(&mut self, place: &str, message: &str) {
        let now = Instant::now();
        // only after his own press, never by itself
        let Some((_, b, _)) = self.openings.pressed.clone().filter(|(p, _, at)| p == place && now.saturating_duration_since(*at) < ENOUGH) else { return };
        self.trouble_of(&b, message);
    }

    /// The same for what his hand turned a moment ago.
    pub(super) fn trouble_of(&mut self, b: &Binding, message: &str) {
        let words = Words::of(&self.lock().store.settings.language);
        // a knob has no icon of its own, and may have no name: its action's
        let action = super::actions::find(&b.action).filter(|a| !super::exec::opens(a.id));
        let name = Some(name_of(b)).filter(|n| !n.is_empty()).or_else(|| Some(super::localize::say(action.as_ref()?.name).into())).unwrap_or_default();
        self.openings.trouble = Some(Trouble { name, icon: icon_of(b, action.as_ref().map_or("app-window", |a| a.icon)), why: why(message, words), at: Instant::now() });
        self.opening_changed();
    }

    /// A battery runs low: the dial says it once, as a trouble looks, for as long.
    pub(super) fn low_battery(&mut self, name: String, left: u8) {
        let words = Words::of(&self.lock().store.settings.language);
        let why = format!("{left} % {}", words.pick("left in its battery", "baterii", "バッテリー残量"));
        log::info!("a battery is low: {left} %");
        self.openings.trouble = Some(Trouble { name, icon: "zap".into(), why, at: Instant::now() });
        self.opening_changed();
    }

    /// A service could not do what a control asked for: when a key of its was just pressed, it is that key's trouble.
    pub(super) fn service_trouble(&mut self, source: &str, message: &str) {
        let Some(of) = service(source) else { return };
        let Some((place, ..)) = self.openings.pressed.clone().filter(|(_, b, at)| b.action.starts_with(of) && at.elapsed() < LATE) else { return };
        self.trouble(&place, message);
        if self.failed_keys.insert(place, message.into()).is_none() {
            self.redraw_keys();
        }
    }

    fn opening_changed(&mut self) {
        self.dial_dirty = true;
        self.redraw_keys();
        self.update_leds();
    }

    /// The lights go on their way.
    pub(super) fn pace_openings(&mut self, now: Instant) {
        let before = (self.openings.list.len(), self.openings.trouble.is_some());
        let moves = self.openings.tick(now);
        let on_dial = self.openings.said(now).is_some();
        if before != (self.openings.list.len(), self.openings.trouble.is_some()) || on_dial != self.openings.on_dial {
            self.openings.on_dial = on_dial;
            self.opening_changed();
        } else if (moves || self.keep_moves())
            && !self.scenes[self.touched].canvas.as_ref().is_some_and(|c| c.busy())
            && now.saturating_duration_since(self.scenes[self.touched].keys_moved) >= self.keys_every(self.touched)
            && !self.keys_wait(self.touched)
        {
            // a scene behind the keys draws them anyway
            let hub = self.touched;
            self.scenes[hub].keys_moved = now;
            self.redraw_keys();
        }
        if crate::automation::get().is_some() {
            let keys: Vec<_> = self.openings.list.iter().map(|o| serde_json::json!({"place": o.place, "runs": o.runs(now), "came": o.came.is_some()})).collect();
            let says = self.openings.trouble.as_ref().map(|t| t.why.clone());
            *SEEN.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(serde_json::json!({"keys": keys, "opens": self.openings.said(now).map(|o| o.name.clone()), "trouble": says, "keep": self.keep_seen()}));
        }
    }

    /// The lights on the panel whose first key is `first` (`own` in the profile): the key's place on it, the light, its colour.
    pub(super) fn key_edges(&self, profile: &str, page: Option<&str>, first: usize, own: usize) -> Vec<(usize, Edge, [f32; 3])> {
        let now = Instant::now();
        let mut out: Vec<_> = self
            .openings
            .list
            .iter()
            .filter_map(|o| {
                let light = match o.came {
                    Some(at) => (Edge::Whole((1.0 - now.saturating_duration_since(at).as_secs_f32() / CAME_FOR.as_secs_f32()).clamp(0.0, 1.0).sqrt()), GREEN),
                    None if o.runs(now) => (Edge::Runs(((now - o.since).as_secs_f32() / ROUND).fract()), o.tone),
                    None => return None,
                };
                let (of, control) = o.place.split_once('|')?;
                let key = (0..15).find(|i| of == profile && control_id(page, &format!("keys.{}", own + i)) == control)?;
                Some((key, light.0, light.1))
            })
            .collect();
        out.extend(self.keep_edge_of(page, first).map(|(key, light)| (key, light, GREEN)));
        out
    }

    /// The dial while a program opens, or says why something did not work.
    pub(super) fn opening_svg(&self, rotation: i32) -> Option<String> {
        let now = Instant::now();
        if let Some(t) = &self.openings.trouble {
            let left = 1.0 - now.saturating_duration_since(t.at).as_secs_f32() / TROUBLE_FOR.as_secs_f32();
            // in steps, so the ring is not another picture every time
            return Some(faces::trouble(&t.icon, &t.name, &t.why, (left * 60.0).ceil() / 60.0, RED, rotation));
        }
        let o = self.openings.said(now)?;
        let words = Words::of(&self.lock().store.settings.language);
        let [r, g, b] = o.tone.map(|v| v as u8);
        Some(faces::moment(&o.icon, &o.name, words.pick("opening", "otwiera się", "開いています"), None, None, 0.0, (0, 0), &format!("#{r:02x}{g:02x}{b:02x}"), rotation))
    }

    /// The deck's edge while the dial says what is wrong.
    pub(super) fn opening_edge(&self, brightness: u8) -> Option<leds::Lights> {
        self.openings.trouble.as_ref()?;
        let k = f32::from(brightness.min(100)) / 100.0;
        Some(leds::Lights::solid(vec![[255u8, 74, 61].map(|c| (f32::from(c) * k) as u8)]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn win(id: isize, path: &str) -> Win {
        Win { id, exe: path.rsplit('\\').next().unwrap().into(), path: path.into(), title: "t".into(), minimised: false }
    }

    fn view(front: usize, all: &[Win]) -> View {
        View { front: all.get(front).cloned(), all: all.to_vec() }
    }

    fn one(target: &str, since: Instant) -> One {
        One { place: "p|keys.2".into(), target: target.into(), since, came: None, tone: GREEN, icon: "film".into(), name: "Film".into() }
    }

    #[test]
    fn a_second_press_opens_nothing_twice() {
        let t = Instant::now();
        let mut o = Openings::default();
        assert!(o.begin(one("a.exe", t)));
        assert!(!o.begin(one("a.exe", t + Duration::from_secs(3))), "it opens already");
        assert!(o.begin(one("b.exe", t)), "the same key held opens another program");
        o.end("p|keys.2", "b.exe", true, t + Duration::from_millis(200));
        assert!(o.list.is_empty(), "there at once: no light was seen, none says it is over");
        assert!(o.begin(one("b.exe", t)), "open, it can be opened again");
    }

    #[test]
    fn the_green_light_is_for_a_window_that_came_and_only_then() {
        let t = Instant::now();
        let after = |ms| t + Duration::from_millis(ms);
        let mut o = Openings::default();
        o.begin(one("a.exe", t));
        assert!(!o.tick(after(400)) && o.tick(after(600)), "half a second of nothing first");
        assert!(o.said(after(600)).is_some() && o.said(after(3200)).is_none(), "the dial goes back to its own, the key goes on");
        o.end("p|keys.2", "a.exe", true, after(4000));
        assert!(o.tick(after(4300)) && !o.tick(after(4800)) && o.list.is_empty());
        o.begin(one("a.exe", t));
        o.end("p|keys.2", "a.exe", false, after(5000));
        assert!(o.list.is_empty(), "no window: it only goes out");
    }

    #[test]
    fn a_window_is_the_one_he_waits_for() {
        let film = Family::at(r"C:\Program Files\Montage\montage.exe");
        let (mail, helper, big, other) = (win(1, r"C:\Mail\mail.exe"), win(2, r"C:\Program Files\Montage\bin\splash.exe"), win(3, r"C:\Program Files\Montage\montage.exe"), win(4, r"D:\Other\o.exe"));
        let before = view(0, std::slice::from_ref(&mail));
        assert!(!came(&film, &before, &before));
        assert!(came(&film, &before, &view(0, &[mail.clone(), big.clone()])), "its window, behind the one he works in");
        assert!(came(&film, &before, &view(1, &[mail.clone(), helper])), "a part of it");
        assert!(!came(&film, &before, &view(0, &[mail.clone(), other.clone()])), "something else opened behind");
        assert!(came(&film, &before, &view(1, &[mail.clone(), other.clone()])), "a starter whose program lives elsewhere");
        let open = view(0, &[mail.clone(), big.clone()]);
        assert!(!came(&film, &open, &open), "open behind, it has not come yet");
        assert!(came(&film, &open, &view(1, &[mail.clone(), big])), "it came forward");
        // a page or a document: any change in front
        let page = Family::of("core.launch", &json!({"target": "https://example.com"}));
        assert!(!page.known() && !came(&page, &before, &before));
        let mut renamed = mail;
        renamed.title = "another page".into();
        assert!(came(&page, &before, &view(0, &[renamed])));
    }

    #[test]
    fn a_folder_of_all_programs_is_no_family() {
        assert_eq!(Family::at(r"C:\Windows\explorer.exe").dir, "");
        assert!(!Family::at(r"C:\Windows\System32\notepad.exe").has(r"C:\Windows\System32\calc.exe"));
        assert!(Family::at(r"C:\Users\a\AppData\Local\Discord\Update.exe").has(r"C:\Users\a\AppData\Local\Discord\app-1.0\Discord.exe"));
        assert!(!Family::at(r"C:\Apps\Mont\m.exe").has(r"C:\Apps\Montage\m.exe"));
        assert!(Family::at("/Applications/Mail.app").has("/Applications/Mail.app/Contents/MacOS/Mail") && !Family::at("/Applications/Mail.app").has("/Applications/Notes.app/Contents/MacOS/Notes"));
    }

    #[test]
    fn the_dial_says_why_in_a_few_words() {
        let says = |m: &str| why(m, Words::English);
        #[cfg(windows)]
        assert_eq!(says(&crate::system::shell_open_beside(r"C:\no\such\file.xyz").unwrap_err()), "It is not there any more", "the system's words in its own language");
        assert_eq!(says("nothing to open: set a target"), "Set it up in the window");
        assert_eq!(says("http://192.168.1.4/x: timeout: global"), "It does not answer");
        assert_eq!(says("http://192.168.1.4/x answered 503 busy"), "It answered 503");
        assert_eq!(says("cannot open \"a\": Something odd."), "Something odd");
        assert!(says(&"long ".repeat(40)).chars().count() <= 60);
        // what the functions of 1.1 say, in Polish too
        for (m, polish) in [
            ("the lamp does not answer: does it have power, and is it on this network?", "Nie odpowiada"),
            ("EMEET S600 is not connected", "Nie odpowiada"),
            ("pick the lamp for this control in the window", "Ustaw to w oknie HubDecka"),
            ("press the round button on the Hue bridge, then pick a lamp or a room from the list", "Ustaw to w oknie HubDecka"),
            ("deaths.txt has other text in it: pick a new or an empty file for the counter", "Ustaw to w oknie HubDecka"),
            ("Twitch ended the sign-in: connect Twitch again (Services, plugins)", "Ustaw to w oknie HubDecka"),
            ("not saved: no new video in Videos. Instant Replay may be off (Alt+Shift+F10 switches it).", "Klip się nie zapisał"),
            ("not saved: the replay buffer is off in OBS", "Klip się nie zapisał"),
            ("obs64 has no open window", "Nie ma tego okna"),
            ("this camera has no focus to set", "Ta kamera tego nie ma"),
        ] {
            assert_eq!(why(m, Words::Polish), polish, "{m}");
        }
    }

    #[test]
    fn the_light_goes_round_the_right_way() {
        // top left, top right, bottom right, bottom left
        let corners = [(-1.0, -0.999), (0.999, -1.0), (1.0, 0.999), (-0.999, 1.0)].map(|(u, v)| round(u, v));
        for (at, want) in corners.iter().zip([0.0, 0.25, 0.5, 0.75]) {
            assert!((at - want).abs() < 0.01 || (at - want).abs() > 0.99, "{corners:?}");
        }
        assert!((round(0.0, -1.0) - 0.125).abs() < 0.01 && (round(1.0, 0.0) - 0.375).abs() < 0.01);
        assert!(Edge::Runs(0.5).at(0.45) > 0.8 && Edge::Runs(0.5).at(0.6) < 0.2, "bright behind the head, dark before it");
        assert_eq!((Edge::Filled(1.0).at(0.99), Edge::Filled(0.5).at(0.2)), (1.0, 1.0));
        assert!(Edge::Filled(0.5).at(0.7) < 0.2);
    }

    #[test]
    fn a_light_stays_on_its_key() {
        let mut px = vec![10u8; 120 * 100 * 4];
        paint(&mut px, 120, (20.0, 15.0, 70.0, 70.0), Edge::Whole(1.0), GREEN, 90);
        let at = |x: usize, y: usize| px[(y * 120 + x) * 4 + 1];
        assert!(at(55, 17) > 200 && at(22, 50) > 200, "its edge is lit");
        assert_eq!((at(55, 50), at(55, 13), at(18, 50), at(20, 15)), (10, 10, 10, 10), "not its middle, not the next key, not the corner");
    }

    /// Real programs on a desktop nobody sees: one whose window comes after three seconds, one that never has a window, one that
    /// works for eight seconds before it shows itself. `cargo test -p hubdeck real_programs -- --ignored --nocapture`
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn real_programs() {
        let shell = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        let form = "Add-Type -A System.Windows.Forms;$f=New-Object Windows.Forms.Form;$f.Text='Test';[void]$f.ShowDialog()";
        let wait = |script: String| {
            let mut unseen = super::super::place::unseen::Unseen::new();
            let before = View::now();
            unseen.run(&format!("\"{shell}\" -NoProfile -Command \"{script}\""));
            let from = Instant::now();
            (watch(&Family::at(shell), &before), from.elapsed().as_secs_f32())
        };
        let runs: Vec<_> = [format!("Start-Sleep 3;{form}"), "Start-Sleep 60".into(), format!("$t=Get-Date;while(((Get-Date)-$t).TotalSeconds -lt 8){{}};{form}")].map(wait).into();
        println!("{runs:?}");
        assert!(runs[0].0 && (3.0..7.0).contains(&runs[0].1), "a slow one is waited for");
        assert!(!runs[1].0 && (4.0..9.0).contains(&runs[1].1), "one without a window is not, and never called there");
        assert!(runs[2].0 && runs[2].1 > 8.0, "one that works is waited for longer");
        // what a look at the windows costs, twice to ten times a second while something opens
        let from = Instant::now();
        (0..20).for_each(|_| drop(View::now()));
        println!("a look at the windows: {:?}", from.elapsed() / 20);
    }

    /// The running light on a key as the deck has it, eight moments beside each other:
    /// `HUBDECK_OUT=<png> cargo test -p hubdeck edge_sheet -- --ignored`
    #[test]
    #[ignore]
    fn edge_sheet() {
        let (n, k) = (8usize, 80usize);
        let mut px = vec![0u8; n * k * 3 * k * 4];
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let light = ((i / (n * k)) % k) as u8 / 4;
            p.copy_from_slice(&[24 + light, 26 + light, 34 + light, 255]);
        }
        for i in 0..n {
            let t = i as f32 / n as f32;
            for (row, (light, tone)) in [(Edge::Runs(t), [255.0, 154.0, 90.0]), (Edge::Filled(t + 0.125), GREEN), (Edge::Whole(1.0 - t), GREEN)].into_iter().enumerate() {
                paint(&mut px, n * k, ((i * k + 4) as f32, (row * k + 4) as f32, 72.0, 72.0), light, tone, 0);
            }
        }
        image::RgbaImage::from_raw((n * k) as u32, (3 * k) as u32, px).unwrap().save(std::env::var("HUBDECK_OUT").unwrap()).unwrap();
    }
}
