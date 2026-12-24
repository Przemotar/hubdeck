//! "Live cut-out" (owner, 2026-12-22: a part of any program, drawn round with the mouse, alive on a key): the part of a
//! window a key keeps, shown as it is now, also while the window is covered.
//!
//! The pictures come from [`super::wins`] (the system's thumbnails, one small window of ours read back), asked for only
//! while such a key is to be seen. They are in memory alone. The window is known by its program and its title when it was
//! picked, so it is found again after that program was started anew; until then the key wears the program's icon and name.
//! Picking is in [`super::cutpick`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use resvg::tiny_skia::Pixmap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::actions::param_str;
use super::profile::Look;
use super::render::{self, PanelGeometry, Renderer};
use super::sheet;
use super::wins::{self, Cut, Shots, View, Win};

pub const ACTION: &str = "core.cutout";

/// Its windows are looked for this often while one is missing, and whether they are still there.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// New pictures go on the keys at most this often: the reading's own pace.
const LIVE_EVERY: Duration = Duration::from_millis(110);

/// What a key keeps: the window and the part of it, in shares of its size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Spec {
    pub exe: String,
    /// The program's file, for its icon and name while no window of it is open.
    pub path: String,
    pub title: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Spec {
    /// The part kept in a binding's params; None before one was picked, or when what is there makes no sense.
    pub fn of(params: &Value) -> Option<Self> {
        let s: Self = serde_json::from_value(params.get("window")?.clone()).ok()?;
        let share = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        (!s.exe.trim().is_empty() && [s.x, s.y, s.w, s.h].into_iter().all(share) && s.w > 0.0 && s.h > 0.0).then_some(s)
    }

    fn cut(&self) -> Cut {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 65535.0).round() as u16;
        Cut { x: q(self.x), y: q(self.y), w: q(self.w).max(1), h: q(self.h).max(1) }
    }

    /// Which window: several parts of one are looked for once.
    fn window(&self) -> (String, String) {
        (self.exe.to_lowercase(), self.title.clone())
    }

    fn as_win(&self) -> Win {
        Win { id: 0, exe: self.exe.clone(), path: self.path.clone(), title: self.title.clone(), minimised: false }
    }
}

/// The window meant among those open now (the one used last first): of the same program, with the same title, else the title
/// most like it, else the program's one used last.
fn find(all: &[Win], exe: &str, title: &str) -> Option<Win> {
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(str::to_string).collect::<std::collections::HashSet<_>>();
    let meant = words(title);
    let same: Vec<&Win> = all.iter().filter(|w| w.exe.eq_ignore_ascii_case(exe)).collect();
    if let Some(w) = same.iter().find(|w| w.title == title) {
        return Some((*w).clone());
    }
    // `max_by_key` keeps the last of equals, the first is the one used last
    same.iter().rev().max_by_key(|w| words(&w.title).intersection(&meant).count()).map(|w| (*w).clone())
}

/// Whether `found` is the window meant by more than being the program's: the same title, or a word of it that is not just
/// the program's own name at its end ("... - Google Chrome").
fn sure(found: &str, title: &str) -> bool {
    let cut = [" - ", " \u{2013} ", " \u{2014} "].iter().filter_map(|dash| title.rfind(dash)).max();
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(str::to_string).collect::<std::collections::HashSet<_>>();
    let name = cut.map(|at| words(&title[at..])).unwrap_or_default();
    let meant = words(&title[..cut.unwrap_or(title.len())]);
    found == title || words(found).iter().any(|w| meant.contains(w) && !name.contains(w))
}

type Found = HashMap<(String, String), (isize, bool)>;

/// The window found last for each program and title, and whether it was a sure match. It outlives the [`Cuts`]: after a
/// sheet or another page the title may have changed, and the search by it would take another window of the program.
static LAST: LazyLock<Mutex<Found>> = LazyLock::new(Mutex::default);

fn last() -> std::sync::MutexGuard<'static, Found> {
    LAST.lock().unwrap_or_else(|e| e.into_inner())
}

/// The box was just drawn on the window `id`: that one, not another with the same title.
pub fn remember(spec: &Spec, id: isize) {
    if id != 0 {
        last().insert(spec.window(), (id, true));
    }
}

/// The window to show: the one `held` from before while it is open and of the same program. One held only for being the
/// program's last used gives way to a sure match.
fn choose(all: &[Win], exe: &str, title: &str, held: Option<(isize, bool)>) -> Option<(Win, bool)> {
    let kept = held.filter(|h| h.0 != 0).and_then(|(id, sure)| all.iter().find(|w| w.id == id && w.exe.eq_ignore_ascii_case(exe)).map(|w| (w.clone(), sure)));
    if let Some((_, true)) = kept {
        return kept;
    }
    let best = find(all, exe, title).map(|w| {
        let is = sure(&w.title, title);
        (w, is)
    });
    match best {
        Some((_, true)) => best,
        _ => kept.or(best),
    }
}

/// Finds the windows on a thread of its own: listing them asks every program's file name.
#[derive(Default)]
struct Finder {
    want: Mutex<Vec<(String, String)>>,
    /// Each with whether it is a sure match.
    found: Mutex<HashMap<(String, String), (Win, bool)>>,
    /// Another number when a window came or went.
    version: AtomicU64,
    stop: AtomicBool,
}

impl Finder {
    fn run(&self) {
        let mut looked: Option<Instant> = None;
        let mut had: Vec<(String, String)> = Vec::new();
        while !self.stop.load(Ordering::Relaxed) {
            let want = self.want.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if want != had || looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
                looked = Some(Instant::now());
                let mut found = self.found.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let before: Vec<_> = want.iter().map(|k| found.get(k).map(|w| w.0.id)).collect();
                // the one found stays the one while it lives, whatever its title says by now (a browser's next page)
                found.retain(|k, w| want.contains(k) && wins::alive(w.0.id));
                // looked for: one that is missing, held only as the program's last used, or picked anew meanwhile
                let open: Vec<_> = {
                    let last = last();
                    want.iter().filter(|k| found.get(*k).is_none_or(|(w, sure)| !sure || last.get(*k).is_some_and(|l| l.0 != w.id))).collect()
                };
                if !open.is_empty() {
                    let all = wins::list_for_cuts();
                    for k in open {
                        let held = last().get(k).copied().or_else(|| found.get(k).map(|(w, sure)| (w.id, *sure)));
                        if let Some((w, sure)) = choose(&all, &k.0, &k.1, held) {
                            if w.id != 0 {
                                last().insert(k.clone(), (w.id, sure));
                            }
                            found.insert(k.clone(), (w, sure));
                        }
                    }
                }
                let after: Vec<_> = want.iter().map(|k| found.get(k).map(|w| w.0.id)).collect();
                *self.found.lock().unwrap_or_else(|e| e.into_inner()) = found;
                if before != after || want != had {
                    self.version.fetch_add(1, Ordering::Relaxed);
                }
                had = want;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}

/// Whether what a cut-out shows has stopped: it changed for a while, and then stands.
#[derive(Default)]
struct Pace {
    last: Option<wins::Shot>,
    /// The seconds in which it changed, since it last stood.
    seconds: Vec<u64>,
    changed: Option<Instant>,
    /// Since when the window has been down.
    waiting: Option<Instant>,
}

/// So many different seconds of changes make it something that goes on (an export, a download), not a word that changed.
const GOES_ON: usize = 6;
/// And so long without one means it is over.
const STANDS: Duration = Duration::from_secs(12);

impl Pace {
    /// The window is minimised: its picture stands because nothing draws it, not because the work is over.
    fn wait(&mut self, now: Instant) {
        self.waiting.get_or_insert(now);
    }

    /// `shot`: what is seen now. True once, when it has stopped.
    fn step(&mut self, shot: &wins::Shot, begun: Instant, now: Instant) -> bool {
        if let Some(since) = self.waiting.take() {
            // on where it was: the time down is no still time, and what differs after it is no change
            self.changed = self.changed.map(|at| at + now.duration_since(since));
            self.last = None;
        }
        if self.last.as_ref().is_none_or(|l| !Arc::ptr_eq(l, shot)) {
            // the first picture is no change
            if self.last.replace(shot.clone()).is_some() {
                let second = now.duration_since(begun).as_secs();
                if self.seconds.last() != Some(&second) {
                    self.seconds.push(second);
                }
                self.changed = Some(now);
            }
            return false;
        }
        if self.changed.is_none_or(|at| now.duration_since(at) < STANDS) {
            return false;
        }
        self.changed = None;
        std::mem::take(&mut self.seconds).len() >= GOES_ON
    }
}

/// Whether the window is down on the taskbar now.
#[cfg(windows)]
fn minimised(id: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::IsIconic;
    // SAFETY: a plain query; a stale handle only says no.
    unsafe { IsIconic(HWND(id as *mut _)) }.as_bool()
}

#[cfg(not(windows))]
fn minimised(_: isize) -> bool {
    false
}

/// A key that shows a cut-out now.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// `keys.3`, `two/keys.17`
    pub control: String,
    pub spec: Spec,
    /// The deck lies turned by a quarter: a key is higher than wide as one looks at it.
    pub sideways: bool,
    /// The edge says when it stopped.
    pub tells: bool,
}

/// The cut-outs to be seen now. Dropped when none is.
pub struct Cuts {
    begun: Instant,
    places: Vec<Place>,
    finder: Arc<Finder>,
    shots: Shots,
    shown: Vec<View>,
    seen: (u64, u64),
    drawn_at: Instant,
    paces: HashMap<String, Pace>,
    /// Counts what was drawn: another number is another picture.
    pub frame: u64,
    /// A key's words over its picture, drawn once for what they are.
    tops: HashMap<String, (String, Pixmap)>,
}

impl Drop for Cuts {
    fn drop(&mut self) {
        self.finder.stop.store(true, Ordering::Relaxed);
    }
}

impl Cuts {
    pub fn start(places: Vec<Place>) -> Self {
        let finder = Arc::new(Finder::default());
        let now = Instant::now();
        let mut cuts = Self {
            begun: now,
            places: Vec::new(),
            finder: finder.clone(),
            shots: Shots::start(),
            shown: Vec::new(),
            seen: (0, 0),
            drawn_at: now,
            paces: HashMap::new(),
            frame: 0,
            tops: HashMap::new(),
        };
        cuts.places(places);
        if let Err(e) = std::thread::Builder::new().name("cut-out windows".into()).spawn(move || finder.run()) {
            log::warn!("cut-outs: {e}");
        }
        cuts
    }

    /// These keys from now on.
    pub fn places(&mut self, places: Vec<Place>) {
        if places == self.places {
            return;
        }
        let mut want: Vec<_> = places.iter().map(|p| p.spec.window()).collect();
        want.sort();
        want.dedup();
        *self.finder.want.lock().unwrap_or_else(|e| e.into_inner()) = want;
        sheet::read_apps(places.iter().map(|p| p.spec.path.clone()).collect());
        self.paces.retain(|c, _| places.iter().any(|p| p.control == *c));
        self.tops.retain(|c, _| places.iter().any(|p| p.control == *c));
        self.places = places;
        self.look();
        self.frame += 1;
    }

    pub fn window(&self, spec: &Spec) -> Option<Win> {
        self.finder.found.lock().unwrap_or_else(|e| e.into_inner()).get(&spec.window()).map(|w| w.0.clone())
    }

    fn view(&self, place: &Place) -> Option<View> {
        let (w, h) = size(place.sideways);
        self.window(&place.spec).map(|win| View { id: win.id, cut: Some(place.spec.cut()), w: w as u16, h: h as u16 })
    }

    fn look(&mut self) {
        let mut views: Vec<View> = Vec::new();
        for v in self.places.iter().filter_map(|p| self.view(p)) {
            if !views.contains(&v) {
                views.push(v);
            }
        }
        if views != self.shown {
            self.shots.show(views.clone());
            self.shown = views;
        }
    }

    /// Called at each turn of the engine: whether the keys are to be drawn again, and whether something that went on has
    /// stopped on a key that says so.
    pub fn tick(&mut self, now: Instant) -> (bool, bool) {
        if now.duration_since(self.drawn_at) < LIVE_EVERY {
            return (false, false);
        }
        self.drawn_at = now;
        let mut stopped = false;
        for p in self.places.iter().filter(|p| p.tells) {
            let Some(view) = self.view(p) else { continue };
            if minimised(view.id) {
                self.paces.entry(p.control.clone()).or_default().wait(now);
            } else if let Some(shot) = self.shots.of(&view) {
                stopped |= self.paces.entry(p.control.clone()).or_default().step(&shot, self.begun, now);
            }
        }
        let seen = (self.shots.version(), self.finder.version.load(Ordering::Relaxed) + sheet::apps_read());
        if seen == self.seen {
            return (false, stopped);
        }
        if seen.1 != self.seen.1 {
            self.look();
        }
        self.seen = seen;
        self.frame += 1;
        (true, stopped)
    }

    fn place(&self, control: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.control == control)
    }

    /// The live picture for a key, when there is one.
    fn shot(&self, control: &str) -> Option<wins::Shot> {
        self.shots.of(&self.view(self.place(control)?)?)
    }

    /// The key's look while it has no picture; `look`: the user's own.
    pub fn look_of(&self, control: &str, look: Look) -> Look {
        let Some(place) = self.place(control) else { return look };
        if self.shot(control).is_some() {
            // its picture is laid over it, nothing is to be drawn under that
            return Look { bg: Some("#000000".into()), pressed: look.pressed, ..Look::default() };
        }
        resting(&place.spec, look)
    }

    /// The live pictures over their keys. `keys`: each key of the panel, its control and whether it is held down.
    pub fn paint(&mut self, renderer: &Renderer, panel: &mut Pixmap, geometry: &PanelGeometry, rotation: i32, keys: &[(usize, String, Option<String>, bool)]) {
        let rotation = rotation.rem_euclid(360);
        for (key, control, label, down) in keys {
            let Some(shot) = self.shot(control) else { continue };
            let (tw, th) = size(rotation % 180 != 0);
            if shot.len() != tw * th * 4 {
                continue; // read for the deck as it lay before
            }
            let mut tile: Vec<[u8; 3]> = shot.as_chunks::<4>().0.iter().map(|p| [p[0], p[1], p[2]]).collect();
            if let Some(top) = self.top(renderer, control, label.as_deref(), tw, th) {
                sheet::over(&mut tile, tw, th, top, 0);
            }
            if *down {
                tile.iter_mut().flatten().for_each(|c| *c = c.saturating_add((255 - *c) / 4));
            }
            sheet::lay(panel, &tile, tw, th, geometry.key_rect(*key), rotation);
        }
    }

    fn top(&mut self, renderer: &Renderer, control: &str, label: Option<&str>, tw: usize, th: usize) -> Option<&Pixmap> {
        let label = label.map(str::trim).filter(|l| !l.is_empty())?;
        let svg = strip(label, tw as f32, th as f32);
        if self.tops.get(control).is_none_or(|(was, _)| *was != svg) {
            let drawn = renderer.pixmap(&svg).inspect_err(|e| log::warn!("cut-out: {e}")).ok()?;
            self.tops.insert(control.to_string(), (svg, drawn));
        }
        self.tops.get(control).map(|(_, p)| p)
    }
}

/// A key's window as one looks at it.
fn size(sideways: bool) -> (usize, usize) {
    if sideways { (75, 79) } else { (79, 75) }
}

/// The user's own label at the foot of the picture.
fn strip(label: &str, w: f32, h: f32) -> String {
    let (rows, px) = render::fit(label, 13.0, 9.5, w - 8.0, false);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect y="{}" width="{w}" height="19" fill="#0a0a0c" fill-opacity=".78"/>{}</svg>"##,
        h - 19.0,
        sheet::words(w / 2.0, h - 5.5, px, "#ffffff", 600, "middle", &rows[0])
    )
}

/// A key without its picture: no window of the program is open, or nothing was picked yet. The program's icon and name, dim.
pub fn resting(spec: &Spec, look: Look) -> Look {
    let app = sheet::app_of(&spec.as_win());
    let own = look.label.as_deref().is_some_and(|l| !l.trim().is_empty());
    Look {
        label: if own { look.label.clone() } else { Some(app.name) },
        fit: app.icon.is_some().then(|| "icon".to_string()).or(look.fit.clone()),
        image: app.icon,
        icon: look.icon.clone().or_else(|| Some("crop".into())),
        fg: Some("#9a9fab".into()),
        bg: Some("#121317".into()),
        ..look
    }
}

/// Whether the edge is to say that it stopped.
pub fn tells(params: &Value) -> bool {
    param_str(params, "tell") == "on"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn win(id: isize, exe: &str, title: &str) -> Win {
        Win { id, exe: exe.into(), title: title.into(), ..Win::default() }
    }

    #[test]
    fn what_a_key_keeps_is_checked() {
        let of = |v: Value| Spec::of(&json!({ "window": v }));
        assert_eq!(Spec::of(&json!({})), None);
        assert_eq!(of(json!(null)), None);
        assert_eq!(of(json!({"exe": "a.exe"})), None, "no part");
        assert_eq!(of(json!({"exe": "a.exe", "x": 0.1, "y": 0.2, "w": 1.5, "h": 0.1})), None);
        assert_eq!(of(json!({"exe": " ", "x": 0.1, "y": 0.2, "w": 0.5, "h": 0.1})), None);
        let s = of(json!({"exe": "a.exe", "title": "T", "x": 0.0, "y": 0.5, "w": 1.0, "h": 0.5})).unwrap();
        assert_eq!(s.cut(), Cut { x: 0, y: 32768, w: 65535, h: 32768 });
    }

    #[test]
    fn the_window_is_found_again() {
        let all = [win(1, "Resolve.exe", "Media"), win(2, "chrome.exe", "Mail - Chrome"), win(3, "chrome.exe", "Match 2:1 live - Chrome"), win(4, "chrome.exe", "Match 1:1 live - Chrome")];
        let to = |exe: &str, title: &str| find(&all, exe, title).map(|w| w.id);
        assert_eq!(to("CHROME.EXE", "Match 1:1 live - Chrome"), Some(4), "the same title");
        assert_eq!(to("chrome.exe", "Match 3:1 live - Chrome"), Some(3), "the most alike, of two the one used last");
        assert_eq!(to("chrome.exe", "Something else"), Some(2), "else the program's one used last");
        assert_eq!(to("resolve.exe", "Export 40 %"), Some(1));
        assert_eq!(to("notepad.exe", "Mail - Chrome"), None, "never another program's");
    }

    #[test]
    fn only_what_went_on_and_stands_has_stopped() {
        let begun = Instant::now();
        let at = |ms: u64| begun + Duration::from_millis(ms);
        let shot = |n: u8| Arc::new(vec![n; 4]);
        // a word that changed twice: nothing
        let mut p = Pace::default();
        let (a, b, c) = (shot(1), shot(2), shot(3));
        assert!(!p.step(&a, begun, at(0)) && !p.step(&b, begun, at(1000)) && !p.step(&c, begun, at(2000)));
        assert!(!p.step(&c, begun, at(60_000)));
        // an export: changes for twenty seconds, then stands
        let mut p = Pace::default();
        let mut last = shot(0);
        for i in 0..100u64 {
            last = shot(i as u8);
            assert!(!p.step(&last, begun, at(i * 200)));
        }
        assert!(!p.step(&last, begun, at(29_000)), "not yet");
        assert!(p.step(&last, begun, at(32_000)), "it stopped");
        assert!(!p.step(&last, begun, at(33_000)) && !p.step(&last, begun, at(90_000)), "said once");
        // it goes on again and stops again
        for i in 0..50u64 {
            last = shot(200 - i as u8);
            assert!(!p.step(&last, begun, at(100_000 + i * 200)));
        }
        assert!(p.step(&last, begun, at(125_000)));
    }

    #[test]
    fn a_minimised_window_has_not_stopped() {
        let begun = Instant::now();
        let at = |ms: u64| begun + Duration::from_millis(ms);
        let shot = |n: u8| Arc::new(vec![n; 4]);
        let mut p = Pace::default();
        let mut last = shot(0);
        for i in 0..100u64 {
            last = shot(i as u8);
            assert!(!p.step(&last, begun, at(i * 200)));
        }
        // down for a minute, four seconds after the last change
        assert!(!p.step(&last, begun, at(23_800)));
        for s in 24..84u64 {
            p.wait(at(s * 1000));
        }
        // back: what is left of the still time is still to pass
        assert!(!p.step(&shot(250), begun, at(84_000)), "the first picture after is no change");
        let last = p.last.clone().unwrap();
        assert!(!p.step(&last, begun, at(90_000)), "not yet");
        assert!(p.step(&last, begun, at(93_000)), "it stopped");
    }

    #[test]
    fn the_window_found_before_comes_first() {
        let all = [win(1, "chrome.exe", "Mail - Google Chrome"), win(2, "chrome.exe", "News - Google Chrome"), win(3, "notes.exe", "Export")];
        let to = |title: &str, held| choose(&all, "chrome.exe", title, held).map(|(w, sure)| (w.id, sure));
        let title = "Export 40 % - Google Chrome";
        assert_eq!(to(title, Some((2, true))), Some((2, true)), "held, whatever its title says by now");
        assert_eq!(to(title, None), Some((1, false)), "the program's name in a title is no match");
        assert_eq!(to(title, Some((2, false))), Some((2, false)), "no better one: it stays");
        assert_eq!(to("News - Google Chrome", Some((1, false))), Some((2, true)), "a better one has come");
        assert_eq!(to(title, Some((3, true))), Some((1, false)), "the handle is another program's now");
        assert_eq!(to(title, Some((9, true))), Some((1, false)), "the handle is gone");
    }

    #[test]
    fn a_picked_window_is_remembered_beyond_its_keys() {
        let spec = Spec { exe: "Remembered.exe".into(), title: "T".into(), ..Spec::default() };
        remember(&spec, 7);
        assert_eq!(last().get(&spec.window()), Some(&(7, true)));
    }

    #[test]
    fn a_key_without_its_window_says_whose_it_is() {
        let spec = Spec { exe: "notes.exe".into(), w: 1.0, h: 1.0, ..Spec::default() };
        let look = resting(&spec, Look::default());
        assert_eq!((look.label.as_deref(), look.icon.as_deref()), (Some("Notes"), Some("crop")));
        assert_eq!(resting(&spec, Look { label: Some("My export".into()), ..Look::default() }).label.as_deref(), Some("My export"));
    }
}
