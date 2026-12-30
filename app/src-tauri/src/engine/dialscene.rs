//! A preset's own scene on the dial, behind what the dial shows (the clockwork's balance wheel, owner,
//! 2026-12-17). Drawn by the living deck's own canvas
//! ([`Canvas`]), of whose frame the dial sees the middle 240x240; the content gets the same soft shadow
//! as the icons on the keys.
//!
//! A face with a picture over the whole dial (a cover, a photo, the weather) stays as it is.

use std::time::Duration;

use resvg::tiny_skia::Pixmap;

use super::calm::cast;
use super::canvas::{BLACK, Canvas, KeyPlace, down_for, shade, shader_dir};
use super::profile::{Effects, Layer};
use super::render::{DIAL_PX, PANEL_H, PANEL_W, Renderer};

/// The layers of the keys with a scene of their own for the dial, `<kind>dial` (`engine.ts` DIAL_SCENES).
const SCENES: &[&str] = &[
    "clockwork",
    "auroraspruce",
    "circuit",
    "firststar",
    "frostpane",
    "fuji",
    "gingerbread",
    "hearth",
    "koi",
    "lavalamp",
    "matrix",
    "midnightriver",
    "nebula",
    "reef",
    "spectrum",
    "summernight",
    "synthwave",
    "teardown",
    "tokyorain",
];
/// Pictures of the dial at most this often: 24 a second, the keys' own pace (at 20 he saw it lag, 2026-12-21).
pub const EVERY: Duration = Duration::from_micros(41_667);

const D: usize = DIAL_PX as usize;
const W: usize = PANEL_W as usize;
const H: usize = PANEL_H as usize;
/// Where the dial sits in the canvas' frame.
const X: usize = (W - D) / 2;
const Y: usize = (H - D) / 2;

/// What the dial shows over the scene, without its ground.
struct Face {
    /// Of its SVG; None: drawn for one picture only.
    hash: Option<u64>,
    drawn: Pixmap,
    /// Its shadow on the scene (`canvas::shade`).
    shadow: super::calm::Spots,
    /// Its ground where the scene is light.
    calm: super::calm::Calm,
}

pub struct DialScene {
    layer: Layer,
    canvas: Canvas,
    /// The face drawn last: one that stands still is drawn once.
    face: Option<Face>,
    /// The canvas's whole picture, the same buffer each time.
    frame: Vec<u8>,
}

/// The dial's layer for these effects, with the options of the keys' layer; None for the others and where the user
/// keeps the scene to the keys.
pub fn layer_of(fx: &Effects) -> Option<Layer> {
    if fx.dial == Some(false) {
        return None;
    }
    fx.stack().into_iter().find_map(|l| {
        // a look being tried brings its dial as `x-<name>-dial.wgsl` beside `x-<name>.wgsl`
        let tried = || shader_dir().filter(|d| l.kind.starts_with("x-") && d.join(format!("{}-dial.wgsl", l.kind)).is_file()).map(|_| format!("{}-dial", l.kind));
        let kind = super::canvas::base_kind(&l.kind);
        // a scene this computer's card cannot run has none on the dial either
        let dial = SCENES.contains(&kind).then(|| format!("{kind}dial")).filter(|_| !super::canvas::left_out().contains(&kind)).or_else(tried)?;
        Some(Layer { kind: dial, ..l })
    })
}

impl DialScene {
    /// None without a graphics card, as on the keys.
    pub fn new(layer: Layer) -> Option<Self> {
        let canvas = Canvas::of(std::slice::from_ref(&layer))?;
        Some(Self { layer, canvas, face: None, frame: Vec::new() })
    }

    pub fn is_for(&self, layer: &Layer) -> bool {
        self.layer == *layer
    }

    /// A key was pressed (0..15): the movement reaches the dial, too.
    pub fn press(&mut self, key: usize) {
        self.canvas.press(key);
    }

    /// Its clock has grown coarse, or its card was lost ([`Canvas::worn`]).
    pub fn worn(&self, nobody_looks: bool) -> bool {
        self.canvas.worn(nobody_looks)
    }

    /// The dial's picture: the scene, the shadow, the content of `svg`, turned by `rotation`. None
    /// when the face covers the dial itself.
    pub fn draw(&mut self, renderer: &Renderer, svg: &str, rotation: i32) -> Option<Pixmap> {
        let face = see_through(svg, rotation)?;
        let hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            face.hash(&mut h);
            h.finish()
        };
        self.draw_face(Some(hash), rotation, || renderer.pixmap(&face).ok())
    }

    /// The same with a face that is drawn by itself, upright and empty where the scene shows (Mochi). `hash`: which
    /// face it is, drawn again only when it is another; None: a new one each time.
    pub fn draw_face(&mut self, hash: Option<u64>, rotation: i32, make: impl FnOnce() -> Option<Pixmap>) -> Option<Pixmap> {
        if hash.is_none() || self.face.as_ref().is_none_or(|f| f.hash != hash) {
            // Mochi's loop was kept packed here; it is drawn faster now than a kept frame was unpacked (2026-12-21)
            let drawn = make()?;
            let cover: Vec<u8> = drawn.data().as_chunks::<4>().0.iter().map(|p| p[3]).collect();
            self.canvas.fill(cover.iter().any(|a| *a > 40));
            self.face = Some(Face { hash, shadow: shade(&cover, D, D), calm: super::calm::Calm::of(&cover, D, D), drawn });
        }
        // where the keys are, for a press's place: the panel's own grid
        let keys: Vec<KeyPlace> = (0..15).map(|i| KeyPlace { x: (i % 5) as f32 * 100.0, y: (i / 5) as f32 * 99.0, w: 79.0, h: 75.0 }).collect();
        self.canvas.step(&keys, down_for(0));
        self.frame.resize(W * H * 4, 0);
        self.frame.as_chunks_mut::<4>().0.fill([0, 0, 0, 255]);
        self.canvas.under_same(&mut self.frame, BLACK);
        let frame = &self.frame;
        let mut seen: Vec<u8> = Vec::with_capacity(D * D * 4);
        for y in Y..Y + D {
            seen.extend_from_slice(&frame[(y * W + X) * 4..(y * W + X + D) * 4]);
        }
        let face = self.face.as_ref()?;
        face.calm.lay(&mut seen);
        cast(&mut seen, &face.shadow);
        let mut out = Pixmap::new(DIAL_PX, DIAL_PX)?;
        let put = out.data_mut().as_chunks_mut::<4>().0;
        // where a row starts and how far it is from one of its pixels to the next: the turn is the same for the whole picture
        let start = |y: usize| turned(0, y, rotation);
        let (right, first) = (turned(1, 0, rotation), start(0));
        let along = (right.1 as isize - first.1 as isize) * D as isize + right.0 as isize - first.0 as isize;
        for (y, (under, ink)) in seen.as_chunks::<4>().0.as_chunks::<D>().0.iter().zip(face.drawn.data().as_chunks::<4>().0.as_chunks::<D>().0).enumerate() {
            let (x0, y0) = start(y);
            let mut to = (y0 * D + x0) as isize;
            for (under, ink) in under.iter().zip(ink) {
                put[to as usize] = match ink[3] {
                    0 => [under[0], under[1], under[2], 255],
                    255 => *ink,
                    a => {
                        let keep = 255 - u32::from(a);
                        // the content's colours come multiplied by its alpha
                        let mix = |c: usize| (u32::from(ink[c]) + u32::from(under[c]) * keep / 255).min(255) as u8;
                        [mix(0), mix(1), mix(2), 255]
                    }
                };
                to += along;
            }
        }
        Some(out)
    }
}

/// Where a pixel lands when the picture is turned clockwise by 0, 90, 180 or 270 degrees.
fn turned(x: usize, y: usize, rotation: i32) -> (usize, usize) {
    match rotation.rem_euclid(360) {
        90 => (D - 1 - y, x),
        180 => (D - 1 - x, D - 1 - y),
        270 => (y, D - 1 - x),
        _ => (x, y),
    }
}

/// A dial face without its background and its turn; None when a picture or a second ground covers the
/// whole dial.
fn see_through(svg: &str, rotation: i32) -> Option<String> {
    let full = format!(r#"<rect width="{DIAL_PX}" height="{DIAL_PX}" "#);
    // a face marks its ground (`faces.rs`); a picture's is its first rectangle
    let (open, close) = super::faces::GROUND;
    let (at, end) = match (svg.find(open), svg.find(close)) {
        (Some(a), Some(b)) => (a, b + close.len()),
        _ => {
            let at = svg.find(&full)?;
            (at, at + svg[at..].find("/>")? + 2)
        }
    };
    let rest = format!("{}{}", &svg[..at], &svg[end..]);
    if rest.contains(&full) || rest.contains(&format!(r#"width="{DIAL_PX}" height="{DIAL_PX}" preserveAspectRatio"#)) {
        return None;
    }
    let c = DIAL_PX as f32 / 2.0;
    Some(rest.replacen(&format!("rotate({rotation} {c} {c})"), &format!("rotate(0 {c} {c})"), 1))
}

#[cfg(test)]
mod tests {
    use super::super::profile::Look;
    use super::super::render;
    use super::*;

    fn plain() -> Look {
        Look { label: Some("Volume".into()), icon: Some("music".into()), ..Look::default() }
    }

    #[test]
    fn only_a_face_without_a_picture_of_its_own_lets_the_scene_through() {
        for rotation in [0, 90, 180, 270] {
            for svg in [
                render::dial_svg(&plain(), None, rotation),
                render::dial_svg(&plain(), Some((Some(0.7), "Music")), rotation),
                render::time_dial_svg(&Look::default(), "16:05", Some("16.12"), Some(0.4), rotation),
            ] {
                let face = see_through(&svg, rotation).expect("a plain face");
                assert!(face.contains("rotate(0 120 120)"), "the scene turns with it, at the end");
                let drawn = Renderer::default().pixmap(&face).unwrap();
                assert_eq!(drawn.data()[3], 0, "its corner is empty");
                assert!(drawn.data().as_chunks::<4>().0.iter().filter(|p| p[3] > 200).count() > 300, "its content is there");
            }
        }
        let cover = render::cover_dial_svg("data:image/png;base64,AAAA", "Song", "Band", Some(0.2), 0);
        assert!(see_through(&cover, 0).is_none(), "a cover stays as it is");
    }

    #[test]
    fn mochi_stands_in_the_scene_without_its_room() {
        use super::super::mochi::{Mood, Stage, Wish};
        let Some(mut scene) = DialScene::new(Layer { kind: "clockworkdial".into(), ..Layer::default() }) else { return }; // no card here
        let mut stage = Stage::default();
        let plan = stage.plan(&Wish { t: 0.3, mood: Mood::Happy, look: 0.0, act: None, outfit: None, heard: None, body: None }, std::time::Instant::now());
        let p = scene.draw_face(plan.rest, 90, || Some(stage.draw(&plan, false, |_| None).clone())).expect("a picture");
        let (x, y) = turned(120, 185, 90);
        let c = p.data().as_chunks::<4>().0[y * D + x];
        assert!(c[2] > 180 && c[2] > c[1], "its body, turned with the dial: {c:?}");
        assert!(p.data().as_chunks::<4>().0.iter().all(|c| c[3] == 255));
        // the same face is not drawn again
        assert!(scene.draw_face(plan.rest, 90, || unreachable!()).is_some());
    }

    /// What the dial shows over a preset's scene, to look at: `HUBDECK_SHEET=<dir> HUBDECK_FX=clockworkdial cargo test
    /// -p hubdeck dump_dial_scene -- --ignored`.
    #[test]
    #[ignore]
    fn dump_dial_scene() {
        use super::super::mochi::{Mood, Stage, Wish};
        let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
        let kind = std::env::var("HUBDECK_FX").unwrap_or_else(|_| "clockworkdial".into());
        render::set_icon_material("enamel");
        let mut scene = DialScene::new(Layer { kind, ..Layer::default() }).expect("a card");
        let r = Renderer::default();
        let faces = [
            ("bare", String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240"><g transform="rotate(0 120 120)"><rect width="240" height="240" fill="#000"/></g></svg>"##)),
            ("clock", render::clock_dial_svg(&Look::default(), "14:52", Some("pon. 21 grudnia"), 38.0, true, 0)),
            // the screensaver's: on black by itself, over a preset's scene when it has one
            ("saver", render::clock_dial_svg(&Look { bg: Some("#000000".into()), fg: Some("#8b5cf6".into()), ..Look::default() }, "14:52", Some("pon. 21 grudnia"), 38.0, true, 0)),
            ("volume", render::dial_svg(&Look { icon: Some("volume-2".into()), icon_color: Some("#79d9ec".into()), ..Look::default() }, Some((Some(0.72), "System")), 0)),
            ("cpu", render::monitor_dial_svg(&Look::default(), super::super::monitor::Metric::Cpu, Some(37.0), Some(58.0), &render::sample_load(), true, 0)),
            ("name", render::dial_svg(&plain(), None, 0)),
        ];
        for (name, svg) in faces {
            std::thread::sleep(Duration::from_millis(60));
            scene.draw(&r, &svg, 0).expect(name).save_png(dir.join(format!("dial-{name}.png"))).unwrap();
            r.pixmap(&svg).unwrap().save_png(dir.join(format!("dial-{name}-alone.png"))).unwrap();
        }
        let mut stage = Stage::default();
        let plan = stage.plan(&Wish { t: 0.3, mood: Mood::Happy, look: 0.0, act: None, outfit: super::super::mochi::outfit_of("auto", 12, 21), heard: None, body: None }, std::time::Instant::now());
        scene.draw_face(plan.rest, 0, || Some(stage.draw(&plan, false, |_| None).clone())).expect("Mochi").save_png(dir.join("dial-mochi.png")).unwrap();
        render::set_icon_material("line");
    }

    /// What one picture of the dial costs, part by part: `cargo test -p hubdeck dial_cost -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn dial_cost() {
        use super::super::mochi::{Mood, Stage, Wish};
        let mut scene = DialScene::new(Layer { kind: std::env::var("HUBDECK_FX").unwrap_or_else(|_| "gingerbreaddial".into()), ..Layer::default() }).expect("a card");
        let mut stage = Stage::default();
        let keys: Vec<KeyPlace> = (0..15).map(|i| KeyPlace { x: (i % 5) as f32 * 100.0, y: (i / 5) as f32 * 99.0, w: 79.0, h: 75.0 }).collect();
        let mut spent: std::collections::BTreeMap<&str, Vec<f64>> = Default::default();
        let mut note = |what: &'static str, at: std::time::Instant| spent.entry(what).or_default().push(at.elapsed().as_secs_f64() * 1e3);
        for n in 0..120 {
            let plan = stage.plan(&Wish { t: f64::from(n) / 24.0, mood: Mood::Happy, look: 0.0, act: None, outfit: None, heard: None, body: None }, std::time::Instant::now());
            let at = std::time::Instant::now();
            let face = stage.draw(&plan, false, |_| None).clone();
            note("1 Mochi", at);
            let at = std::time::Instant::now();
            scene.draw_face(None, 0, || Some(face.clone())).expect("a picture");
            note("2 all but Mochi", at);
            let cover: Vec<u8> = face.data().as_chunks::<4>().0.iter().map(|p| p[3]).collect();
            let at = std::time::Instant::now();
            std::hint::black_box((shade(&cover, D, D), super::super::calm::Calm::of(&cover, D, D)));
            note("3 its shadow and ground made", at);
            let at = std::time::Instant::now();
            scene.canvas.step(&keys, down_for(0));
            note("4 the scene steps", at);
            let mut frame = [0u8, 0, 0, 255].repeat(W * H);
            let at = std::time::Instant::now();
            scene.canvas.under(&mut frame);
            note("5 the scene drawn", at);
            std::thread::sleep(Duration::from_millis(5));
        }
        for (what, mut ms) in spent {
            ms.sort_by(f64::total_cmp);
            println!("{what}: median {:.2} ms, tenth {:.2}", ms[ms.len() / 2], ms[ms.len() / 10]);
        }
    }

    #[test]
    fn a_turn_moves_the_corners_clockwise() {
        assert_eq!(turned(0, 0, 90), (D - 1, 0));
        assert_eq!(turned(0, 0, 180), (D - 1, D - 1));
        assert_eq!(turned(0, 0, 270), (0, D - 1));
        assert_eq!(turned(5, 7, 0), (5, 7));
    }

    #[test]
    fn a_preset_brings_its_scene_for_the_dial() {
        let fx = |kind: &str| Effects { layers: vec![Layer { kind: kind.into(), strength: Some(30), ..Layer::default() }], ..Effects::default() };
        assert!(layer_of(&fx("vinyl")).is_none());
        let l = layer_of(&fx("clockwork")).expect("the balance");
        assert_eq!((l.kind.as_str(), l.strength), ("clockworkdial", Some(30)), "with the user's own options");
        // the one drawing for both turns has the one dial
        assert_eq!(layer_of(&fx("koi-up")).expect("the pond from its middle").kind, "koidial");
        // the user's switch: only on the keys
        assert!(layer_of(&Effects { dial: Some(false), ..fx("clockwork") }).is_none());
        assert!(layer_of(&Effects { dial: Some(true), ..fx("clockwork") }).is_some());
        // the window tells of the same ones
        let ts = include_str!("../../../src/engine.ts");
        let line = ts.lines().find(|l| l.starts_with("export const DIAL_SCENES")).expect("DIAL_SCENES");
        let window: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        assert_eq!(window, SCENES);
    }

    #[test]
    fn a_preset_with_two_scenes_moves_on_both_without_a_press() {
        // left out of the list of scenes that always move, the keys stood still between presses: 1.2
        // pictures a second instead of 25 (2026-12-17)
        for kind in SCENES.iter().filter(|k| !super::super::canvas::left_out().contains(k)).flat_map(|k| [(*k).to_string(), format!("{k}dial")]) {
            let Some(mut c) = Canvas::of(&[Layer { kind: kind.clone(), ..Layer::default() }]) else {
                assert!(super::super::gpu::get().is_none(), "{kind} does not run on this card");
                return; // no card here
            };
            assert!(c.step(&[], down_for(0)) && c.busy(), "{kind}");
        }
    }

    #[test]
    fn the_scene_moves_behind_a_face_that_stands_still() {
        let Some(mut scene) = DialScene::new(Layer { kind: "clockworkdial".into(), ..Layer::default() }) else { return }; // no card here
        let svg = render::time_dial_svg(&Look::default(), "16:05", Some("16.12"), None, 0);
        let r = Renderer::default();
        let a = scene.draw(&r, &svg, 0).expect("a picture");
        std::thread::sleep(Duration::from_millis(120));
        let b = scene.draw(&r, &svg, 0).expect("a picture");
        if super::super::gpu::frames_comparable() {
            assert_ne!(a.data(), b.data(), "the balance swings");
            assert!(a.data().as_chunks::<4>().0.iter().any(|p| p[0] > 60), "something is drawn");
        }
        let white = |p: &Pixmap| p.data().as_chunks::<4>().0.iter().filter(|c| c[0] > 225 && c[1] > 220 && c[2] > 225).count();
        assert!(white(&a) > 400, "the time is read over it");
    }
}
