//! "Desk" (owner, 2026-12-22, "Biurko na klawiszu"): each such key is a desk of its own, with the windows that were open on
//! it. A press goes there: its windows come back as they lay, the ones before go down to the taskbar and are kept by the
//! desk he left. The desk he is on is lit; its own press goes back to the one before. A key that is held shows its desk on
//! the screen for as long as it is held.
//!
//! A new desk is empty, which looks as if his windows were gone (owner, 2026-12-22: hard to understand,
//! make it simple): the keys are "Desk 1, 2, 3" and the dial says that this one is empty and which key goes back.
//!
//! The windows are only minimised, so they are in the taskbar whatever happens here, and what lies where is written down
//! (`desks.json`: handles, programs and places, no titles): HubDeck that starts anew knows its desks. The window of a call
//! stays on the screen, and so do those of the programs he named.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use resvg::tiny_skia::Pixmap;
use serde::{Deserialize, Serialize};

use super::actions::param_str;
use super::exec::{self, Feedback, InputEvent};
use super::peek::{self, Peek};
use super::profile::{Binding, Look, Profile};
use super::render::{self, PanelGeometry, Renderer};
use super::sheet::{self, Words};
use super::wins::{self, Rect, Win};
use super::{Worker, faces};

pub const ACTION: &str = "core.desk";
const FILE: &str = "desks.json";
/// The programs of the desk he is on are looked at this often while such a key is to be seen.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// A desk whose key is gone from every profile for so long gives its windows back.
const ORPHAN: Duration = Duration::from_secs(10);
/// The dial says for so long that a desk is empty, or until a window is opened there or the dial is touched.
const NOTE_FOR: Duration = Duration::from_secs(12);

/// A window of a desk that was left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    id: isize,
    exe: String,
    path: String,
    rect: Rect,
}

/// Which desk he is on, the one before, and the windows of those he left, the one used last first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    here: Option<String>,
    before: Option<String>,
    desks: BTreeMap<String, Vec<Kept>>,
}

/// He came to an empty desk, or to a clean screen: what the dial says.
struct Note {
    /// The desk; none = a clean screen.
    at: Option<String>,
    title: String,
    /// The desk he left, whose key goes back.
    back: String,
    /// His windows lie there.
    full: bool,
    since: Instant,
}

/// What a press comes to.
#[derive(Debug, Default, PartialEq)]
struct Move {
    /// These come back, the last one on top.
    back: Vec<isize>,
    /// These go down, from the back.
    down: Vec<isize>,
}

fn stem(exe: &str) -> String {
    exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_lowercase().trim_end_matches(".exe").to_string()
}

impl Book {
    /// A press on `to`. `first`: the desk he counts as being on before the first press ever. `seen`: the windows on the screen,
    /// the front one first; `stay`: programs whose windows are on every desk; `there`: every window open now.
    fn go(&mut self, to: &str, first: &str, seen: &[(Win, Rect)], stay: &[String], there: &[Win]) -> Move {
        if self.untouched() {
            self.here = Some(first.into());
        }
        let to = self.target(to, first);
        let left = self.here.take();
        let mut down = Vec::new();
        if let Some(left) = &left {
            let kept: Vec<Kept> = seen.iter().filter(|(w, _)| w.id != 0 && !stay.contains(&stem(&w.exe))).map(|(w, r)| Kept { id: w.id, exe: w.exe.clone(), path: w.path.clone(), rect: *r }).collect();
            down = kept.iter().rev().map(|k| k.id).collect();
            // a window is on one desk: one he fetched from another by hand is this one's now
            for windows in self.desks.values_mut() {
                windows.retain(|k| !down.contains(&k.id));
            }
            self.desks.insert(left.clone(), kept);
        }
        let back = to.as_ref().and_then(|t| self.desks.remove(t)).unwrap_or_default();
        // a handle can come to stand for another program's window; one he opened himself is up already
        let back = back.iter().rev().filter(|k| there.iter().any(|w| w.id == k.id && w.minimised && w.exe.eq_ignore_ascii_case(&k.exe))).map(|k| k.id).collect();
        self.before = left;
        self.here = to;
        Move { back, down }
    }

    /// Where a press on `to` goes: its own key back to the one before, or to a clean screen when there is none.
    fn target(&self, to: &str, first: &str) -> Option<String> {
        let here = if self.untouched() { Some(first) } else { self.here.as_deref() };
        if here == Some(to) { self.before.clone().filter(|b| b != to) } else { Some(to.to_string()) }
    }

    /// No desk's key was ever pressed.
    fn untouched(&self) -> bool {
        self.here.is_none() && self.before.is_none() && self.desks.is_empty()
    }

    /// The windows of desk `name` that are still there.
    fn of(&self, name: &str) -> &[Kept] {
        self.desks.get(name).map_or(&[], Vec::as_slice)
    }

    /// Without the windows that were closed meanwhile.
    fn tidy(&mut self, there: &[Win]) {
        for windows in self.desks.values_mut() {
            windows.retain(|k| there.iter().any(|w| w.id == k.id && w.exe.eq_ignore_ascii_case(&k.exe)));
        }
    }
}

/// The programs of some windows, the ones that take the most room first, each once.
fn programs(windows: &[(String, Rect)]) -> Vec<String> {
    let mut room: HashMap<&str, i64> = HashMap::new();
    for (path, r) in windows {
        let of = room.entry(path).or_default();
        *of = (*of).max(i64::from(r.2) * i64::from(r.3));
    }
    let mut all: Vec<_> = room.into_iter().collect();
    // full ones are as large: the order stays the same
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    all.into_iter().map(|(p, _)| p.to_string()).collect()
}

/// What the keys show.
#[derive(Debug, Clone, Default, PartialEq)]
struct Shown {
    here: Option<String>,
    /// The programs' files, desk by desk.
    of: BTreeMap<String, Vec<String>>,
    /// Before the first press ever: the programs on the screen, which are the first desk's.
    fresh: Option<Vec<String>>,
}

enum Cmd {
    Go {
        to: String,
        first: String,
        stay: Vec<String>,
    },
    Look {
        stay: Vec<String>,
    },
    /// Desks whose keys are gone.
    Drop(Vec<String>),
}

type Seen = Arc<Mutex<(Book, Shown)>>;

/// Everything open, and what of it is on the screen. A test copy knows its own windows alone.
fn open_now() -> (Vec<Win>, Vec<(Win, Rect)>) {
    let all = if exec::test_copy_holds(ACTION) { wins::list_for_cuts() } else { wins::everything() };
    (all, wins::laid_out())
}

fn read(file: &Path) -> Book {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write(book: &Book, file: &Path) {
    if let Err(e) = serde_json::to_string(book).map_err(|e| e.to_string()).and_then(|t| std::fs::write(file, t).map_err(|e| e.to_string())) {
        log::warn!("desks: not written down: {e}");
    }
}

fn bring_back(ids: &[isize]) {
    for id in ids {
        wins::set_minimised(*id, false);
        // each comes up before the next: else their order is the programs' speed
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn shown(book: &Book, seen: &[(Win, Rect)], stay: &[String]) -> Shown {
    let mut of: BTreeMap<String, Vec<String>> = book.desks.iter().map(|(n, w)| (n.clone(), programs(&w.iter().map(|k| (k.path.clone(), k.rect)).collect::<Vec<_>>()))).collect();
    let now = programs(&seen.iter().filter(|(w, _)| !stay.contains(&stem(&w.exe))).map(|(w, r)| (w.path.clone(), *r)).collect::<Vec<_>>());
    let fresh = book.untouched().then(|| now.clone());
    if let Some(here) = &book.here {
        of.insert(here.clone(), now);
    }
    Shown { here: book.here.clone(), of, fresh }
}

/// The desks' own thread: windows may take their time, and the deck never waits for them.
fn work(rx: &std::sync::mpsc::Receiver<Cmd>, file: &Path, tell: &Seen) {
    let mut book = tell.lock().unwrap_or_else(|e| e.into_inner()).0.clone();
    let mut stays = Vec::new();
    while let Ok(cmd) = rx.recv() {
        let (all, seen) = open_now();
        match cmd {
            Cmd::Go { to, first, stay } => {
                let todo = book.go(&to, &first, &seen, &stay, &all);
                write(&book, file);
                // his key is lit at once
                *tell.lock().unwrap_or_else(|e| e.into_inner()) = (book.clone(), shown(&book, &[], &stay));
                // the ones that come are over the others before those go: no bare screen in between
                bring_back(&todo.back);
                for id in &todo.down {
                    wins::set_minimised(*id, true);
                }
                if let Some(front) = todo.back.last().filter(|_| !exec::test_copy_holds(ACTION)) {
                    wins::to_front(*front);
                }
                std::thread::sleep(Duration::from_millis(300));
                let up = open_now().0;
                let stayed = todo.down.iter().filter(|id| up.iter().any(|w| w.id == **id && !w.minimised)).count();
                log::info!("desk: {} windows came, {} went, {stayed} stayed", todo.back.len(), todo.down.len() - stayed);
                stays = stay;
            }
            Cmd::Look { stay } => {
                book.tidy(&all);
                stays = stay;
            }
            Cmd::Drop(gone) => {
                for name in gone {
                    let windows = book.desks.remove(&name).unwrap_or_default();
                    log::info!("desk: a key is gone, its {} windows come back", windows.len());
                    bring_back(&still_down(&windows, &all));
                    book.here.take_if(|h| *h == name);
                    book.before.take_if(|b| *b == name);
                }
                write(&book, file);
            }
        }
        let now = shown(&book, &open_now().1, &stays);
        sheet::read_apps(now.of.values().chain(&now.fresh).flatten().cloned().collect());
        *tell.lock().unwrap_or_else(|e| e.into_inner()) = (book.clone(), now);
    }
}

fn still_down(kept: &[Kept], there: &[Win]) -> Vec<isize> {
    kept.iter().rev().filter(|k| there.iter().any(|w| w.id == k.id && w.minimised && w.exe.eq_ignore_ascii_case(&k.exe))).map(|k| k.id).collect()
}

/// He quits HubDeck: every desk's windows come back, for without it nothing on the deck does it. Not at a restart.
pub fn give_back(data_dir: &Path) {
    let file = data_dir.join(FILE);
    let book = read(&file);
    if book.desks.is_empty() {
        return;
    }
    let all = open_now().0;
    for windows in book.desks.values() {
        bring_back(&still_down(windows, &all));
    }
    let _ = std::fs::remove_file(&file);
}

/// Which desk a key is: its own, or the one its settings name.
fn name(binding: &Binding, profile: &str, control: &str) -> String {
    match param_str(&binding.params, "desk") {
        "" | "own" => format!("{profile}|{control}"),
        n => format!("#{n}"),
    }
}

/// Every desk of these profiles.
fn names<'a>(profiles: impl Iterator<Item = &'a Profile>) -> Vec<String> {
    profiles.flat_map(|p| p.controls.iter().filter(|(_, b)| b.action == ACTION).map(|(id, b)| name(b, &p.id, id.split(':').next().unwrap_or(id)))).collect()
}

/// His own name for a desk.
fn own_label(look: &Look) -> Option<String> {
    look.label.as_deref().map(str::trim).filter(|l| !l.is_empty() && !PLAIN.contains(l)).map(|l| l.replace('\n', " "))
}

/// What the desks of a profile are called: his names, else "Desk 1, 2, 3" by their order on the deck, page by page. A desk that is
/// a number in its settings keeps that number.
fn titles(p: &Profile, words: Words) -> HashMap<String, String> {
    let mut keys: Vec<_> = p
        .controls
        .iter()
        .filter(|(_, b)| b.action == ACTION)
        .map(|(id, b)| {
            let id = id.split(':').next().unwrap_or(id);
            let page = id.split_once('/').map_or(0, |(page, _)| p.pages.iter().position(|q| q.id == page).map_or(usize::MAX, |n| n + 1));
            ((page, place(id)), name(b, &p.id, id), own_label(&b.look))
        })
        .collect();
    keys.sort();
    let numbered: Vec<String> = keys.iter().filter_map(|(_, n, _)| n.strip_prefix('#').map(Into::into)).collect();
    let mut free = (1..).map(|n: usize| n.to_string()).filter(|n| !numbered.contains(n));
    let desk = words.pick("Desk", "Biurko", "デスク");
    let mut out: HashMap<String, String> = HashMap::new();
    for (_, n, own) in keys {
        if out.contains_key(&n) {
            continue;
        }
        let number = n.strip_prefix('#').map(Into::into).or_else(|| free.next()).unwrap_or_default();
        out.insert(n, own.unwrap_or_else(|| format!("{desk} {number}")));
    }
    out
}

/// A key's place on its page.
fn place(id: &str) -> usize {
    id.rsplit('.').next().and_then(|n| n.split(':').next()?.parse().ok()).unwrap_or(99)
}

struct Down {
    control: String,
    id: String,
    since: Instant,
    looked: bool,
    _peek: Option<Peek>,
}

/// One key's drawing, and what it is of.
type Drawn = (String, Pixmap);

pub struct Desks {
    tx: Option<Sender<Cmd>>,
    file: PathBuf,
    seen: Seen,
    looked: Option<Instant>,
    /// Desks without a key, and since when.
    orphans: HashMap<String, Instant>,
    down: Option<Down>,
    note: Option<Note>,
    tops: HashMap<usize, Drawn>,
    last: Shown,
    /// Counts what changed on the keys.
    pub frame: u64,
}

impl Desks {
    pub fn start(data_dir: &Path) -> Self {
        let file = data_dir.join(FILE);
        let mut book = read(&file);
        book.tidy(&if book.desks.is_empty() { Vec::new() } else { open_now().0 });
        let last = shown(&book, &[], &[]);
        Self { tx: None, file, seen: Arc::new(Mutex::new((book, last.clone()))), looked: None, orphans: HashMap::new(), down: None, note: None, tops: HashMap::new(), last, frame: 0 }
    }

    fn ask(&mut self, cmd: Cmd) {
        let tx = self.tx.get_or_insert_with(|| {
            let (tx, rx) = channel();
            let (file, seen) = (self.file.clone(), self.seen.clone());
            if let Err(e) = std::thread::Builder::new().name("desks".into()).spawn(move || work(&rx, &file, &seen)) {
                log::warn!("desks: {e}");
            }
            tx
        });
        let _ = tx.send(cmd);
    }

    fn book(&self) -> Book {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).0.clone()
    }

    /// For a test copy's walk: which desk is on, how many windows each keeps, and the empty desk the dial speaks of.
    pub fn say(seen: &Said) -> serde_json::Value {
        serde_json::json!({"here": seen.0, "kept": seen.1, "note": seen.2})
    }
}

/// What [`Desks::say`] says, kept where the local API can read it.
pub static NOW: Mutex<Said> = Mutex::new((None, Vec::new(), None));
pub type Said = (Option<String>, Vec<(String, usize)>, Option<String>);

impl Worker {
    /// The binding of a desk's key that has no hold or double press of its own, and its desk.
    fn desk_of(&self, id: &str) -> Option<(Binding, String)> {
        let s = self.lock();
        let p = s.at(id)?;
        if ["hold", "double"].iter().any(|g| p.controls.contains_key(&format!("{id}:{g}"))) {
            return None;
        }
        let b = p.controls.get(id).filter(|b| b.action == ACTION)?;
        Some((b.clone(), name(b, &p.id, &s.place(id).1)))
    }

    /// A desk's key: a press is known when it comes up, for held it is a look.
    pub(super) fn desk_input(&mut self, control: &str, id: &str, event: InputEvent) -> bool {
        match event {
            InputEvent::Press(true) if self.desks.down.is_none() && self.desk_of(id).is_some() => {
                self.desks.down = Some(Down { control: control.into(), id: id.into(), since: Instant::now(), looked: false, _peek: None });
                true
            }
            InputEvent::Press(false) => self.desk_up(control, true),
            _ => false,
        }
    }

    /// The key came up; `acts`: it was let go, not taken from him.
    pub(super) fn desk_up(&mut self, control: &str, acts: bool) -> bool {
        let Some(down) = self.desks.down.take_if(|d| d.control == control) else { return false };
        if down.looked {
            self.redraw();
            self.update_leds();
        } else if acts && let Some((binding, _)) = self.desk_of(&down.id) {
            self.desk_fire(&down.id, &binding);
        }
        true
    }

    /// A module came off: nobody will say that its key came up.
    pub(super) fn desk_lost(&mut self, attached: impl Fn(&str) -> bool) {
        if self.desks.down.as_ref().is_some_and(|d| !attached(&d.control)) {
            self.desk_let_go();
        }
    }

    /// Something else took the keys while one was held.
    fn desk_let_go(&mut self) {
        if let Some(control) = self.desks.down.as_ref().map(|d| d.control.clone()) {
            self.desk_up(&control, false);
        }
    }

    /// The programs whose windows are on every desk: the call's, and those any desk's key names.
    fn desk_stays(&self) -> Vec<String> {
        let s = self.lock();
        let mut stay: Vec<String> = s.store.profiles.values().flat_map(|p| p.controls.values()).filter(|b| b.action == ACTION).flat_map(|b| sheet::named(&b.params, "always")).collect();
        stay.extend(self.in_call.as_deref().map(stem));
        stay.sort();
        stay.dedup();
        stay
    }

    pub(super) fn desk_fire(&mut self, id: &str, binding: &Binding) {
        let (to, first) = {
            let s = self.lock();
            let Some(p) = s.at(id) else { return };
            let id = id.split(':').next().unwrap_or(id);
            // desks are kept by the profile's own names of their keys
            let named = |b: &Binding, c: &str| name(b, &p.id, &s.place(c).1);
            // before the first press ever he is on the first desk of this deck
            let mut keys: Vec<(usize, String)> = p
                .controls
                .iter()
                .filter(|(c, b)| b.action == ACTION && c.split_once('/').map(|(page, _)| page) == id.split_once('/').map(|(page, _)| page))
                .map(|(c, b)| (place(c), named(b, c.split(':').next().unwrap_or(c))))
                .collect();
            keys.sort();
            let to = named(binding, id);
            let first = keys.into_iter().next().map_or_else(|| to.clone(), |(_, n)| n);
            (to, first)
        };
        let stay = self.desk_stays();
        let book = self.desks.book();
        let words = self.desk_words();
        // its own key goes back: what he comes to is said
        let at = book.target(&to, &first);
        let left = if book.untouched() { Some(first.clone()) } else { book.here.clone() };
        let title = at.as_ref().map(|a| self.desk_title(a));
        // from a clean screen his windows are on the desk he comes to
        let empty = at.as_ref().is_none_or(|a| book.of(a).is_empty());
        self.desks.note = left.filter(|_| empty).map(|left| Note {
            at,
            title: title.clone().unwrap_or_else(|| words.pick("Clean screen", "Czysty ekran", "何もない画面").into()),
            back: self.desk_title(&left),
            full: self.desks.last.fresh.as_ref().or_else(|| self.desks.last.of.get(&left)).is_some_and(|p| !p.is_empty()),
            since: Instant::now(),
        });
        self.feedback = title.filter(|_| self.desks.note.is_none()).map(|caption| (Feedback { value: None, caption }, Instant::now()));
        self.dial_dirty = true;
        self.desks.ask(Cmd::Go { to, first, stay });
    }

    fn desk_words(&self) -> Words {
        Words::of(&self.lock().store.settings.language)
    }

    /// What a desk is called, one of another profile too.
    fn desk_title(&self, name: &str) -> String {
        let words = self.desk_words();
        let s = self.lock();
        // (the profiles as they are kept: a desk's name has the key's own)
        let shown = s.shown_profiles().into_iter().filter_map(|id| s.store.profiles.get(id));
        let own = shown.filter_map(|p| titles(p, words).remove(name)).next();
        own.or_else(|| s.store.profiles.values().find_map(|p| titles(p, words).remove(name))).unwrap_or_else(|| words.pick("Desk", "Biurko", "デスク").into())
    }

    /// The dial was touched: it is his again.
    pub(super) fn desk_note_seen(&mut self) {
        if self.desks.note.take().is_some() {
            self.dial_dirty = true;
        }
    }

    pub(super) fn pace_desks(&mut self, now: Instant) {
        if self.keys_taken() {
            self.desk_let_go();
        }
        // held long enough: that desk on the screen, unless he is on it or nothing is there
        let due = self.desks.down.as_ref().filter(|d| !d.looked && peek::possible() && now.saturating_duration_since(d.since) >= peek::AFTER).map(|d| d.id.clone());
        if let Some(id) = due {
            let book = self.desks.book();
            let windows = self.desk_of(&id).map(|(_, n)| book.of(&n).to_vec()).unwrap_or_default();
            if !windows.is_empty() {
                let colour = windows.first().map_or_else(|| "#8a93a3".into(), |k| sheet::app_of(&as_win(k)).colour);
                let parts = windows.iter().rev().map(|k| (k.id, k.rect)).collect();
                if let Some(d) = &mut self.desks.down {
                    d.looked = true;
                    d._peek = Peek::desk(parts, &colour, exec::test_copy_holds(ACTION));
                }
                self.redraw();
                self.update_leds();
            }
        }
        // what the keys show: only while one is to be seen
        let (here, all) = {
            let s = self.lock();
            let seen = s.worn().flat_map(|p| p.controls.iter()).any(|(id, b)| b.action == ACTION && id.split_once('/').map(|(pg, _)| pg) == s.of(s.seats.at(id)).page.as_deref());
            (seen && !self.saving() && !self.blanked && !self.locked, names(s.store.profiles.values()))
        };
        if here && self.desks.looked.is_none_or(|at| now.saturating_duration_since(at) >= LOOK_EVERY) {
            self.desks.looked = Some(now);
            let stay = self.desk_stays();
            self.desks.ask(Cmd::Look { stay });
        }
        let (book, seen) = self.desks.seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if crate::automation::get().is_some() {
            *NOW.lock().unwrap_or_else(|e| e.into_inner()) = (book.here.clone(), book.desks.iter().map(|(n, w)| (n.clone(), w.len())).collect(), self.desks.note.as_ref().map(|n| n.title.clone()));
        }
        if seen != self.desks.last {
            self.desks.last = seen;
            self.desks.frame += 1;
            self.redraw_keys();
        }
        // a window was opened there, or it was said for long enough
        let shown = &self.desks.last;
        if self
            .desks
            .note
            .as_ref()
            .is_some_and(|n| now.saturating_duration_since(n.since) >= NOTE_FOR || n.at.is_some() && n.at == shown.here && n.at.as_ref().and_then(|a| shown.of.get(a)).is_some_and(|p| !p.is_empty()))
        {
            self.desk_note_seen();
        }
        // a key that was taken off or moved: its windows are not to be lost in the taskbar
        self.desks.orphans.retain(|n, _| book.desks.contains_key(n) && !all.contains(n));
        for n in book.desks.keys().filter(|n| !all.contains(n)) {
            self.desks.orphans.entry(n.clone()).or_insert(now);
        }
        let gone: Vec<String> = self.desks.orphans.extract_if(|_, at| now.saturating_duration_since(*at) >= ORPHAN).map(|(n, _)| n).collect();
        if !gone.is_empty() {
            self.desks.ask(Cmd::Drop(gone));
        }
    }

    /// The dial while a desk is looked at.
    pub(super) fn desk_svg(&self, rotation: i32) -> Option<String> {
        let Some(down) = self.desks.down.as_ref().filter(|d| d.looked) else { return self.desk_note_svg(rotation) };
        let (_, name) = self.desk_of(&down.id)?;
        let words = self.desk_words();
        let title = self.desk_title(&name);
        let colour = self.desks.last.of.get(&name).and_then(|p| p.first()).map_or_else(|| "#8a93a3".into(), |p| app(p).colour);
        Some(faces::moment("eye", &title, words.pick("let go to go back", "puść, żeby wrócić", "離すと戻る"), None, None, 1.0, (0, 0), &colour, rotation))
    }

    /// The dial at an empty desk. What he turns, plays or is asked goes before it.
    fn desk_note_svg(&self, rotation: i32) -> Option<String> {
        let note = self.desks.note.as_ref()?;
        let asked = {
            let s = self.lock();
            s.calibration.is_some() || s.status.is_some() || s.prompt.as_ref().is_some_and(|p| p.waiting())
        };
        if asked
            || self.feedback.is_some()
            || self.sheet.is_some()
            || self.arcade.is_some()
            || self.saving()
            || self.lent_key().is_some()
            || self.crank.is_some()
            || self.moment_svg(rotation, Instant::now()).is_some()
        {
            return None;
        }
        Some(note_svg(note, self.desk_words(), rotation))
    }

    /// The key of the desk looked at: the others stand back.
    pub(super) fn desk_looked(&self) -> Option<usize> {
        self.desks.down.as_ref().filter(|d| d.looked)?.control.strip_prefix("keys.")?.parse().ok()
    }
}

fn as_win(k: &Kept) -> Win {
    Win { id: k.id, exe: k.exe.clone(), path: k.path.clone(), ..Win::default() }
}

fn app(path: &str) -> sheet::App {
    sheet::app_of(&Win { exe: path.rsplit(['\\', '/']).next().unwrap_or(path).into(), path: path.into(), ..Win::default() })
}

/// The words a key gets when the action is put on it: no name of his own.
const PLAIN: [&str; 3] = ["Desk", "Biurko", "デスク"];

fn note_svg(note: &Note, words: Words, rotation: i32) -> String {
    let (state, todo) = match &note.at {
        Some(_) => (words.pick("is empty", "jest puste", "は空です"), words.pick("open windows here", "otwórz tu okna", "ここで開けます")),
        None => (words.pick("windows put away", "okna schowane", "しまいました"), ""),
    };
    let whose = if note.full { words.pick("your windows wait on", "okna czekają na", "ウィンドウはこちら") } else { words.pick("press to go back", "wróć, wciskając", "押すと戻る") };
    faces::empty_desk(&note.title, state, todo, whose, &note.back, rotation)
}

/// A desk's key: its programs' icons over its name; the one he is on is lit.
fn key_svg(title: &str, programs: &[String], here: bool, down: bool, (w, h): (f32, f32)) -> String {
    let main = programs.first().map(|p| app(p));
    let colour = main.as_ref().map_or_else(|| "#8a93a3".to_string(), |a| a.colour.clone());
    let strip = if here { 22.0 } else { 20.0 };
    let mut out = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="#101218"/>"##);
    if here {
        let _ = write!(out, r#"<rect width="{w}" height="{h}" fill="{colour}" fill-opacity=".5"/>"#);
    }
    let icons: Vec<_> = programs.iter().take(2).map(|p| app(p).icon).collect();
    let size = if icons.len() > 1 { 31.0 } else { 38.0 };
    let (middle, mut x) = ((h - strip) / 2.0 + 1.0, w / 2.0 - (icons.len() as f32 * size + (icons.len().max(1) - 1) as f32 * 5.0) / 2.0);
    if icons.is_empty() {
        out += &sheet::glyph("layers", w / 2.0, middle, 34.0, if here { "#ffffff" } else { "#8b929b" });
    }
    for icon in icons {
        out += &match icon {
            Some(uri) => format!(r#"<image href="{uri}" x="{x}" y="{}" width="{size}" height="{size}"/>"#, middle - size / 2.0),
            None => sheet::glyph("app-window", x + size / 2.0, middle, size, "#ffffff"),
        };
        x += size + 5.0;
    }
    // how many more programs lie there
    if programs.len() > 2 {
        let _ = write!(out, r##"<rect x="{}" y="3" width="21" height="14" rx="7" fill="#0a0a0c" fill-opacity=".85"/>"##, w - 24.0);
        out += &sheet::words(w - 13.5, 14.0, 11.0, "#ffffff", 700, "middle", &format!("+{}", programs.len() - 2));
    }
    let _ = write!(out, r#"<rect y="{}" width="{w}" height="{strip}" fill="{colour}"/>"#, h - strip);
    // inside the frame of a lit one
    let (size, room, up) = if here { (12.5, 14.0, 2.5) } else { (13.5, 7.0, 0.0) };
    let (rows, px) = render::fit(title, size, 10.0, w - room, false);
    out += &sheet::words(w / 2.0, h - strip / 2.0 + px * 0.35 - up, px, sheet::ink(&colour), 700, "middle", &rows[0]);
    if here {
        let _ = write!(out, r##"<rect x="2" y="2" width="{}" height="{}" rx="7" fill="none" stroke="#fff" stroke-width="3.5"/>"##, w - 4.0, h - 4.0);
    }
    if down {
        let _ = write!(out, r##"<rect width="{w}" height="{h}" fill="#fff" fill-opacity=".22"/>"##);
    }
    out + "</svg>"
}

/// A desk's key on the panel: which one, its desk, what it is called and whether it is down.
pub type Key = (usize, String, String, bool);

impl Desks {
    /// The desks' keys of a page, by the panel's own numbers. `own`: its first key in the profile's file, by which a desk is kept.
    pub fn keys(profile: &Profile, page: Option<&str>, first: usize, own: usize, looks: &[Look], language: &str) -> Vec<Key> {
        let titles = titles(profile, Words::of(language));
        (0..15)
            .filter_map(|i| {
                let id = super::control_id(page, &format!("keys.{}", first + i));
                let b = profile.controls.get(&id).filter(|b| b.action == ACTION)?;
                let name = name(b, &profile.id, &super::control_id(page, &format!("keys.{}", own + i)));
                let title = titles.get(&name).cloned().unwrap_or_default();
                Some((i, name, title, looks.get(i).is_some_and(|l| l.pressed)))
            })
            .collect()
    }

    /// Another text when they are to be drawn again.
    pub fn sign(&self, keys: &[Key]) -> String {
        let mut out = format!("<!--desks {} {}", self.frame, sheet::apps_read());
        for (i, name, title, down) in keys {
            let _ = write!(out, " {i}:{name}:{title}:{down}");
        }
        out.replace("--", "- -").replacen("<!- -", "<!--", 1) + "-->"
    }

    pub fn paint(&mut self, renderer: &Renderer, panel: &mut Pixmap, geometry: &PanelGeometry, rotation: i32, keys: &[Key]) {
        let rotation = rotation.rem_euclid(360);
        let (tw, th) = if rotation % 180 == 0 { (79usize, 75usize) } else { (75, 79) };
        for (i, (key, name, title, down)) in keys.iter().enumerate() {
            let none = Vec::new();
            // he starts on the first desk: it is lit before any press
            let first = self.last.fresh.as_ref().filter(|_| i == 0);
            let programs = first.or_else(|| self.last.of.get(name)).unwrap_or(&none);
            let svg = key_svg(title, programs, first.is_some() || self.last.here.as_ref() == Some(name), *down, (tw as f32, th as f32));
            if self.tops.get(key).is_none_or(|(was, _)| *was != svg) {
                match renderer.pixmap(&svg) {
                    Ok(p) => drop(self.tops.insert(*key, (svg, p))),
                    Err(e) => {
                        log::warn!("desk: {e}");
                        continue;
                    }
                }
            }
            let Some((_, top)) = self.tops.get(key) else { continue };
            let mut tile = vec![[0u8; 3]; tw * th];
            sheet::over(&mut tile, tw, th, top, 0);
            sheet::lay(panel, &tile, tw, th, geometry.key_rect(*key), rotation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: isize, exe: &str, minimised: bool) -> Win {
        Win { id, exe: exe.into(), path: format!("C:\\none\\{exe}"), minimised, ..Win::default() }
    }

    /// The windows of a pretended computer, which does what a move says.
    struct Pc(Vec<Win>);

    impl Pc {
        fn seen(&self) -> Vec<(Win, Rect)> {
            self.0.iter().filter(|w| !w.minimised).map(|w| (w.clone(), (0, 0, 100 * w.id as i32, 100))).collect()
        }

        fn up(&self) -> Vec<isize> {
            self.seen().iter().map(|(w, _)| w.id).collect()
        }

        fn press(&mut self, book: &mut Book, to: &str, stay: &[&str]) -> Move {
            let stay: Vec<String> = stay.iter().map(|s| (*s).into()).collect();
            let m = book.go(to, "a", &self.seen(), &stay, &self.0);
            for id in &m.back {
                let i = self.0.iter().position(|w| w.id == *id).unwrap();
                let mut w = self.0.remove(i);
                w.minimised = false;
                self.0.insert(0, w);
            }
            for w in &mut self.0 {
                w.minimised |= m.down.contains(&w.id);
            }
            m
        }
    }

    #[test]
    fn each_desk_gets_its_own_windows_back_in_their_order() {
        let mut pc = Pc(vec![win(1, "code.exe", false), win(2, "chrome.exe", false), win(3, "old.exe", true)]);
        let mut book = Book::default();
        assert_eq!(pc.press(&mut book, "b", &[]), Move { back: vec![], down: vec![2, 1] });
        assert!(pc.up().is_empty(), "a desk never used is a clean screen");
        pc.0.insert(0, win(4, "vlc.exe", false));
        pc.press(&mut book, "a", &[]);
        assert_eq!(pc.up(), [1, 2], "as they lay, the one used last in front; one that was down already stays down");
        pc.press(&mut book, "b", &[]);
        assert_eq!((pc.up(), book.here.as_deref()), (vec![4], Some("b")));
    }

    #[test]
    fn the_lit_key_goes_back_and_forth() {
        let mut pc = Pc(vec![win(1, "code.exe", false)]);
        let mut book = Book::default();
        pc.press(&mut book, "b", &[]);
        pc.press(&mut book, "b", &[]);
        assert_eq!((pc.up(), book.here.as_deref()), (vec![1], Some("a")));
        pc.press(&mut book, "a", &[]);
        assert_eq!((pc.up().len(), book.here.as_deref()), (0, Some("b")));
    }

    #[test]
    fn one_key_alone_clears_the_screen_and_brings_it_back() {
        let mut pc = Pc(vec![win(1, "code.exe", false), win(2, "chrome.exe", false)]);
        let mut book = Book::default();
        pc.press(&mut book, "a", &[]);
        assert_eq!((pc.up().len(), book.here.as_deref()), (0, None));
        // what he opens on the clean screen stays with him
        pc.0.insert(0, win(5, "calc.exe", false));
        pc.press(&mut book, "a", &[]);
        assert_eq!((pc.up(), book.here.as_deref()), (vec![1, 2, 5], Some("a")));
        pc.press(&mut book, "a", &[]);
        assert_eq!(book.of("a").len(), 3);
    }

    #[test]
    fn a_call_stays_and_a_window_is_on_one_desk() {
        let mut pc = Pc(vec![win(1, "Zoom.exe", false), win(2, "chrome.exe", false)]);
        let mut book = Book::default();
        pc.press(&mut book, "b", &["zoom"]);
        assert_eq!(pc.up(), [1], "the call goes on before his eyes");
        // he fetches chrome from the taskbar onto desk b: it is b's now
        pc.0[1].minimised = false;
        pc.press(&mut book, "a", &["zoom"]);
        assert_eq!(pc.up(), [1]);
        assert_eq!((book.of("a").len(), book.of("b").len()), (0, 1));
    }

    #[test]
    fn before_the_first_press_the_screen_is_the_first_desks() {
        let seen = Pc(vec![win(1, "code.exe", false)]).seen();
        let mut book = Book::default();
        assert_eq!(shown(&book, &seen, &[]).fresh.map(|p| p.len()), Some(1));
        book.go("a", "a", &seen, &[], &[]);
        let clean = shown(&book, &[], &[]);
        assert!(clean.fresh.is_none() && clean.here.is_none(), "a screen he cleared is no desk's");
    }

    #[test]
    fn closed_windows_and_reused_handles_are_let_go() {
        let mut pc = Pc(vec![win(1, "code.exe", false), win(2, "chrome.exe", false)]);
        let mut book = Book::default();
        pc.press(&mut book, "b", &[]);
        pc.0 = vec![win(2, "calc.exe", true)];
        assert_eq!(pc.press(&mut book, "a", &[]), Move::default(), "1 was closed, 2 is another program's now");
        pc.press(&mut book, "b", &[]);
        book.desks.insert("c".into(), vec![Kept { id: 9, exe: "x.exe".into(), path: String::new(), rect: (0, 0, 1, 1) }]);
        book.tidy(&pc.0);
        assert!(book.of("c").is_empty());
    }

    #[test]
    fn what_lies_where_outlives_a_restart() {
        let mut pc = Pc(vec![win(1, "code.exe", false)]);
        let mut book = Book::default();
        pc.press(&mut book, "b", &[]);
        let file = std::env::temp_dir().join(format!("hubdeck-desks-{}.json", std::process::id()));
        write(&book, &file);
        assert_eq!(read(&file), book);
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(read(&file), Book::default());
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_key_is_a_desk_of_its_own_unless_it_names_one() {
        let b = |params: serde_json::Value| Binding { action: ACTION.into(), params, look: Look::default(), accel: false, look_on: None, swap_turns: false };
        assert_eq!(name(&b(serde_json::json!({})), "p", "keys.3"), "p|keys.3");
        assert_eq!(name(&b(serde_json::json!({"desk": "own"})), "p", "two/keys.3"), "p|two/keys.3");
        assert_eq!(name(&b(serde_json::json!({"desk": "2"})), "p", "keys.3"), name(&b(serde_json::json!({"desk": "2"})), "q", "keys.9"));
    }

    #[test]
    fn desks_are_called_by_their_order_unless_he_named_them() {
        let key = |label: &str, desk: &str| serde_json::json!({"action": ACTION, "params": {"desk": desk}, "look": {"label": label}});
        let p: Profile = serde_json::from_value(serde_json::json!({"id": "p", "name": "P", "pages": [{"id": "z", "name": "Z"}, {"id": "a", "name": "A"}], "controls": {
            "keys.10": key("Biurko", "own"), "keys.9": key("Desk", "own"), "a/keys.0": key("", "own"), "z/keys.4": key("Work", "own"), "z/keys.5": key("Desk", "2"), "a/keys.7": key("", "2"),
        }}))
        .unwrap();
        let all = titles(&p, Words::Polish);
        let of = |n: &str| all[n].as_str();
        assert_eq!(
            [of("p|keys.9"), of("p|keys.10"), of("p|z/keys.4"), of("#2"), of("p|a/keys.0")],
            ["Biurko 1", "Biurko 3", "Work", "Biurko 2", "Biurko 5"],
            "main page first, a number in the settings stays that desk's"
        );
        assert_eq!(all.len(), 5);
    }

    #[test]
    fn where_a_press_goes() {
        let mut book = Book::default();
        assert_eq!((book.target("b", "a"), book.target("a", "a")), (Some("b".into()), None), "the first desk's own key clears the screen");
        book.go("b", "a", &[], &[], &[]);
        assert_eq!((book.target("b", "a"), book.target("c", "a")), (Some("a".into()), Some("c".into())));
    }

    /// `HUBDECK_SHEET=<dir> cargo test -p hubdeck --lib dump_desk_dials -- --ignored`: the dial at an empty desk.
    #[test]
    #[ignore = "writes pictures"]
    fn dump_desk_dials() {
        let dir = PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
        let r = Renderer::default();
        for (i, (at, title, back, words)) in [
            (Some("x"), "Biurko 2", "Biurko 1", Words::Polish),
            (Some("x"), "Desk 2", "Desk 1", Words::English),
            (Some("x"), "デスク 2", "デスク 1", Words::Japanese),
            (None, "Czysty ekran", "Biurko 1", Words::Polish),
            (Some("x"), "Montaż filmów", "Praca i poczta", Words::Polish),
        ]
        .into_iter()
        .enumerate()
        {
            let note = Note { at: at.map(Into::into), title: title.into(), back: back.into(), full: i != 1, since: Instant::now() };
            r.pixmap(&note_svg(&note, words, 0)).unwrap().save_png(dir.join(format!("desk-{i}.png"))).unwrap();
        }
    }

    #[test]
    fn a_key_shows_its_two_largest_programs_and_its_name() {
        let p = |n: &str, side: i32| (format!("C:\\none\\{n}.exe"), (0, 0, side, side));
        assert_eq!(programs(&[p("small", 10), p("large", 90), p("small", 20), p("mid", 50)]), ["C:\\none\\large.exe", "C:\\none\\mid.exe", "C:\\none\\small.exe"]);
        let all = programs(&[p("large", 90), p("mid", 50), p("small", 10)]);
        let svg = key_svg("Work", &all, true, false, (79.0, 75.0));
        assert!(svg.contains("Work") && svg.contains("+1") && svg.contains(r##"stroke="#fff""##));
        assert!(!key_svg("Work", &all[..1], false, false, (79.0, 75.0)).contains("+1"));
    }
}
