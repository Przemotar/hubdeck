//! Device service: runs the hot-plug hub on its own thread (HID never touches the UI or async
//! runtime), keeps a snapshot of what is attached, and forwards every change to the window.
//!
//! The hub can be let go and started again: while the deck is paused (tray menu) or the computer
//! sleeps, keys and dial are back in hardware mode and nothing is read or drawn.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mh_device::{Event, Hub, ModuleId};
use mh_protocol::{ModuleKind, Orientation, Query, report};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::engine::{InputEvent, Msg as EngineMsg};

/// Name of the event the window listens to.
pub const DECK_EVENT: &str = "deck://event";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleInfo {
    pub id: String,
    pub kind: &'static str,
    pub serial: String,
    pub firmware: Option<String>,
    /// Slot inside the base, e.g. "1-4-3" (USB port path below the base's hub tree).
    pub slot: Option<String>,
    #[serde(skip)]
    pub port_path: Option<Vec<u8>>,
    /// The number of its first control: 0, or for a second module of the same kind the numbers
    /// after (`knobs.3` .. `knobs.5`, `keys.15` .. `keys.29`, `dial.1`). Each module keeps its numbers
    /// (remembered by serial number in `module-numbers.json`), so taking one off never hands its
    /// actions to another (owner, 2026-11-01); every kind works this way since 2026-11-02 (owner).
    pub first: u16,
    /// The hub (base) it hangs from: 1 for the first base ever seen, kept by the base's serial in
    /// `hub-numbers.json`. Modules of hub 1 keep the control ids they had before multi-hub.
    pub hub: u16,
    /// For a module on hub 2 on: the number of its first control from before multi-hub, when hubs
    /// were one deck and its controls were hub 1's (`keys.15` .. `keys.29`). Set only while no
    /// hub-1 module of its kind holds those numbers; the window offers once per profile to move
    /// those controls to the module's own ids (`h2/keys.0` ..; [`old_first`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was_first: Option<u16>,
}

/// Kinds whose second module gets controls of its own: every kind with controls (the base has none).
/// The living deck's scene and the screensaver are shared by keys modules; their keys are not.
const OWN_CONTROLS: [ModuleKind; 5] = [ModuleKind::Keys, ModuleKind::Knobs, ModuleKind::Faders, ModuleKind::Rollers, ModuleKind::Dial];

/// The group of every attached module (by id; its first control is `group * control_count`): a
/// module keeps the group it had (`remembered`) unless an attached one took it first; a new one
/// gets the lowest group free. The base is always 0. Modules are taken in
/// the order of their port paths, so the result does not depend on the order they came in.
fn assign_groups<'a>(modules: impl Iterator<Item = &'a ModuleInfo>, remembered: &BTreeMap<String, u16>) -> BTreeMap<String, u16> {
    let mut by_kind: BTreeMap<&'static str, Vec<&ModuleInfo>> = BTreeMap::new();
    for m in modules {
        by_kind.entry(m.kind).or_default().push(m);
    }
    let mut out = BTreeMap::new();
    for (kind, mut ms) in by_kind {
        if !OWN_CONTROLS.iter().any(|k| k.name() == kind) {
            out.extend(ms.into_iter().map(|m| (m.id.clone(), 0)));
            continue;
        }
        ms.sort_by(|a, b| (&a.port_path, &a.serial).cmp(&(&b.port_path, &b.serial)));
        let mut taken = std::collections::BTreeSet::new();
        let mut later = Vec::new();
        for m in ms {
            match remembered.get(&m.id) {
                Some(g) if taken.insert(*g) => {
                    out.insert(m.id.clone(), *g);
                }
                _ => later.push(m),
            }
        }
        for m in later {
            let g = (0u16..).find(|g| !taken.contains(g)).unwrap_or(0);
            taken.insert(g);
            out.insert(m.id.clone(), g);
        }
    }
    out
}

/// The first control number of a module in `group`.
fn first_of(kind: &str, group: u16) -> u16 {
    OWN_CONTROLS.iter().find(|k| k.name() == kind).map_or(0, |k| group * k.control_count() as u16)
}

/// The event with its control numbered as the engine and the window know it (see `first`).
fn numbered(ui: UiEvent, first: u16) -> UiEvent {
    let at = |index: u8| (u16::from(index) + first).min(u16::from(u8::MAX)) as u8;
    match ui {
        UiEvent::Fader { module, index, value } => UiEvent::Fader { module, index: at(index), value },
        UiEvent::Knob { module, index, delta } => UiEvent::Knob { module, index: at(index), delta },
        UiEvent::KnobDown { module, index } => UiEvent::KnobDown { module, index: at(index) },
        UiEvent::KnobUp { module, index } => UiEvent::KnobUp { module, index: at(index) },
        UiEvent::Roller { module, index, delta } => UiEvent::Roller { module, index: at(index), delta },
        UiEvent::KeyDown { module, index } => UiEvent::KeyDown { module, index: at(index) },
        UiEvent::KeyUp { module, index } => UiEvent::KeyUp { module, index: at(index) },
        UiEvent::Dial { module, index, delta } => UiEvent::Dial { module, index: at(index), delta },
        UiEvent::DialDown { module, index } => UiEvent::DialDown { module, index: at(index) },
        UiEvent::DialUp { module, index } => UiEvent::DialUp { module, index: at(index) },
        other => other,
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckSnapshot {
    pub modules: Vec<ModuleInfo>,
    /// "horizontal" | "vertical", from the base sensor; None until a base answers. With more than
    /// one hub this, `turn` and `turn_override` are hub 1's; every hub's are in `hubs`.
    pub orientation: Option<&'static str>,
    /// Clockwise degrees the base is turned on the desk (0, 90, 180, 270): the user's choice if
    /// set, otherwise from the sensor (horizontal = 270, vertical = 0).
    pub turn: i32,
    /// The user's choice of `turn`; None = follow the sensor.
    pub turn_override: Option<i32>,
    /// Modules that need to be restarted or reseated (firmware wedged).
    pub unresponsive: Vec<String>,
    /// Paused from the tray: keys and dial are handed back to their firmware.
    pub paused: bool,
    /// Where each fader stands now, by `<module>#<index>`: a fader reports its place once when
    /// attached, so a window opened later showed every cap in the middle until it moved
    /// (owner, 2026-10-15).
    pub faders: BTreeMap<String, u8>,
    /// While no module is attached yet: how long ago the hub began looking (ms). A restart takes
    /// the deck back in about 6 s; until then the window says "Connecting", not "No MasterHUB".
    pub looking_ms: Option<u64>,
    /// Each attached hub's own base: how it lies and is turned (multi-hub; two hubs need not lie
    /// the same way on the desk), by hub number.
    pub hubs: BTreeMap<u16, HubInfo>,
}

/// One hub's base: its sensor, the user's choice of turn and the turn that results (see
/// [`DeckSnapshot::turn`]).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubInfo {
    pub orientation: Option<&'static str>,
    pub turn: i32,
    pub turn_override: Option<i32>,
    /// The name the user gave this hub; None = shown as its number.
    pub name: Option<String>,
}

impl DeckSnapshot {
    /// Clockwise degrees hub `hub`'s base is turned on the desk.
    pub fn turn_of(&self, hub: u16) -> i32 {
        self.hubs.get(&hub.max(1)).map_or(self.turn, |h| h.turn)
    }
}

/// Longest hub name kept, in characters: it shows on a tab of the hub switcher.
pub const HUB_NAME_MAX: usize = 24;

/// A hub name as kept: on one line, spaces trimmed, at most [`HUB_NAME_MAX`] characters; None
/// when nothing is left (the hub then shows as its number).
pub fn hub_name(name: &str) -> Option<String> {
    let one_line: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept: String = one_line.chars().take(HUB_NAME_MAX).collect();
    let kept = kept.trim_end();
    (!kept.is_empty()).then(|| kept.to_string())
}

/// The sensor only tells one upright position (vertical) from the rest (`PROTOCOL.md`); the rest
/// is taken as lying flat, turned left. Upright, the drawings stood upside down at 0 (owner's deck,
/// 2026-10-14): that position is a half turn
/// from 0, 90 degrees on from lying flat at 270 the other way.
pub fn base_turn(orientation: Option<&str>, turn_override: Option<i32>) -> i32 {
    match (turn_override, orientation) {
        (Some(t), _) => t.rem_euclid(360) / 90 * 90,
        (None, Some("horizontal")) => 270,
        (None, Some("vertical")) => 180,
        _ => 0,
    }
}

/// What the window receives. Tagged so TypeScript can switch on `type`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum UiEvent {
    Snapshot {
        deck: DeckSnapshot,
    },
    KeyDown {
        module: String,
        index: u8,
    },
    KeyUp {
        module: String,
        index: u8,
    },
    Fader {
        module: String,
        index: u8,
        value: u8,
    },
    Knob {
        module: String,
        index: u8,
        delta: i8,
    },
    KnobDown {
        module: String,
        index: u8,
    },
    KnobUp {
        module: String,
        index: u8,
    },
    Roller {
        module: String,
        index: u8,
        delta: i8,
    },
    /// `index` 0 is the first dial (`dial`), 1 a second one (`dial.1`).
    Dial {
        module: String,
        index: u8,
        delta: i8,
    },
    DialDown {
        module: String,
        index: u8,
    },
    DialUp {
        module: String,
        index: u8,
    },
}

/// The one place a control id is made (multi-hub; owner, 2026-12-12): control `index` of `kind`
/// on hub `hub`. Hub 1 (and 0, no hub known) keeps the ids profiles have always used (`keys.4`,
/// `dial`, `dial.1`, `base`); hub 2 on gets a prefix (`h2/keys.4`, `h2/dial`, `h2/base`).
pub fn control_id(hub: u16, kind: &str, index: u16) -> String {
    let control = match (kind, index) {
        ("dial", 0) | ("base", _) => kind.to_string(),
        _ => format!("{kind}.{index}"),
    };
    on_hub(hub, &control)
}

/// `id` (a control, maybe with its page: `keys.4`, `tools/keys.4`) as hub `hub` names it: the hub
/// goes in front of everything else (`h2/keys.4`, `h2/tools/keys.4`); hub 1 has no prefix.
pub fn on_hub(hub: u16, id: &str) -> String {
    if hub > 1 { format!("h{hub}/{id}") } else { id.to_string() }
}

/// The hub of a control id and the rest: `h2/keys.4` -> (2, `keys.4`), `keys.4` -> (1, `keys.4`).
/// Only the spelling `on_hub` writes names a hub: `parse` alone also reads `+2` and `02`, and a
/// control saved as `h02/keys.4` would be valid and never found.
pub fn split_hub(id: &str) -> (u16, &str) {
    let hub = |n: &str| n.parse::<u16>().ok().filter(|hub| *hub > 1 && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit()));
    id.strip_prefix('h').and_then(|r| r.split_once('/')).and_then(|(n, rest)| Some((hub(n)?, rest))).unwrap_or((1, id))
}

/// The key a module's group is remembered by in `module-numbers.json`: its id on hub 1 (as before
/// multi-hub), with the hub in front on another (`h2/keys:SERIAL`), so it numbers anew there.
fn remembered_key(hub: u16, id: &str) -> String {
    on_hub(hub, id)
}

/// The first control number module `m`, now on hub `hub`, had before multi-hub (see
/// [`ModuleInfo::was_first`]): its group remembered under its hub-1 key (`keys:SERIAL`), when
/// `hub` is 2 or more and no hub-1 module holds that group: none attached (`hub_1`, with their
/// first numbers) and none remembered that is not on another hub now (a remembered module with
/// no `h<n>/` entry of its own is still hub 1's, even when it is not plugged in).
fn old_first<'a>(m: &ModuleInfo, hub: u16, remembered: &BTreeMap<String, u16>, mut hub_1: impl Iterator<Item = (&'a ModuleInfo, u16)>) -> Option<u16> {
    if hub < 2 || !OWN_CONTROLS.iter().any(|k| k.name() == m.kind) {
        return None;
    }
    let g = *remembered.get(&m.id)?;
    let first = first_of(m.kind, g);
    if hub_1.any(|(o, f)| o.kind == m.kind && o.id != m.id && f == first) {
        return None;
    }
    let moved = |id: &str| remembered.keys().any(|k| split_hub(k).0 > 1 && split_hub(k).1 == id);
    let held = remembered.iter().any(|(k, og)| *og == g && k != &m.id && split_hub(k).0 == 1 && k.split_once(':').is_some_and(|(kind, _)| kind == m.kind) && !moved(k));
    (!held).then_some(first)
}

/// UI event on hub `hub` -> (control id, engine input), e.g. ("keys.4", Press(true)).
fn engine_input(ev: &UiEvent, hub: u16) -> Option<(String, InputEvent)> {
    let id = |kind: &str, index: &u8| control_id(hub, kind, u16::from(*index));
    Some(match ev {
        UiEvent::KeyDown { index, .. } => (id("keys", index), InputEvent::Press(true)),
        UiEvent::KeyUp { index, .. } => (id("keys", index), InputEvent::Press(false)),
        UiEvent::Fader { index, value, .. } => (id("faders", index), InputEvent::Slide(*value)),
        UiEvent::Knob { index, delta, .. } => (id("knobs", index), InputEvent::Turn(*delta)),
        UiEvent::KnobDown { index, .. } => (id("knobs", index), InputEvent::Press(true)),
        UiEvent::KnobUp { index, .. } => (id("knobs", index), InputEvent::Press(false)),
        UiEvent::Roller { index, delta, .. } => (id("rollers", index), InputEvent::Turn(*delta)),
        UiEvent::Dial { index, delta, .. } => (id("dial", index), InputEvent::Turn(*delta)),
        UiEvent::DialDown { index, .. } => (id("dial", index), InputEvent::Press(true)),
        UiEvent::DialUp { index, .. } => (id("dial", index), InputEvent::Press(false)),
        UiEvent::Snapshot { .. } => return None,
    })
}

fn orientation_name(o: Orientation) -> &'static str {
    match o {
        Orientation::Horizontal => "horizontal",
        Orientation::Vertical => "vertical",
    }
}

fn module_key(id: &ModuleId) -> String {
    format!("{}:{}", id.kind.name(), id.serial)
}

#[derive(Default)]
struct Inner {
    modules: BTreeMap<String, ModuleInfo>,
    /// What each base's sensor says, by the base's module id ("" in test mode, for a deck with no base).
    orientations: BTreeMap<String, &'static str>,
    /// The user's choice of turn, by hub.
    turn_overrides: BTreeMap<u16, i32>,
    /// The names the user gave hubs, by hub number (settings `hub_names`).
    hub_names: BTreeMap<u16, String>,
    unresponsive: BTreeMap<String, ()>,
    paused: bool,
    faders: BTreeMap<String, u8>,
    /// When the hub last began looking for modules (start, resume).
    looking_since: Option<Instant>,
    /// Each attached module's group (see [`assign_groups`]), by id.
    groups: BTreeMap<String, u16>,
    /// Every module's group as last given, attached or not (`module-numbers.json`), by
    /// [`remembered_key`].
    remembered: BTreeMap<String, u16>,
    numbers_file: Option<std::path::PathBuf>,
    /// Each attached module's hub, by id (see [`ModuleInfo::hub`]).
    hub_of: BTreeMap<String, u16>,
    /// Every base's hub number, by the base's serial, attached or not (`hub-numbers.json`).
    hub_numbers: BTreeMap<String, u16>,
    hubs_file: Option<std::path::PathBuf>,
}

fn save_json<T: Serialize>(path: Option<&std::path::Path>, what: &str, value: &T) {
    let Some(path) = path else { return };
    match serde_json::to_string_pretty(value) {
        Ok(text) => {
            if let Err(e) = std::fs::write(path, text) {
                log::warn!("{what} not saved: {e}");
            }
        }
        Err(e) => log::warn!("{what} not saved: {e}"),
    }
}

/// Hub numbers for bases that have none yet: the lowest number no base was ever given, so a base
/// taken off keeps its number. Several new at once: the one holding most of hub 1's remembered
/// first modules (the deck from before multi-hub) first, then by port path.
fn number_new_hubs(bases: &[&ModuleInfo], modules: &[&ModuleInfo], numbers: &mut BTreeMap<String, u16>, remembered: &BTreeMap<String, u16>) -> bool {
    let mut new: Vec<&ModuleInfo> = bases.iter().copied().filter(|b| !numbers.contains_key(&b.serial)).collect();
    if new.is_empty() {
        return false;
    }
    let firsts = |b: &ModuleInfo| modules.iter().filter(|m| remembered.get(&m.id) == Some(&0) && base_of(m, bases.iter().copied()).is_some_and(|o| o.id == b.id)).count();
    new.sort_by_key(|b| (std::cmp::Reverse(firsts(b)), b.port_path.clone(), b.serial.clone()));
    for b in new {
        let n = (1u16..).find(|n| !numbers.values().any(|v| v == n)).unwrap_or(1);
        log::info!("{} is hub {n}", b.id);
        numbers.insert(b.serial.clone(), n);
    }
    true
}

impl Inner {
    /// Give the attached modules their groups after one came or went; new ones are remembered.
    /// Hubs are numbered first (new bases get a number), then each hub's modules on their own.
    fn renumber(&mut self) {
        let all: Vec<&ModuleInfo> = self.modules.values().collect();
        let bases: Vec<&ModuleInfo> = all.iter().copied().filter(|m| m.kind == "base").collect();
        if number_new_hubs(&bases, &all, &mut self.hub_numbers, &self.remembered) {
            save_json(self.hubs_file.as_deref(), "hub numbers", &self.hub_numbers);
        }
        // a module with no base found (none attached, or its own not yet there) counts as hub 1;
        // with bases attached its group is not remembered until its base is known
        let mut by_hub: BTreeMap<u16, Vec<&ModuleInfo>> = BTreeMap::new();
        let mut known = BTreeMap::new();
        for m in &all {
            let base = base_of(m, bases.iter().copied());
            let hub = base.and_then(|b| self.hub_numbers.get(&b.serial).copied()).unwrap_or(1);
            known.insert(m.id.clone(), base.is_some() || bases.is_empty());
            by_hub.entry(hub).or_default().push(m);
        }
        self.groups.clear();
        self.hub_of.clear();
        let mut changed = false;
        for (hub, ms) in by_hub {
            let remembered: BTreeMap<String, u16> = ms.iter().filter_map(|m| Some((m.id.clone(), *self.remembered.get(&remembered_key(hub, &m.id))?))).collect();
            for (id, g) in assign_groups(ms.into_iter(), &remembered) {
                self.hub_of.insert(id.clone(), hub);
                let own = self.modules.get(&id).is_some_and(|m| OWN_CONTROLS.iter().any(|k| k.name() == m.kind));
                if own && known[&id] && remembered.get(&id) != Some(&g) {
                    self.remembered.insert(remembered_key(hub, &id), g);
                    changed = true;
                }
                self.groups.insert(id, g);
            }
        }
        if changed {
            save_json(self.numbers_file.as_deref(), "module numbers", &self.remembered);
        }
        let second: Vec<String> = self.groups.iter().filter(|(_, g)| **g > 0).map(|(id, g)| format!("{id} -> {}", self.modules.get(id).map_or(0, |m| first_of(m.kind, *g)))).collect();
        if !second.is_empty() {
            log::info!("more than one module of a kind: {} (first control number)", second.join(", "));
        }
    }

    /// The first control number of attached module `id`.
    fn first(&self, id: &str) -> u16 {
        self.modules.get(id).map_or(0, |m| first_of(m.kind, self.groups.get(id).copied().unwrap_or(0)))
    }

    /// The hub of attached module `id` (1 if not known).
    fn hub(&self, id: &str) -> u16 {
        self.hub_of.get(id).copied().unwrap_or(1)
    }

    /// How hub `hub`'s base lies, from its own sensor.
    fn orientation_of(&self, hub: u16) -> Option<&'static str> {
        let base = self.modules.values().find(|m| m.kind == "base" && self.hub(&m.id) == hub);
        base.and_then(|b| self.orientations.get(&b.id)).or_else(|| self.orientations.get("").filter(|_| base.is_none() && hub == 1)).copied()
    }

    fn hub_info(&self, hub: u16) -> HubInfo {
        let (orientation, turn_override) = (self.orientation_of(hub), self.turn_overrides.get(&hub).copied());
        HubInfo { orientation, turn: base_turn(orientation, turn_override), turn_override, name: self.hub_names.get(&hub).cloned() }
    }

    fn snapshot(&self) -> DeckSnapshot {
        let hubs: BTreeMap<u16, HubInfo> = self.hub_of.values().chain([&1]).map(|h| (*h, self.hub_info(*h))).collect();
        let main = hubs[&1].clone();
        let modules = self
            .modules
            .values()
            .map(|m| {
                let base = base_of(m, self.modules.values());
                let slot = match (&m.port_path, base.and_then(|b| b.port_path.as_ref())) {
                    (Some(p), Some(b)) => mh_device::location::slot_in_base(p, b),
                    _ => None,
                };
                let hub = self.hub(&m.id);
                let was_first = old_first(m, hub, &self.remembered, self.modules.values().filter(|o| self.hub(&o.id) == 1).map(|o| (o, self.first(&o.id))));
                ModuleInfo { slot, first: self.first(&m.id), hub, was_first, ..m.clone() }
            })
            .collect();
        DeckSnapshot {
            modules,
            orientation: main.orientation,
            turn: main.turn,
            turn_override: main.turn_override,
            hubs,
            unresponsive: self.unresponsive.keys().cloned().collect(),
            paused: self.paused,
            faders: self.faders.clone(),
            looking_ms: self.looking_since.filter(|_| self.modules.is_empty()).map(|t| t.elapsed().as_millis() as u64),
        }
    }
}

/// The base module `m` hangs from (multi-hub): the base whose hub tree's top starts `m`'s port path;
/// the deepest one if trees nest. A base hangs from itself.
fn base_of<'a>(m: &ModuleInfo, modules: impl Iterator<Item = &'a ModuleInfo>) -> Option<&'a ModuleInfo> {
    let path = m.port_path.as_deref()?;
    modules
        .filter(|b| b.kind == "base")
        .filter_map(|b| Some((b, mh_device::location::base_root(b.port_path.as_deref()?)?)))
        .filter(|(_, root)| path.starts_with(root))
        .max_by_key(|(_, root)| root.len())
        .map(|(b, _)| b)
}

/// Shared with Tauri commands through `State`.
#[derive(Clone, Default)]
pub struct Deck {
    inner: Arc<Mutex<Inner>>,
    stop: Arc<AtomicBool>,
    /// Paused by the user (tray menu).
    paused: Arc<AtomicBool>,
    /// The computer is going to sleep, or has just woken up and USB is settling.
    suspended: Arc<AtomicBool>,
    /// True while a hub owns the modules (keys and dial in software mode).
    running: Arc<AtomicBool>,
    hub: Arc<Mutex<Option<Arc<Hub>>>>,
    engine: Arc<Mutex<Option<crossbeam_channel::Sender<EngineMsg>>>>,
    app: Arc<Mutex<Option<AppHandle>>>,
}

/// How long to wait after resume before opening the modules again; USB devices come back one by
/// one and a module that is still attaching would be reported as not responding.
#[cfg_attr(not(windows), allow(dead_code))]
const RESUME_SETTLE: Duration = Duration::from_secs(2);

/// When HubDeck last handed the modules back (`<data>/released-at`, written at exit).
const RELEASED_AT: &str = "released-at";
/// How long keys and dial get after a hand-back before the next start takes them. On macOS a module
/// taken a second after the last app gave it back refused every command until it was reseated
/// (2026-10-13, three times in about fifteen restarts).
const SETTLE: Duration = Duration::from_secs(6);

/// Remember the hand-back time for the next start.
pub fn mark_released(app: &AppHandle) {
    if let Ok(dir) = app.path().app_data_dir() {
        mark_released_in(&dir);
    }
}

/// The same from the guard, which has no app handle.
pub fn mark_released_in(dir: &std::path::Path) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let _ = std::fs::write(dir.join(RELEASED_AT), now.to_string());
}

/// Wait out the rest of `SETTLE` if the last app gave the modules back only moments ago.
fn settle_after_last_release(app: &AppHandle) {
    let Ok(dir) = app.path().app_data_dir() else { return };
    let Some(at) = std::fs::read_to_string(dir.join(RELEASED_AT)).ok().and_then(|s| s.trim().parse::<u128>().ok()) else { return };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let since = Duration::from_millis(now.saturating_sub(at).min(u64::MAX as u128) as u64);
    if since < SETTLE {
        log::info!("modules were handed back {} ms ago; waiting before taking them", since.as_millis());
        std::thread::sleep(SETTLE - since);
    }
}

impl Deck {
    pub fn snapshot(&self) -> DeckSnapshot {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).snapshot()
    }

    /// Where input and deck changes go besides the window. Set before [`Deck::spawn`].
    /// Where each module's control numbers are kept (`module-numbers.json`), read now.
    /// The hub numbers (`hub-numbers.json`) are kept beside it.
    pub fn set_numbers_file(&self, path: std::path::PathBuf) {
        fn read<T: serde::de::DeserializeOwned + Default>(path: &std::path::Path) -> T {
            std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
        }
        let hubs = path.with_file_name("hub-numbers.json");
        let mut inner = self.lock();
        inner.remembered = read(&path);
        inner.hub_numbers = read(&hubs);
        inner.numbers_file = Some(path);
        inner.hubs_file = Some(hubs);
        inner.renumber();
    }

    pub fn set_engine(&self, tx: crossbeam_channel::Sender<EngineMsg>) {
        *self.engine.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    }

    fn to_engine(&self, msg: EngineMsg) {
        if let Some(tx) = self.engine.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = tx.send(msg);
        }
    }

    /// Stop for good (app exit) and wait until keys and dial are handed back.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        // the hand-back must finish before the app exits: a module left mid-way refused every
        // command at the next start (2026-10-14, macOS; the log missed "deck released" each time)
        let started = Instant::now();
        self.wait_released(Duration::from_secs(8));
        if self.running.load(Ordering::SeqCst) {
            log::warn!("the deck was not handed back within {:?}", started.elapsed());
        }
    }

    /// Hand the modules back to their firmware (`true`) or take them again (`false`).
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
        self.lock().paused = paused;
        if let Some(app) = self.app() {
            self.publish_snapshot(&app);
        }
        log::info!("deck {}", if paused { "paused" } else { "resumed" });
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    /// The computer is about to sleep: release keys and dial before USB goes down. Blocks until
    /// they are released (Windows gives the callback about two seconds).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn suspend(&self) {
        log::info!("system suspend: releasing the deck");
        self.suspended.store(true, Ordering::SeqCst);
        self.wait_released(Duration::from_millis(1500));
    }

    /// The computer woke up: open the modules again once USB has settled.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn resume(&self) {
        if !self.suspended.load(Ordering::SeqCst) {
            return;
        }
        log::info!("system resume: opening the deck in {RESUME_SETTLE:?}");
        let suspended = self.suspended.clone();
        std::thread::spawn(move || {
            std::thread::sleep(RESUME_SETTLE);
            suspended.store(false, Ordering::SeqCst);
        });
    }

    /// Set (or with `None`, clear) the turn of hub `hub`'s base chosen by the user.
    pub fn set_turn_override(&self, hub: u16, turn: Option<i32>) {
        match turn {
            Some(t) => self.lock().turn_overrides.insert(hub.max(1), t.rem_euclid(360) / 90 * 90),
            None => self.lock().turn_overrides.remove(&hub.max(1)),
        };
        if let Some(app) = self.app() {
            self.publish_snapshot(&app);
        }
        self.to_engine(EngineMsg::DeckChanged);
    }

    /// Name hub `hub` (or with `None`, forget its name); returns the name kept (see [`hub_name`]).
    pub fn set_hub_name(&self, hub: u16, name: Option<&str>) -> Option<String> {
        let name = name.and_then(hub_name);
        match &name {
            Some(n) => self.lock().hub_names.insert(hub.max(1), n.clone()),
            None => self.lock().hub_names.remove(&hub.max(1)),
        };
        if let Some(app) = self.app() {
            self.publish_snapshot(&app);
        }
        name
    }

    fn held(&self) -> bool {
        self.paused.load(Ordering::SeqCst) || self.suspended.load(Ordering::SeqCst)
    }

    fn wait_released(&self, timeout: Duration) {
        let until = Instant::now() + timeout;
        while self.running.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn app(&self) -> Option<AppHandle> {
        self.app.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// An open module by its UI id (`"kind:serial"`), for commands that draw or light it.
    pub fn module(&self, id: &str) -> Option<Arc<mh_device::Module>> {
        // quitting: nothing more is drawn or lit, so the hand-back has the modules to itself
        if self.stop.load(Ordering::SeqCst) {
            return None;
        }
        let hub = self.hub.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
        hub.modules().into_iter().find(|m| module_key(&m.id) == id)
    }

    /// Start the device thread. It lives until [`Deck::stop`]; whenever it lets the hub go, keys
    /// and dial are handed back to hardware mode.
    pub fn spawn(&self, app: AppHandle) {
        *self.app.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());
        let deck = self.clone();
        std::thread::Builder::new().name("deck".into()).spawn(move || deck.run(app)).expect("spawn deck thread");
    }

    /// Test mode (`automation`): these modules instead of the hardware; nothing is drawn.
    pub fn spawn_virtual(&self, app: AppHandle, modules: Vec<(ModuleKind, Vec<u8>)>) {
        *self.app.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());
        {
            let mut inner = self.lock();
            for (i, (kind, path)) in modules.into_iter().enumerate() {
                let serial = format!("VIRTUAL{i}");
                let id = format!("{}:{serial}", kind.name());
                inner.modules.insert(id.clone(), ModuleInfo { id, kind: kind.name(), serial, firmware: None, slot: None, port_path: Some(path), first: 0, hub: 1, was_first: None });
            }
            inner.renumber();
            inner.orientations.insert(String::new(), "horizontal");
        }
        log::info!("automation: {} virtual module(s)", self.lock().modules.len());
        self.publish_snapshot(&app);
        self.to_engine(EngineMsg::DeckChanged);
    }

    /// Test mode: a control of a virtual module used as if by hand (`keys` 4 `press`, `dial` `turn`
    /// -1, `faders` 2 `slide` 60, `knobs` 4 `turn` 1 on a second knobs module); the window and the
    /// engine get what the hardware would send.
    /// `kind` may name a hub (`h2/keys`).
    pub fn virtual_input(&self, kind: &str, index: u8, gesture: &str, value: i64) -> Result<(), String> {
        let app = self.app.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("not started")?;
        let (hub, kind) = split_hub(kind);
        // the module whose numbers hold `index` (the last one starting at or below it)
        let (module, first) = {
            let inner = self.lock();
            inner
                .modules
                .values()
                .filter(|m| m.kind == kind && inner.hub(&m.id) == hub)
                .map(|m| (m.id.clone(), inner.first(&m.id)))
                .filter(|(_, f)| *f <= u16::from(index))
                .max_by_key(|(_, f)| *f)
                .ok_or_else(|| format!("no {kind} module"))?
        };
        let index = (u16::from(index) - first) as u8;
        let delta = value.clamp(-10, 10) as i8;
        let events = match (kind, gesture) {
            ("keys", "press") => vec![UiEvent::KeyDown { module: module.clone(), index }, UiEvent::KeyUp { module, index }],
            ("knobs", "press") => vec![UiEvent::KnobDown { module: module.clone(), index }, UiEvent::KnobUp { module, index }],
            ("dial", "press") => vec![UiEvent::DialDown { module: module.clone(), index }, UiEvent::DialUp { module, index }],
            ("knobs", "turn") => vec![UiEvent::Knob { module, index, delta }],
            ("rollers", "turn") => vec![UiEvent::Roller { module, index, delta }],
            ("dial", "turn") => vec![UiEvent::Dial { module, index, delta }],
            ("faders", "slide") => vec![UiEvent::Fader { module, index, value: value.clamp(0, 100) as u8 }],
            _ => return Err(format!("{kind} cannot {gesture}")),
        };
        for ui in events.into_iter().map(|ui| numbered(ui, first)) {
            if let Some((control, input)) = engine_input(&ui, hub) {
                self.to_engine(EngineMsg::Input { control, event: input });
            }
            let _ = app.emit(DECK_EVENT, ui);
        }
        Ok(())
    }

    fn run(&self, app: AppHandle) {
        self.lock().looking_since = Some(Instant::now());
        settle_after_last_release(&app);
        let mut first = true;
        while !self.stop.load(Ordering::SeqCst) {
            if self.held() {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            if !std::mem::take(&mut first) {
                self.lock().looking_since = Some(Instant::now());
            }
            let hub = match Hub::start() {
                Ok(hub) => Arc::new(hub),
                Err(e) => {
                    log::error!("hub failed to start: {e}");
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                }
            };
            self.running.store(true, Ordering::SeqCst);
            *self.hub.lock().unwrap_or_else(|e| e.into_inner()) = Some(hub.clone());
            self.serve(&app, &hub);
            // the last Arc drops here: the hub hands keys and dial back to hardware mode
            self.hub.lock().unwrap_or_else(|e| e.into_inner()).take();
            drop(hub);
            self.running.store(false, Ordering::SeqCst);
            {
                let mut inner = self.lock();
                inner.modules.clear();
                inner.unresponsive.clear();
            }
            self.publish_snapshot(&app);
            self.to_engine(EngineMsg::DeckChanged);
            log::info!("deck released");
            crate::engine::vjoy::release_all();
        }
    }

    /// Forward hub events until the app stops or the deck is paused or suspended.
    fn serve(&self, app: &AppHandle, hub: &Hub) {
        // all in before numbering: a module seen before its base would be numbered on hub 1
        for m in hub.modules() {
            self.on_connected(hub, &m.id, false);
        }
        self.lock().renumber();
        self.publish_snapshot(app);
        self.to_engine(EngineMsg::DeckChanged);
        let mut fader_seen = std::collections::HashSet::<String>::new();

        while !self.stop.load(Ordering::SeqCst) && !self.held() {
            let Ok(event) = hub.events().recv_timeout(Duration::from_millis(50)) else { continue };
            let ui = match event {
                Event::Connected(id) => {
                    self.on_connected(hub, &id, true);
                    self.publish_snapshot(app);
                    self.to_engine(EngineMsg::DeckChanged);
                    continue;
                }
                Event::Disconnected(id) => {
                    let key = module_key(&id);
                    crate::module_check::note(&key, "gone", "");
                    fader_seen.retain(|k| !k.starts_with(&format!("{key}#")));
                    let mut inner = self.lock();
                    inner.faders.retain(|k, _| !k.starts_with(&format!("{key}#")));
                    inner.modules.remove(&key);
                    inner.orientations.remove(&key);
                    inner.renumber();
                    drop(inner);
                    self.publish_snapshot(app);
                    self.to_engine(EngineMsg::DeckChanged);
                    continue;
                }
                Event::Unresponsive(id) => {
                    crate::module_check::note(&module_key(&id), "not answering", "");
                    self.lock().unresponsive.insert(id.kind.name().to_string(), ());
                    self.publish_snapshot(app);
                    continue;
                }
                Event::Orientation { module, orientation } => {
                    self.lock().orientations.insert(module_key(&module), orientation_name(orientation));
                    self.publish_snapshot(app);
                    self.to_engine(EngineMsg::DeckChanged);
                    continue;
                }
                Event::KeyDown { module, index } => UiEvent::KeyDown { module: module_key(&module), index },
                Event::KeyUp { module, index } => UiEvent::KeyUp { module: module_key(&module), index },
                Event::Fader { module, index, value } => UiEvent::Fader { module: module_key(&module), index, value },
                Event::Knob { module, index, delta } => UiEvent::Knob { module: module_key(&module), index, delta },
                Event::KnobDown { module, index } => UiEvent::KnobDown { module: module_key(&module), index },
                Event::KnobUp { module, index } => UiEvent::KnobUp { module: module_key(&module), index },
                Event::Roller { module, index, delta } => UiEvent::Roller { module: module_key(&module), index, delta },
                Event::Dial { module, delta } => UiEvent::Dial { module: module_key(&module), index: 0, delta },
                Event::DialDown { module } => UiEvent::DialDown { module: module_key(&module), index: 0 },
                Event::DialUp { module } => UiEvent::DialUp { module: module_key(&module), index: 0 },
            };
            // a second module of a kind: its controls numbered after the first's
            let (ui, hub_n) = {
                let inner = self.lock();
                let module = match &ui {
                    UiEvent::Fader { module, .. }
                    | UiEvent::Knob { module, .. }
                    | UiEvent::KnobDown { module, .. }
                    | UiEvent::KnobUp { module, .. }
                    | UiEvent::Roller { module, .. }
                    | UiEvent::KeyDown { module, .. }
                    | UiEvent::KeyUp { module, .. }
                    | UiEvent::Dial { module, .. }
                    | UiEvent::DialDown { module, .. }
                    | UiEvent::DialUp { module, .. } => Some(module.clone()),
                    UiEvent::Snapshot { .. } => None,
                };
                let first = module.as_deref().map_or(0, |m| inner.first(m));
                let hub = module.as_deref().map_or(1, |m| inner.hub(m));
                (numbered(ui, first), hub)
            };
            // a fader reports its position once when attached; that only feeds the drawing,
            // actions run when it is moved (otherwise starting the app would set volumes)
            let baseline = match &ui {
                UiEvent::Fader { module, index, value } => {
                    self.lock().faders.insert(format!("{module}#{index}"), *value);
                    fader_seen.insert(format!("{module}#{index}"))
                }
                _ => false,
            };
            match (baseline, &ui) {
                (true, UiEvent::Fader { index, value, .. }) => self.to_engine(EngineMsg::Level { control: control_id(hub_n, "faders", u16::from(*index)), value: *value }),
                (false, _) => {
                    if let Some((control, input)) = engine_input(&ui, hub_n) {
                        self.to_engine(EngineMsg::Input { control, event: input });
                    }
                }
                _ => {}
            }
            let _ = app.emit(DECK_EVENT, ui);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn on_connected(&self, hub: &Hub, id: &ModuleId, renumber: bool) {
        let Some(m) = hub.module(id) else { return };
        let firmware = m.firmware().ok().flatten();
        if id.kind == ModuleKind::Base
            && let Some(o) = m.query(Query::Orientation).ok().and_then(|a| report::parse_orientation(&a))
        {
            self.lock().orientations.insert(module_key(id), orientation_name(o));
        }
        crate::module_check::note(&module_key(id), "attached", firmware.as_deref().map(|f| format!("firmware {f}")).unwrap_or_else(|| "no firmware answer".into()));
        let info = ModuleInfo { id: module_key(id), kind: id.kind.name(), serial: id.serial.clone(), firmware, slot: None, port_path: m.port_path.clone(), first: 0, hub: 1, was_first: None };
        let mut inner = self.lock();
        inner.unresponsive.remove(id.kind.name());
        inner.modules.insert(info.id.clone(), info);
        if renumber {
            inner.renumber();
        }
    }

    fn publish_snapshot(&self, app: &AppHandle) {
        let _ = app.emit(DECK_EVENT, UiEvent::Snapshot { deck: self.snapshot() });
    }
}

#[cfg(test)]
mod tests {
    fn module(kind: ModuleKind, serial: &str, path: &[u8]) -> ModuleInfo {
        ModuleInfo { id: format!("{}:{serial}", kind.name()), kind: kind.name(), serial: serial.into(), firmware: None, slot: None, port_path: Some(path.to_vec()), first: 0, hub: 1, was_first: None }
    }

    #[test]
    fn a_second_module_of_a_kind_keeps_its_numbers_when_the_first_goes() {
        // the owner's case (2026-11-01): knobs 1 in, then knobs 2, then knobs 1 out
        let one = module(ModuleKind::Knobs, "A", &[1, 4, 3]);
        let two = module(ModuleKind::Knobs, "B", &[1, 1, 3]);
        let mut remembered = BTreeMap::new();
        let g = assign_groups([&one].into_iter(), &remembered);
        assert_eq!(g["knobs:A"], 0);
        remembered.extend(g);
        // the second one sits in a lower slot, but the first keeps its numbers
        let g = assign_groups([&one, &two].into_iter(), &remembered);
        assert_eq!((g["knobs:A"], g["knobs:B"]), (0, 1));
        assert_eq!(first_of("knobs", g["knobs:B"]), 3);
        remembered.extend(g);
        let g = assign_groups([&two].into_iter(), &remembered);
        assert_eq!(g["knobs:B"], 1, "knobs 2 keeps knobs.3 .. knobs.5 with knobs 1 taken off");
        // a new module alone (one swapped for another) takes the lowest free numbers: the profile's
        // knobs.0 .. knobs.2 still work for someone who owns one
        let three = module(ModuleKind::Knobs, "C", &[1, 4, 3]);
        assert_eq!(assign_groups([&three].into_iter(), &remembered)["knobs:C"], 0);
        // keys and the dial too (2026-11-02): a second keys module is keys.15 .. keys.29, a second dial dial.1
        let k1 = module(ModuleKind::Keys, "K1", &[2, 3]);
        let k2 = module(ModuleKind::Keys, "K2", &[3, 3]);
        let g = assign_groups([&k1, &k2].into_iter(), &BTreeMap::new());
        assert_eq!((g["keys:K1"], g["keys:K2"]), (0, 1));
        assert_eq!(first_of("keys", 1), 15);
        assert_eq!(first_of("dial", 1), 1);
        let base = module(ModuleKind::Base, "B", &[1]);
        assert_eq!(assign_groups([&base].into_iter(), &BTreeMap::new())["base:B"], 0);
        assert_eq!(first_of("faders", 1), 5);
        assert_eq!(first_of("rollers", 2), 4);
    }

    #[test]
    fn events_of_a_second_module_go_on_from_the_firsts_numbers() {
        let ui = numbered(UiEvent::Knob { module: "knobs:B".into(), index: 1, delta: 1 }, 3);
        assert_eq!(engine_input(&ui, 1).map(|(c, _)| c).as_deref(), Some("knobs.4"));
        let ui = numbered(UiEvent::KeyDown { module: "keys:K2".into(), index: 4 }, 15);
        assert_eq!(engine_input(&ui, 1).map(|(c, _)| c).as_deref(), Some("keys.19"), "a second keys module's keys go on from 15");
        let ui = numbered(UiEvent::Dial { module: "dial:D2".into(), index: 0, delta: 1 }, 1);
        assert_eq!(engine_input(&ui, 1).map(|(c, _)| c).as_deref(), Some("dial.1"));
        let ui = numbered(UiEvent::DialDown { module: "dial:D1".into(), index: 0 }, 0);
        assert_eq!(engine_input(&ui, 1).map(|(c, _)| c).as_deref(), Some("dial"), "the first dial keeps its old name");
    }

    use super::*;

    #[test]
    fn modules_belong_to_the_base_they_hang_from_measured_2026_12_12() {
        // the owner's two hubs (Linux log, bus not yet in the path); hub B sits behind an extra USB hub
        let a = module(ModuleKind::Base, "600815", &[1, 1, 4, 4]);
        let b = module(ModuleKind::Base, "600614", &[5, 3, 1, 4, 4]);
        let hub_a = [
            module(ModuleKind::Keys, "KA", &[1, 1, 1, 1]),
            module(ModuleKind::Knobs, "NA", &[1, 1, 3, 4]),
            module(ModuleKind::Dial, "DA", &[1, 1, 4, 3]),
            module(ModuleKind::Faders, "FA", &[1, 2, 3]),
        ];
        let hub_b = [module(ModuleKind::Keys, "KB", &[5, 3, 1, 1, 3]), module(ModuleKind::Faders, "FB", &[5, 3, 4, 2]), module(ModuleKind::Rollers, "RB", &[5, 3, 4, 4])];
        let mut inner = Inner::default();
        for m in [&a, &b].into_iter().chain(&hub_a).chain(&hub_b) {
            inner.modules.insert(m.id.clone(), m.clone());
        }
        for m in std::iter::once(&a).chain(&hub_a) {
            assert_eq!(base_of(m, inner.modules.values()).map(|b| b.id.as_str()), Some("base:600815"), "{}", m.id);
        }
        for m in std::iter::once(&b).chain(&hub_b) {
            assert_eq!(base_of(m, inner.modules.values()).map(|b| b.id.as_str()), Some("base:600614"), "{}", m.id);
        }
        // each slot from its own base: before, hub B's base (sorting first) was used for all
        let slots: BTreeMap<String, Option<String>> = inner.snapshot().modules.into_iter().map(|m| (m.id, m.slot)).collect();
        let want = [
            ("keys:KA", "1-1-1"),
            ("knobs:NA", "1-3-4"),
            ("dial:DA", "1-4-3"),
            ("faders:FA", "2-3"),
            ("keys:KB", "1-1-3"),
            ("faders:FB", "4-2"),
            ("rollers:RB", "4-4"),
            ("base:600815", "1-4-4"),
            ("base:600614", "1-4-4"),
        ];
        for (id, slot) in want {
            assert_eq!(slots[id].as_deref(), Some(slot), "{id}");
        }
        // with the bus in front (Linux, step 0) the same ports on two buses stay apart
        let a = module(ModuleKind::Base, "A", &[1, 1, 1, 4, 4]);
        let b = module(ModuleKind::Base, "B", &[2, 1, 1, 4, 4]);
        let keys = module(ModuleKind::Keys, "K", &[2, 1, 2, 3]);
        assert_eq!(base_of(&keys, [&a, &b].into_iter()).map(|b| b.id.as_str()), Some("base:B"));
        assert!(base_of(&module(ModuleKind::Keys, "X", &[3, 1, 2, 3]), [&a, &b].into_iter()).is_none(), "no base on that bus");
    }

    #[test]
    fn control_ids_name_the_hub_from_hub_2_on() {
        assert_eq!(control_id(1, "keys", 4), "keys.4");
        assert_eq!(control_id(0, "dial", 0), "dial");
        assert_eq!(control_id(1, "dial", 1), "dial.1");
        assert_eq!(control_id(1, "base", 0), "base");
        assert_eq!(control_id(2, "keys", 4), "h2/keys.4");
        assert_eq!(control_id(2, "dial", 0), "h2/dial");
        assert_eq!(control_id(5, "base", 0), "h5/base");
        for id in ["keys.4", "h2/keys.4", "h2/dial", "h12/faders.3", "dial.1"] {
            let (hub, rest) = split_hub(id);
            let (kind, n) = rest.split_once('.').map_or((rest, 0), |(k, n)| (k, n.parse().unwrap()));
            assert_eq!(control_id(hub, kind, n), id);
        }
        // a page's key (`tools/keys.4`) and `h1/..` are not another hub
        assert_eq!(split_hub("tools/keys.4"), (1, "tools/keys.4"));
        assert_eq!(split_hub("h1/keys.4"), (1, "h1/keys.4"));
        // nor is a spelling that is never written: a sign, a zero in front, no number
        for id in ["h+2/keys.4", "h02/keys.4", "h002/keys.4", "h0/keys.4", "h/keys.4", "h2x/keys.4", "h-2/keys.4"] {
            assert_eq!(split_hub(id), (1, id));
        }
        assert_eq!(split_hub("h20/keys.4"), (20, "keys.4"));
        let ui = UiEvent::DialDown { module: "dial:D2".into(), index: 0 };
        assert_eq!(engine_input(&ui, 2).map(|(c, _)| c).as_deref(), Some("h2/dial"));
    }

    #[test]
    fn hubs_keep_their_numbers_and_number_their_modules_on_their_own() {
        // the owner's two hubs (MULTI-HUB.md) with the bus in front; hub B's base sorts first
        let a = module(ModuleKind::Base, "600815", &[2, 1, 1, 4, 4]);
        let b = module(ModuleKind::Base, "600614", &[1, 5, 3, 1, 4, 4]);
        let hub_a = [
            module(ModuleKind::Keys, "KA", &[2, 1, 1, 1, 1]),
            module(ModuleKind::Knobs, "NA", &[2, 1, 1, 3, 4]),
            module(ModuleKind::Dial, "DA", &[2, 1, 1, 4, 3]),
            module(ModuleKind::Faders, "FA", &[2, 1, 2, 3]),
        ];
        let hub_b = [module(ModuleKind::Keys, "KB", &[1, 5, 3, 1, 1, 3]), module(ModuleKind::Faders, "FB", &[1, 5, 3, 4, 2]), module(ModuleKind::Rollers, "RB", &[1, 5, 3, 4, 4])];
        // numbers from before multi-hub: one deck, hub B's keys and faders after hub A's
        let mut inner =
            Inner { remembered: BTreeMap::from([("keys:KA".into(), 0), ("keys:KB".into(), 1), ("faders:FA".into(), 0), ("faders:FB".into(), 1), ("knobs:NA".into(), 0)]), ..Inner::default() };
        // as the hub reports them: hub B's modules before any base
        for m in hub_b.iter().chain(&hub_a).chain([&b, &a]) {
            inner.modules.insert(m.id.clone(), m.clone());
        }
        inner.renumber();
        // the hub with the deck's first modules is hub 1 though its base sorts second
        assert_eq!(inner.hub_numbers, BTreeMap::from([("600815".into(), 1), ("600614".into(), 2)]));
        let ids: BTreeMap<String, (u16, u16)> = inner.snapshot().modules.into_iter().map(|m| (m.id, (m.hub, m.first))).collect();
        // hub 1 keeps today's ids (keys.0, knobs.0, dial, faders.0)
        for id in ["keys:KA", "knobs:NA", "dial:DA", "faders:FA", "base:600815"] {
            assert_eq!(ids[id], (1, 0), "{id}");
        }
        // hub 2 numbers from 0 again: h2/keys.0, h2/faders.0
        for id in ["keys:KB", "faders:FB", "rollers:RB", "base:600614"] {
            assert_eq!(ids[id], (2, 0), "{id}");
        }
        assert_eq!(control_id(ids["keys:KB"].0, "keys", ids["keys:KB"].1 + 4), "h2/keys.4");
        // remembered per hub; hub 1's entries untouched
        assert_eq!(inner.remembered.get("h2/keys:KB"), Some(&0));
        assert_eq!(inner.remembered.get("keys:KA"), Some(&0));
        // a second keys module on hub 2 goes on from h2/keys.15, and keeps it when the first goes
        let kb2 = module(ModuleKind::Keys, "KB2", &[1, 5, 3, 1, 2, 3]);
        inner.modules.insert(kb2.id.clone(), kb2.clone());
        inner.renumber();
        assert_eq!((inner.hub("keys:KB2"), inner.first("keys:KB2")), (2, 15));
        inner.modules.remove("keys:KB");
        inner.renumber();
        assert_eq!(inner.first("keys:KB2"), 15);
        // hub A taken off and put back keeps 1; a new hub C is 3, never 1
        for m in std::iter::once(&a).chain(&hub_a) {
            inner.modules.remove(&m.id);
        }
        inner.renumber();
        let c = module(ModuleKind::Base, "C", &[3, 1, 4, 4]);
        let kc = module(ModuleKind::Keys, "KC", &[3, 1, 1, 1]);
        for m in [&c, &kc].into_iter().chain([&a]).chain(&hub_a) {
            inner.modules.insert(m.id.clone(), m.clone());
        }
        inner.renumber();
        assert_eq!((inner.hub("base:600815"), inner.hub("keys:KA"), inner.first("keys:KA")), (1, 1, 0));
        assert_eq!((inner.hub("keys:KC"), inner.first("keys:KC")), (3, 0));
        // a module whose base is not attached yet: not remembered (it would be numbered on hub 1)
        let stray = module(ModuleKind::Knobs, "NX", &[4, 1, 3, 4]);
        inner.modules.insert(stray.id.clone(), stray);
        inner.renumber();
        assert_eq!(inner.hub("knobs:NX"), 1);
        assert!(!inner.remembered.contains_key("knobs:NX"));
    }

    #[test]
    fn hub_2_modules_tell_their_numbers_from_before_multi_hub() {
        // the owner's two hubs: before multi-hub, hub B's keys were keys.15 .. keys.29 and its
        // faders faders.5 .. faders.9 (issue #7); now they are h2/keys.0 .., h2/faders.0 ..
        let a = module(ModuleKind::Base, "600815", &[2, 1, 1, 4, 4]);
        let b = module(ModuleKind::Base, "600614", &[1, 5, 3, 1, 4, 4]);
        let ka = module(ModuleKind::Keys, "KA", &[2, 1, 1, 1, 1]);
        let fa = module(ModuleKind::Faders, "FA", &[2, 1, 2, 3]);
        let kb = module(ModuleKind::Keys, "KB", &[1, 5, 3, 1, 1, 3]);
        let fb = module(ModuleKind::Faders, "FB", &[1, 5, 3, 4, 2]);
        let rb = module(ModuleKind::Rollers, "RB", &[1, 5, 3, 4, 4]);
        let old = BTreeMap::from([("keys:KA".into(), 0), ("keys:KB".into(), 1), ("faders:FA".into(), 0), ("faders:FB".into(), 1)]);
        let mut inner = Inner { remembered: old.clone(), ..Inner::default() };
        for m in [&a, &b, &ka, &fa, &kb, &fb, &rb] {
            inner.modules.insert(m.id.clone(), m.clone());
        }
        inner.renumber();
        let was = |inner: &Inner| -> BTreeMap<String, Option<u16>> { inner.snapshot().modules.into_iter().map(|m| (m.id, m.was_first)).collect() };
        let w = was(&inner);
        assert_eq!((w["keys:KB"], w["faders:FB"]), (Some(15), Some(5)));
        // hub 1's own modules, and a module never numbered before (rollers), have none
        assert_eq!((w["keys:KA"], w["faders:FA"], w["rollers:RB"], w["base:600614"]), (None, None, None, None));
        // hub 1 really has a second keys module (keys.15 .. are its): nothing for hub B's keys,
        // whether that module is attached or only remembered
        let ka2 = module(ModuleKind::Keys, "KA2", &[2, 1, 1, 2, 3]);
        let mut remembered = old.clone();
        remembered.insert("keys:KA2".into(), 1);
        remembered.insert("keys:KB".into(), 2);
        let mut two = Inner { remembered: remembered.clone(), ..Inner::default() };
        for m in [&a, &b, &ka, &ka2, &kb] {
            two.modules.insert(m.id.clone(), m.clone());
        }
        two.renumber();
        assert_eq!(two.first("keys:KA2"), 15);
        assert_eq!(was(&two)["keys:KB"], Some(30), "keys.30 .. are hub B's, no hub-1 module holds them");
        remembered.insert("keys:KB".into(), 1);
        let mut held = Inner { remembered, ..Inner::default() };
        for m in [&a, &b, &ka, &kb] {
            held.modules.insert(m.id.clone(), m.clone());
        }
        held.renumber();
        assert_eq!(was(&held)["keys:KB"], None, "keys.15 .. belong to KA2, unplugged");
        // a remembered module that went to another hub itself does not hold its old numbers
        held.remembered.insert("h3/keys:KA2".into(), 0);
        assert_eq!(was(&held)["keys:KB"], Some(15));
    }

    #[test]
    fn each_hub_lies_and_is_turned_on_its_own() {
        let a = module(ModuleKind::Base, "A", &[1, 1, 1, 4, 4]);
        let b = module(ModuleKind::Base, "B", &[2, 1, 1, 4, 4]);
        let keys_b = module(ModuleKind::Keys, "KB", &[2, 1, 1, 1, 1]);
        let mut inner = Inner::default();
        for m in [&a, &b, &keys_b] {
            inner.modules.insert(m.id.clone(), m.clone());
        }
        inner.renumber();
        // hub 1 lies flat, hub 2 stands; whichever reported last, each keeps its own
        inner.orientations.insert("base:B".into(), "vertical");
        inner.orientations.insert("base:A".into(), "horizontal");
        let s = inner.snapshot();
        assert_eq!((s.turn_of(1), s.turn_of(2)), (270, 180));
        assert_eq!((s.orientation, s.turn), (Some("horizontal"), 270), "the deck-wide fields are hub 1's");
        assert_eq!(s.hubs[&2].orientation, Some("vertical"));
        // the user's turn is per hub too
        inner.turn_overrides.insert(2, 90);
        let s = inner.snapshot();
        assert_eq!((s.turn_of(1), s.turn_of(2), s.turn_override, s.hubs[&2].turn_override), (270, 90, None, Some(90)));
        // hub 2's base taken off: its sensor is forgotten, hub 1 is as it was
        inner.modules.remove("base:B");
        inner.orientations.remove("base:B");
        inner.renumber();
        assert_eq!(inner.snapshot().turn_of(1), 270);
        // test mode: no base at all, the deck lies flat
        let mut inner = Inner::default();
        inner.modules.insert(keys_b.id.clone(), keys_b.clone());
        inner.orientations.insert(String::new(), "horizontal");
        inner.renumber();
        assert_eq!(inner.snapshot().turn, 270);
    }

    #[test]
    fn hub_names_are_kept_on_one_line_and_shown_per_hub() {
        assert_eq!(hub_name("  Stream   desk \n"), Some("Stream desk".into()));
        assert_eq!(hub_name(" \t "), None, "nothing left: the hub shows as its number");
        assert_eq!(hub_name(&"x".repeat(40)).map(|n| n.chars().count()), Some(HUB_NAME_MAX));
        assert_eq!(hub_name("Ćma żółta ąęśź ółżź ńćąę x").map(|n| n.chars().count()), Some(HUB_NAME_MAX), "cut by characters, not bytes");
        assert_eq!(hub_name(&format!("{} y", "a".repeat(HUB_NAME_MAX - 1))), Some("a".repeat(HUB_NAME_MAX - 1)), "no space left at the end of a cut");

        let a = module(ModuleKind::Base, "A", &[1, 1, 1, 4, 4]);
        let b = module(ModuleKind::Base, "B", &[2, 1, 1, 4, 4]);
        let mut inner = Inner::default();
        for m in [&a, &b] {
            inner.modules.insert(m.id.clone(), m.clone());
        }
        inner.renumber();
        inner.hub_names.insert(2, "Stream".into());
        let s = inner.snapshot();
        assert_eq!((s.hubs[&1].name.as_deref(), s.hubs[&2].name.as_deref()), (None, Some("Stream")));
    }

    #[test]
    fn base_turn_follows_the_sensor_unless_overridden() {
        assert_eq!(base_turn(None, None), 0);
        assert_eq!(base_turn(Some("vertical"), None), 180);
        assert_eq!(base_turn(Some("horizontal"), None), 270);
        assert_eq!(base_turn(Some("horizontal"), Some(90)), 90);
        assert_eq!(base_turn(None, Some(-90)), 270);
        assert_eq!(base_turn(None, Some(185)), 180);
    }
}
