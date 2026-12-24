//! "Help improve HubDeck" (owner, 2026-12-17; once a day since 2026-12-22, once a week for a yes to the older list): only after the user said yes, the
//! numbers that say what is used and what breaks. Every name in a report is an identifier from
//! HubDeck's own code (an action, a preset, a place in the source); nothing a person typed, no
//! address, no serial number; of programs only those on a closed list (`PROGRAMS`), any other is "other". The window shows the very report before the yes and after it.
//! The server: `server/insights/`.
//!
//! Counting starts with the yes; a no (or switching it off) forgets the counts and asks the server
//! to delete what this installation sent.
//!
//! How long an action stands on the deck and which places of the window are opened came with 0.3.0 (owner, 2026-12-21).
//! Who said yes before that said yes to a shorter list: they are asked once whether the report may say more, and until
//! they say so neither is counted (`File::wider`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State};

use super::Engine;
use super::profile::{Profile, Settings};

/// Where reports go. Empty = this build has no server: nothing is asked, counted or sent.
const ENDPOINT: &str = "https://hubdeck-insights.przemotar.workers.dev";
/// A test copy's server (`HUBDECK_AUTOMATION` only), e.g. a local `wrangler dev`.
const TEST_ENDPOINT: &str = "HUBDECK_INSIGHTS_URL";

/// Days between reports: of who said yes to the list of 0.3.0, and of who has only said yes to the one before.
const EVERY_DAYS: i64 = 1;
const EVERY_DAYS_BEFORE: i64 = 7;
const SAVE_EVERY: Duration = Duration::from_secs(120);
/// A knob turned is one use, not one a detent.
const ONE_TURN: Duration = Duration::from_secs(5);
/// Different places of errors kept in a week.
const MAX_PLACES: usize = 60;

/// The programs a report may name when they have a key, a knob or a profile; a test keeps this and the server's list the same.
const PROGRAMS: [&str; 63] = [
    "1password",
    "adobeaudition",
    "afterfx",
    "battle.net",
    "bitwarden",
    "blender",
    "brave",
    "calculator",
    "chrome",
    "claude",
    "code",
    "cs2",
    "cursor",
    "davinci-resolve",
    "discord",
    "ea",
    "epicgameslauncher",
    "excel",
    "explorer",
    "figma",
    "firefox",
    "gimp",
    "gog-galaxy",
    "illustrator",
    "inkscape",
    "keepass",
    "krita",
    "lightroom",
    "msedge",
    "notepad",
    "notepad++",
    "notion",
    "obs64",
    "obsidian",
    "olk",
    "onenote",
    "opera",
    "outlook",
    "photoshop",
    "powerpnt",
    "powershell",
    "premiere-pro",
    "reaper",
    "rider",
    "signal",
    "slack",
    "spotify",
    "starcitizen",
    "steam",
    "streamlabs-obs",
    "teams",
    "telegram",
    "thunderbird",
    "tidal",
    "unity",
    "unrealeditor",
    "vivaldi",
    "vlc",
    "whatsapp",
    "windowsterminal",
    "winword",
    "zen",
    "zoom",
];

/// The presets of Deck look by name (`engine.ts` THEMES; a test keeps the two the same). Any other
/// name in a profile (a trial, a file edited by hand) is not sent.
const PRESETS: [&str; 31] = [
    "halloween-hill",
    "halloween-hollow",
    "halloween-night",
    "halloween-lanterns",
    "halloween-spooky",
    "poland-autumn",
    "poland-hunt",
    "japan-sakura",
    "japan-koi",
    "japan-tokyo-rain",
    "calm-aquarium",
    "calm-fireplace",
    "clockwork",
    "calm-lava-lamp",
    "calm-summer-night",
    "newyear-midnight",
    "christmas-gingerbread",
    "christmas-first-star",
    "christmas-tree",
    "winter-aurora",
    "winter-frost-pane",
    "matrix-rain",
    "dev-editor",
    "neon-synthwave",
    "neon-circuit",
    "studio-ink",
    "studio-impasto",
    "space-nebula",
    "space-orbit",
    "music-spectrum",
    "music-vinyl",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
struct Uses {
    used: u64,
    failed: u64,
}

/// How long an action was to be seen, seconds.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Stood {
    keys: u64,
    dial: u64,
}

/// The places of the window (`Shell.tsx` Place); no other name is counted.
const PLACES: [&str; 6] = ["deck", "look", "games", "assistant", "services", "settings"];

/// A preset on the keys: how long, and how often the user put it on a profile.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Shown {
    seconds: u64,
    picked: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct Counts {
    actions: BTreeMap<String, Uses>,
    /// By preset; `none`: keys without the living deck, `own`: layers of the user's own making.
    shown: BTreeMap<String, Shown>,
    /// Screensavers, seconds.
    savers: BTreeMap<String, u64>,
    /// By action, on the page that shows and on the dial.
    stood: BTreeMap<String, Stood>,
    /// How often each place of the window was opened.
    places: BTreeMap<String, u64>,
    errors: BTreeMap<String, u64>,
    crashes: u64,
}

/// `insights.json`
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct File {
    /// The question was answered (either way): it does not come back by itself.
    asked: bool,
    /// The day of that answer (none for answers before 0.3.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    asked_on: Option<String>,
    on: bool,
    /// The yes was to the list of 0.3.0, with the time on the deck and the window's places.
    wider: bool,
    /// A control was set in the window since the yes: the deck is not only what the start or the assistant made.
    by_hand: bool,
    /// Whether the report may say more was asked of who had said yes before, and answered.
    asked_wider: bool,
    /// A random number of this installation, made at the yes, gone at the no.
    install: Option<String>,
    /// The day counting started, or of the last report sent (`2026-12-17`).
    since: Option<String>,
    sent: Option<String>,
    counts: Counts,
    /// Numbers of installations to delete at the server (switched off while offline, too).
    forget: Vec<String>,
}

struct State_ {
    path: PathBuf,
    file: File,
    saved: Instant,
    dirty: bool,
    last_turn: BTreeMap<String, Instant>,
    /// On the keys now (a preset, or a screensaver: true) and since when it is not yet counted.
    now: Option<(String, bool, Instant)>,
    /// Each profile's preset as last seen: another one is the user's pick, a change of profile is not.
    /// Only in memory, by the profile's id.
    worn: BTreeMap<String, String>,
    /// Up to when what stands on the deck is counted.
    stood_at: Option<Instant>,
}

static STATE: Mutex<Option<State_>> = Mutex::new(None);
/// Read on every log line: no lock for those who said no.
static ON: AtomicBool = AtomicBool::new(false);
static WAKE: OnceLock<crossbeam_channel::Sender<()>> = OnceLock::new();

fn with<T>(f: impl FnOnce(&mut State_) -> T) -> Option<T> {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(f)
}

impl State_ {
    fn save(&mut self) {
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.file) {
            let _ = super::profile::write_atomic(&self.path, &bytes);
        }
        self.saved = Instant::now();
        self.dirty = false;
    }

    fn changed(&mut self) {
        self.dirty = true;
        if self.saved.elapsed() >= SAVE_EVERY {
            self.save();
        }
    }
}

pub(super) fn endpoint() -> Option<String> {
    let url = match crate::automation::get() {
        Some(_) => std::env::var(TEST_ENDPOINT).unwrap_or_default(),
        None => ENDPOINT.to_string(),
    };
    (!url.is_empty()).then(|| url.trim_end_matches('/').to_string())
}

pub(super) fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Whole days from `from` to `to` (both start with `2026-12-17`); None when one is not a day.
pub(super) fn days_between(from: &str, to: &str) -> Option<i64> {
    let day = |s: &str| chrono::NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok();
    Some((day(to)? - day(from)?).num_days())
}

pub fn init(data_dir: &Path) {
    if endpoint().is_none() {
        return;
    }
    let path = data_dir.join("insights.json");
    let file: File = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut s = State_ { path, file, saved: Instant::now(), dirty: false, last_turn: BTreeMap::new(), now: None, worn: BTreeMap::new(), stood_at: None };
    // the guard leaves a crash report beside: one more crash for the next report
    if s.file.on && data_dir.join(crate::guard::REPORT).is_file() {
        s.file.counts.crashes += 1;
        s.save();
    }
    ON.store(s.file.on, Ordering::Relaxed);
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
}

/// The sender: looks once an hour (and when the switch moves) whether a report is due.
pub fn start(app: AppHandle) {
    if endpoint().is_none() {
        return;
    }
    let (tx, rx) = crossbeam_channel::unbounded();
    let _ = WAKE.set(tx);
    let first = if crate::automation::get().is_some() { Duration::from_secs(1) } else { Duration::from_secs(180) };
    let spawned = std::thread::Builder::new().name("insights".into()).spawn(move || {
        let mut wait = first;
        loop {
            let _ = rx.recv_timeout(wait);
            wait = Duration::from_secs(3600);
            tick(&app);
        }
    });
    if let Err(e) = spawned {
        log::warn!("usage reports: no thread: {e}");
    }
}

fn tick(app: &AppHandle) {
    let Some(url) = endpoint() else { return };
    let agent: ureq::Agent = super::calls::builder().timeout_global(Some(Duration::from_secs(15))).build().into();
    for install in with(|s| s.file.forget.clone()).unwrap_or_default() {
        match agent.delete(format!("{url}/v1/usage/{install}")).call() {
            Ok(_) => {
                with(|s| {
                    s.file.forget.retain(|i| *i != install);
                    s.save();
                });
                log::info!("usage reports: what this installation sent is deleted");
            }
            Err(e) => log::info!("usage reports: the server did not delete yet: {e}"),
        }
    }
    let due = with(|s| {
        s.file.on
            && s.file.install.is_some()
            && s.file.sent.as_deref().and_then(|d| days_between(d, &today())).is_none_or(|d| !(0..if s.file.wider { EVERY_DAYS } else { EVERY_DAYS_BEFORE }).contains(&d))
    })
    .unwrap_or(false);
    if !due {
        return;
    }
    let engine = app.state::<Engine>();
    let Some((report, counted)) = current(&engine, false) else { return };
    match agent.post(format!("{url}/v1/usage")).send_json(&report) {
        Ok(_) => {
            with(|s| {
                // a no while the report was on its way: nothing is written back
                if !s.file.on {
                    return;
                }
                s.file.counts = minus(&s.file.counts, &counted);
                s.file.sent = Some(today());
                s.file.since = Some(today());
                s.save();
            });
            log::info!("usage reports: a report is sent");
        }
        Err(e) => log::info!("usage reports: not sent, tried again in an hour: {e}"),
    }
}

/// What was counted while the report was on its way stays for the next one.
fn minus(all: &Counts, sent: &Counts) -> Counts {
    let mut left = all.clone();
    for (id, u) in &sent.actions {
        if let Some(l) = left.actions.get_mut(id) {
            l.used = l.used.saturating_sub(u.used);
            l.failed = l.failed.saturating_sub(u.failed);
        }
    }
    left.actions.retain(|_, u| u.used + u.failed > 0);
    for (id, p) in &sent.shown {
        if let Some(l) = left.shown.get_mut(id) {
            l.seconds = l.seconds.saturating_sub(p.seconds);
            l.picked = l.picked.saturating_sub(p.picked);
        }
    }
    left.shown.retain(|_, p| p.seconds + p.picked > 0);
    for (id, n) in &sent.savers {
        if let Some(l) = left.savers.get_mut(id) {
            *l = l.saturating_sub(*n);
        }
    }
    left.savers.retain(|_, n| *n > 0);
    for (id, t) in &sent.stood {
        if let Some(l) = left.stood.get_mut(id) {
            l.keys = l.keys.saturating_sub(t.keys);
            l.dial = l.dial.saturating_sub(t.dial);
        }
    }
    left.stood.retain(|_, t| t.keys + t.dial > 0);
    for (place, n) in &sent.places {
        if let Some(l) = left.places.get_mut(place) {
            *l = l.saturating_sub(*n);
        }
    }
    left.places.retain(|_, n| *n > 0);
    for (place, n) in &sent.errors {
        if let Some(l) = left.errors.get_mut(place) {
            *l = l.saturating_sub(*n);
        }
    }
    left.errors.retain(|_, n| *n > 0);
    left.crashes = left.crashes.saturating_sub(sent.crashes);
    left
}

/// The action's own name when it is HubDeck's, else that it is a plugin's.
fn action_name(id: &str) -> Option<&'static str> {
    static BUILT_IN: OnceLock<BTreeSet<&'static str>> = OnceLock::new();
    if id.is_empty() {
        return None;
    }
    let known = BUILT_IN.get_or_init(|| super::actions::catalog().into_iter().map(|a| a.id).collect());
    Some(known.get(id).copied().unwrap_or("plugin"))
}

/// A control did its action. `turn`: a knob, a roller or a fader moved (one use per movement).
pub fn note_action(id: &str, turn: bool, failed: bool) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let Some(name) = action_name(id) else { return };
    with(|s| {
        let now = Instant::now();
        let same = turn && s.last_turn.insert(name.to_string(), now).is_some_and(|t| now - t < ONE_TURN);
        let uses = s.file.counts.actions.entry(name.to_string()).or_default();
        if !same {
            uses.used += 1;
        }
        if failed {
            uses.failed += 1;
        }
        s.changed();
    });
}

pub fn counting() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The name a look goes by in a report.
fn look_name(theme: Option<&str>) -> &'static str {
    match theme {
        None => "none",
        Some(t) => PRESETS.iter().find(|p| **p == t).copied().unwrap_or("own"),
    }
}

fn saver_name(id: &str) -> &'static str {
    // a preset of Deck look as the screensaver is `preset:<its name>`
    let id = id.strip_prefix("preset:").unwrap_or(id);
    PRESETS.iter().copied().chain(super::saver::SCENES.iter().map(|s| s.0)).find(|s| *s == id).unwrap_or("other")
}

/// What the keys show: (the profile's id, its preset, the screensaver if it runs); None = dark. Called
/// at every tick of the engine; a whole second is counted at the earliest.
pub fn note_shown(what: Option<(&str, Option<&str>, Option<&str>)>) {
    with(|s| s.shown(what, Instant::now()));
}

/// Whether a second or more of what stands on the deck is still to be counted: the engine asks at every tick and
/// gathers the actions only then.
pub fn stood_due() -> bool {
    ON.load(Ordering::Relaxed) && with(|s| s.file.wider && s.stood_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(1))).unwrap_or(false)
}

/// The actions to be seen now, on the keys' page that shows and on the dial; none while the screens are dark or show
/// something else.
pub fn note_stood(keys: &[&str], dial: &[&str]) {
    with(|s| s.stood(keys, dial, Instant::now()));
}

impl State_ {
    fn stood(&mut self, keys: &[&str], dial: &[&str], at: Instant) {
        let since = self.stood_at.replace(at);
        let Some(seconds) = since.map(|s| at.duration_since(s).as_secs()).filter(|_| self.file.wider) else { return };
        if seconds == 0 {
            self.stood_at = since;
            return;
        }
        // a computer that slept in between was not showing anything
        if seconds > 60 {
            return;
        }
        // the rest of a second is not lost
        self.stood_at = since.map(|s| s + Duration::from_secs(seconds));
        let names = |ids: &[&str]| ids.iter().filter_map(|id| action_name(id)).collect::<BTreeSet<_>>();
        for name in names(keys) {
            self.file.counts.stood.entry(name.to_string()).or_default().keys += seconds;
        }
        for name in names(dial) {
            self.file.counts.stood.entry(name.to_string()).or_default().dial += seconds;
        }
        self.changed();
    }

    fn opened(&mut self, place: &str) {
        if let Some(p) = PLACES.iter().find(|p| **p == place).filter(|_| self.file.on && self.file.wider) {
            *self.file.counts.places.entry(p.to_string()).or_default() += 1;
            self.changed();
        }
    }

    fn shown(&mut self, what: Option<(&str, Option<&str>, Option<&str>)>, at: Instant) {
        let name = what.map(|(_, theme, saver)| saver.map_or((look_name(theme), false), |id| (saver_name(id), true)));
        let same = match (&self.now, name) {
            (Some((n, s, _)), Some((name, saver))) => n == name && *s == saver,
            (None, None) => true,
            _ => false,
        };
        if let Some((n, saver, since)) = &mut self.now {
            let seconds = at.duration_since(*since).as_secs();
            // a computer that slept in between was not showing anything: a tick is never that late
            if seconds > 0 {
                if seconds <= 60 {
                    let c = &mut self.file.counts;
                    *if *saver { c.savers.entry(n.clone()).or_default() } else { &mut c.shown.entry(n.clone()).or_default().seconds } += seconds;
                }
                *since += Duration::from_secs(seconds);
                self.dirty = true;
            }
        }
        if !same {
            self.now = name.map(|(n, saver)| (n.to_string(), saver, at));
        }
        if let Some((profile, theme, _)) = what {
            let look = look_name(theme);
            if self.worn.get(profile).is_none_or(|w| w != look) && self.worn.insert(profile.to_string(), look.to_string()).is_some() {
                self.file.counts.shown.entry(look.to_string()).or_default().picked += 1;
                self.dirty = true;
            }
        }
        if self.dirty && self.saved.elapsed() >= SAVE_EVERY {
            self.save();
        }
    }
}

/// A warning or an error went to the log: only where in HubDeck's code, never what it said.
pub fn note_log(record: &log::Record) {
    if record.level() > log::Level::Warn || !ON.load(Ordering::Relaxed) {
        return;
    }
    let Some(place) = record.file().zip(record.line()).and_then(|(f, l)| place(f, l)) else { return };
    // never waits: a line written by this thread while it holds the lock would wait for itself
    let Ok(mut held) = STATE.try_lock() else { return };
    let Some(s) = held.as_mut() else { return };
    let errors = &mut s.file.counts.errors;
    if errors.len() < MAX_PLACES || errors.contains_key(&place) {
        *errors.entry(place).or_default() += 1;
        s.dirty = true; // written with the next use, or when HubDeck stops
    }
}

/// `app\src-tauri\src\engine\spotify.rs`, 412 -> `engine/spotify.rs:412`; None for other people's code.
fn place(file: &str, line: u32) -> Option<String> {
    let file = file.replace('\\', "/");
    if file.contains("/registry/") || file.contains("/rustc/") {
        return None;
    }
    let short = match (file.rfind("src-tauri/src/"), file.rfind("crates/mh-")) {
        (Some(i), _) => file[i + "src-tauri/src/".len()..].to_string(),
        (None, Some(i)) => file[i + "crates/".len()..].replace("/src/", "/").replace('-', "_"),
        (None, None) => file.strip_prefix("src/")?.to_string(),
    };
    let plain = short.ends_with(".rs") && short.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_/.".contains(c));
    plain.then(|| format!("{short}:{line}"))
}

/// Where a panic's line says it happened (`panicked at src\engine\canvas.rs:10:5:`).
fn panic_place(text: &str) -> Option<String> {
    let at = text.split_once("panicked at ")?.1.lines().next()?.trim_end_matches(':');
    let (rest, _column) = at.rsplit_once(':')?;
    let (file, line) = rest.rsplit_once(':')?;
    place(file, line.parse().ok()?)
}

pub(super) fn head() -> Value {
    // "11 (26200)" -> "11"
    let os_version = sysinfo::System::os_version().unwrap_or_default().split(' ').next().unwrap_or_default().to_string();
    json!({
        "schema": 1,
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "osVersion": os_version,
        "arch": std::env::consts::ARCH,
    })
}

/// The report about these settings and profiles.
/// The known programs the profiles have a place for, by how many places; the others together.
fn programs<'a>(profiles: impl Iterator<Item = &'a Profile>) -> BTreeMap<&'static str, u64> {
    use super::actions::param_str;
    let mut out = BTreeMap::new();
    let mut note = |name: &str| {
        let stem = super::profile::app_stem(name);
        if !stem.is_empty() {
            *out.entry(PROGRAMS.iter().find(|p| **p == stem).copied().unwrap_or("other")).or_default() += 1;
        }
    };
    for p in profiles {
        p.apps.iter().for_each(|a| note(a));
        for b in p.controls.values() {
            match b.action.as_str() {
                // a page, a folder and a document are not programs
                "core.launch" if [".exe", ".app"].iter().any(|e| param_str(&b.params, "target").trim().to_lowercase().ends_with(e)) => note(param_str(&b.params, "target")),
                "core.volume" if param_str(&b.params, "target") == "app" => note(param_str(&b.params, "app")),
                _ => {}
            }
        }
    }
    out
}

/// `wider`: with the time on the deck, the window's places and the known programs.
fn build<'a>(settings: &Settings, profiles: impl Iterator<Item = &'a Profile>, modules: BTreeMap<String, u32>, counts: &Counts, days: i64, wider: bool, by_hand: bool) -> Value {
    let (mut presets, mut layers, mut savers, mut features) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let mut set: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut count = 0;
    let profiles: Vec<&Profile> = profiles.collect();
    let (known, assistant) = (programs(profiles.iter().copied()), profiles.iter().any(|p| p.assistant));
    let preset = |id: &str| PRESETS.iter().find(|p| **p == id).copied();
    let saver = |id: &str| (!id.is_empty()).then(|| saver_name(id));
    savers.extend(saver(&settings.saver));
    for p in profiles {
        count += 1;
        for b in p.controls.values() {
            if let Some(name) = action_name(&b.action) {
                *set.entry(name).or_default() += 1;
            }
        }
        if let Some(fx) = &p.effects {
            presets.extend(fx.theme.as_deref().and_then(preset));
            layers.extend(fx.layers.iter().filter_map(|l| super::canvas::KINDS.iter().find(|k| **k == l.kind).copied()));
            if fx.lights.is_some() {
                features.insert("presetLights");
            }
        }
        savers.extend(p.saver.as_ref().and_then(|s| saver(&s.effect)));
        for (on, name) in [(p.panel.is_some(), "panel"), (!p.pages.is_empty(), "pages"), (p.assistant, "assistantProfile"), (!p.apps.is_empty(), "appProfile")] {
            if on {
                features.insert(name);
            }
        }
    }
    for (on, name) in [
        (settings.auto_switch, "autoSwitch"),
        (settings.pinned, "pinned"),
        (settings.auto_profiles, "autoProfiles"),
        (settings.call_switch, "callSwitch"),
        (settings.count_presses, "countPresses"),
        (settings.blank_after_minutes > 0, "blankAfter"),
        (settings.profiles_dir.is_some(), "profilesFolder"),
        (settings.deck_font.is_some(), "deckFont"),
        (settings.ha_url.is_some(), "homeAssistant"),
        (settings.spotify_client_id.is_some(), "spotifyApp"),
        (!settings.apps.is_empty(), "ownApps"),
        (!settings.look_templates.is_empty(), "lookTemplates"),
    ] {
        if on {
            features.insert(name);
        }
    }
    let mut actions: BTreeMap<&str, Value> = set.iter().map(|(id, n)| (*id, json!({ "set": n, "used": 0, "failed": 0 }))).collect();
    for (id, u) in &counts.actions {
        let bound = set.get(id.as_str()).copied().unwrap_or(0);
        actions.insert(id, json!({ "set": bound, "used": u.used, "failed": u.failed }));
    }
    if wider {
        for id in counts.stood.keys() {
            actions.entry(id).or_insert_with(|| json!({ "set": 0, "used": 0, "failed": 0 }));
        }
        for (id, a) in &mut actions {
            let t = counts.stood.get(*id).cloned().unwrap_or_default();
            a["minutes"] = json!((t.keys + 30) / 60);
            a["dialMinutes"] = json!((t.dial + 30) / 60);
        }
    }
    let shown: BTreeMap<&String, Value> = counts.shown.iter().map(|(id, p)| (id, json!({ "minutes": (p.seconds + 30) / 60, "picked": p.picked }))).collect();
    let saver_minutes: BTreeMap<&String, u64> = counts.savers.iter().map(|(id, s)| (id, (s + 30) / 60)).collect();
    let mut report = head();
    let language = ["en", "pl", "ja"].into_iter().find(|l| *l == settings.language).unwrap_or("other");
    let more = json!({
        "language": language, "days": days, "modules": modules, "profiles": count, "presets": presets, "layers": layers, "savers": savers,
        "shown": shown, "saverMinutes": saver_minutes,
        "features": features, "actions": actions, "errors": counts.errors, "crashes": counts.crashes,
    });
    if let (Some(r), Value::Object(m)) = (report.as_object_mut(), more) {
        r.extend(m);
        if wider {
            r.insert("places".into(), json!(counts.places));
            r.insert("programs".into(), json!(known));
            r.insert(
                "start".into(),
                json!(if assistant {
                    "assistant"
                } else if by_hand {
                    "hand"
                } else {
                    "starter"
                }),
            );
            r.insert("daily".into(), json!(true));
        }
    }
    report
}

/// This installation's report as it would go now, and the counts in it. `asked`: as it would be after the yes the
/// window asks for.
fn current(engine: &Engine, asked: bool) -> Option<(Value, Counts)> {
    let (install, counts, since, wider, by_hand) = with(|s| (s.file.install.clone(), s.file.counts.clone(), s.file.since.clone(), s.file.wider || asked, s.file.by_hand))?;
    let mut modules: BTreeMap<String, u32> = BTreeMap::new();
    for m in &engine.deck().snapshot().modules {
        *modules.entry(m.kind.to_string()).or_default() += 1;
    }
    let days = since.and_then(|d| days_between(&d, &today())).unwrap_or(0).max(0);
    let mut report = {
        let s = engine.lock();
        // drafts of the assistant are not profiles yet
        let drafts = &s.store.settings.drafts;
        build(&s.store.settings, s.store.profiles.values().filter(|p| !drafts.contains(&p.id)), modules, &counts, days, wider, by_hand)
    };
    report["install"] = json!(install.unwrap_or_else(|| "made when you say yes".into()));
    if crate::automation::get().is_some() || cfg!(debug_assertions) || option_env!("HUBDECK_TEST_BUILD").is_some() {
        report["test"] = json!(true);
    }
    Some((report, counts))
}

/// HubDeck stops: what is counted is written.
pub fn flush() {
    with(|s| {
        if s.dirty {
            s.save();
        }
    });
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// This build has a server; without one the window shows nothing of it.
    available: bool,
    on: bool,
    /// The question is due.
    ask: bool,
    /// The report says how long an action stands on the deck and which places of the window are opened.
    wider: bool,
    /// Who said yes to the shorter list is to be asked whether it may.
    ask_wider: bool,
    /// The day of the last report.
    sent: Option<String>,
}

/// The question comes the day after the first start, once the deck is set up (owner, 2026-12-22, his pick: by then one
/// has used it; it was three days, and for some hours right after the guide).
fn due_to_ask(set_up: bool, first_start: &str, today: &str) -> bool {
    set_up && days_between(first_start, today).is_some_and(|d| d >= 1)
}

#[tauri::command]
pub fn insights_get() -> View {
    let due = due_to_ask(SET_UP.load(Ordering::Relaxed), &super::usage::since(), &today());
    with(|s| View { available: true, on: s.file.on, ask: !s.file.asked && due, wider: s.file.wider, ask_wider: s.file.on && !s.file.wider && !s.file.asked_wider, sent: s.file.sent.clone() })
        .unwrap_or(View { available: false, on: false, ask: false, wider: false, ask_wider: false, sent: None })
}

/// The question about reports stands in the window, or was answered in the last days: nothing else
/// asks anything of the user then.
pub(super) fn just_asked(days: i64) -> bool {
    if insights_get().ask || insights_get().ask_wider {
        return true;
    }
    with(|s| s.file.asked_on.as_deref().and_then(|d| days_between(d, &today())).is_some_and(|d| (0..days).contains(&d))).unwrap_or(false)
}

/// The report as it would go now, word for word; `asked`: as it would be after a yes.
#[tauri::command]
pub fn insights_report(engine: State<'_, Engine>, asked: bool) -> Option<Value> {
    current(&engine, asked).map(|(r, _)| r)
}

/// Whether the report of who said yes before 0.3.0 may say more. Asked once.
#[tauri::command]
pub fn insights_wider(yes: bool) -> View {
    with(|s| {
        s.file.asked_wider = true;
        s.file.wider |= yes && s.file.on;
        s.stood_at = None;
        s.save();
    });
    insights_get()
}

/// The first start's guide is over (or was, at an earlier start).
static SET_UP: AtomicBool = AtomicBool::new(false);

pub fn set_up() {
    SET_UP.store(true, Ordering::Relaxed);
}

/// A control was set in the window.
pub fn note_by_hand() {
    if ON.load(Ordering::Relaxed) {
        with(|s| {
            if !s.file.by_hand {
                s.file.by_hand = true;
                s.save();
            }
        });
    }
}

/// The user opened a place of the window.
#[tauri::command]
pub fn insights_place(place: String) {
    if ON.load(Ordering::Relaxed) {
        with(|s| s.opened(&place));
    }
}

/// Yes or no. A no forgets the counts here and deletes the reports at the server.
#[tauri::command]
pub fn insights_set(on: bool) -> View {
    with(|s| switch(&mut s.file, on, &today()));
    with(State_::save);
    with(|s| (s.now, s.worn, s.stood_at) = (None, BTreeMap::new(), None));
    ON.store(with(|s| s.file.on).unwrap_or(false), Ordering::Relaxed);
    if let Some(tx) = WAKE.get() {
        let _ = tx.send(());
    }
    insights_get()
}

fn switch(f: &mut File, on: bool, today: &str) {
    f.asked = true;
    f.asked_on = Some(today.to_string());
    if on == f.on {
        return;
    }
    f.on = on;
    // the yes is given beside the whole list
    f.wider = on;
    f.counts = Counts::default();
    f.by_hand = false;
    f.since = on.then(|| today.to_string());
    if on {
        f.install = Some(uuid::Uuid::new_v4().to_string());
    } else {
        // only a number the server may know
        let known = f.sent.is_some();
        f.forget.extend(f.install.take().filter(|_| known));
    }
    f.sent = None;
}

/// A crash report the user read and sent with a click; it works with the weekly reports off, too.
#[tauri::command]
pub async fn insights_crash(text: String) -> Result<(), String> {
    let url = endpoint().ok_or("this build has no server for reports")?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut body = head();
        body["place"] = json!(panic_place(&text).unwrap_or_else(|| "unknown".into()));
        body["text"] = json!(text);
        let agent: ureq::Agent = super::calls::builder().timeout_global(Some(Duration::from_secs(15))).build().into();
        agent.post(format!("{url}/v1/crash")).send_json(&body).map(|_| ()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "Secret Anna";

    #[test]
    fn the_presets_are_the_window_s() {
        let ts = include_str!("../../../src/engine.ts");
        let themes = &ts[ts.find("export const THEMES").expect("THEMES")..];
        let themes = &themes[..themes.find("\n];").expect("its end")];
        let ids: Vec<&str> = themes.lines().filter_map(|l| l.trim().trim_start_matches("{ ").strip_prefix("id: \"")?.split('"').next()).collect();
        assert_eq!(ids, PRESETS, "PRESETS here and THEMES in engine.ts");
    }

    #[test]
    fn nothing_typed_by_a_person_is_in_a_report() {
        let mut p = super::super::presets::lightroom();
        p.name = SECRET.into();
        p.apps = vec![format!("{SECRET}.exe")];
        p.color = Some(SECRET.into());
        let typed: super::super::profile::Binding = serde_json::from_value(json!({ "action": "core.text", "params": { "text": SECRET }, "look": { "label": SECRET, "image": SECRET } })).unwrap();
        let plugin: super::super::profile::Binding = serde_json::from_value(json!({ "action": format!("com.{SECRET}.do"), "params": { "key": SECRET } })).unwrap();
        p.controls.insert("keys.0".into(), typed);
        p.controls.insert("keys.1".into(), plugin);
        p.effects = Some(serde_json::from_value(json!({ "theme": SECRET, "layers": [{ "kind": SECRET }, { "kind": "circuit", "tint": SECRET }] })).unwrap());
        let mut q = p.clone();
        q.effects = Some(serde_json::from_value(json!({ "theme": "neon-circuit", "layers": [] })).unwrap());
        let mut settings: Settings = serde_json::from_value(json!({ "active": SECRET, "fallback": SECRET })).unwrap();
        settings.saver = SECRET.into();
        settings.ha_url = Some(format!("http://{SECRET}.local"));
        settings.language = SECRET.into();
        let report = build(&settings, [&p, &q].into_iter(), BTreeMap::from([("keys".to_string(), 1)]), &Counts::default(), 7, true, false);
        let text = report.to_string();
        assert!(!text.contains("Secret") && !text.contains("Anna"), "{text}");
        assert_eq!(report["presets"], json!(["neon-circuit"]));
        assert_eq!(report["layers"], json!(["circuit"]));
        assert_eq!(report["savers"], json!(["other"]));
        assert_eq!(report["actions"]["plugin"]["set"], 2);
        assert!(report["features"].as_array().unwrap().contains(&json!("homeAssistant")));
    }

    #[test]
    fn an_error_is_a_place_in_our_code() {
        assert_eq!(place(r"app\src-tauri\src\engine\spotify.rs", 412).as_deref(), Some("engine/spotify.rs:412"));
        assert_eq!(place("src/deck.rs", 7).as_deref(), Some("deck.rs:7"));
        assert_eq!(place(r"crates\mh-device\src\hub.rs", 9).as_deref(), Some("mh_device/hub.rs:9"));
        assert_eq!(place(r"C:\Users\anna\.cargo\registry\src\index\wgpu-25.0.0\src\lib.rs", 1), None);
        assert_eq!(place("/home/anna/hubdeck/app/src-tauri/src/lib.rs", 3).as_deref(), Some("lib.rs:3"), "a build of one's own: no folder names");
        assert_eq!(panic_place("[x][ERROR] panic in thread engine: panicked at app\\src-tauri\\src\\engine\\canvas.rs:10:5:\nboom").as_deref(), Some("engine/canvas.rs:10"));
        assert_eq!(panic_place("HubDeck ended without quitting at 12:00."), None);
    }

    #[test]
    fn a_no_forgets_and_asks_the_server_to_delete() {
        let mut f = File::default();
        switch(&mut f, false, "2026-12-17");
        assert!(f.asked && !f.on && f.install.is_none() && f.forget.is_empty());
        switch(&mut f, true, "2026-12-17");
        let first = f.install.clone().expect("a number");
        f.counts.crashes = 2;
        switch(&mut f, true, "2026-12-18");
        assert_eq!((f.install.as_ref(), f.counts.crashes), (Some(&first), 2), "yes again changes nothing");
        f.sent = Some("2026-12-18".into());
        switch(&mut f, false, "2026-12-19");
        assert_eq!((f.forget.clone(), f.install.clone(), f.counts.clone()), (vec![first.clone()], None, Counts::default()));
        switch(&mut f, true, "2026-12-20");
        assert_ne!(f.install, Some(first), "a new number: the two cannot be joined");
        assert!(f.sent.is_none());
    }

    #[test]
    fn what_happens_while_sending_is_kept() {
        let uses = |used, failed| Uses { used, failed };
        let sent = Counts { actions: [("a".to_string(), uses(3, 1)), ("b".to_string(), uses(2, 0))].into(), errors: [("x.rs:1".to_string(), 4)].into(), crashes: 1, ..Counts::default() };
        let mut now = sent.clone();
        now.actions.insert("a".into(), uses(5, 1));
        now.errors.insert("y.rs:2".into(), 1);
        let left = minus(&now, &sent);
        assert_eq!(left, Counts { actions: [("a".to_string(), uses(2, 0))].into(), errors: [("y.rs:2".to_string(), 1)].into(), ..Counts::default() });
    }

    #[test]
    fn a_preset_s_time_and_the_user_s_picks_are_counted() {
        let mut s = State_ {
            path: std::env::temp_dir().join("hubdeck-insights-test.json"),
            file: File::default(),
            saved: Instant::now(),
            dirty: false,
            last_turn: BTreeMap::new(),
            now: None,
            worn: BTreeMap::new(),
            stood_at: None,
        };
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_millis(s * 1000 + 10);
        let (aurora, rig) = (Some("winter-aurora"), Some("neon-circuit"));
        for t in 0..=30 {
            s.shown(Some(("p", aurora, None)), at(t)); // 30 s of the aurora
        }
        for t in 31..=40 {
            s.shown(Some(("p", rig, None)), at(t)); // the user picks another
        }
        for t in 41..=50 {
            s.shown(Some(("q", aurora, None)), at(t)); // an app's profile comes up: no pick
        }
        s.shown(Some(("q", aurora, Some("fire"))), at(51)); // the screensaver
        s.shown(Some(("q", aurora, Some("fire"))), at(61));
        s.shown(None, at(62)); // dark
        s.shown(None, at(90));
        s.shown(Some(("q", aurora, None)), at(91));
        s.shown(Some(("q", aurora, None)), at(8000)); // the computer slept
        assert_eq!((saver_name("preset:winter-aurora"), saver_name("picture:anna.gif")), ("winter-aurora", "other"));
        let c = &s.file.counts;
        assert_eq!(c.shown["winter-aurora"], Shown { seconds: 41, picked: 0 });
        assert_eq!(c.shown["neon-circuit"], Shown { seconds: 10, picked: 1 });
        assert_eq!(c.savers, [("fire".to_string(), 11)].into());
        s.shown(Some(("q", Some("Secret Anna"), None)), at(8001));
        assert_eq!(s.file.counts.shown["own"].picked, 1, "a name that is not ours goes as the user's own");
    }

    #[test]
    fn what_stands_on_the_deck_is_counted_only_after_a_yes_to_it() {
        let state = |file: File| State_ {
            path: std::env::temp_dir().join("hubdeck-insights-stood.json"),
            file,
            saved: Instant::now(),
            dirty: false,
            last_turn: BTreeMap::new(),
            now: None,
            worn: BTreeMap::new(),
            stood_at: None,
        };
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        // a file of 0.2.9: on, nothing said about the longer list
        let mut s = state(serde_json::from_value(json!({ "asked": true, "on": true, "install": "x" })).unwrap());
        for t in 0..10 {
            s.stood(&["core.launch"], &["core.volume"], at(t * 1000));
            s.opened("look");
        }
        assert_eq!(s.file.counts, Counts::default());
        let settings: Settings = serde_json::from_value(json!({ "active": "a", "fallback": "a" })).unwrap();
        let old = build(&settings, std::iter::empty(), BTreeMap::new(), &s.file.counts, 7, false, false).to_string();
        assert!(!old.contains("inutes\":0") && !old.contains("places"), "{old}");
        s.file.wider = true;
        s.stood_at = None;
        // every 40 ms for 90 s, two keys with the same action are one
        for t in 0..=2250 {
            s.stood(&["core.launch", "core.launch", "com.Secret Anna.do"], &["core.volume"], at(20_000 + t * 40));
        }
        s.stood(&["core.launch"], &[], at(9_000_000)); // the computer slept
        for place in ["look", "look", "deck", "Secret Anna"] {
            s.opened(place);
        }
        let c = &s.file.counts;
        assert_eq!((c.stood["core.launch"].keys, c.stood["plugin"].keys, c.stood["core.volume"].dial), (90, 90, 90));
        assert_eq!(c.places, [("deck".to_string(), 1), ("look".to_string(), 2)].into());
        let report = build(&settings, std::iter::empty(), BTreeMap::new(), c, 7, true, true);
        assert_eq!(report["actions"]["core.launch"], json!({ "set": 0, "used": 0, "failed": 0, "minutes": 2, "dialMinutes": 0 }));
        assert_eq!(report["places"], json!({ "deck": 1, "look": 2 }));
        assert!(!report.to_string().contains("Anna"));
        assert_eq!(minus(c, c), Counts::default());
        let mut f = File::default();
        switch(&mut f, true, "2026-12-21");
        assert!(f.wider, "a new yes is to the whole list");
    }

    #[test]
    fn a_program_is_named_only_when_it_is_on_the_list() {
        let js = include_str!("../../../../server/insights/src/report.js");
        let list = &js[js.find("export const PROGRAMS").expect("PROGRAMS")..];
        let ids: Vec<&str> = list[..list.find("];").expect("its end")].split('"').skip(1).step_by(2).collect();
        assert_eq!(ids, PROGRAMS, "the server's list");
        let mut p = Profile::new("Anna's");
        p.apps = vec!["Photoshop.exe".into(), "Annas Diary.exe".into()];
        let key = |action: &str, params: Value| serde_json::from_value::<super::super::profile::Binding>(json!({ "action": action, "params": params })).unwrap();
        p.controls.insert("keys.0".into(), key("core.launch", json!({ "target": "C:\\Users\\Anna\\Spotify.exe" })));
        p.controls.insert("keys.1".into(), key("core.launch", json!({ "target": "https://anna.example/spotify" })));
        p.controls.insert("keys.2".into(), key("core.launch", json!({ "target": "C:\\Users\\Anna\\letter.docx" })));
        p.controls.insert("knobs.0".into(), key("core.volume", json!({ "target": "app", "app": "spotify.exe" })));
        assert_eq!(programs([&p].into_iter()), [("photoshop", 1), ("spotify", 2), ("other", 1)].into());
        let settings: Settings = serde_json::from_value(json!({ "active": "a", "fallback": "a" })).unwrap();
        let of = |p: &Profile, wider, by_hand| build(&settings, [p].into_iter(), BTreeMap::new(), &Counts::default(), 1, wider, by_hand);
        assert!(of(&p, false, true).get("programs").is_none() && of(&p, false, true).get("start").is_none(), "not before a yes to it");
        assert!(!of(&p, true, true).to_string().contains("nna"));
        assert_eq!((of(&p, true, false)["start"].as_str(), of(&p, true, true)["start"].as_str()), (Some("starter"), Some("hand")));
        p.assistant = true;
        assert_eq!(of(&p, true, true)["start"], "assistant");
    }

    #[test]
    fn the_question_waits_for_the_next_day_and_a_deck_that_is_set_up() {
        assert!(!due_to_ask(true, "2026-12-22 23:50", "2026-12-22"), "not on the first day");
        assert!(due_to_ask(true, "2026-12-22 23:50", "2026-12-23"));
        assert!(!due_to_ask(false, "2026-12-20 10:00", "2026-12-23"), "the guide was never finished");
    }

    #[test]
    fn days_are_counted_from_either_kind_of_date() {
        assert_eq!(days_between("2026-12-10 16:30", "2026-12-17"), Some(7));
        assert_eq!(days_between("nonsense", "2026-12-17"), None);
    }
}
