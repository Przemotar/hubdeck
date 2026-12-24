//! A held key's dial on the deck: what [`super::grip`] decides, done and shown.

use std::time::Instant;

use super::actions::param_str;
use super::exec::{self, Feedback, InputEvent};
use super::grip::{self, Grip, Lends, Up};
use super::profile::{Binding, app_stem};
use super::volume::{self, Target};
use super::{Worker, faces, gestures, homeassistant, installed, leds, songs, spotify};

/// A detent of the dial, as a share of the whole; turned fast it goes further (`gestures::accel_factor`).
const STEP: f32 = 0.02;

/// The key held now.
pub(super) struct Held {
    grip: Grip,
    id: String,
    binding: Binding,
    /// The dial says it already.
    shown: bool,
    /// The dial was pressed: letting go does nothing more.
    dropped: bool,
    /// The song the dial is on, as a place among [`songs::Songs::choices`].
    at: usize,
    level: Option<f32>,
    /// The program has no sound open, or its volume cannot be read.
    silent: bool,
    turned: Option<Instant>,
}

/// What a test copy's walk may read of it.
static SEEN: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);

/// `GET /api/test/held`.
pub fn seen() -> serde_json::Value {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or(serde_json::Value::Null)
}

/// How dark the other keys stand while one is held.
pub(super) const BESIDE: f32 = 0.42;

/// `#rrggbb` from a look, when it is one a light can take: not black or nearly.
fn bright(colour: Option<&String>) -> Option<String> {
    let rgb = leds::parse_hex(colour?)?;
    (rgb.iter().max().copied().unwrap_or(0) > 110).then(|| colour.cloned()).flatten()
}

/// A cover's colour as `#rrggbb`, light enough for black words on it: a navy one stands lighter.
fn readable(rgb: [f32; 3]) -> String {
    let c = rgb.map(|v| v.clamp(0.0, 1.0));
    let light = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let white = if light < 0.5 { (0.5 - light) / (1.0 - light) } else { 0.0 };
    let [r, g, b] = c.map(|v| ((v + (1.0 - v) * white) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl Worker {
    /// The song that plays, for the like key held later.
    pub(super) fn remember_song(&mut self) {
        let Some((title, artist, true)) = self.now_playing.clone() else { return };
        let cover = super::images::uri(super::images::COVER_REF).map(|uri| {
            let tone = super::images::cover_small().map_or([1.0, 0.42, 0.55], |(_, c)| c[0]);
            songs::Cover { uri, tone: readable(tone) }
        });
        // a song that begins while he goes through the ones before does not push another under his finger
        let on = self
            .held_key
            .as_ref()
            .filter(|h| h.grip.lends == Lends::Songs && (h.shown || h.turned.is_some()))
            .and_then(|h| self.songs.get(*self.songs.choices().get(h.at)?))
            .map(|s| (s.title.clone(), s.artist.clone()));
        self.songs.plays(&title, &artist, cover, Instant::now());
        if let (Some((title, artist)), Some(h)) = (on, &mut self.held_key) {
            match self.songs.choices().iter().position(|i| self.songs.get(*i).is_some_and(|s| s.title == title && s.artist == artist)) {
                Some(at) => h.at = at,
                // Spotify does not know it: there is nothing to like any more
                None => h.dropped = true,
            }
            self.dial_dirty = true;
        }
    }

    /// The dial turned or pressed while a key lends it, and that key going down and up. True: it was all of the touch.
    pub(super) fn grip_input(&mut self, control: &str, id: &str, event: InputEvent) -> bool {
        let now = Instant::now();
        if self.held_key.is_some() && control.starts_with("dial") {
            match event {
                InputEvent::Turn(d) => self.grip_turn(d, now),
                InputEvent::Press(true) => {
                    if let Some(h) = &mut self.held_key {
                        h.dropped = true;
                    }
                    self.grip_changed();
                }
                _ => {}
            }
            return true;
        }
        match event {
            InputEvent::Press(true) if self.held_key.is_none() && control.starts_with("keys.") => {
                let Some((lends, binding)) = self.lent_by(id) else { return false };
                self.held_key = Some(Held { grip: Grip::new(control, lends, now), id: id.into(), binding, shown: false, dropped: false, at: 0, level: None, silent: false, turned: None });
                true
            }
            InputEvent::Press(false) => {
                let Some(held) = self.held_key.take_if(|h| h.grip.control == control) else { return false };
                self.grip_changed();
                self.grip_up(held, now);
                true
            }
            _ => false,
        }
    }

    /// What the key `id` lends, when a dial is there to take it and the key has no hold or double press of its own.
    fn lent_by(&self, id: &str) -> Option<(Lends, Binding)> {
        if !self.deck.snapshot().modules.iter().any(|m| m.kind == "dial") {
            return None;
        }
        let binding = {
            let s = self.lock();
            let p = s.active_profile().filter(|_| s.store.settings.motion.hold)?;
            if ["hold", "double"].iter().any(|g| p.controls.contains_key(&format!("{id}:{g}"))) {
                return None;
            }
            p.controls.get(id)?.clone()
        };
        let lends = grip::lends(&binding, installed::target_named)?;
        // nothing to go back to yet: the key acts at once, as it always did
        if lends == Lends::Songs && self.songs.choices().len() < 2 {
            return None;
        }
        Some((lends, binding))
    }

    fn grip_turn(&mut self, d: i8, now: Instant) {
        let last = self.songs.choices().len().saturating_sub(1);
        let Some(h) = &mut self.held_key else { return };
        if h.dropped {
            return;
        }
        h.grip.turn();
        let fast = h.turned.replace(now).map_or(1, |t| gestures::accel_factor(now.duration_since(t)));
        let by = f32::from(d) * f32::from(fast) * STEP;
        match h.grip.lends.clone() {
            // back is back in time
            Lends::Songs => h.at = if d < 0 { (h.at + usize::from(d.unsigned_abs())).min(last) } else { h.at.saturating_sub(usize::from(d.unsigned_abs())) },
            Lends::Volume(app) => {
                let target = Target::App(app);
                let real = !exec::test_copy_holds("core.volume");
                let base = h.level.or_else(|| if real { volume::get(&target).ok() } else { Some(0.5) });
                let level = base.map(|v| (v + by).clamp(0.0, 1.0));
                h.silent = match level {
                    Some(v) if real => volume::set(&target, v).is_err(),
                    Some(_) => false,
                    None => true,
                };
                h.level = level.filter(|_| !h.silent);
            }
            Lends::Light(entity) => {
                let ask = match h.level {
                    Some(v) => {
                        let v = (v + by).clamp(0.0, 1.0);
                        h.level = Some(v);
                        homeassistant::Request::Brightness { entity, percent: v * 100.0 }
                    }
                    // it has not said yet how bright it is
                    None => homeassistant::Request::BrightnessStep { entity, step: by * 100.0 },
                };
                if !exec::test_copy_holds("ha.brightness") {
                    homeassistant::request(ask);
                }
            }
        }
        self.grip_changed();
    }

    fn grip_up(&mut self, h: Held, now: Instant) {
        if h.dropped {
            return;
        }
        match h.grip.up(now) {
            Up::Tap => self.grip_tap(&h.id, &h.binding),
            Up::Done(Lends::Songs) => {
                let Some(song) = self.songs.choices().get(h.at).and_then(|i| self.songs.get(*i)).cloned() else { return };
                match song.uri {
                    // never taken back here: whoever went back through the songs came to like one
                    _ if song.liked == Some(true) => self.grip_says("Already liked", "Już polubiona"),
                    Some(uri) => {
                        self.like_on_deck(&h.id);
                        if exec::test_copy_holds("spotify.like") {
                            self.songs.liked(&uri, true);
                        } else {
                            spotify::request(spotify::Request::Like { uri, title: song.title });
                        }
                    }
                    // the one that plays, not from Spotify or not told by it yet: a switch pressed blindly could take a heart away
                    None => self.grip_says("Spotify does not play this", "Spotify tego nie gra"),
                }
            }
            // it makes no sound, so there was nothing to turn: he wants the program
            Up::Done(Lends::Volume(_)) if h.silent && h.turned.is_none() => self.grip_tap(&h.id, &h.binding),
            Up::Done(_) => {}
        }
    }

    /// The press the key had to wait with.
    fn grip_tap(&mut self, id: &str, binding: &Binding) {
        self.like_on_deck(id);
        self.fire_binding(id, binding, InputEvent::Press(true));
    }

    fn grip_says(&mut self, en: &str, pl: &str) {
        let says = if self.lock().store.settings.language.starts_with("pl") { pl } else { en };
        self.feedback = Some((Feedback { value: None, caption: says.into() }, Instant::now()));
        self.dial_dirty = true;
    }

    /// The dial says what the held key lends, once it is held long enough for it.
    pub(super) fn pace_grip(&mut self, now: Instant) {
        // a question, a sheet, the screensaver or a lock took the keys: nobody will say that this one came up
        if self.keys_taken() && self.held_key.take().is_some() {
            self.grip_changed();
        }
        let Some(h) = &mut self.held_key else { return };
        if h.shown || h.dropped || !h.grip.shows(now) {
            return;
        }
        h.shown = true;
        match &h.grip.lends {
            Lends::Volume(app) if h.level.is_none() => {
                let real = !exec::test_copy_holds("core.volume");
                h.level = if real { volume::get(&Target::App(app.clone())).ok() } else { Some(0.5) };
                h.silent = h.level.is_none();
            }
            Lends::Light(entity) if h.level.is_none() && !exec::test_copy_holds("ha.brightness") => homeassistant::level(entity),
            _ => {}
        }
        self.grip_changed();
    }

    /// Home Assistant said how bright the held key's light is.
    pub(super) fn grip_light(&mut self, entity: &str, level: f32) {
        if let Some(h) = &mut self.held_key
            && h.grip.lends == Lends::Light(entity.to_string())
            && h.level.is_none()
        {
            h.level = Some(level);
            self.grip_changed();
        }
    }

    /// The held key's module came off: nobody will say that it came up.
    pub(super) fn grip_lost(&mut self, attached: impl Fn(&str) -> bool) {
        if self.held_key.take_if(|h| !attached(&h.grip.control)).is_some() {
            self.grip_changed();
        }
    }

    fn grip_changed(&mut self) {
        self.dial_dirty = true;
        self.redraw_keys();
        self.update_leds();
        if crate::automation::get().is_some() {
            let song = self.held_key.as_ref().filter(|h| h.grip.lends == Lends::Songs).and_then(|h| self.songs.get(*self.songs.choices().get(h.at)?)).map(|s| s.title.clone());
            let of = |i: usize| self.songs.get(i).map(|s| serde_json::json!({"title": s.title, "liked": s.liked}));
            *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(serde_json::json!({
                "key": self.lent_key(), "level": self.held_key.as_ref().and_then(|h| h.level), "song": song, "songs": (0..15).map_while(of).collect::<Vec<_>>(),
            }));
        }
    }

    /// The key whose the dial is now; the others stand back.
    pub(super) fn lent_key(&self) -> Option<usize> {
        let h = self.held_key.as_ref().filter(|h| !h.dropped && (h.shown || h.turned.is_some()))?;
        h.grip.control.strip_prefix("keys.")?.parse().ok()
    }

    fn lent_tone(&self, h: &Held) -> String {
        let own = || bright(h.binding.look.icon_color.as_ref()).or_else(|| bright(h.binding.look.bg.as_ref()));
        match &h.grip.lends {
            Lends::Songs => self.songs.choices().get(h.at).and_then(|i| self.songs.get(*i)).and_then(|s| s.cover.as_ref()).map_or_else(|| "#ff6b8b".into(), |c| c.tone.clone()),
            Lends::Volume(_) => own().unwrap_or_else(|| "#8ecbff".into()),
            Lends::Light(_) => own().unwrap_or_else(|| "#ffd86b".into()),
        }
    }

    /// The dial while a held key has it.
    pub(super) fn grip_svg(&self, rotation: i32) -> Option<String> {
        self.lent_key()?;
        let h = self.held_key.as_ref()?;
        let polish = self.lock().store.settings.language.starts_with("pl");
        let says = |en: &'static str, pl: &'static str| if polish { pl } else { en };
        let tone = self.lent_tone(h);
        let label = h.binding.look.label.as_deref().map(|l| l.replace('\n', " ").trim().to_string()).filter(|l| !l.is_empty());
        let percent = h.level.map(|v| format!("{:.0} %", v * 100.0));
        Some(match &h.grip.lends {
            Lends::Songs => {
                let choices = self.songs.choices();
                let i = *choices.get(h.at)?;
                let song = self.songs.get(i)?;
                let verb = if song.liked == Some(true) { says("already liked", "już polubiona") } else { says("let go: like", "puść: lubię to") };
                let ring = 1.0 - h.at as f32 / choices.len().max(1) as f32;
                let picture = song.cover.as_ref().map(|c| c.uri.as_str());
                faces::moment("heart", &song.title, &songs::when(self.songs.over_for(i, Instant::now()), polish), Some(verb), picture, ring, (0, 0), &tone, rotation)
            }
            Lends::Volume(app) => {
                let name = label.unwrap_or_else(|| app_stem(app));
                if h.silent {
                    faces::moment("volume-x", says("No sound now", "Teraz cicho"), &name, h.turned.is_none().then(|| says("let go: open", "puść: otwórz")), None, 0.0, (0, 0), "#8a93a3", rotation)
                } else {
                    faces::moment("volume-2", percent.as_deref().unwrap_or("…"), &name, None, None, h.level.unwrap_or(0.0), (0, 0), &tone, rotation)
                }
            }
            Lends::Light(_) => {
                let name = label.unwrap_or_else(|| param_str(&h.binding.params, "entity").trim_start_matches("light.").replace('_', " "));
                faces::moment("lightbulb", percent.as_deref().unwrap_or("…"), &name, None, None, h.level.unwrap_or(0.0), (0, 0), &tone, rotation)
            }
        })
    }

    /// The edge while a held key has the dial: the cover's colour, or the level's.
    pub(super) fn grip_edge(&self, brightness: u8) -> Option<leds::Lights> {
        self.lent_key()?;
        let h = self.held_key.as_ref()?;
        let level = if h.grip.lends == Lends::Songs { 1.0 } else { 0.12 + 0.88 * h.level.unwrap_or(0.0) };
        let k = level * f32::from(brightness.min(100)) / 100.0;
        Some(leds::Lights::solid(vec![leds::parse_hex(&self.lent_tone(h))?.map(|c| (f32::from(c) * k) as u8)]))
    }
}

/// The other keys of the panel stood back, `key` left as it is. `rects`: each key's left, top, width and height.
pub(super) fn stand_back(px: &mut [u8], width: usize, rects: impl Iterator<Item = (usize, (f32, f32, f32, f32))>, key: usize) {
    let height = px.len() / 4 / width.max(1);
    for (_, (x, y, w, h)) in rects.filter(|(i, _)| *i != key) {
        let (x0, y0) = ((x.floor() as i32 - 3).max(0) as usize, (y.floor() as i32 - 3).max(0) as usize);
        let (x1, y1) = (((x + w).ceil() as usize + 3).min(width), ((y + h).ceil() as usize + 3).min(height));
        for row in y0..y1 {
            for c in px[(row * width + x0) * 4..(row * width + x1) * 4].as_chunks_mut::<4>().0 {
                for v in &mut c[..3] {
                    *v = (f32::from(*v) * BESIDE) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_others_stand_back_and_the_held_one_does_not() {
        let mut px = vec![200u8; 40 * 20 * 4];
        let rects = [(5.0, 5.0, 8.0, 8.0), (25.0, 5.0, 8.0, 8.0)];
        stand_back(&mut px, 40, rects.into_iter().enumerate(), 1);
        let at = |x: usize, y: usize| px[(y * 40 + x) * 4];
        assert_eq!((at(8, 8), at(28, 8), at(39, 19)), (84, 200, 200));
        assert_eq!(px[(8 * 40 + 8) * 4 + 3], 200, "the opacity stays");
    }

    #[test]
    fn a_dark_covers_colour_is_light_enough_for_words() {
        for c in [[0.08, 0.16, 0.42], [0.0, 0.0, 0.0], [0.6, 0.0, 0.1]] {
            let [r, g, b] = leds::parse_hex(&readable(c)).unwrap().map(f32::from);
            assert!(0.3 * r + 0.59 * g + 0.11 * b >= 126.0, "{c:?}: {r} {g} {b}");
        }
        assert_eq!(readable([0.1, 0.9, 0.6]), "#1ae699", "a light one stays");
    }

    #[test]
    fn a_black_key_lends_no_black_light() {
        assert_eq!(bright(Some(&"#1b1a20".to_string())), None);
        assert_eq!(bright(Some(&"#8c79ec".to_string())).as_deref(), Some("#8c79ec"));
        assert_eq!(bright(None), None);
    }
}
