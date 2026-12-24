//! The dial pet, Mochi (owner's picks, 2026-10-14: a sweet companion that lives only on the dial; its mood follows the
//! day and shows in the dial's color, nowhere else on the deck; it never dies, it only gets sad and falls asleep):
//! turning plays with it, a press pets it, a double press feeds it, a hold puts it to sleep or wakes it. It wears what
//! the season asks for, dances to music and greets the user after a break (2026-12-21). Its needs and moods are here,
//! how it moves and looks in `mochi.rs`.
//!
//! The state lives in `pet.json` next to the profiles, so Mochi remembers across restarts.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use resvg::tiny_skia::Pixmap;
use serde::{Deserialize, Serialize};

pub use super::mochi::Mood;
use super::mochi::{self, Act, Fit, State, Wear};
use super::{actions, render};

pub const ACTION: &str = "core.pet";

/// What a gesture does to the pet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PetCmd {
    /// Detents: it plays and looks that way.
    Play(i32),
    Pet,
    Feed,
    /// To sleep, or awake.
    Sleep,
}

/// Mochi's needs, 0..=1, and when they were last worked out (seconds since 1970).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Needs {
    pub fullness: f32,
    pub joy: f32,
    pub asleep: bool,
    pub at: u64,
    /// What a profile's dial had before a key put Mochi there, by profile id (`{"dial": binding,
    /// "dial:double": .., "dial:hold": ..}`), given back when it is taken off.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub dials: std::collections::BTreeMap<String, serde_json::Value>,
    /// Mochi's own dial bindings as the user set them (its name, body, fit; `{"dial": binding, ..}`),
    /// kept while a key has taken it off, so it comes back as it was (Discussions #3: hidden and
    /// shown again, its name and body went back to the defaults).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mochi: Option<serde_json::Value>,
}

impl Default for Needs {
    fn default() -> Self {
        Self { fullness: 0.8, joy: 0.8, asleep: false, at: now_secs(), dials: Default::default(), mochi: None }
    }
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Fullness goes from full to empty in about 8 hours, joy in about 5; both rest while it sleeps.
const FULL_HOURS: f32 = 8.0;
/// Sad after about 8.5 hours alone (owner's 2a, 2026-10-16: at 5 it was sad every time he looked).
const JOY_HOURS: f32 = 12.0;

impl Needs {
    /// Time passes (`now` in seconds since 1970).
    pub fn age(&mut self, now: u64) {
        let hours = now.saturating_sub(self.at) as f32 / 3600.0;
        if !self.asleep {
            self.fullness = (self.fullness - hours / FULL_HOURS).max(0.0);
            self.joy = (self.joy - hours / JOY_HOURS).max(0.0);
        }
        self.at = now;
    }
}

/// Mochi as the engine keeps it.
#[derive(Debug, Clone)]
pub struct Pet {
    pub needs: Needs,
    /// The last thing that happened, since when, and which way (the detents of a turn).
    pub moment: Option<(Act, Instant, f64)>,
    /// How it felt when that began: fed, it is hungry until it has swallowed.
    felt: Mood,
    /// Where it looks: -1 left .. 1 right, from the last turn.
    pub look: f32,
    greeted: Option<Instant>,
    file: Option<std::path::PathBuf>,
}

impl Pet {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("pet.json");
        let mut needs: Needs = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        needs.age(now_secs());
        Self { needs, moment: None, felt: Mood::Happy, look: 0.0, greeted: None, file: Some(file) }
    }

    pub fn save(&self) {
        if let Some(f) = &self.file
            && let Ok(json) = serde_json::to_vec_pretty(&self.needs)
            && let Err(e) = super::profile::write_atomic(f, &json)
        {
            log::warn!("pet.json: {e}");
        }
    }

    pub fn apply(&mut self, cmd: PetCmd, now: Instant) {
        self.needs.age(now_secs());
        self.felt = self.mood(false, chrono::Timelike::hour(&chrono::Local::now()));
        match cmd {
            PetCmd::Play(_) | PetCmd::Pet | PetCmd::Feed if self.needs.asleep => {
                // any touch wakes it, with a yawn (owner, 2026-10-14: it "slept all the time", only
                // a second hold woke it)
                self.needs.asleep = false;
                self.moment = Some((Act::Wake, now, 1.0));
            }
            PetCmd::Play(d) => {
                self.look = (d as f32 / 3.0).clamp(-1.0, 1.0);
                self.needs.joy = (self.needs.joy + 0.03 * d.unsigned_abs() as f32).min(1.0);
                let dir = f64::from(d.clamp(-3, 3));
                // a hop in the air is not begun again by the next detent the same way: turned on and on it hops on, it
                // does not stand there gathering itself
                let hopping = self.acting(now).is_some_and(|(what, age, before)| what == Act::Play && age < LANDS && before * dir > 0.0);
                if !hopping {
                    self.moment = Some((Act::Play, now, dir));
                }
            }
            PetCmd::Pet => {
                self.needs.joy = (self.needs.joy + 0.15).min(1.0);
                self.moment = Some((Act::Pet, now, 1.0));
            }
            PetCmd::Feed => {
                self.needs.fullness = (self.needs.fullness + 0.35).min(1.0);
                self.moment = Some((Act::Feed, now, 1.0));
            }
            PetCmd::Sleep => {
                self.needs.asleep = !self.needs.asleep;
                self.moment = Some((if self.needs.asleep { Act::Yawn } else { Act::Wake }, now, 1.0));
            }
        }
        self.save();
    }

    /// What it does at `now`: which, for how long already (seconds), and which way.
    pub fn acting(&self, now: Instant) -> Option<(Act, f64, f64)> {
        self.moment.map(|(what, at, dir)| (what, now.saturating_duration_since(at).as_secs_f64(), dir)).filter(|(what, age, _)| *age < what.seconds())
    }

    /// The user is back at the computer (a break of [`BREAK`], or it was locked): it greets them, unless it sleeps, it
    /// is night, or it did so a minute ago.
    pub fn greet(&mut self, now: Instant, hour: u32) -> bool {
        let just = self.greeted.is_some_and(|at| now.saturating_duration_since(at) < Duration::from_secs(60));
        if self.needs.asleep || !DAY.contains(&hour) || just || self.acting(now).is_some() {
            return false;
        }
        self.greeted = Some(now);
        self.moment = Some((Act::Greet, now, 1.0));
        true
    }

    /// The mood it shows at `now`: what a touch changes in it shows when its moment is nearly over (the cookie comes out
    /// of a hungry one's thought; put to bed, it yawns first).
    pub fn shows(&self, locked: bool, hour: u32, now: Instant) -> Mood {
        let still = match self.acting(now) {
            Some((Act::Pet | Act::Yawn, age, _)) => age < 1.9,
            Some((Act::Feed, age, _)) => age < 2.6,
            Some((Act::Play, age, _)) => age < 0.9,
            _ => false,
        };
        if still && !locked { self.felt } else { self.mood(locked, hour) }
    }

    /// How it feels now: asleep while the computer is locked or put to bed, sleepy late at night.
    pub fn mood(&self, locked: bool, hour: u32) -> Mood {
        if self.needs.asleep || locked {
            Mood::Asleep
        } else if self.needs.fullness < 0.25 {
            Mood::Hungry
        } else if self.needs.joy < 0.3 {
            Mood::Sad
        } else if !DAY.contains(&hour) {
            Mood::Sleepy
        } else {
            Mood::Happy
        }
    }
}

/// When it is not sleepy.
const DAY: std::ops::Range<u32> = 7..23;

/// When a hop has landed, seconds from its start.
const LANDS: f64 = 0.55;

/// The user was away when nothing was touched for this long.
const BREAK: Duration = Duration::from_secs(600);

/// Sees the user come back after a break ([`BREAK`]).
#[derive(Debug, Default)]
pub struct Break {
    idle: Duration,
}

impl Break {
    /// `idle`: how long nothing was touched, asked again and again. True once, when it was long and is not any more. On
    /// the lock screen nobody is back yet: the unlocking says so.
    pub fn over(&mut self, idle: Duration, locked: bool) -> bool {
        let before = std::mem::replace(&mut self.idle, idle);
        before >= BREAK && idle < BREAK && !locked
    }
}

/// Everything Mochi does at rest repeats every [`mochi::LOOP`] seconds on a grid of [`STEP_MS`] (one engine
/// tick), so each resting frame is drawn once and then only sent again (owner, 2026-10-14: more
/// than 12 frames a second without doubling the CPU).
const STEP_MS: u64 = 40;
const LOOP_FRAMES: u64 = 420;

/// The clock Mochi is drawn at: seconds on the loop's grid.
pub fn loop_clock() -> f64 {
    loop_at(loop_start().elapsed())
}

fn loop_start() -> Instant {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *START.get_or_init(Instant::now)
}

/// When the loop's step after the one `at` falls in begins (a few ms into it): the dial wakes then,
/// so each resting frame is a new step; waking on a beat of its own put two frames in one step now
/// and then, and the second was the same picture, not sent (22.9 a second, 2026-10-30).
pub fn next_step(at: Instant) -> Instant {
    let start = loop_start();
    let step = at.saturating_duration_since(start).as_millis() as u64 / STEP_MS;
    start + Duration::from_millis((step + 1) * STEP_MS + 2)
}

fn loop_at(since: Duration) -> f64 {
    ((since.as_millis() as u64 / STEP_MS) % LOOP_FRAMES * STEP_MS) as f64 / 1000.0
}

/// The action's param of a picture of the user's own for Mochi's body (Discussions #3; owner,
/// 2026-10-18: only the picture, without the eyes, mouth and moods): only the body changes, the face, the
/// moods and every reaction are drawn over it as on Mochi.
pub const BODY_PARAM: &str = "body";

/// The param of how the body picture sits: `{size, x, y}`, size in percent, x and y in dial pixels.
pub const FIT_PARAM: &str = "bodyFit";

/// A body picture of the user's own and how it sits (owner's 2a, 2026-10-18).
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub name: String,
    /// 1.0 = as big as Mochi.
    pub size: f32,
    pub x: f32,
    pub y: f32,
}

/// The body picture in a binding's params; None: Mochi's own body.
pub fn body_of(params: &serde_json::Value) -> Option<Body> {
    let name = params.get(BODY_PARAM).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty())?;
    let fit = params.get(FIT_PARAM);
    let num = |k: &str, d: f64, lo: f64, hi: f64| fit.and_then(|f| f.get(k)).and_then(|v| v.as_f64()).unwrap_or(d).clamp(lo, hi) as f32;
    Some(Body { name: name.to_string(), size: num("size", 100.0, 40.0, 200.0) / 100.0, x: num("x", 0.0, -100.0, 100.0), y: num("y", 0.0, -100.0, 100.0) })
}

impl Body {
    pub fn fit(&self) -> Fit {
        Fit { size: self.size.into(), x: self.x.into(), y: self.y.into() }
    }
}

/// Mochi with the body of these params in four moments: happy, petted, hungry, asleep (the Fit
/// field's previews); empty without a body picture.
pub fn previews(params: &serde_json::Value) -> Vec<String> {
    let Some(body) = body_of(params) else { return Vec::new() };
    let outfit = outfit_today(actions::param_str(params, OUTFIT_PARAM));
    [(Mood::Happy, None), (Mood::Happy, Some((Act::Pet, 0.8, 1.0))), (Mood::Hungry, None), (Mood::Asleep, None)]
        .into_iter()
        .map(|(mood, act)| framed(&mochi::still(&State { t: 0.3, mood, act, look: 0.0, music: None, outfit }, Some((&body.name, body.fit())), body_picture)))
        .collect()
}

/// Mochi at rest and without clothes, for the dial gallery: drawn once.
pub fn portrait() -> String {
    static DRAWN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DRAWN.get_or_init(|| framed(&mochi::still(&State { t: 0.5, mood: Mood::Happy, act: None, look: 0.0, music: None, outfit: None }, None, |_| None))).clone()
}

/// A frame as an SVG that holds it as one picture, for the window.
fn framed(frame: &Pixmap) -> String {
    use base64::Engine as _;
    let jpeg = render::encode_jpeg(frame, 92).unwrap_or_default();
    let s = render::DIAL_PX;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}" viewBox="0 0 {s} {s}"><image width="{s}" height="{s}" href="data:image/jpeg;base64,{}"/></svg>"#,
        base64::engine::general_purpose::STANDARD.encode(jpeg)
    )
}

/// The params of what it wears (`auto`, `none` or one piece's name) and whether it dances (`on`, `off`).
pub const OUTFIT_PARAM: &str = "outfit";
pub const DANCE_PARAM: &str = "dance";

/// What the outfit param means today.
pub fn outfit_today(value: &str) -> Option<Wear> {
    let today = chrono::Local::now();
    mochi::outfit_of(value, chrono::Datelike::month(&today), chrono::Datelike::day(&today))
}

/// A param of Mochi on the dial: the dial's own, else the one set on the key that put it there.
pub fn set_on<'a>(controls: &'a std::collections::BTreeMap<String, super::profile::Binding>, dial: &'a super::profile::Binding, param: &str) -> &'a str {
    match actions::param_str(&dial.params, param) {
        "" => controls.get(actions::param_str(&dial.params, FROM_PARAM)).filter(|b| b.action == ACTION).map_or("", |b| actions::param_str(&b.params, param)),
        own => own,
    }
}

/// The dial's param naming the key that put Mochi there.
pub const FROM_PARAM: &str = "from";

/// Mochi's body on the dial when the dial's own binding has none: the one set on the key that put
/// it there (`from`), else on any Mochi key of the profile, in their order.
pub fn body_on(controls: &std::collections::BTreeMap<String, super::profile::Binding>, from: Option<&str>) -> Option<Body> {
    let mochi = |b: &&super::profile::Binding| b.action == ACTION;
    from.and_then(|f| controls.get(f)).filter(mochi).and_then(|b| body_of(&b.params)).or_else(|| controls.values().filter(mochi).find_map(|b| body_of(&b.params)))
}

/// Mochi's bindings among the dial's `gestures`, as kept in [`Needs::mochi`] when a key takes it
/// off: everything the user set, without the key that brought it.
pub fn kept_bindings(controls: &std::collections::BTreeMap<String, super::profile::Binding>, gestures: &[&str]) -> Option<serde_json::Value> {
    let kept: serde_json::Map<String, serde_json::Value> = gestures
        .iter()
        .filter_map(|g| controls.get(*g).filter(|b| b.action == ACTION).map(|b| (g.to_string(), b)))
        .map(|(g, b)| {
            let mut b = b.clone();
            if let Some(params) = b.params.as_object_mut() {
                params.remove(FROM_PARAM);
            }
            (g, serde_json::json!(b))
        })
        .collect();
    (!kept.is_empty()).then_some(serde_json::Value::Object(kept))
}

/// A body picture of the user's own for [`mochi::Stage::draw`]: in the box Mochi's body takes, standing on its bottom
/// edge, two pixels to one, in its own shape: what is see-through in it stays so, a picture without see-through parts is
/// its rectangle (owner, 2026-10-18).
pub fn body_picture(name: &str) -> Option<Pixmap> {
    let (w, h) = (mochi::BOX.0 * 2.0, mochi::BOX.1 * 2.0);
    let (uri, _) = super::images::fitted(name, w as u32)?;
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><image href="{uri}" width="{w}" height="{h}" preserveAspectRatio="xMidYMax meet"/></svg>"#);
    render::Renderer::default().pixmap(&svg).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mochi_gets_hungry_and_sad_over_hours_but_not_asleep() {
        let mut n = Needs { fullness: 1.0, joy: 1.0, asleep: false, at: 0, ..Needs::default() };
        n.age(4 * 3600);
        assert!((n.fullness - 0.5).abs() < 0.01 && (n.joy - 2.0 / 3.0).abs() < 0.01);
        let mut s = Needs { fullness: 1.0, joy: 1.0, asleep: true, at: 0, ..Needs::default() };
        s.age(10 * 3600);
        assert_eq!((s.fullness, s.joy), (1.0, 1.0), "asleep, nothing runs down");
    }

    fn calm() -> Pet {
        Pet { needs: Needs::default(), moment: None, felt: Mood::Happy, look: 0.0, greeted: None, file: None }
    }

    /// A body picture of the user's own: only the body changes (owner, 2026-10-18).
    #[test]
    fn a_body_picture_keeps_the_face() {
        // the pictures folder of this test run (another test may have set it first)
        super::super::images::init(&std::env::temp_dir().join(format!("hubdeck-pet-body-{}", std::process::id())));
        let store = |img: image::RgbaImage| {
            let mut png = Vec::new();
            img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
            super::super::images::import_bytes(&png, "png").unwrap()
        };
        let red = store(image::RgbaImage::from_pixel(400, 400, image::Rgba([230, 20, 20, 255])));
        // a cut-out: a red square on a see-through background
        let cut = store(image::RgbaImage::from_fn(300, 300, |x, y| if (60..240).contains(&x) && (60..240).contains(&y) { image::Rgba([230, 20, 20, 255]) } else { image::Rgba([0, 0, 0, 0]) }));
        let draw = |mood: Mood, act: Option<(Act, f64, f64)>, outfit: Option<Wear>, params: serde_json::Value| {
            let body = body_of(&params);
            mochi::still(&State { t: 0.3, mood, act, look: 0.0, music: None, outfit }, body.as_ref().map(|b| (b.name.as_str(), b.fit())), body_picture)
        };
        let count = |p: &Pixmap, is: fn(&[u8; 4]) -> bool| p.data().as_chunks::<4>().0.iter().filter(|c| is(c)).count();
        let reds = |p: &Pixmap| count(p, |c| c[0] > 180 && c[1] < 80 && c[2] < 80);
        let at = |p: &Pixmap, x: usize, y: usize| p.data().as_chunks::<4>().0[y * 240 + x];
        let own = draw(Mood::Happy, None, None, serde_json::json!({}));
        for name in [&red, &cut] {
            let p = draw(Mood::Happy, None, None, serde_json::json!({ "body": name }));
            assert!(reds(&p) > 5000, "the picture shows: {}", reds(&p));
            // the face is drawn over the picture: the same eyes and mouth as Mochi's, in the same places
            let ink = |p: &Pixmap, x: usize, y: usize| at(p, x, y)[..3].iter().all(|c| *c < 90);
            let eye: Vec<(usize, usize)> = (125..150).flat_map(|y| (88..108).map(move |x| (x, y))).filter(|(x, y)| ink(&own, *x, *y)).collect();
            assert!(eye.len() > 150 && eye.iter().filter(|(x, y)| ink(&p, *x, *y)).count() * 100 > eye.len() * 95, "the eye is where it was");
        }
        // its own shape, never Mochi's: the square's corner is there
        assert!(at(&draw(Mood::Happy, None, None, serde_json::json!({ "body": red })), 60, 70)[0] > 180);
        // the moods, the reactions and the clothes stay with a picture
        let body = || serde_json::json!({ "body": red });
        let calm = draw(Mood::Happy, None, None, body());
        assert!(at(&draw(Mood::Asleep, None, None, body()), 150, 30)[0] < at(&calm, 150, 30)[0], "the night round it");
        let differ = |p: &Pixmap| p.data().iter().zip(calm.data()).filter(|(a, b)| a.abs_diff(**b) > 40).count();
        assert!(differ(&draw(Mood::Happy, Some((Act::Feed, 0.6, 1.0)), None, body())) > 2000, "the cookie");
        let white = |c: &[u8; 4]| c[..3].iter().all(|c| *c > 210);
        assert!(count(&draw(Mood::Happy, None, Some(Wear::Santa), body()), white) > count(&calm, white) + 300, "the hat's fur");
        // set on the key that brings Mochi to the dial (the Fun page's Mochi key): its body there
        let binding = |params: serde_json::Value| serde_json::from_value::<super::super::profile::Binding>(serde_json::json!({ "action": ACTION, "params": params })).unwrap();
        let dial = binding(serde_json::json!({"from": "fun/keys.10"}));
        let mut controls =
            std::collections::BTreeMap::from([("dial".to_string(), dial.clone()), ("fun/keys.10".to_string(), binding(serde_json::json!({"press": "dial", "body": red, "outfit": "witch"})))]);
        assert_eq!(body_on(&controls, None).map(|b| b.name), Some(red.clone()));
        // and what it wears there; the dial's own word goes first
        assert_eq!((set_on(&controls, &dial, OUTFIT_PARAM), set_on(&controls, &dial, DANCE_PARAM)), ("witch", ""));
        assert_eq!(set_on(&controls, &binding(serde_json::json!({"from": "fun/keys.10", "outfit": "none"})), OUTFIT_PARAM), "none");
        // two Mochi keys with their own pictures: the dial shows the one of the key that put it there
        let blue = store(image::RgbaImage::from_pixel(50, 50, image::Rgba([20, 40, 230, 255])));
        controls.insert("keys.10".into(), binding(serde_json::json!({"press": "dial", "body": blue})));
        assert_eq!(body_on(&controls, Some("keys.10")).map(|b| b.name), Some(blue));
        assert_eq!(body_on(&controls, Some("fun/keys.10")).map(|b| b.name), Some(red.clone()));
        // a picture that is gone: Mochi's own body
        assert!(draw(Mood::Happy, None, None, serde_json::json!({ "body": "gone.png" })).data() == own.data());
        // its size and place: half as big, moved right and down; values out of range are held in
        let small = serde_json::json!({ "body": red, "bodyFit": { "size": 50, "x": 20, "y": 10 } });
        let fit = body_of(&small).unwrap();
        assert_eq!((fit.size, fit.x, fit.y), (0.5, 20.0, 10.0));
        let p = draw(Mood::Happy, None, None, small);
        // 70 by 70 round x = 140, its foot at 206 (a square picture in a box of 76 by 70)
        assert!(at(&p, 168, 160)[0] > 180 && at(&p, 180, 160)[0] < 120 && at(&p, 168, 130)[0] < 120, "in its place");
        assert!(reds(&p) * 2 < reds(&calm));
        assert_eq!(body_of(&serde_json::json!({ "body": red, "bodyFit": { "size": 9000 } })).unwrap().size, 2.0);
        assert_eq!(body_of(&serde_json::json!({ "body": " " })), None);
        // the window's previews are four pictures without a word
        let shots = previews(&body());
        assert!(shots.len() == 4 && shots.iter().all(|s| s.starts_with("<svg") && s.contains("<image") && !s.contains("<text")));
    }

    #[test]
    fn taken_off_the_dial_it_keeps_its_name_and_body() {
        // Discussions #3: hidden and shown again by a key, the name and body set on the dial reset
        let b = |v: serde_json::Value| serde_json::from_value::<super::super::profile::Binding>(v).unwrap();
        let controls = std::collections::BTreeMap::from([
            ("dial".to_string(), b(serde_json::json!({"action": ACTION, "params": {"name": "Tama", "body": "cat.png", "bodyFit": {"size": 80}, "from": "keys.3"}}))),
            ("dial:hold".to_string(), b(serde_json::json!({"action": ACTION, "params": {"name": "Tama", "press": "sleep"}}))),
            ("dial:double".to_string(), b(serde_json::json!({"action": "core.media", "params": {}}))),
            ("keys.3".to_string(), b(serde_json::json!({"action": ACTION, "params": {"press": "dial"}}))),
        ]);
        let kept = kept_bindings(&controls, &["dial", "dial:double", "dial:hold"]).unwrap();
        assert_eq!(kept["dial"]["params"], serde_json::json!({"name": "Tama", "body": "cat.png", "bodyFit": {"size": 80}}), "without the key that brought it");
        assert_eq!(kept["dial:hold"]["params"]["name"], "Tama");
        assert!(kept.get("dial:double").is_none(), "only Mochi's own");
        // what is kept goes through pet.json and back
        let needs = Needs { mochi: Some(kept.clone()), ..Needs::default() };
        let back: Needs = serde_json::from_str(&serde_json::to_string(&needs).unwrap()).unwrap();
        assert_eq!(back.mochi, Some(kept));
        assert!(kept_bindings(&std::collections::BTreeMap::new(), &["dial"]).is_none());
    }

    #[test]
    fn its_rest_is_a_loop() {
        let at = |ms: u64| loop_at(Duration::from_millis(ms));
        assert_eq!(at(3_000), at(3_000 + 16_800), "the same moment a loop later");
        assert_eq!(at(3_000), at(9 * 24 * 3600 * 1000 + 3_000 - 9 * 24 * 3600 * 1000 % 16_800), "and after days");
        let steps: std::collections::HashSet<u64> = (0..2 * LOOP_FRAMES).map(|f| at(f * STEP_MS).to_bits()).collect();
        assert_eq!(steps.len(), LOOP_FRAMES as usize);
        assert_eq!(LOOP_FRAMES * STEP_MS, (mochi::LOOP * 1000.0).round() as u64);
    }

    #[test]
    fn its_mood_follows_needs_the_day_and_the_lock() {
        let mut p = Pet { needs: Needs { fullness: 0.9, joy: 0.9, asleep: false, at: now_secs(), ..Needs::default() }, ..calm() };
        assert_eq!(p.mood(false, 14), Mood::Happy);
        assert_eq!(p.mood(true, 14), Mood::Asleep, "the computer is locked");
        assert_eq!(p.mood(false, 2), Mood::Sleepy);
        p.needs.fullness = 0.1;
        assert_eq!(p.mood(false, 14), Mood::Hungry);
        let now = Instant::now();
        p.apply(PetCmd::Feed, now);
        assert_eq!(p.mood(false, 14), Mood::Happy);
        assert_eq!(p.shows(false, 14, now + Duration::from_secs(1)), Mood::Hungry, "until it has swallowed");
        assert_eq!(p.shows(false, 14, now + Duration::from_secs(3)), Mood::Happy);
        let now = now + Duration::from_secs(10);
        p.apply(PetCmd::Sleep, now);
        assert_eq!(p.mood(false, 14), Mood::Asleep);
        assert_ne!(p.shows(false, 14, now + Duration::from_secs(1)), Mood::Asleep, "it yawns first");
        assert_eq!(p.shows(true, 14, now + Duration::from_secs(1)), Mood::Asleep, "locked, at once");
        assert_eq!(p.shows(false, 14, now + Duration::from_secs(2)), Mood::Asleep);
        p.apply(PetCmd::Pet, now + Duration::from_secs(20));
        assert!(!p.needs.asleep, "any touch wakes it");
        assert_eq!(p.moment.map(|m| m.0), Some(Act::Wake), "with a yawn");
        p.apply(PetCmd::Sleep, now + Duration::from_secs(30));
        p.apply(PetCmd::Sleep, now + Duration::from_secs(40));
        assert_eq!((p.needs.asleep, p.moment.map(|m| m.0)), (false, Some(Act::Wake)), "a second hold, too");
    }

    #[test]
    fn turned_on_and_on_it_hops_on() {
        let (mut p, now) = (calm(), Instant::now());
        p.apply(PetCmd::Play(1), now);
        assert_eq!(p.moment, Some((Act::Play, now, 1.0)));
        p.apply(PetCmd::Play(2), now + Duration::from_millis(200));
        assert_eq!(p.moment, Some((Act::Play, now, 1.0)), "the hop in the air goes on");
        let back = now + Duration::from_millis(300);
        p.apply(PetCmd::Play(-5), back);
        assert_eq!(p.moment, Some((Act::Play, back, -3.0)), "the other way at once, a fast one higher");
        let landed = back + Duration::from_millis(600);
        p.apply(PetCmd::Play(-1), landed);
        assert_eq!(p.moment, Some((Act::Play, landed, -1.0)), "landed, it hops again");
    }

    #[test]
    fn it_greets_after_a_break_by_day() {
        let mut away = Break::default();
        let min = |m: u64| Duration::from_secs(m * 60);
        assert!(!away.over(min(3), false));
        assert!(!away.over(min(0), false), "three minutes are no break");
        assert!(!away.over(min(11), false), "still away");
        assert!(away.over(min(0), false), "back");
        assert!(!away.over(min(0), false), "once");
        assert!(!away.over(min(60), true) && !away.over(min(0), true), "a touch on the lock screen: the unlocking counts");
        assert!(!away.over(min(0), false));

        let (mut p, now) = (calm(), Instant::now());
        assert!(!p.greet(now, 23) && !p.greet(now, 3), "at night it is sleepy");
        p.needs.asleep = true;
        assert!(!p.greet(now, 14), "put to bed, it sleeps on");
        p.needs.asleep = false;
        assert!(p.greet(now, 14) && p.moment.map(|m| m.0) == Some(Act::Greet));
        assert!(!p.greet(now + Duration::from_secs(20), 14), "unlocked and moved at once: one greeting");
        let later = now + Duration::from_secs(700);
        p.apply(PetCmd::Pet, later);
        assert!(!p.greet(later + Duration::from_secs(1), 14), "being petted goes on");
        assert!(p.greet(later + Duration::from_secs(5), 14));
    }
}
