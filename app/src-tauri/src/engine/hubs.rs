//! Several hubs on one computer ("hub" is a base, in the window's words): what HubDeck remembers of each
//! one and how it knows it again. With one hub nothing is remembered and no file changes.
//!
//! A control has two names then. On the deck its number is one of its own among all the hubs' (`keys.17`): the engine, the
//! plugins and what is pressed use it. In a profile it is counted on its own hub (`keys.2`), so every hub's profile is written
//! alike. [`Seats`] is where the two meet: a hub's profile is laid out under the deck's numbers ([`Seats::lay`]) for the engine
//! to read, and what goes back to a file, or to the window, is told by [`Seats::owner`].

use std::collections::HashMap;

use mh_device::location::UsbPlace;
use serde::{Deserialize, Serialize};
use sha2::Digest as _;

use super::actions;
use super::profile::{Layer, LightSettings, Profile, Settings, Store};
use crate::deck::ModuleInfo;

/// A hub HubDeck knows (`settings.json` > `hubs`, the first hub first). Written once two are attached
/// together; the first one's turn stays in `baseTurn`, where every older version reads it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubRecord {
    /// [`hub_id`] of its serial number: what profiles and the API name it by, so neither carries the
    /// serial number itself.
    pub id: String,
    /// What the base says of itself; stays on this computer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub serial: String,
    /// The name the user gave it; None = "Hub 2", by its place in the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Where its base was last plugged in ([`UsbPlace`] as text): its modules often come before it, and
    /// go to the right hub at once by this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usb: Option<String>,
    /// How it is turned by the user's choice, for every hub after the first; None = follow its sensor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<i32>,
    /// It wears the first hub's profile, its controls counted on from the first hub's, as every second hub did in 1.0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub same: bool,
    /// What the engine keeps of it; the device service only carries it along.
    #[serde(flatten)]
    pub own: HubOwn,
}

/// A further hub's own choices. The first hub's are in the settings themselves, where every version has them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubOwn {
    /// The profile picked on it last, and the one it starts with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<String>,
    #[serde(default, skip_serializing_if = "HubStyle::is_empty")]
    pub style: HubStyle,
}

/// How a further hub looks where it is set for a whole hub and not in its profile. What is not there is as on the first hub.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lights: Option<LightSettings>,
    /// The change of page and the song's cover; the rest of these settings is the person's ([`Settings::motion_on`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<super::motion::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saver: Option<SaverStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<TextStyle>,
}

/// The screensaver a hub's profiles share.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaverStyle {
    /// Empty = none.
    #[serde(default)]
    pub effect: String,
    #[serde(default)]
    pub after_minutes: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<Vec<Layer>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dial: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lights: Option<String>,
}

/// What the keys and the dial are drawn with.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    pub app_icons: String,
    pub icon_material: String,
    pub dial_face: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_font: Option<String>,
}

/// The parts of [`HubStyle`], as the window names them.
pub const PARTS: [&str; 4] = ["lights", "motion", "saver", "text"];

impl HubStyle {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The parts that are this hub's own.
    pub fn own(&self) -> Vec<&'static str> {
        let has = [self.lights.is_some(), self.motion.is_some(), self.saver.is_some(), self.text.is_some()];
        PARTS.into_iter().zip(has).filter(|(_, own)| *own).map(|(p, _)| p).collect()
    }
}

impl Settings {
    fn style(&self, hub: usize) -> Option<&HubStyle> {
        // the first hub's own are the settings themselves
        self.hubs.get(hub).filter(|_| hub > 0).map(|r| &r.own.style)
    }

    pub fn lights_on(&self, hub: usize) -> &LightSettings {
        self.style(hub).and_then(|s| s.lights.as_ref()).unwrap_or(&self.lights)
    }

    /// How pages change and songs show on a hub. What the hands and the moments do is one for all: they are the person's.
    pub fn motion_on(&self, hub: usize) -> super::motion::Settings {
        let shared = self.motion.clone();
        match self.style(hub).and_then(|s| s.motion.clone()) {
            Some(own) => super::motion::Settings { song_any: shared.song_any, hold: shared.hold, catch: shared.catch, next: shared.next, keep: shared.keep, moments: shared.moments, ..own },
            None => shared,
        }
    }

    pub fn saver_on(&self, hub: usize) -> SaverStyle {
        self.style(hub).and_then(|s| s.saver.clone()).unwrap_or_else(|| SaverStyle {
            effect: self.saver.clone(),
            after_minutes: self.saver_after_minutes,
            layers: self.saver_layers.clone(),
            dial: self.saver_dial.clone(),
            lights: self.saver_lights.clone(),
        })
    }

    pub fn text_on(&self, hub: usize) -> TextStyle {
        self.style(hub).and_then(|s| s.text.clone()).unwrap_or_else(|| TextStyle {
            app_icons: self.app_icons.clone(),
            icon_material: self.icon_material.clone(),
            dial_face: self.dial_face.clone(),
            deck_font: self.deck_font.clone(),
        })
    }

    /// Where a change of one of hub `hub`'s own parts goes; None: the settings themselves (the first hub).
    pub fn own_style(&mut self, hub: usize) -> Option<&mut HubStyle> {
        self.hubs.get_mut(hub).filter(|_| hub > 0).map(|r| &mut r.own.style)
    }

    /// The first hub was let go of: what the one that is the first now had of its own is what the settings say.
    pub fn first_is(&mut self, turn: Option<i32>) {
        let Some(own) = self.hubs.first_mut().map(|r| std::mem::take(&mut r.own)) else { return };
        self.base_turn = turn;
        (self.active, self.fallback) = (own.active, own.home);
        if let Some(l) = own.style.lights {
            self.lights = l;
        }
        if let Some(m) = own.style.motion {
            let kept = std::mem::take(&mut self.motion);
            self.motion = super::motion::Settings { song_any: kept.song_any, hold: kept.hold, catch: kept.catch, next: kept.next, keep: kept.keep, moments: kept.moments, ..m };
        }
        if let Some(s) = own.style.saver {
            (self.saver, self.saver_after_minutes, self.saver_layers, self.saver_dial, self.saver_lights) = (s.effect, s.after_minutes, s.layers, s.dial, s.lights);
        }
        if let Some(t) = own.style.text {
            (self.app_icons, self.icon_material, self.dial_face, self.deck_font) = (t.app_icons, t.icon_material, t.dial_face, t.deck_font);
        }
    }
}

/// What one hub shows now, and what was picked on it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnHub {
    /// [`HubRecord::id`]; empty with one hub.
    pub id: String,
    pub active: Option<String>,
    /// The profile the user picked by hand (or the home profile at start).
    pub home: Option<String>,
    /// The app whose own profile is showing now.
    pub auto_app: Option<String>,
    /// The key page on the deck; None = the main page.
    pub page: Option<String>,
}

impl OnHub {
    /// Hub number `hub` as HubDeck starts it: with its home profile.
    pub fn start(store: &Store, hub: usize) -> Self {
        let home = store.home_of(hub);
        Self { id: store.settings.hubs.get(hub).map(|r| r.id.clone()).unwrap_or_default(), active: home.clone(), home, ..Self::default() }
    }
}

/// One module's controls: from `first` on the deck, from `own` in the profile of the hub it is on.
#[derive(Debug, Clone, PartialEq)]
struct Seat {
    module: String,
    kind: &'static str,
    count: u16,
    first: u16,
    own: u16,
    hub: usize,
}

/// Which control of the deck is which one of whose profile. Empty with one hub: there both names are the same.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seats(Vec<Seat>);

/// A control's name taken apart: `page/keys.4:hold` is page, `keys`, 4, `:hold`.
fn parts(id: &str) -> Option<(&str, &str, u16, &str)> {
    let (page, rest) = id.rsplit_once('/').map_or(("", id), |(p, r)| (p, r));
    let (control, gesture) = rest.find(':').map_or((rest, ""), |at| rest.split_at(at));
    let (kind, n) = match control.split_once('.') {
        Some((kind, n)) => (kind, n.parse().ok()?),
        None => (control, 0),
    };
    super::api::CONTROLS.iter().any(|(k, _)| *k == kind).then_some((page, kind, n, gesture))
}

fn named(page: &str, kind: &str, n: u16, gesture: &str) -> String {
    let control = if kind == "dial" { crate::deck::dial_id(n.min(255) as u8) } else { format!("{kind}.{n}") };
    if page.is_empty() { format!("{control}{gesture}") } else { format!("{page}/{control}{gesture}") }
}

impl Seats {
    pub fn of(modules: &[ModuleInfo], hubs: &[HubRecord]) -> Self {
        if hubs.len() < 2 {
            return Self::default();
        }
        let at = |m: &ModuleInfo| hubs.iter().position(|h| Some(&h.id) == m.hub.as_ref());
        let seat = |m: &ModuleInfo| {
            let (kind, count) = super::api::CONTROLS.iter().find(|(k, _)| *k == m.kind).copied().unwrap_or((m.kind, 0));
            // on a hub that is not remembered yet a module is one more of the first one's
            let (hub, own) = at(m).map_or((0, m.first), |h| (h, m.own()));
            Seat { module: m.id.clone(), kind, count: count as u16, first: m.first, own, hub }
        };
        Self(modules.iter().map(seat).collect())
    }

    /// The hub a module is on.
    pub fn hub_of(&self, module: &str) -> usize {
        self.0.iter().find(|s| s.module == module).map_or(0, |s| s.hub)
    }

    pub fn any_on(&self, hub: usize) -> bool {
        self.0.iter().any(|s| s.hub == hub)
    }

    /// The hub that has key number `key` of the deck; None while no module has it.
    pub fn key_on(&self, key: usize) -> Option<usize> {
        self.0.iter().find(|s| s.kind == "keys" && (usize::from(s.first)..usize::from(s.first + s.count)).contains(&key)).map(|s| s.hub)
    }

    /// The hub control `id` of the deck is on (`keys.17`, with a page or a gesture or without).
    pub fn at(&self, id: &str) -> usize {
        self.seat(id).map_or(0, |(s, ..)| s.hub)
    }

    fn seat<'a>(&self, id: &'a str) -> Option<(&Seat, &'a str, u16, &'a str)> {
        if self.0.is_empty() {
            return None;
        }
        let (page, kind, n, gesture) = parts(id)?;
        self.0.iter().find(|s| s.kind == kind && (s.first..s.first + s.count).contains(&n)).map(|s| (s, page, n, gesture))
    }

    /// Whose control `id` of the deck is, and what it is called in that hub's profile.
    pub fn owner(&self, id: &str) -> (usize, String) {
        self.seat(id).map_or_else(|| (0, id.to_string()), |(s, page, n, gesture)| (s.hub, named(page, s.kind, n - s.first + s.own, gesture)))
    }

    /// What control `id` of hub `hub`'s profile is called on the deck; None while its module is not there.
    pub fn to_deck(&self, hub: usize, id: &str) -> Option<String> {
        if self.0.is_empty() {
            return Some(id.to_string());
        }
        let (page, kind, n, gesture) = parts(id)?;
        let s = self.0.iter().find(|s| s.hub == hub && s.kind == kind && (s.own..s.own + s.count).contains(&n))?;
        Some(named(page, kind, n - s.own + s.first, gesture))
    }

    /// `p` as hub `hub` wears it: its controls under the deck's numbers, those of its modules alone. Never saved: written to its file
    /// it would lose what is not attached ([`Store::save_profile`] refuses it).
    pub fn lay(&self, hub: usize, p: &Profile) -> Profile {
        #[cfg(test)]
        LAID.with(|n| n.set(n.get() + 1));
        let on_deck = |(id, b): (&String, &super::profile::Binding)| {
            let (id, mut b) = (self.to_deck(hub, id)?, b.clone());
            // Mochi on the dial wears what the key that brought it has: that key's name is laid out, too
            if b.action == super::pet::ACTION
                && let Some(from) = b.params.get(super::pet::FROM_PARAM).and_then(|v| v.as_str()).and_then(|from| self.to_deck(hub, from))
            {
                b.params[super::pet::FROM_PARAM] = serde_json::json!(from);
            }
            Some((id, b))
        };
        let controls = p.controls.iter().filter_map(on_deck).collect();
        Profile { controls, laid: true, ..p.clone() }
    }
}

#[cfg(test)]
thread_local! {
    pub(super) static LAID: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The hubs as the device service has them now, each with what was its own before.
pub fn with_own(mut hubs: Vec<HubRecord>, before: &[HubRecord]) -> Vec<HubRecord> {
    for h in &mut hubs {
        if let Some(was) = before.iter().find(|b| b.id == h.id) {
            h.own = was.own.clone();
        }
    }
    hubs
}

/// What the window calls hub number `hub`: its name, or its place in the list.
pub fn name_of(settings: &Settings, hub: usize) -> String {
    let plain = || format!("{} {}", super::sheet::Words::of(&settings.language).pick("Hub", "Hub", "ハブ"), hub + 1);
    settings.hubs.get(hub).and_then(|r| r.name.clone()).unwrap_or_else(plain)
}

/// The first profiles of a hub that has just come, number `hub`: of each profile whose actions stood on its controls (1.0 counted
/// them on from the first hub's) a copy with those alone and the same programs, "Desk · Hub 2". The originals stay as they
/// are. With no such action, one ready profile. By the profile each was made from.
pub fn first_profiles(store: &Store, seats: &Seats, hub: usize, name: &str) -> Vec<(Option<String>, Profile)> {
    let Some(id) = store.settings.hubs.get(hub).map(|r| r.id.clone()) else { return Vec::new() };
    let mut made: Vec<(Option<String>, Profile)> = Vec::new();
    for p in store.profiles.values().filter(|p| p.hub.is_none() && !store.settings.drafts.contains(&p.id)) {
        let controls: std::collections::BTreeMap<_, _> =
            p.controls.iter().filter(|(_, b)| !b.action.is_empty()).map(|(c, b)| (seats.owner(c), b)).filter(|((h, _), _)| *h == hub).map(|((_, own), b)| (own, b.clone())).collect();
        if controls.is_empty() {
            continue;
        }
        // a page none of its keys is on would be an empty one with no way back
        let pages = p.pages.iter().filter(|x| controls.keys().any(|c| c.split_once('/').is_some_and(|(page, _)| page == x.id))).cloned().collect();
        let copy = Profile {
            name: format!("{} · {name}", p.name),
            apps: p.apps.clone(),
            controls,
            pages,
            edge: p.edge.clone(),
            edge_effect: p.edge_effect.clone(),
            edge_speed: p.edge_speed,
            color: p.color.clone(),
            key_style: p.key_style.clone(),
            in_bar: p.in_bar,
            switch_in: p.switch_in,
            hub: Some(id.clone()),
            ..Profile::new("")
        };
        made.push((Some(p.id.clone()), copy));
    }
    // a key that goes to a profile goes to that profile's copy
    let to: HashMap<String, String> = made.iter().filter_map(|(from, p)| Some((from.clone()?, p.id.clone()))).collect();
    for b in made.iter_mut().flat_map(|(_, p)| p.controls.values_mut()).filter(|b| ["core.profile", actions::DAY_MODE].contains(&b.action.as_str())) {
        if let Some(copy) = b.params.get("profile").and_then(|v| v.as_str()).and_then(|v| to.get(v)) {
            b.params["profile"] = serde_json::json!(copy);
        }
    }
    if made.is_empty() {
        made.push((None, Profile { name: name.into(), hub: Some(id), ..super::presets::everyday_desk() }));
    }
    made
}

/// A hub's short id, `h-3f9a12c4`, from the serial number of its base; `place` goes in with it when the
/// serial number does not tell two bases apart.
pub fn hub_id(serial: &str, place: Option<&UsbPlace>) -> String {
    let text = place.map_or_else(|| serial.to_string(), |p| format!("{serial}@{p}"));
    format!("h-{}", sha2::Sha256::digest(text.as_bytes()).iter().take(4).map(|b| format!("{b:02x}")).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hubs_id_is_short_the_same_every_time_and_tells_no_serial_number() {
        let id = hub_id("MHBS01AA461251602207", None);
        assert_eq!(id, hub_id("MHBS01AA461251602207", None));
        assert!(id.len() == 10 && id.starts_with("h-") && !id.contains("2207"), "{id}");
        assert_ne!(id, hub_id("MHBS01AA461251603151", None));
        let place = UsbPlace { controller: "0".into(), ports: vec![6, 1, 4, 4] };
        assert_ne!(hub_id("", Some(&place)), hub_id("", Some(&UsbPlace { ports: vec![7, 1, 4, 4], ..place.clone() })));
    }

    fn record(id: &str) -> HubRecord {
        HubRecord { id: id.into(), ..HubRecord::default() }
    }

    /// Eight hubs, each with two keys modules, a dial, knobs, faders and rollers.
    fn eight() -> (Vec<ModuleInfo>, Vec<HubRecord>) {
        let hubs: Vec<HubRecord> = (0..8).map(|h| record(&format!("h{h}"))).collect();
        let mut next: HashMap<&'static str, u16> = HashMap::new();
        let mut modules = Vec::new();
        for h in &hubs {
            for (kind, own) in [("keys", 0), ("keys", 15), ("dial", 0), ("knobs", 0), ("faders", 0), ("rollers", 0), ("base", 0)] {
                let count = super::super::api::CONTROLS.iter().find(|(k, _)| *k == kind).map_or(0, |(_, n)| *n as u16);
                let first = next.entry(kind).or_default();
                modules.push(ModuleInfo::on_hub(&h.id, kind, *first, own));
                *first += count;
            }
        }
        (modules, hubs)
    }

    #[test]
    fn every_control_of_every_hub_leads_to_that_hubs_profile_and_back() {
        let (modules, hubs) = eight();
        let seats = Seats::of(&modules, &hubs);
        let mut names = std::collections::BTreeSet::new();
        for hub in 0..hubs.len() {
            for (kind, count) in super::super::api::CONTROLS {
                let count = if kind == "keys" { 2 * count } else { count };
                for n in 0..count as u16 {
                    for (page, gesture) in [("", ""), ("tools", ""), ("", ":hold"), ("p1a2b3c4", ":double")] {
                        let own = named(page, kind, n, gesture);
                        let deck = seats.to_deck(hub, &own).unwrap();
                        assert_eq!(seats.owner(&deck), (hub, own.clone()), "{own} of hub {hub} is {deck}");
                        assert_eq!(seats.at(&deck), hub);
                        assert!(names.insert(deck.clone()), "{deck} twice");
                    }
                }
            }
            assert_eq!(seats.to_deck(hub, "keys.30"), None, "no third keys module on it");
            assert_eq!(seats.to_deck(hub, "keys.x"), None);
        }
        assert_eq!((seats.key_on(17), seats.key_on(30), seats.key_on(240)), (Some(0), Some(1), None));
        // what is no control of the deck stays as it is called
        assert_eq!(seats.owner("run.core.text"), (0, "run.core.text".into()));
    }

    #[test]
    fn with_one_hub_both_names_are_the_same() {
        let (modules, _) = eight();
        for hubs in [Vec::new(), vec![record("h0")]] {
            let seats = Seats::of(&modules, &hubs);
            assert_eq!(seats, Seats::default());
            for id in ["keys.17", "tools/keys.3:hold", "dial.1", "multi-action"] {
                assert_eq!((seats.owner(id), seats.to_deck(0, id)), ((0, id.to_string()), Some(id.to_string())));
            }
        }
        // two keys modules on one hub: nothing is made for a second one
        let dir = std::env::temp_dir().join(format!("hubdeck-two-keys-{}", std::process::id()));
        assert!(first_profiles(&Store::load(&dir), &Seats::default(), 1, "Hub 2").is_empty());
    }

    #[test]
    fn a_key_to_a_profile_goes_to_its_copy_and_a_page_without_keys_stays_behind() {
        let dir = std::env::temp_dir().join(format!("hubdeck-first-profiles-{}", std::process::id()));
        let mut store = Store::load(&dir);
        store.settings.hubs = vec![record("h0"), record("h1")];
        let modules = [ModuleInfo::on_hub("h0", "keys", 0, 0), ModuleInfo::on_hub("h1", "keys", 15, 0)];
        let profiles = serde_json::json!([
            {"id": "a", "name": "A", "pages": [{"id": "p", "name": "P"}, {"id": "q", "name": "Q"}], "effects": {"canvas": "rain"}, "edge": "#ff0000",
             "controls": {"keys.15": {"action": "core.profile", "params": {"profile": "b"}}, "q/keys.16": {"action": "core.profile", "params": {"profile": "c"}}, "p/keys.0": {"action": "core.text"}}},
            {"id": "b", "name": "B", "controls": {"keys.20": {"action": "core.text"}}},
            {"id": "c", "name": "C", "controls": {"keys.2": {"action": "core.text"}, "keys.21": {"action": ""}}}
        ]);
        for p in profiles.as_array().unwrap() {
            let p: Profile = serde_json::from_value(p.clone()).unwrap();
            store.profiles.insert(p.id.clone(), p);
        }
        let made = first_profiles(&store, &Seats::of(&modules, &store.settings.hubs), 1, "Hub 2");
        assert_eq!(made.iter().map(|(from, p)| (from.as_deref().unwrap(), p.name.as_str())).collect::<Vec<_>>(), [("a", "A · Hub 2"), ("b", "B · Hub 2")]);
        let (a, b) = (&made[0].1, &made[1].1);
        assert_eq!((a.controls["keys.0"].params["profile"].as_str(), a.controls["q/keys.1"].params["profile"].as_str()), (Some(b.id.as_str()), Some("c")), "one without a copy is where it was");
        assert_eq!((a.pages.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), a.edge.as_deref(), a.effects.is_none()), (vec!["q"], Some("#ff0000"), true));
        assert!(b.controls.contains_key("keys.5") && b.hub.as_deref() == Some("h1"));
        // laid out for the engine, Mochi still finds the key that brought it to the dial
        let pet: Profile = serde_json::from_value(serde_json::json!({"id": "pet", "name": "Pet", "controls": {
            "keys.3": {"action": super::super::pet::ACTION, "params": {"press": "dial"}}, "keys.4": {"action": super::super::pet::ACTION, "params": {"from": "keys.3"}}}}))
        .unwrap();
        let laid = Seats::of(&modules, &store.settings.hubs).lay(1, &pet);
        assert!(laid.controls.contains_key("keys.18") && laid.controls["keys.19"].params["from"] == "keys.18" && laid.laid);
    }

    #[test]
    fn a_further_hub_is_as_the_first_one_until_a_part_is_its_own() {
        let mut s = Settings { hubs: vec![record("h0"), record("h1")], ..Settings::default() };
        s.lights.color = "#112233".into();
        (s.saver, s.saver_after_minutes) = ("rain".into(), 7);
        assert_eq!((s.lights_on(1).color.as_str(), s.saver_on(1).effect.as_str(), s.saver_on(1).after_minutes, s.motion_on(1) == s.motion), ("#112233", "rain", 7, true));
        assert!(s.own_style(0).is_none(), "the first hub's own are the settings");
        let own = s.own_style(1).unwrap();
        own.lights = Some(LightSettings { color: "#445566".into(), ..LightSettings::default() });
        own.motion = Some(super::super::motion::Settings { kind: "wave".into(), hold: true, ..Default::default() });
        own.saver = Some(SaverStyle { effect: "snow".into(), after_minutes: 2, ..SaverStyle::default() });
        assert_eq!(own.own(), ["lights", "motion", "saver"]);
        assert_eq!((s.lights_on(1).color.as_str(), s.lights_on(0).color.as_str(), s.saver_on(1).after_minutes, s.saver_on(0).after_minutes), ("#445566", "#112233", 2, 7));
        // what the hands do is the person's, on every hub
        s.motion.hold = false;
        assert_eq!((s.motion_on(1).kind.as_str(), s.motion_on(1).hold, s.motion_on(0).kind.as_str()), ("wave", false, "cards"));
        // over a restart, and in the file only what is its own
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.hubs, s.hubs);
        assert_eq!(serde_json::to_string(&record("h1")).unwrap(), r#"{"id":"h1"}"#);
        // the first one let go of: what was the second one's own is what the settings say
        s.hubs.remove(0);
        s.first_is(Some(180));
        assert_eq!((s.lights.color.as_str(), s.saver.as_str(), s.base_turn, s.hubs[0].own == HubOwn::default(), s.motion.hold), ("#445566", "snow", Some(180), true, false));
    }
}
