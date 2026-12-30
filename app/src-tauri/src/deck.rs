//! Device service: runs the hot-plug hub on its own thread (HID never touches the UI or async
//! runtime), keeps a snapshot of what is attached, and forwards every change to the window.
//!
//! The hub can be let go and started again: while the deck is paused (tray menu) or the computer
//! sleeps, keys and dial are back in hardware mode and nothing is read or drawn.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mh_device::location::{UsbPlace, base_root};
use mh_device::{Event, Hub, ModuleId};
use mh_protocol::{ModuleKind, Orientation, Query, report};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::automation::VirtualModule;
use crate::engine::api::{DECK_MODULES, SAME_KIND_MODULES};
use crate::engine::hubs::{HubRecord, hub_id};
use crate::engine::{InputEvent, Msg as EngineMsg};

/// Name of the event the window listens to.
pub const DECK_EVENT: &str = "deck://event";

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleInfo {
    pub id: String,
    pub kind: &'static str,
    pub serial: String,
    pub firmware: Option<String>,
    /// Slot inside the base, e.g. "1-4-3" (USB port path below the base's hub tree).
    pub slot: Option<String>,
    #[serde(skip)]
    pub usb: Option<UsbPlace>,
    /// The number of its first control: 0, or for a second module of the same kind the numbers
    /// after (`knobs.3` .. `knobs.5`, `keys.15` .. `keys.29`, `dial.1`). Each module keeps its numbers
    /// (remembered by serial number in `module-numbers.json`), so taking one off never hands its
    /// actions to another (owner, 2026-11-01); every kind works this way since 2026-11-02 (owner).
    pub first: u16,
    /// The hub it sits on ([`HubInfo::id`]); left out while there is one hub.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hub: Option<String>,
    /// The number of its first control in its own hub's profile, with several hubs ([`ModuleInfo::own`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<u16>,
    /// The place of its hub among the hubs, so new modules are numbered hub after hub.
    #[serde(skip)]
    at: usize,
    /// How its hub is turned on the desk, as [`DeckSnapshot::turn`] is for the first hub.
    #[serde(skip)]
    pub turn: i32,
}

impl ModuleInfo {
    /// The number of its first control counted on its own hub alone: `first` with one hub.
    pub fn own(&self) -> u16 {
        self.own.unwrap_or(self.first)
    }

    #[cfg(test)]
    pub fn on_hub(hub: &str, kind: &'static str, first: u16, own: u16) -> Self {
        Self { id: format!("{kind}{own}:{hub}"), kind, first, own: Some(own), hub: Some(hub.into()), ..Self::default() }
    }
}

/// One of several hubs ("hub" is a base, in the window's words; [`Hub`] is the hot-plug service).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubInfo {
    pub id: String,
    /// The user's name for it; None = "Hub 2", by its place in the list.
    pub name: Option<String>,
    pub attached: bool,
    /// One more than HubDeck runs ([`MAX_HUBS`]): it stays with its own firmware.
    pub refused: bool,
    /// Modules on it that stay with their firmware, as there are [`DECK_MODULES`] of their kind already.
    pub left_out: usize,
    /// It wears the first hub's profile ([`HubRecord::same`]).
    pub same: bool,
    /// As in [`DeckSnapshot`], for this hub.
    pub orientation: Option<&'static str>,
    pub turn: i32,
    pub turn_override: Option<i32>,
}

/// A hub as this service knows it now.
#[derive(Debug, Clone, PartialEq)]
struct HubNow {
    id: String,
    /// Its base's module id, while attached.
    base: Option<String>,
    /// Where its base sits, or last sat.
    usb: Option<UsbPlace>,
}

/// The serial number as the module says it: a second one with the same number is told apart by its
/// place after an `@` (`mh_device::Hub`).
fn own_serial(serial: &str) -> &str {
    serial.split('@').next().unwrap_or("")
}

/// Which of `hubs` a module sits on: the one whose top is the start of its USB path, the longest
/// when a base is plugged in behind another. The first one for a module that fits none: its base is
/// not there yet, or the system does not tell where it is.
fn hub_of(m: &ModuleInfo, hubs: &[HubNow]) -> usize {
    if hubs.len() < 2 {
        return 0;
    }
    if let Some(i) = hubs.iter().position(|h| h.base.as_ref() == Some(&m.id)) {
        return i;
    }
    let fits = |h: &HubNow| {
        let top = base_root(h.usb.as_ref()?)?;
        m.usb.as_ref()?.under(&top).then_some((top.ports.len(), h.base.is_some()))
    };
    hubs.iter().enumerate().filter_map(|(i, h)| Some((fits(h)?, std::cmp::Reverse(i)))).max().map_or(0, |(_, i)| i.0)
}

/// As many hubs run at once (owner, 2026-12-29); a further one is handed back to its own firmware.
pub const MAX_HUBS: usize = 8;

/// Kinds whose second module gets controls of its own: every kind with controls (the base has none).
/// The living deck's scene and the screensaver are shared by keys modules; their keys are not.
const OWN_CONTROLS: [ModuleKind; 5] = [ModuleKind::Keys, ModuleKind::Knobs, ModuleKind::Faders, ModuleKind::Rollers, ModuleKind::Dial];

/// The group of every attached module (by id; its first control is `group * control_count`): a
/// module keeps the group it had (`remembered`) unless an attached one took it first; a new one
/// gets the lowest group free. The base is always 0. Modules are taken hub by hub in
/// the order of their port paths, so the result does not depend on the order they came in. Asked once for
/// all modules (`first`) and once for each hub's (`own`).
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
        ms.sort_by(|a, b| (a.at, &a.usb, &a.serial).cmp(&(b.at, &b.usb, &b.serial)));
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
    /// "horizontal" | "vertical", from the base sensor; None until a base answers. With several hubs
    /// this and the two below are the first one's.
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
    /// The hubs, the first one first; left out while there is one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hubs: Vec<HubInfo>,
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

/// The control id of dial `index`: the first is `dial` (every profile made before a second dial
/// was possible names it so), a second `dial.1`.
pub fn dial_id(index: u8) -> String {
    if index == 0 { "dial".into() } else { format!("dial.{index}") }
}

/// UI event -> (control id, engine input), e.g. ("keys.4", Press(true)).
fn engine_input(ev: &UiEvent) -> Option<(String, InputEvent)> {
    Some(match ev {
        UiEvent::KeyDown { index, .. } => (format!("keys.{index}"), InputEvent::Press(true)),
        UiEvent::KeyUp { index, .. } => (format!("keys.{index}"), InputEvent::Press(false)),
        UiEvent::Fader { index, value, .. } => (format!("faders.{index}"), InputEvent::Slide(*value)),
        UiEvent::Knob { index, delta, .. } => (format!("knobs.{index}"), InputEvent::Turn(*delta)),
        UiEvent::KnobDown { index, .. } => (format!("knobs.{index}"), InputEvent::Press(true)),
        UiEvent::KnobUp { index, .. } => (format!("knobs.{index}"), InputEvent::Press(false)),
        UiEvent::Roller { index, delta, .. } => (format!("rollers.{index}"), InputEvent::Turn(*delta)),
        UiEvent::Dial { index, delta, .. } => (dial_id(*index), InputEvent::Turn(*delta)),
        UiEvent::DialDown { index, .. } => (dial_id(*index), InputEvent::Press(true)),
        UiEvent::DialUp { index, .. } => (dial_id(*index), InputEvent::Press(false)),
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
    /// What a base's sensor last said, whichever base it was: a base that does not answer is taken so.
    orientation: Option<&'static str>,
    /// What each base's sensor last said, by its module id.
    orientations: BTreeMap<String, &'static str>,
    /// The hubs now, the first one first ([`Inner::find_hubs`]): every remembered one, attached or not.
    hubs: Vec<HubNow>,
    /// The hubs remembered (`settings.json`); none until two were attached together.
    records: Vec<HubRecord>,
    turn_override: Option<i32>,
    unresponsive: BTreeMap<String, ()>,
    paused: bool,
    faders: BTreeMap<String, u8>,
    /// When the hub last began looking for modules (start, resume).
    looking_since: Option<Instant>,
    /// Each attached module's group (see [`assign_groups`]), by id.
    groups: BTreeMap<String, u16>,
    /// The same counted on each one's own hub.
    own: BTreeMap<String, u16>,
    /// Every module's group as last given, attached or not (`module-numbers.json`). With several hubs its
    /// group on its own hub, too, with the hub's id in front (`h-3f9a12c4/keys:...`), which older versions
    /// pass over: a module moved to another hub is a new one there.
    remembered: BTreeMap<String, u16>,
    /// Attached modules past the limits, bases among them: handed back to their firmware, and part of
    /// nothing until they are plugged in again.
    refused: BTreeSet<String>,
    numbers_file: Option<std::path::PathBuf>,
    /// The deck as last told ([`Inner::told`]); none after a change.
    now: Option<Arc<DeckSnapshot>>,
}

impl Inner {
    /// Which hubs there are and which one each module sits on, after a module came or went.
    fn find_hubs(&mut self) {
        let mut hubs: Vec<HubNow> = self.records.iter().map(|r| HubNow { id: r.id.clone(), base: None, usb: r.usb.as_ref().and_then(|u| u.parse().ok()) }).collect();
        for (base, id) in self.hub_ids() {
            let usb = self.modules.get(&base).and_then(|m| m.usb.clone());
            match hubs.iter_mut().find(|h| h.id == id) {
                Some(h) => (h.base, h.usb) = (Some(base), usb.or(h.usb.take())),
                None => hubs.push(HubNow { id, base: Some(base), usb }),
            }
        }
        // hubs not remembered yet: the one with the lowest numbers first, and keys count first, so the hub
        // someone has had all along stays the first one when a second comes
        let mut lowest = vec![(true, u16::MAX); hubs.len()];
        for m in self.modules.values().filter(|m| m.kind != "base") {
            let at = hub_of(m, &hubs);
            if let (Some(low), Some(group)) = (lowest.get_mut(at), self.remembered.get(&m.id)) {
                *low = (*low).min((m.kind != "keys", *group));
            }
        }
        let mut new: Vec<_> = lowest.into_iter().zip(hubs).collect();
        new[self.records.len()..].sort_by_key(|(low, _)| *low);
        self.hubs = new.into_iter().map(|(_, h)| h).collect();
        for m in self.modules.values_mut() {
            m.at = hub_of(m, &self.hubs);
            let hub = self.hubs.get(m.at).filter(|_| self.hubs.len() > 1);
            m.slot = match (&m.usb, hub, self.hubs.first()) {
                (Some(p), Some(h), _) => h.usb.as_ref().and_then(|b| p.slot_in(b)),
                // one base: its ports are enough, however the system names the controller
                (Some(p), None, Some(h)) => h.usb.as_ref().and_then(|b| mh_device::location::slot_in_base(&p.ports, &b.ports)),
                _ => None,
            };
            m.hub = hub.map(|h| h.id.clone());
        }
    }

    /// Each attached base's hub, by the base's module id. The serial number names it; where two bases have
    /// the same one, or a base has none, the place on USB does too (such a hub is a new one after it
    /// moves to another port).
    fn hub_ids(&self) -> Vec<(String, String)> {
        let bases: Vec<&ModuleInfo> = self.modules.values().filter(|m| m.kind == "base").collect();
        let known = |id: &str| self.records.iter().find(|r| r.id == id);
        bases
            .iter()
            .map(|b| {
                let serial = own_serial(&b.serial);
                let (plain, placed) = (hub_id(serial, None), hub_id(serial, b.usb.as_ref()));
                let alone = !serial.is_empty() && bases.iter().filter(|o| own_serial(&o.serial) == serial).count() == 1;
                let here = |r: &HubRecord| r.usb.is_some() && r.usb == b.usb.as_ref().map(ToString::to_string);
                let by_serial = known(&placed).is_none() && (alone || known(&plain).is_some_and(here));
                (b.id.clone(), if by_serial { plain } else { placed })
            })
            .collect()
    }

    /// Remember the hubs once two are attached together, and where each one sits from then on; the list to
    /// save when something in it is new.
    fn remember_hubs(&mut self) -> Option<Vec<HubRecord>> {
        if self.records.is_empty() && self.hubs.iter().filter(|h| h.base.is_some()).count() < 2 {
            return None;
        }
        let before = self.records.clone();
        for h in &self.hubs {
            // one too many is a new one each time, so the ones he has go before it
            let Some(base) = h.base.as_ref().filter(|b| !self.refused.contains(*b)).and_then(|b| self.modules.get(b)) else { continue };
            let usb = h.usb.as_ref().map(ToString::to_string);
            match self.records.iter_mut().find(|r| r.id == h.id) {
                Some(r) => r.usb = usb.or(r.usb.take()),
                None => {
                    let serial = own_serial(&base.serial).to_string();
                    if h.id != hub_id(&serial, None) {
                        log::warn!("hub {}: its serial number does not tell it from another ({} signs), so its place on USB does", h.id, serial.len());
                    }
                    self.records.push(HubRecord { id: h.id.clone(), serial, usb, ..HubRecord::default() });
                }
            }
        }
        if self.records == before {
            return None;
        }
        self.renumber();
        log::info!("hubs: {}", self.records.iter().map(|r| format!("{} at {}", r.id, r.usb.as_deref().unwrap_or("?"))).collect::<Vec<_>>().join(", "));
        Some(self.records.clone())
    }

    /// A change of a remembered hub: the list to save, and whether it is drawn otherwise now.
    fn change_hub(&mut self, id: &str, change: impl FnOnce(&mut HubRecord)) -> Result<(Vec<HubRecord>, bool), String> {
        let hub = self.records.iter_mut().find(|r| r.id == id).ok_or_else(|| format!("no hub {id}"))?;
        let (turn, same) = (hub.turn, hub.same);
        change(hub);
        let (turned, counts) = (hub.turn != turn, hub.same != same);
        if counts {
            self.renumber();
        }
        Ok((self.records.clone(), turned || counts))
    }

    /// Lets go of a hub that is not attached: its name, its turn, its place and its modules' numbers. The next one is the first
    /// after the first; one left alone counts its modules as one hub does.
    fn forget_hub(&mut self, id: &str) -> Result<Vec<HubRecord>, String> {
        let at = self.records.iter().position(|r| r.id == id).ok_or_else(|| format!("no hub {id}"))?;
        if self.hubs.get(at).is_some_and(|h| h.base.is_some()) {
            return Err("this hub is attached".into());
        }
        self.records.remove(at);
        let of = |hub: &str, known: &BTreeMap<String, u16>| -> Vec<(String, u16)> { known.iter().filter_map(|(k, g)| Some((k.strip_prefix(hub)?.strip_prefix('/')?.to_string(), *g))).collect() };
        let gone = of(id, &self.remembered);
        self.remembered.retain(|k, _| k.split_once('/').is_none_or(|(hub, _)| hub != id));
        let elsewhere: BTreeSet<String> = self.remembered.keys().filter_map(|k| Some(k.split_once('/')?.1.to_string())).collect();
        self.remembered.retain(|k, _| elsewhere.contains(k) || !gone.iter().any(|(m, _)| m == k));
        if let Some(first) = self.records.first_mut().filter(|_| at == 0) {
            first.same = false;
            self.turn_override = first.turn.take();
        }
        if let [one] = &self.records[..] {
            let own = of(&one.id, &self.remembered);
            self.remembered.retain(|k, _| !k.contains('/'));
            self.remembered.extend(own);
        }
        self.renumber();
        self.save_numbers();
        Ok(self.records.clone())
    }

    /// Whether hub number `at` counts its modules as the first one's profile did in 1.0, over all hubs: a hub that wears that
    /// profile does, and then the first one, too, or both would have a `keys.15`.
    fn counts_all(&self, at: usize) -> bool {
        self.records.get(at).is_some_and(|r| r.same) || at == 0 && self.records.iter().any(|r| r.same)
    }

    /// The base `id` says how it lies.
    fn lies(&mut self, id: String, how: &'static str) {
        self.orientation = Some(how);
        self.orientations.insert(id, how);
    }

    /// How hub number `i` lies: what its own sensor said, also of one that is away now; with one hub,
    /// whatever a base said last.
    fn orientation_of(&self, i: usize) -> Option<&'static str> {
        let away = || self.records.get(i).map(|r| format!("base:{}", r.serial));
        let own = self.hubs.get(i).and_then(|h| h.base.clone()).or_else(away).and_then(|base| self.orientations.get(&base)).copied();
        own.or(self.orientation.filter(|_| self.hubs.len() < 2))
    }

    /// The user's choice of how hub number `i` is turned.
    fn turn_override_of(&self, i: usize) -> Option<i32> {
        if i == 0 { self.turn_override } else { self.records.get(i).and_then(|r| r.turn) }
    }

    fn turn_of(&self, i: usize) -> i32 {
        base_turn(self.orientation_of(i), self.turn_override_of(i))
    }

    /// Give the attached modules their groups after one came or went; new ones are remembered.
    fn renumber(&mut self) {
        self.find_hubs();
        let used: Vec<&ModuleInfo> = self.modules.values().filter(|m| !self.refused.contains(&m.id)).collect();
        self.groups = assign_groups(used.iter().copied(), &self.remembered);
        self.own = match self.hubs.len() {
            0 | 1 => self.groups.clone(),
            n => (0..n)
                .flat_map(|at| {
                    let on: Vec<&ModuleInfo> = used.iter().copied().filter(|m| m.at == at).collect();
                    if self.counts_all(at) {
                        return on.iter().map(|m| (m.id.clone(), self.groups[&m.id])).collect();
                    }
                    let before = on.iter().filter_map(|m| Some((m.id.clone(), self.own_before(at, &m.id)?))).collect();
                    assign_groups(on.into_iter(), &before)
                })
                .collect(),
        };
        let numbered = used.iter().filter(|m| OWN_CONTROLS.iter().any(|k| k.name() == m.kind));
        // on a remembered hub that is there: before its base came a module may only seem to be on another
        let on_hub =
            |m: &ModuleInfo| self.hubs.get(m.at).filter(|h| self.hubs.len() > 1 && m.at < self.records.len() && h.base.is_some() && !self.counts_all(m.at)).map(|h| format!("{}/{}", h.id, m.id));
        let new: Vec<(String, u16)> =
            numbered.flat_map(|m| [Some((m.id.clone(), self.groups[&m.id])), on_hub(m).map(|k| (k, self.own[&m.id]))]).flatten().filter(|(k, g)| self.remembered.get(k) != Some(g)).collect();
        let changed = !new.is_empty();
        self.remembered.extend(new);
        if changed {
            self.save_numbers();
        }
        let second: Vec<String> = self.groups.iter().filter(|(_, g)| **g > 0).map(|(id, g)| format!("{id} -> {}", self.modules.get(id).map_or(0, |m| first_of(m.kind, *g)))).collect();
        if !second.is_empty() {
            log::info!("more than one module of a kind: {} (first control number)", second.join(", "));
        }
    }

    fn save_numbers(&self) {
        let Some(path) = &self.numbers_file else { return };
        match serde_json::to_string_pretty(&self.remembered) {
            Ok(text) => {
                if let Err(e) = std::fs::write(path, text) {
                    log::warn!("module numbers not saved: {e}");
                }
            }
            Err(e) => log::warn!("module numbers not saved: {e}"),
        }
    }

    /// The group module `id` had on hub number `at`. The first hub's modules had theirs before there were
    /// two hubs, unless they have been on another one since.
    fn own_before(&self, at: usize, id: &str) -> Option<u16> {
        let here = self.remembered.get(&format!("{}/{id}", self.hubs.get(at)?.id));
        let moved = || self.remembered.keys().any(|k| k.split_once('/').is_some_and(|(_, m)| m == id));
        // (one a profile has no numbers for is none to keep)
        here.or_else(|| self.remembered.get(id).filter(|g| at == 0 && usize::from(**g) < SAME_KIND_MODULES && !moved())).copied()
    }

    /// A module came. The ids of those to hand back to their firmware now: it, when it is one of a kind too
    /// many or sits on a hub too many, and what came before its base when this is that base. Nothing in use
    /// is ever given up for a new one; only a hub that was never here before makes way for a remembered one that came later.
    fn add(&mut self, info: ModuleInfo) -> Vec<String> {
        let out = self.take_in(info);
        self.renumber();
        out
    }

    /// [`Inner::add`] before the numbers: a test copy's modules get theirs all at once.
    fn take_in(&mut self, info: ModuleInfo) -> Vec<String> {
        let (id, kind) = (info.id.clone(), info.kind);
        self.modules.insert(id.clone(), info);
        self.refused.remove(&id);
        self.find_hubs();
        let others = self.modules.values().filter(|m| m.kind == kind && m.id != id && !self.refused.contains(&m.id)).count();
        let most = if kind == "base" { MAX_HUBS } else { DECK_MODULES };
        let mut out: Vec<String> = Vec::new();
        if others >= most {
            let known = |id: &String| self.hubs.iter().take(self.records.len()).any(|h| h.base.as_ref() == Some(id));
            let new = self.modules.values().filter(|m| kind == "base" && m.kind == kind && known(&id) && !known(&m.id) && !self.refused.contains(&m.id)).map(|m| m.id.clone()).next_back();
            out.push(new.unwrap_or(id));
        }
        let too_many = |h: &HubNow| h.base.as_ref().is_some_and(|b| self.refused.contains(b) || out.contains(b));
        let on_it: Vec<String> =
            self.modules.values().filter(|m| self.hubs.len() > 1 && self.hubs.get(m.at).is_some_and(too_many) && !self.refused.contains(&m.id) && !out.contains(&m.id)).map(|m| m.id.clone()).collect();
        out.extend(on_it);
        self.refused.extend(out.iter().cloned());
        if !out.is_empty() {
            log::warn!("not used, HubDeck runs {MAX_HUBS} hubs and {DECK_MODULES} modules of a kind: {}", out.join(", "));
        }
        out
    }

    /// A module went.
    fn remove(&mut self, id: &str) {
        self.modules.remove(id);
        self.refused.remove(id);
        self.renumber();
    }

    /// The first control number of attached module `id`.
    fn first(&self, id: &str) -> u16 {
        self.numbered_from(id, &self.groups)
    }

    fn numbered_from(&self, id: &str, groups: &BTreeMap<String, u16>) -> u16 {
        self.modules.get(id).map_or(0, |m| first_of(m.kind, groups.get(id).copied().unwrap_or(0)))
    }

    /// The deck now, put together after a change and not at every question: the engine asks several times a picture.
    fn told(&mut self) -> Arc<DeckSnapshot> {
        if let Some(now) = &self.now {
            return now.clone();
        }
        let now = Arc::new(self.snapshot());
        // how long it has been looking for modules is another answer each time
        self.now = now.looking_ms.is_none().then(|| now.clone());
        now
    }

    fn snapshot(&self) -> DeckSnapshot {
        let turns: Vec<i32> = (0..self.hubs.len().max(1)).map(|i| self.turn_of(i)).collect();
        let modules = self
            .modules
            .values()
            .filter(|m| !self.refused.contains(&m.id))
            .map(|m| ModuleInfo {
                first: self.first(&m.id),
                // (on a hub that has just come a module is one more of the first one's until the hub is remembered)
                own: m.hub.as_ref().filter(|_| m.at < self.records.len()).map(|_| self.numbered_from(&m.id, &self.own)),
                turn: turns[m.at.min(turns.len() - 1)],
                ..m.clone()
            })
            .collect();
        let refused = |h: &HubNow| h.base.as_ref().is_some_and(|b| self.refused.contains(b));
        let hubs = self
            .hubs
            .iter()
            .enumerate()
            .filter(|_| self.hubs.len() > 1)
            .map(|(i, h)| HubInfo {
                id: h.id.clone(),
                name: self.records.get(i).and_then(|r| r.name.clone()),
                attached: h.base.is_some(),
                refused: refused(h),
                same: self.records.get(i).is_some_and(|r| r.same),
                left_out: if refused(h) { 0 } else { self.modules.values().filter(|m| m.at == i && self.refused.contains(&m.id)).count() },
                orientation: self.orientation_of(i),
                turn: turns[i],
                turn_override: self.turn_override_of(i),
            })
            .collect();
        DeckSnapshot {
            modules,
            hubs,
            orientation: self.orientation_of(0),
            turn: turns[0],
            turn_override: self.turn_override,
            unresponsive: self.unresponsive.keys().cloned().collect(),
            paused: self.paused,
            faders: self.faders.clone(),
            looking_ms: self.looking_since.filter(|_| self.modules.is_empty()).map(|t| t.elapsed().as_millis() as u64),
        }
    }
}

/// Writes the hubs down where they are kept.
type SaveHubs = Box<dyn Fn(Vec<HubRecord>) + Send>;

/// The hubs are remembered this long after the last module came: whose numbers are the lowest is
/// known only when all of them are there.
const HUBS_SETTLE: Duration = Duration::from_secs(5);

/// Shared with Tauri commands through `State`.
#[derive(Clone, Default)]
pub struct Deck {
    inner: Arc<Mutex<Inner>>,
    stop: Arc<AtomicBool>,
    /// Paused by the user (tray menu).
    paused: Arc<AtomicBool>,
    /// The computer is going to sleep, or has just woken up and USB is settling.
    suspended: Arc<Sleep>,
    /// The session ends (shutdown, restart, sign-out).
    ending: Arc<AtomicBool>,
    /// True while a hub owns the modules (keys and dial in software mode).
    running: Arc<AtomicBool>,
    hub: Arc<Mutex<Option<Arc<Hub>>>>,
    engine: Arc<Mutex<Option<crossbeam_channel::Sender<EngineMsg>>>>,
    app: Arc<Mutex<Option<AppHandle>>>,
    save_hubs: Arc<Mutex<Option<SaveHubs>>>,
}

/// Whether the computer sleeps, for the deck: `times` counts the sleeps, so a wake-up's wait does not end the
/// next sleep (a wake-up for a moment took the deck back while the computer was going to sleep again).
#[derive(Default)]
struct Sleep {
    on: AtomicBool,
    times: std::sync::atomic::AtomicU32,
}

impl Sleep {
    fn asleep(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    fn begins(&self) {
        self.times.fetch_add(1, Ordering::SeqCst);
        self.on.store(true, Ordering::SeqCst);
    }

    /// Which sleep the computer wakes from, for [`Sleep::over`] once USB has settled.
    fn this(&self) -> u32 {
        self.times.load(Ordering::SeqCst)
    }

    fn over(&self, sleep: u32) {
        if self.this() == sleep {
            self.on.store(false, Ordering::SeqCst);
        }
    }
}

/// How long to wait after resume before opening the modules again; USB devices come back one by
/// one and a module that is still attaching would be reported as not responding.
#[cfg_attr(not(any(windows, target_os = "linux", target_os = "macos")), allow(dead_code))]
const RESUME_SETTLE: Duration = Duration::from_secs(if cfg!(target_os = "macos") { 3 } else { 2 });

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
    pub fn snapshot(&self) -> Arc<DeckSnapshot> {
        self.read().told()
    }

    /// Where input and deck changes go besides the window. Set before [`Deck::spawn`].
    /// Where each module's control numbers are kept (`module-numbers.json`), read now.
    pub fn set_numbers_file(&self, path: std::path::PathBuf) {
        let remembered = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut inner = self.lock();
        inner.remembered = remembered;
        inner.numbers_file = Some(path);
        inner.renumber();
    }

    /// The hubs remembered from before, and what saves them when that changes.
    pub fn set_hubs(&self, hubs: Vec<HubRecord>, save: impl Fn(Vec<HubRecord>) + Send + 'static) {
        self.lock().records = hubs;
        *self.save_hubs.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(save));
    }

    /// See [`Inner::remember_hubs`].
    fn remember_hubs(&self) -> bool {
        let new = self.lock().remember_hubs();
        let known = self.read().records.clone();
        // (told each time: one of them may have no profile yet)
        if new.is_some() || known.len() > 1 {
            self.keep_hubs(known);
        }
        new.is_some()
    }

    /// The deck's lock is free again before anything is saved: the engine asks for the deck while it
    /// holds its own.
    fn keep_hubs(&self, hubs: Vec<HubRecord>) {
        if let Some(save) = self.save_hubs.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            save(hubs);
        }
    }

    /// The user renamed hub `id` or turned it (the first one's turn: [`Deck::set_turn_override`]).
    pub fn change_hub(&self, id: &str, change: impl FnOnce(&mut HubRecord)) -> Result<(), String> {
        // two that came seconds ago
        self.remember_hubs();
        let (hubs, turned) = self.lock().change_hub(id, change)?;
        self.keep_hubs(hubs);
        if let Some(app) = self.app() {
            self.publish_snapshot(&app);
        }
        if turned {
            self.to_engine(EngineMsg::DeckChanged);
        }
        Ok(())
    }

    /// See [`Inner::forget_hub`]; the hubs that are left, the first one first.
    pub fn forget_hub(&self, id: &str) -> Result<Vec<HubRecord>, String> {
        let left = self.lock().forget_hub(id)?;
        // the window's row, too
        if let Some(app) = self.app() {
            self.publish_snapshot(&app);
        }
        Ok(left)
    }

    /// Whether hub `id` is the first one, whose turn every version keeps in `baseTurn`.
    pub fn is_first_hub(&self, id: &str) -> bool {
        self.read().hubs.first().is_some_and(|h| h.id == id)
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

    /// The computer shuts down, restarts or the user signs out: let the deck go with its lights off
    /// (many boards keep USB powered while they are off, #22). Blocks until it is done.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn end_session(&self) {
        log::info!("session ends: releasing the deck, lights off");
        self.ending.store(true, Ordering::SeqCst);
        self.stop.store(true, Ordering::SeqCst);
        // Windows calls an app that takes over 5 s here not responding
        self.wait_released(Duration::from_secs(3));
    }

    /// The computer is about to sleep: release keys and dial before USB goes down, and turn the
    /// lights off (they kept their colour through the whole sleep, #22). Blocks until they are
    /// released (Windows, Linux and macOS give the callback about two seconds).
    #[cfg_attr(not(any(windows, target_os = "linux", target_os = "macos")), allow(dead_code))]
    pub fn suspend(&self) {
        log::info!("system suspend: releasing the deck");
        self.suspended.begins();
        self.wait_released(Duration::from_millis(1500));
    }

    /// The computer woke up: open the modules again once USB has settled.
    #[cfg_attr(not(any(windows, target_os = "linux", target_os = "macos")), allow(dead_code))]
    pub fn resume(&self) {
        if !self.suspended.asleep() {
            return;
        }
        log::info!("system resume: opening the deck in {RESUME_SETTLE:?}");
        let suspended = self.suspended.clone();
        let sleep = suspended.this();
        std::thread::spawn(move || {
            std::thread::sleep(RESUME_SETTLE);
            suspended.over(sleep);
        });
    }

    /// Set (or with `None`, clear) the base turn chosen by the user.
    pub fn set_turn_override(&self, turn: Option<i32>) {
        self.lock().turn_override = turn.map(|t| t.rem_euclid(360) / 90 * 90);
        if let Some(app) = self.app() {
            self.publish_snapshot(&app);
        }
        self.to_engine(EngineMsg::DeckChanged);
    }

    fn held(&self) -> bool {
        self.paused.load(Ordering::SeqCst) || self.suspended.asleep()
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

    /// What each open module sent by itself or by hand, for the diagnostics: `base 240 (120 in the last
    /// minute)`.
    pub fn heard(&self) -> Vec<String> {
        let hub = self.hub.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let modules = hub.map(|h| h.modules()).unwrap_or_default();
        modules.iter().map(|m| (m, m.heard())).map(|(m, h)| format!("{} {} ({} in the last minute)", m.kind().name(), h.total, h.minute)).collect()
    }

    /// Start the device thread. It lives until [`Deck::stop`]; whenever it lets the hub go, keys
    /// and dial are handed back to hardware mode.
    pub fn spawn(&self, app: AppHandle) {
        *self.app.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());
        let deck = self.clone();
        std::thread::Builder::new().name("deck".into()).spawn(move || deck.run(app)).expect("spawn deck thread");
    }

    /// Test mode (`automation`): these modules instead of the hardware; nothing is drawn.
    pub fn spawn_virtual(&self, app: AppHandle, modules: Vec<VirtualModule>) {
        *self.app.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());
        self.lock().orientation = Some("horizontal");
        self.plug_virtual(&app, modules);
        log::info!("automation: {} virtual module(s)", self.read().modules.len());
    }

    /// Test mode: these are the modules now. What is not among them, or sat elsewhere, is pulled off first.
    pub fn plug_virtual(&self, app: &AppHandle, modules: Vec<VirtualModule>) {
        {
            let mut inner = self.lock();
            let id = |m: &VirtualModule| format!("{}:{}", m.kind.name(), m.serial);
            let gone: Vec<String> = inner.modules.values().filter(|m| !modules.iter().any(|v| id(v) == m.id && Some(&v.usb) == m.usb.as_ref())).map(|m| m.id.clone()).collect();
            gone.iter().for_each(|id| inner.remove(id));
            for v in modules {
                match v.lies {
                    Some(how) if v.kind == ModuleKind::Base => inner.lies(id(&v), how),
                    _ => drop(inner.orientations.remove(&id(&v))),
                }
                if !inner.modules.contains_key(&id(&v)) {
                    inner.take_in(ModuleInfo { id: id(&v), kind: v.kind.name(), serial: v.serial, usb: Some(v.usb), ..ModuleInfo::default() });
                }
            }
            inner.renumber();
        }
        self.remember_hubs();
        self.publish_snapshot(app);
        self.to_engine(EngineMsg::DeckChanged);
    }

    /// Test mode: a control of a virtual module used as if by hand (`keys` 4 `press`, `dial` `turn`
    /// -1, `faders` 2 `slide` 60, `knobs` 4 `turn` 1 on a second knobs module); the window and the
    /// engine get what the hardware would send.
    pub fn virtual_input(&self, kind: &str, index: u8, gesture: &str, value: i64) -> Result<(), String> {
        let app = self.app.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("not started")?;
        // the module whose numbers hold `index` (the last one starting at or below it)
        let (module, first) = {
            let inner = self.read();
            inner
                .modules
                .values()
                .filter(|m| m.kind == kind)
                .map(|m| (m.id.clone(), inner.first(&m.id)))
                .filter(|(_, f)| *f <= u16::from(index))
                .max_by_key(|(_, f)| *f)
                .ok_or_else(|| format!("no {kind} module"))?
        };
        let index = (u16::from(index) - first) as u8;
        let delta = value.clamp(-10, 10) as i8;
        let events = match (kind, gesture) {
            ("keys", "press") => vec![UiEvent::KeyDown { module: module.clone(), index }, UiEvent::KeyUp { module, index }],
            // one half of a press, to look at what is held meanwhile
            ("keys", "down") => vec![UiEvent::KeyDown { module, index }],
            ("keys", "up") => vec![UiEvent::KeyUp { module, index }],
            ("knobs", "press") => vec![UiEvent::KnobDown { module: module.clone(), index }, UiEvent::KnobUp { module, index }],
            ("dial", "press") => vec![UiEvent::DialDown { module: module.clone(), index }, UiEvent::DialUp { module, index }],
            ("knobs", "turn") => vec![UiEvent::Knob { module, index, delta }],
            ("rollers", "turn") => vec![UiEvent::Roller { module, index, delta }],
            ("dial", "turn") => vec![UiEvent::Dial { module, index, delta }],
            ("faders", "slide") => vec![UiEvent::Fader { module, index, value: value.clamp(0, 100) as u8 }],
            _ => return Err(format!("{kind} cannot {gesture}")),
        };
        for ui in events.into_iter().map(|ui| numbered(ui, first)) {
            if let Some((control, input)) = engine_input(&ui) {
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
            if self.suspended.asleep() || self.ending.load(Ordering::SeqCst) {
                hub.leave_dark();
            }
            // the last Arc drops here: the hub hands keys and dial back to hardware mode
            self.hub.lock().unwrap_or_else(|e| e.into_inner()).take();
            drop(hub);
            self.running.store(false, Ordering::SeqCst);
            {
                let mut inner = self.lock();
                inner.modules.clear();
                inner.refused.clear();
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
        for m in hub.modules() {
            self.on_connected(hub, &m.id);
        }
        self.publish_snapshot(app);
        self.to_engine(EngineMsg::DeckChanged);
        let mut fader_seen = std::collections::HashSet::<String>::new();
        let mut hubs_at = Some(Instant::now() + HUBS_SETTLE);

        while !self.stop.load(Ordering::SeqCst) && !self.held() {
            if hubs_at.is_some_and(|at| Instant::now() >= at) {
                hubs_at = None;
                if self.remember_hubs() {
                    self.publish_snapshot(app);
                    self.to_engine(EngineMsg::DeckChanged);
                }
            }
            let Ok(event) = hub.events().recv_timeout(Duration::from_millis(50)) else { continue };
            let ui = match event {
                Event::Connected(id) => {
                    self.on_connected(hub, &id);
                    hubs_at = Some(Instant::now() + HUBS_SETTLE);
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
                    inner.remove(&key);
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
                    self.lock().lies(module_key(&module), orientation_name(orientation));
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
            let ui = {
                let inner = self.read();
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
                // handed back to its firmware (`Inner::add`): what is pressed there is not HubDeck's
                if module.as_ref().is_some_and(|m| inner.refused.contains(m)) {
                    continue;
                }
                let first = module.map_or(0, |m| inner.first(&m));
                numbered(ui, first)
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
                (true, UiEvent::Fader { index, value, .. }) => self.to_engine(EngineMsg::Level { control: format!("faders.{index}"), value: *value }),
                (false, _) => {
                    if let Some((control, input)) = engine_input(&ui) {
                        self.to_engine(EngineMsg::Input { control, event: input });
                    }
                }
                _ => {}
            }
            let _ = app.emit(DECK_EVENT, ui);
        }
    }

    /// To change something: what was told of the deck is over.
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        let mut inner = self.read();
        inner.now = None;
        inner
    }

    /// To look only.
    fn read(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn on_connected(&self, hub: &Hub, id: &ModuleId) {
        let Some(m) = hub.module(id) else { return };
        let firmware = m.firmware().ok().flatten();
        if id.kind == ModuleKind::Base
            && let Some(o) = m.query(Query::Orientation).ok().and_then(|a| report::parse_orientation(&a))
        {
            self.lock().lies(module_key(id), orientation_name(o));
        }
        crate::module_check::note(&module_key(id), "attached", firmware.as_deref().map(|f| format!("firmware {f}")).unwrap_or_else(|| "no firmware answer".into()));
        let info = ModuleInfo { id: module_key(id), kind: id.kind.name(), serial: id.serial.clone(), firmware, usb: m.usb.clone(), ..ModuleInfo::default() };
        let mut inner = self.lock();
        inner.unresponsive.remove(id.kind.name());
        let refused = inner.add(info);
        drop(inner);
        for m in hub.modules().iter().filter(|m| refused.contains(&module_key(&m.id))) {
            if let Err(e) = m.release(false) {
                log::warn!("release {}: {e}", m.id);
            }
        }
        crate::engine::insights::note_attached(self);
    }

    fn publish_snapshot(&self, app: &AppHandle) {
        let _ = app.emit(DECK_EVENT, UiEvent::Snapshot { deck: (*self.snapshot()).clone() });
    }
}

#[cfg(test)]
mod tests {
    fn module(kind: ModuleKind, serial: &str, path: &[u8]) -> ModuleInfo {
        ModuleInfo {
            id: format!("{}:{serial}", kind.name()),
            kind: kind.name(),
            serial: serial.into(),
            usb: Some(UsbPlace { controller: String::new(), ports: path.to_vec() }),
            ..ModuleInfo::default()
        }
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
        assert_eq!(engine_input(&ui).map(|(c, _)| c).as_deref(), Some("knobs.4"));
        let ui = numbered(UiEvent::KeyDown { module: "keys:K2".into(), index: 4 }, 15);
        assert_eq!(engine_input(&ui).map(|(c, _)| c).as_deref(), Some("keys.19"), "a second keys module's keys go on from 15");
        let ui = numbered(UiEvent::Dial { module: "dial:D2".into(), index: 0, delta: 1 }, 1);
        assert_eq!(engine_input(&ui).map(|(c, _)| c).as_deref(), Some("dial.1"));
        let ui = numbered(UiEvent::DialDown { module: "dial:D1".into(), index: 0 }, 0);
        assert_eq!(engine_input(&ui).map(|(c, _)| c).as_deref(), Some("dial"), "the first dial keeps its old name");
    }

    use super::*;

    /// A module on a controller of its own name.
    fn on(controller: &str, kind: ModuleKind, serial: &str, path: &[u8]) -> ModuleInfo {
        ModuleInfo { usb: Some(UsbPlace { controller: controller.into(), ports: path.to_vec() }), ..module(kind, serial, path) }
    }

    fn deck(modules: impl IntoIterator<Item = ModuleInfo>) -> Inner {
        let mut inner = Inner::default();
        inner.modules.extend(modules.into_iter().map(|m| (m.id.clone(), m)));
        inner.renumber();
        inner
    }

    fn id(serial: &str) -> String {
        hub_id(serial, None)
    }

    /// (hub, slot, turn) of module `id`.
    fn sits(deck: &DeckSnapshot, id: &str) -> (Option<String>, Option<String>, i32) {
        deck.modules.iter().find(|m| m.id == id).map(|m| (m.hub.clone(), m.slot.clone(), m.turn)).unwrap()
    }

    #[test]
    fn one_hub_is_told_to_the_window_as_before_there_could_be_two() {
        let mut one = deck([module(ModuleKind::Base, "B", &[6, 1, 4, 4]), module(ModuleKind::Keys, "K", &[6, 2, 3])]);
        one.lies("base:B".into(), "horizontal");
        one.faders.insert("faders:F#1".into(), 40);
        let text = serde_json::to_string(&one.snapshot()).unwrap();
        assert_eq!(
            text,
            r#"{"modules":[{"id":"base:B","kind":"base","serial":"B","firmware":null,"slot":"1-4-4","first":0},{"id":"keys:K","kind":"keys","serial":"K","firmware":null,"slot":"2-3","first":0}],"orientation":"horizontal","turn":270,"turnOverride":null,"unresponsive":[],"paused":false,"faders":{"faders:F#1":40},"lookingMs":null}"#
        );
        // a base the system names another controller for still gives its modules their slots
        let named = deck([on("A", ModuleKind::Base, "B", &[6, 1, 4, 4]), on("a", ModuleKind::Keys, "K", &[6, 2, 3])]);
        assert_eq!(sits(&named.snapshot(), "keys:K"), (None, Some("2-3".into()), 0));
        // keys before their base: no slot yet, and what a base said last holds when it is gone
        one.modules.remove("base:B");
        one.renumber();
        assert_eq!(sits(&one.snapshot(), "keys:K"), (None, None, 270));
    }

    #[test]
    fn two_hubs_have_their_own_modules_slots_and_turns() {
        // the same ports on two controllers
        let mut two = deck([
            on("A", ModuleKind::Base, "B1", &[6, 1, 4, 4]),
            on("A", ModuleKind::Keys, "K1", &[6, 2, 3]),
            on("B", ModuleKind::Base, "B2", &[6, 1, 4, 4]),
            on("B", ModuleKind::Keys, "K2", &[6, 3, 3]),
        ]);
        two.lies("base:B1".into(), "horizontal");
        two.lies("base:B2".into(), "vertical");
        let s = two.snapshot();
        assert_eq!(sits(&s, "keys:K1"), (Some(id("B1")), Some("2-3".into()), 270));
        assert_eq!(sits(&s, "keys:K2"), (Some(id("B2")), Some("3-3".into()), 180));
        assert_eq!((s.turn, s.orientation), (270, Some("horizontal")), "the deck's own turn is the first hub's");
        // one sensor leaves the other hub alone, and so does the first hub's turn by hand
        two.lies("base:B2".into(), "horizontal");
        two.turn_override = Some(90);
        let s = two.snapshot();
        assert_eq!((sits(&s, "keys:K1").2, sits(&s, "keys:K2").2), (90, 270));
        assert_eq!(s.hubs.iter().map(|h| (h.turn, h.turn_override)).collect::<Vec<_>>(), vec![(90, Some(90)), (270, None)]);
        // the second one off: one hub again, turned as its own sensor said
        two.turn_override = None;
        two.modules.remove("base:B2");
        two.modules.remove("keys:K2");
        two.lies("base:B1".into(), "vertical");
        two.renumber();
        let s = two.snapshot();
        assert!(s.hubs.is_empty());
        assert_eq!(sits(&s, "keys:K1"), (None, Some("2-3".into()), 180));
    }

    #[test]
    fn a_base_behind_a_base_keeps_its_own_modules() {
        let s = deck([
            on("A", ModuleKind::Base, "B1", &[6, 1, 4, 4]),
            on("A", ModuleKind::Knobs, "N1", &[6, 1, 4, 3]),
            on("A", ModuleKind::Base, "B2", &[6, 2, 1, 1, 4, 4]),
            on("A", ModuleKind::Keys, "K2", &[6, 2, 1, 2, 3]),
            on("A", ModuleKind::Dial, "D", &[9, 1]),
        ])
        .snapshot();
        assert_eq!(sits(&s, "knobs:N1").0, Some(id("B1")));
        assert_eq!(sits(&s, "keys:K2"), (Some(id("B2")), Some("2-3".into()), 0));
        assert_eq!(sits(&s, "dial:D"), (Some(id("B1")), None, 0), "on neither: the first, without a slot");
    }

    #[test]
    fn hubs_are_remembered_only_once_two_are_attached_together() {
        let (b1, k1) = (on("A", ModuleKind::Base, "B1", &[6, 1, 4, 4]), on("A", ModuleKind::Keys, "K1", &[6, 2, 3]));
        let mut d = deck([b1.clone(), k1.clone()]);
        assert_eq!(d.remember_hubs(), None);
        // the base swapped for another one (a warranty): still the one hub, its keys keep their numbers
        d.modules.remove("base:B1");
        d.modules.insert("base:B9".into(), on("A", ModuleKind::Base, "B9", &[6, 1, 4, 4]));
        d.renumber();
        assert_eq!(d.remember_hubs(), None);
        assert_eq!(sits(&d.snapshot(), "keys:K1"), (None, Some("2-3".into()), 0));
        // a second one: both, and the one with the lower key numbers is the first although `A0` sorts before
        for m in [on("B", ModuleKind::Base, "A0", &[6, 1, 4, 4]), on("B", ModuleKind::Keys, "K2", &[6, 2, 3])] {
            d.modules.insert(m.id.clone(), m);
            d.renumber();
        }
        let saved = d.remember_hubs().unwrap();
        assert_eq!(saved.iter().map(|r| (r.serial.as_str(), r.usb.as_deref().unwrap())).collect::<Vec<_>>(), vec![("B9", "A/6.1.4.4"), ("A0", "B/6.1.4.4")]);
        assert_eq!(d.remember_hubs(), None, "nothing new to save");
        d.lies("base:B9".into(), "horizontal");
        // the first one off: the second keeps its place, its name and its turn; the first is drawn as it lay
        d.records[1].turn = Some(90);
        d.modules.remove("base:B9");
        d.modules.remove("keys:K1");
        d.renumber();
        assert_eq!(d.remember_hubs(), None);
        let s = d.snapshot();
        assert_eq!(s.hubs.iter().map(|h| (h.id.clone(), h.attached, h.turn)).collect::<Vec<_>>(), vec![(id("B9"), false, 270), (id("A0"), true, 90)]);
        assert_eq!(sits(&s, "keys:K2").0, Some(id("A0")));
    }

    /// (deck number, own number) of module `id`.
    fn numbers(d: &Inner, id: &str) -> (u16, u16) {
        d.snapshot().modules.iter().find(|m| m.id == id).map(|m| (m.first, m.own())).unwrap()
    }

    fn hub(controller: &str, base: &str, keys: &[(&str, u8)]) -> Vec<ModuleInfo> {
        let base = on(controller, ModuleKind::Base, base, &[6, 1, 4, 4]);
        keys.iter().map(|(serial, port)| on(controller, ModuleKind::Keys, serial, &[6, *port, 3])).chain([base]).collect()
    }

    #[test]
    fn a_two_hub_user_of_1_0_keeps_every_number_and_each_hub_counts_its_own() {
        let mut d = Inner { remembered: BTreeMap::from([("keys:K1".into(), 0), ("keys:K2".into(), 1)]), ..Default::default() };
        for m in hub("B", "B2", &[("K2", 2)]).into_iter().chain(hub("A", "B1", &[("K1", 2)])) {
            d.add(m);
        }
        assert_eq!(d.remember_hubs().unwrap()[0].serial, "B1", "the hub with keys.0 is the first");
        assert_eq!((numbers(&d, "keys:K1"), numbers(&d, "keys:K2")), ((0, 0), (15, 0)));
        // his own file goes on as it was; what is new in it an older version passes over
        assert_eq!((d.remembered["keys:K1"], d.remembered["keys:K2"], d.remembered[&format!("{}/keys:K2", id("B2"))]), (0, 1, 0));
        // a third keys module, on the first hub: the next numbers of the deck, the second place on its hub
        d.add(on("A", ModuleKind::Keys, "K3", &[6, 3, 3]));
        assert_eq!(numbers(&d, "keys:K3"), (30, 15));
        // K1 and K2 change places: each is the first on the hub it sits on now, with the number it had
        d.remove("keys:K1");
        d.remove("keys:K2");
        d.add(on("B", ModuleKind::Keys, "K1", &[6, 2, 3]));
        d.add(on("A", ModuleKind::Keys, "K2", &[6, 2, 3]));
        assert_eq!((numbers(&d, "keys:K1"), numbers(&d, "keys:K2"), numbers(&d, "keys:K3")), ((0, 0), (15, 0), (30, 15)));
    }

    #[test]
    fn numbers_stay_whatever_is_plugged_in_and_out() {
        // the same row of random numbers every time
        let mut seed = 20261229u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for round in 0..40 {
            let hubs = 1 + next(MAX_HUBS);
            let mut all: Vec<ModuleInfo> = (0..hubs)
                .flat_map(|h| {
                    let c = format!("c{h}");
                    let set = [
                        (ModuleKind::Base, &[6u8, 1, 4, 4][..]),
                        (ModuleKind::Keys, &[6, 2, 3]),
                        (ModuleKind::Keys, &[6, 3, 3]),
                        (ModuleKind::Dial, &[6, 1, 3, 4]),
                        (ModuleKind::Knobs, &[6, 1, 4, 3]),
                    ];
                    let without = 1 + next(4);
                    set.into_iter().enumerate().filter(|(i, _)| *i != without).map(|(i, (kind, path))| on(&c, kind, &format!("{h}{i}"), path)).collect::<Vec<_>>()
                })
                .collect();
            for i in (1..all.len()).rev() {
                all.swap(i, next(i + 1));
            }
            let mut d = Inner::default();
            for m in &all {
                assert!(d.add(m.clone()).is_empty());
            }
            d.remember_hubs();
            let given: BTreeMap<String, (u16, u16)> = all.iter().map(|m| (m.id.clone(), numbers(&d, &m.id))).collect();
            for _ in 0..60 {
                let m = &all[next(all.len())];
                if d.modules.contains_key(&m.id) {
                    d.remove(&m.id);
                } else {
                    d.add(m.clone());
                }
                d.remember_hubs();
                let s = d.snapshot();
                for m in &s.modules {
                    assert_eq!((m.first, m.own()), given[&m.id], "round {round}, {hubs} hubs, {}", m.id);
                    assert!(hubs > 1 || m.own.is_none() && m.hub.is_none());
                    if hubs > 1 {
                        assert_eq!(m.hub.as_deref().map(|h| s.hubs.iter().position(|x| x.id == h).unwrap()), Some(d.modules[&m.id].at));
                    }
                }
                let deck: BTreeSet<(&str, u16)> = s.modules.iter().filter(|m| m.kind != "base").map(|m| (m.kind, m.first)).collect();
                let own: BTreeSet<(&str, usize, u16)> = s.modules.iter().filter(|m| m.kind != "base").map(|m| (m.kind, m.at, m.own())).collect();
                let count = s.modules.iter().filter(|m| m.kind != "base").count();
                assert_eq!((deck.len(), own.len()), (count, count), "no number twice");
            }
        }
    }

    #[test]
    fn a_module_moved_to_another_slot_keeps_its_numbers() {
        let mut d = Inner::default();
        for m in hub("A", "B1", &[("K1", 2), ("K2", 3)]) {
            d.add(m);
        }
        let known = d.remembered.clone();
        d.remove("keys:K2");
        d.add(on("A", ModuleKind::Keys, "K2", &[6, 1, 3]));
        assert_eq!((numbers(&d, "keys:K2"), sits(&d.snapshot(), "keys:K2").1), ((15, 15), Some("1-3".into())));
        assert_eq!(d.remembered, known);
    }

    #[test]
    fn the_deck_is_put_together_after_a_change_and_not_at_a_question() {
        let mut d = deck([module(ModuleKind::Base, "B", &[6, 1, 4, 4]), module(ModuleKind::Keys, "K", &[6, 2, 3])]);
        let told = d.told();
        assert!(Arc::ptr_eq(&told, &d.told()));
        // (`Deck::lock` does this before every change)
        d.now = None;
        d.lies("base:B".into(), "vertical");
        assert_eq!((told.turn, d.told().turn), (0, 180));
        // with nothing attached it says how long it has been looking, another answer each time
        let mut none = Inner { looking_since: Some(Instant::now()), ..Default::default() };
        assert!(none.told().looking_ms.is_some() && none.now.is_none());
    }

    #[test]
    fn a_hub_that_wears_the_first_ones_profile_counts_on_from_it() {
        let mut d = Inner::default();
        for m in hub("A", "B1", &[("K1", 2)]).into_iter().chain(hub("B", "B2", &[("K2", 2)])) {
            d.add(m);
        }
        d.remember_hubs();
        assert_eq!(numbers(&d, "keys:K2"), (15, 0));
        let kept = d.remembered.clone();
        let (_, anew) = d.change_hub(&id("B2"), |r| r.same = true).unwrap();
        assert!(anew && d.snapshot().hubs[1].same);
        assert_eq!((numbers(&d, "keys:K1"), numbers(&d, "keys:K2")), ((0, 0), (15, 15)));
        // a second keys module on the first hub does not take the numbers of the second hub's
        d.add(on("A", ModuleKind::Keys, "K3", &[6, 3, 3]));
        assert_eq!(numbers(&d, "keys:K3"), (30, 30));
        d.remove("keys:K3");
        assert!(kept.iter().all(|(k, g)| d.remembered[k] == *g), "its own numbers wait");
        d.change_hub(&id("B2"), |r| r.same = false).unwrap();
        assert_eq!(numbers(&d, "keys:K2"), (15, 0));
    }

    #[test]
    fn a_hub_let_go_of_takes_its_settings_with_it() {
        let two = || {
            let mut d = Inner::default();
            for m in hub("A", "B1", &[("K1", 2)]).into_iter().chain(hub("B", "B2", &[("K2", 2)])) {
                d.add(m);
            }
            d.remember_hubs();
            d.change_hub(&id("B2"), |r| (r.name, r.turn) = (Some("Stream".into()), Some(90))).unwrap();
            d
        };
        let mut d = two();
        assert!(d.forget_hub(&id("B2")).is_err(), "it is attached");
        d.remove("base:B2");
        d.remove("keys:K2");
        assert_eq!(d.forget_hub(&id("B2")).unwrap().len(), 1);
        let s = d.snapshot();
        assert!(s.hubs.is_empty() && s.modules.iter().all(|m| m.hub.is_none() && m.own.is_none()));
        assert_eq!(d.remembered, BTreeMap::from([("keys:K1".to_string(), 0)]));
        // it comes back as a new one, without its name
        for m in hub("B", "B2", &[("K2", 2)]) {
            d.add(m);
        }
        d.remember_hubs().unwrap();
        assert_eq!((d.snapshot().hubs[1].name.clone(), d.snapshot().hubs[1].turn, numbers(&d, "keys:K2")), (None, 0, (15, 0)));
        // the first one instead: the second is the only one, its keys are keys.0 on, and its turn is the deck's
        let mut d = two();
        d.remove("base:B1");
        d.remove("keys:K1");
        assert_eq!(d.forget_hub(&id("B1")).unwrap()[0].name.as_deref(), Some("Stream"));
        assert_eq!((numbers(&d, "keys:K2"), d.snapshot().turn, d.snapshot().hubs.len()), ((0, 0), 90, 0));
    }

    #[test]
    fn the_hubs_he_has_win_over_a_ninth_whatever_comes_first() {
        let known = || -> Vec<Vec<ModuleInfo>> { (0..MAX_HUBS).map(|h| hub(&format!("c{h}"), &format!("B{h}"), &[(&format!("K{h}"), 2)])).collect() };
        let mut d = Inner::default();
        known().into_iter().flatten().for_each(|m| drop(d.add(m)));
        d.remember_hubs();
        // the next start: the new one's modules are there first, and the last of the known ones comes last
        let mut again = Inner { records: d.records.clone(), remembered: d.remembered.clone(), ..Default::default() };
        let mut order = known();
        let last = order.pop().unwrap();
        for m in hub("c9", "B9", &[("K9", 2)]).into_iter().chain(order.into_iter().flatten()) {
            assert!(again.add(m).is_empty());
        }
        assert!(again.add(last[0].clone()).is_empty());
        assert_eq!(again.add(last[1].clone()), vec!["base:B9".to_string(), "keys:K9".into()], "the new one makes way");
        again.remember_hubs();
        let s = again.snapshot();
        assert_eq!((again.records.len(), s.hubs.iter().filter(|h| h.refused).count(), s.modules.len()), (MAX_HUBS, 1, 2 * MAX_HUBS));
        assert_eq!(s.modules.iter().find(|m| m.id == "keys:K7").map(|m| m.hub.clone()), Some(Some(id("B7"))));
    }

    #[test]
    fn a_ninth_hub_and_a_seventeenth_module_are_handed_back() {
        let mut d = Inner::default();
        for h in 0..MAX_HUBS {
            for m in hub(&format!("c{h}"), &format!("B{h}"), &[(&format!("K{h}"), 2)]) {
                assert!(d.add(m).is_empty());
            }
        }
        d.remember_hubs();
        // the ninth: its keys come first and look like the first hub's until their base says otherwise
        let ninth = hub("c9", "B9", &[("K9", 2)]);
        assert!(d.add(ninth[0].clone()).is_empty());
        assert_eq!(d.add(ninth[1].clone()), vec!["base:B9".to_string(), "keys:K9".into()]);
        assert_eq!(d.add(on("c9", ModuleKind::Dial, "D9", &[6, 1, 3, 4])), vec!["dial:D9".to_string()], "and what comes to it later");
        d.remember_hubs();
        let s = d.snapshot();
        assert_eq!(s.modules.len(), 2 * MAX_HUBS, "none of its modules is on the deck");
        assert_eq!(s.hubs.iter().map(|h| h.refused).collect::<Vec<_>>(), [vec![false; 8], vec![true]].concat());
        // plugged in again once there is room for it
        for id in ["base:B3", "keys:K3", "base:B9", "keys:K9"] {
            d.remove(id);
        }
        assert!(ninth.iter().all(|m| d.add(m.clone()).is_empty()));
        assert!(d.snapshot().hubs[8].attached && !d.snapshot().hubs[8].refused);
        // modules of one kind: 16, each with controls of its own in one byte
        let mut d = Inner::default();
        for i in 0..DECK_MODULES {
            assert!(d.add(on("A", ModuleKind::Keys, &format!("K{i:02}"), &[6, i as u8, 3])).is_empty());
        }
        assert_eq!(d.snapshot().modules.iter().map(|m| m.first).max(), Some(225));
        assert_eq!(d.add(on("A", ModuleKind::Keys, "K99", &[6, 99, 3])), vec!["keys:K99".to_string()]);
    }

    #[test]
    fn every_module_in_every_slot_of_every_hub_reads_upright_at_every_turn() {
        // the table counts itself: `kind@slot` -> how the module lies in it
        let table: BTreeMap<String, serde_json::Value> = serde_json::from_str(include_str!("../../src/slots.generated.json")).unwrap();
        let lies: std::collections::HashMap<String, i32> = table.iter().filter_map(|(k, v)| Some((k.clone(), v.get("rotation")?.as_i64()? as i32))).collect();
        let mut cases = 0;
        for (key, lying) in &lies {
            let (kind, slot) = key.split_once('@').unwrap();
            let kind = ModuleKind::from_name(kind).unwrap();
            let ports: Vec<u8> = std::iter::once(6).chain(slot.split('-').map(|p| p.parse().unwrap())).collect();
            let mut d = Inner::default();
            for h in 0..MAX_HUBS {
                d.add(on(&format!("c{h}"), ModuleKind::Base, &format!("B{h}"), &[6, 1, 4, 4]));
                d.add(on(&format!("c{h}"), kind, &format!("M{h}"), &ports));
            }
            d.remember_hubs();
            for shift in 0..4 {
                let turn = |h: usize| (h as i32 + shift) % 4 * 90;
                d.turn_override = Some(turn(0));
                for (h, r) in d.records.iter_mut().enumerate().skip(1) {
                    r.turn = Some(turn(h));
                }
                for m in d.snapshot().modules.iter().filter(|m| m.kind == kind.name()) {
                    let h: usize = m.serial[1..].parse().unwrap();
                    assert_eq!(m.slot.as_deref(), Some(slot), "{key} on hub {h}");
                    let rotation = crate::engine::content_rotation(m, &BTreeMap::new(), &lies);
                    assert_eq!((rotation + lying + turn(h)).rem_euclid(360), 0, "{key} on hub {h} turned {}", turn(h));
                    cases += 1;
                }
            }
        }
        assert!(lies.len() > 100 && cases == lies.len() * 4 * MAX_HUBS, "{cases} cases of {} pairs", lies.len());
    }

    #[test]
    fn a_hubs_name_and_turn_are_kept_over_a_restart() {
        let started = |records: Vec<HubRecord>| {
            let mut d = Inner { records, ..Default::default() };
            for m in hub("A", "B1", &[("K1", 2)]).into_iter().chain(hub("B", "B2", &[("K2", 2)])) {
                d.add(m);
            }
            d.remember_hubs();
            d
        };
        let mut d = started(Vec::new());
        let (_, turned) = d.change_hub(&id("B2"), |r| r.name = Some("Stream".into())).unwrap();
        assert!(!turned, "a name alone draws nothing anew");
        let (kept, turned) = d.change_hub(&id("B2"), |r| r.turn = Some(90)).unwrap();
        assert!(turned && d.change_hub("h-00000000", |r| r.turn = Some(0)).is_err());
        let s = started(kept).snapshot();
        assert_eq!((s.hubs[1].name.as_deref(), s.hubs[1].turn, s.hubs[0].turn), (Some("Stream"), 90, 0));
        assert_eq!(sits(&s, "keys:K2").2, 90);
    }

    #[test]
    fn a_module_that_comes_before_its_base_goes_to_the_right_hub() {
        let record = |serial: &str, usb: &str| HubRecord { id: id(serial), serial: serial.into(), usb: Some(usb.into()), ..Default::default() };
        let mut d = Inner { records: vec![record("B1", "A/6.1.4.4"), record("B2", "B/6.1.4.4")], ..Default::default() };
        d.modules.insert("keys:K2".into(), on("B", ModuleKind::Keys, "K2", &[6, 3, 3]));
        d.renumber();
        assert_eq!(sits(&d.snapshot(), "keys:K2"), (Some(id("B2")), Some("3-3".into()), 0));
        // hub 1 now sits where hub 2 used to: the base that is there wins, and is remembered there
        d.modules.insert("base:B1".into(), on("B", ModuleKind::Base, "B1", &[6, 1, 4, 4]));
        d.renumber();
        assert_eq!(sits(&d.snapshot(), "keys:K2").0, Some(id("B1")));
        assert_eq!(d.remember_hubs().unwrap()[0].usb.as_deref(), Some("B/6.1.4.4"));
    }

    #[test]
    fn bases_with_one_serial_number_or_none_are_told_apart_by_their_place() {
        for serial in ["S", ""] {
            let (a, b) = (on("A", ModuleKind::Base, serial, &[6, 1, 4, 4]), on("B", ModuleKind::Base, &format!("{serial}@1"), &[6, 1, 4, 4]));
            let mut d = deck([a.clone(), b.clone()]);
            let ids: Vec<String> = d.remember_hubs().unwrap().into_iter().map(|r| r.id).collect();
            assert_eq!(ids.len(), 2);
            assert_ne!(ids[0], ids[1]);
            // whichever of the two comes first next time, and one of them alone
            let mut again = Inner { records: d.records.clone(), ..Default::default() };
            let b_first = ModuleInfo { id: a.id.clone(), serial: serial.into(), ..b };
            again.modules.insert(b_first.id.clone(), b_first);
            again.renumber();
            assert_eq!(again.remember_hubs(), None);
            assert_eq!(again.snapshot().hubs.iter().map(|h| h.attached).collect::<Vec<_>>(), vec![false, true]);
        }
        // a hub remembered by its number keeps it when a second base with that number comes
        let mut d = deck([on("A", ModuleKind::Base, "S", &[6, 1, 4, 4]), on("A", ModuleKind::Base, "T", &[7, 1, 4, 4])]);
        d.remember_hubs();
        d.modules.insert("base:S@1".into(), on("B", ModuleKind::Base, "S@1", &[6, 1, 4, 4]));
        d.renumber();
        let saved = d.remember_hubs().unwrap();
        assert!(saved.len() == 3 && saved[0].id == id("S") && saved[2].id != id("S"), "{saved:?}");
    }

    #[test]
    fn a_wake_up_for_a_moment_does_not_take_the_deck_in_the_next_sleep() {
        let sleep = Sleep::default();
        sleep.begins();
        let first = sleep.this();
        sleep.begins();
        sleep.over(first);
        assert!(sleep.asleep(), "asleep again before the first wake-up's wait ended");
        sleep.over(sleep.this());
        assert!(!sleep.asleep());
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
