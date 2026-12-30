//! What is turned on the dial's steel face (`steel.rs`): the value on it follows the hand softly, and one of several comes round
//! with its neighbours beside it. Here is what the face has to remember between two pictures.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::exec::{Feedback, InputEvent, Picked};
use super::profile::{Binding, Look, Profile};
use super::sheet::Words;
use super::{Worker, actions, audiodev, faces, house, render, steel};

/// How far behind the hand the picture runs.
const BEHIND: f32 = 0.055;
/// How long a turn is felt in the speed.
const DIES: f32 = 0.14;
/// After the last notch or the mute nothing moves any more: the longest of the face's own movements.
const STILL: f32 = 0.85;

/// A soft follower.
#[derive(Debug, Clone)]
struct Soft {
    v: f32,
    to: f32,
    /// Notches a second, dying away.
    speed: f32,
    turned: Instant,
    muted: bool,
    muted_at: Instant,
    at: Instant,
}

impl Soft {
    fn new(v: f32, now: Instant) -> Self {
        let long_ago = now.checked_sub(Duration::from_secs(9)).unwrap_or(now);
        Self { v, to: v, speed: 0.0, turned: long_ago, muted: false, muted_at: long_ago, at: now }
    }

    fn turn(&mut self, notches: f32, now: Instant) {
        self.speed += notches * 4.0;
        self.turned = now;
    }

    fn mute(&mut self, muted: bool, now: Instant) {
        if self.muted != muted {
            self.muted = muted;
            self.muted_at = now;
        }
    }

    fn tick(&mut self, now: Instant) {
        let dt = now.saturating_duration_since(self.at).as_secs_f32();
        self.at = now;
        self.speed *= (-dt / DIES).exp();
        self.v += (self.to - self.v) * (1.0 - (-dt / BEHIND).exp());
        if (self.to - self.v).abs() < 0.0008 {
            self.v = self.to;
        }
        if !self.moves(now) {
            self.speed = 0.0;
        }
    }

    fn since(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.turned).as_secs_f32()
    }

    fn since_mute(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.muted_at).as_secs_f32()
    }

    fn moves(&self, now: Instant) -> bool {
        self.v != self.to || self.since(now) < STILL || self.since_mute(now) < STILL
    }
}

/// One of several, just chosen.
struct Chosen {
    /// The moment of the feedback it belongs to: another one that came since is said instead.
    at: Instant,
    items: Vec<steel::Item>,
    chosen: usize,
    soft: Soft,
}

#[derive(Default)]
pub struct Turning {
    /// The level each dial shows, and whose it is.
    levels: HashMap<String, (String, Soft)>,
    chosen: Option<Chosen>,
    /// Notches turned since the dial was drawn last.
    notches: f32,
    /// A knob was pressed since then.
    pressed: bool,
    /// The level a mute will come back to.
    back: Option<f32>,
    moves: bool,
}

impl Turning {
    /// What the hand does, before the action it runs says how much is set now.
    pub fn felt(&mut self, event: InputEvent) {
        match event {
            InputEvent::Turn(d) => self.notches += f32::from(d.clamp(-12, 12)),
            InputEvent::Press(down) => self.pressed |= down,
            InputEvent::Slide(_) => {}
        }
    }

    /// The level a mute that was just switched on comes back to.
    pub fn comes_back(&mut self, level: Option<f32>) {
        self.back = level;
    }

    /// Whether the last picture was one of a movement: the next one is wanted at once.
    pub fn moves(&self) -> bool {
        self.moves
    }

    pub fn before_drawing(&mut self) {
        self.moves = false;
    }

    pub fn drawn(&mut self) {
        self.notches = 0.0;
        self.pressed = false;
    }
}

/// The name a caption says, and whether it is muted ("Music: muted", "Music: wyciszone").
fn who(caption: &str) -> (&str, bool) {
    caption.rsplit_once(": ").filter(|(_, w)| ["muted", "wyciszone"].contains(&w.to_lowercase().as_str())).map_or((caption, false), |(name, _)| (name, true))
}

/// A device's name as short as it can be said: Windows' "Speakers (Realtek(R) Audio)" is "Speakers", but a digital output is known
/// by the thing behind it, and so are two that share their first name.
fn short(names: &[String], i: usize) -> String {
    fn parts(name: &str) -> (&str, Option<&str>) {
        match name.split_once(" (") {
            Some((outer, rest)) if rest.ends_with(')') => (outer.trim(), Some(rest[..rest.len() - 1].trim())),
            _ => (name.trim(), None),
        }
    }
    let bare = |name: &str| {
        // the number Windows puts before a name it has seen twice
        let cut = name.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start();
        let cut = cut.strip_prefix(['-', '–', '—']).filter(|_| cut.len() < name.len()).unwrap_or(name);
        cut.trim().replace("(R)", "").replace("(TM)", "").split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let (outer, inner) = parts(&names[i]);
    let Some(inner) = inner.filter(|n| !n.is_empty()) else { return bare(outer) };
    let lower = outer.to_lowercase();
    let digital = ["spdif", "s/pdif", "digital", "cyfrow", "interfejs", "interface", "デジタル"].iter().any(|w| lower.contains(w));
    let alike = |of: fn(&str) -> (&str, Option<&str>), pick: usize| {
        let part = |n: &str| if pick == 0 { bare(of(n).0) } else { bare(of(n).1.unwrap_or_default()) };
        names.iter().enumerate().any(|(j, n)| j != i && part(n) == part(&names[i]))
    };
    match (digital || alike(parts, 0), alike(parts, 1)) {
        (false, _) => bare(outer),
        (true, false) => bare(inner),
        (true, true) => format!("{} · {}", bare(outer), bare(inner)),
    }
}

/// The icon of a sound device nobody gave one.
fn device_icon(name: &str, input: bool) -> &'static str {
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if input {
        "mic"
    } else if has(&["headphone", "headset", "earphone", "earbud", "buds", "airpods", "słuchawk", "zestaw słuch", "ヘッド", "イヤ"]) {
        "headphones"
    } else if has(&["nvidia", "amd high", "intel(r) display", "hdmi", "displayport", "display audio"]) {
        "monitor"
    } else {
        "volume-2"
    }
}

/// The key pages in their order, the main one first, each with the icon of a key that opens it.
fn page_names(p: &Profile, main: &str) -> Vec<(String, String)> {
    let icon = |id: &str| {
        p.controls
            .values()
            .find(|b| b.action == "core.page" && actions::param_str(&b.params, "page") == id && b.look.icon.as_deref().is_some_and(|i| render::icon_svg(i).is_some()))
            .and_then(|b| b.look.icon.clone())
            .unwrap_or_else(|| "layers".into())
    };
    // a key back to the main page has an arrow, which says nothing about the page
    std::iter::once((main.to_string(), "house".to_string())).chain(p.pages.iter().map(|x| (x.name.clone(), icon(&x.id)))).collect()
}

fn item(name: String, icon: &str, hue: f32) -> steel::Item {
    let look = Look { icon: Some(icon.into()), icon_color: Some(house::icon_color(hue)), ..Look::default() };
    steel::Item { name, mark: render::dial_mark(&look), hue }
}

impl Worker {
    fn steel_face(&self) -> bool {
        let s = self.lock();
        if self.drawn_for > 0 { s.store.settings.text_on(self.drawn_for).dial_face != "plain" } else { s.store.settings.dial_face != "plain" }
    }

    /// A press or a turn chose one of several: it is said with its neighbours. Called after the feedback is set.
    pub(super) fn chose(&mut self, picked: Picked, items: Vec<steel::Item>) {
        let Some((_, at)) = self.feedback else { return };
        let n = items.len() as f32;
        if items.is_empty() {
            return;
        }
        let now = Instant::now();
        let same = |c: &Chosen| c.items.len() == items.len() && c.items.iter().zip(&items).all(|(a, b)| a.name == b.name);
        let was = self.turning.chosen.take().filter(same).map(|c| c.soft);
        let step = if items.len() > 1 { picked.step as f32 } else { 0.0 };
        let mut soft = was.unwrap_or_else(|| Soft::new(picked.at as f32 - step, now));
        // to the chosen one the way the hand went, wherever the round is now
        let ahead = if step == 0.0 { 0.0 } else { (picked.at as f32 - soft.to).rem_euclid(n) };
        soft.to += if step < 0.0 && ahead > 0.0 { ahead - n } else { ahead };
        soft.at = now;
        soft.turn(step, now);
        self.turning.chosen = Some(Chosen { at, items, chosen: picked.at, soft });
        self.dial_dirty = true;
    }

    /// The devices of an audio key: its own two icons where it has them, on any key of this profile.
    pub(super) fn device_items(&self, binding: &Binding, names: &[String]) -> Vec<steel::Item> {
        let input = actions::param_str(&binding.params, "kind") == "input";
        let paired: Vec<(String, String)> = {
            let s = self.lock();
            let keys: Vec<Binding> = s.worn().flat_map(|p| p.controls.values().cloned()).collect();
            std::iter::once(binding)
                .chain(keys.iter())
                .filter(|b| (actions::param_str(&b.params, "kind") == "input") == input)
                .filter_map(|b| super::audio_pair(b).map(|icons| (b, icons)))
                .flat_map(|(b, (first, second))| [(actions::param_str(&b.params, "device").to_string(), first), (actions::param_str(&b.params, "with").to_string(), second)])
                .collect()
        };
        let hue = binding.look.icon_color.as_deref().and_then(house::hue_of).unwrap_or(if input { house::hue::MIC } else { house::hue::SOUND });
        names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let own = paired.iter().find(|(device, _)| audiodev::known(std::slice::from_ref(name), device)).map(|(_, icon)| icon.as_str());
                item(short(names, i), own.unwrap_or_else(|| device_icon(name, input)), hue)
            })
            .collect()
    }

    /// The modes of a knob: what each turns.
    pub(super) fn mode_items(&self, modes: &[actions::Mode]) -> Vec<steel::Item> {
        modes
            .iter()
            .map(|m| {
                let action = actions::find(&m.action);
                let name = if m.label.trim().is_empty() { action.as_ref().map(|a| a.name.to_string()).unwrap_or_default() } else { m.label.replace('\n', " ") };
                let icon = match (m.action.as_str(), actions::param_str(&m.params, "target")) {
                    ("core.volume", "mic") => "mic",
                    _ => action.as_ref().map_or("circle-dot", |a| a.icon),
                };
                item(name, icon, house::hue_for_action(&m.action, &m.params).unwrap_or(house::hue::TOOL))
            })
            .collect()
    }

    /// The profiles by their ids: each with the icon of a key that opens it, in its own colour.
    pub(super) fn profile_items(&self, ids: &[String]) -> Vec<steel::Item> {
        let s = self.lock();
        let opens = |id: &str| {
            s.store
                .profiles
                .values()
                .flat_map(|p| p.controls.values())
                .find(|b| b.action == "core.profile" && actions::param_str(&b.params, "profile") == id && b.look.icon.as_deref().is_some_and(|i| render::icon_svg(i).is_some()))
        };
        ids.iter()
            .filter_map(|id| s.store.profiles.get(id))
            .map(|p| {
                let key = opens(&p.id);
                let own =
                    p.color.as_deref().and_then(house::hue_of).or_else(|| super::leds::preset_colors(Some(p)).and_then(|(c, _)| house::hue_of(&format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))));
                let hue = own.or_else(|| key.and_then(|b| b.look.icon_color.as_deref()).and_then(house::hue_of)).unwrap_or(house::hue::NAV);
                let icon = key.and_then(|b| b.look.icon.clone()).unwrap_or_else(|| if p.apps.is_empty() { "layers" } else { "app-window" }.into());
                item(p.name.clone(), &icon, hue)
            })
            .collect()
    }

    /// The page a turn came to, said on the dial with its neighbours. `step`: the way through the pages.
    pub(super) fn page_turned(&mut self, hub: usize, step: i32) {
        let (pages, at) = {
            let s = self.lock();
            let Some(p) = s.on_hub(hub) else { return };
            let main = Words::of(&s.store.settings.language).pick("Main", "Główna", "メイン");
            (page_names(p, main), s.of(hub).page.as_ref().and_then(|id| p.pages.iter().position(|x| x.id == *id)).map_or(0, |i| i + 1))
        };
        self.feedback = Some((Feedback { value: None, caption: pages[at].0.clone() }, Instant::now()));
        self.dial_dirty = true;
        let items = pages.into_iter().map(|(name, icon)| item(name, &icon, house::hue::NAV)).collect();
        self.chose(Picked { at, names: Vec::new(), step }, items);
    }

    /// The sources of a monitor.
    #[cfg(windows)]
    pub(super) fn input_items(names: Vec<String>) -> Vec<steel::Item> {
        names.into_iter().map(|name| item(name, "monitor", house::hue::SHOW)).collect()
    }

    /// The face of one of several that was just chosen: a table with its neighbours, with a steel edge or, beside the plain level, a smooth one.
    pub(super) fn choice_svg(&mut self, look: &Look, rotation: i32, now: Instant) -> Option<String> {
        let at = self.feedback.as_ref()?.1;
        let edge = if self.steel_face() { steel::Edge::Fluted } else { steel::Edge::Smooth };
        let c = self.turning.chosen.as_mut().filter(|c| c.at == at)?;
        c.soft.tick(now);
        self.turning.moves |= c.soft.moves(now);
        Some(steel::choice(
            &self.renderer,
            &steel::Choice { edge, items: &c.items, ground: steel::ground(look), at: c.soft.v, chosen: c.chosen, since: c.soft.since(now), speed: c.soft.speed, rotation },
        ))
    }

    /// The face of a level on the dial `dial`: in steel, or the plain one when that is chosen in Look. `by_hand`: it is turned now.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn level_svg(&mut self, dial: &str, look: &Look, value: f32, caption: &str, by_hand: bool, rotation: i32, now: Instant) -> String {
        if !self.steel_face() {
            return render::dial_svg(look, Some((Some(value), caption)), rotation);
        }
        let (name, muted) = who(caption);
        let value = match self.turning.back {
            // a mute says 0; the wheel stays where the sound comes back
            Some(back) if muted && by_hand => back,
            _ => value.clamp(0.0, 1.0),
        };
        let mark = render::dial_mark(look);
        let key = format!("{name}\u{0}{mark}");
        let (notches, pressed) = if by_hand { (self.turning.notches, self.turning.pressed) } else { (0.0, false) };
        let entry = self.turning.levels.entry(dial.to_string()).or_insert_with(|| (String::new(), Soft::new(value, now)));
        if entry.0 != key {
            // another thing: its value stands there at once, and what the hand just did to it is seen
            let mut soft = Soft::new(value, now);
            soft.muted = muted != (pressed && notches == 0.0);
            *entry = (key, soft);
        }
        let soft = &mut entry.1;
        // a fader has no notches: how far it went, in the scale's slots
        let notches = if by_hand && notches == 0.0 && !pressed { (value - soft.to) * 50.0 } else { notches };
        soft.to = value;
        soft.tick(now);
        soft.mute(muted, now);
        if notches != 0.0 {
            soft.turn(notches, now);
        }
        self.turning.moves |= soft.moves(now);
        let soft = soft.clone();
        let word = Words::of(&self.lock().store.settings.language).pick("muted", "wyciszone", "ミュート");
        steel::level(
            &self.renderer,
            &steel::Level {
                name,
                mark: &mark,
                hue: faces::hue(look, house::hue::SOUND),
                ground: steel::ground(look),
                value: soft.v,
                wanted: soft.to,
                muted: muted.then_some(word),
                since_mute: soft.since_mute(now),
                since: soft.since(now),
                speed: soft.speed,
                rotation,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_follows_the_hand_and_then_stands_still() {
        let t0 = Instant::now();
        let after = |ms: u64| t0 + Duration::from_millis(ms);
        let mut s = Soft::new(0.4, t0);
        assert!(!s.moves(t0));
        s.to = 0.5;
        s.turn(5.0, t0);
        s.tick(after(42));
        assert!(s.v > 0.44 && s.v < 0.5 && s.speed > 10.0, "{s:?}");
        s.tick(after(400));
        assert!(s.v == 0.5 && s.moves(after(400)), "the wheel still sways: {s:?}");
        s.tick(after(900));
        assert!(!s.moves(after(900)) && s.speed == 0.0);
        // the same way at any rate of pictures
        let run = |step: u64| {
            let mut s = Soft::new(0.0, t0);
            s.to = 1.0;
            (1..=120 / step).for_each(|i| s.tick(after(i * step)));
            s.v
        };
        assert!((run(10) - run(40)).abs() < 1e-3);
    }

    #[test]
    fn a_caption_says_whose_level_it_is() {
        assert_eq!(who("Music: muted"), ("Music", true));
        assert_eq!(who("Muzyka: wyciszone"), ("Muzyka", true));
        assert_eq!(who("Desk: left"), ("Desk: left", false));
    }

    #[test]
    fn the_pages_are_said_in_their_order_the_main_one_first() {
        let p: Profile = serde_json::from_value(serde_json::json!({
            "id": "p", "name": "P", "pages": [{"id": "b", "name": "Music"}, {"id": "a", "name": "Work"}],
            "controls": {
                "keys.0": {"action": "core.page", "params": {"page": "b"}, "look": {"icon": "music"}},
                "keys.1": {"action": "core.page", "params": {"page": "a"}, "look": {"icon": "no-such-icon"}},
                "b/keys.10": {"action": "core.page", "params": {"page": ""}, "look": {"icon": "arrow-left"}}
            }
        }))
        .unwrap();
        let said = page_names(&p, "Main");
        assert_eq!(said.iter().map(|(n, i)| (n.as_str(), i.as_str())).collect::<Vec<_>>(), [("Main", "house"), ("Music", "music"), ("Work", "layers")]);
        assert!(said.iter().all(|(_, i)| render::icon_svg(i).is_some()));
    }

    #[test]
    fn a_device_is_said_shortly() {
        let of = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
            (0..names.len()).map(|i| short(&names, i)).collect::<Vec<_>>()
        };
        // his two
        assert_eq!(of(&["Interfejs SPDIF (FiiO USB DAC-E10)", "Głośniki (Realtek(R) Audio)"]), ["FiiO USB DAC-E10", "Głośniki"]);
        assert_eq!(of(&["1 - BenQ EW277HDR (NVIDIA High Definition Audio)", "Speakers (2 — Realtek(R) Audio)"]), ["BenQ EW277HDR", "Speakers"]);
        // two of one name are told apart by what is behind them
        assert_eq!(of(&["Speakers (Realtek(R) Audio)", "Speakers (Jabra Link 380)"]), ["Realtek Audio", "Jabra Link 380"]);
        assert_eq!(of(&["MacBook Pro Speakers", "AirPods"]), ["MacBook Pro Speakers", "AirPods"]);
        assert_eq!(
            (device_icon("Słuchawki (X)", false), device_icon("BenQ (NVIDIA High Definition Audio)", false), device_icon("Głośniki", false), device_icon("USB", true)),
            ("headphones", "monitor", "volume-2", "mic")
        );
    }
}
