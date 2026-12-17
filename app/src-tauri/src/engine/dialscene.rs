//! A preset's own scene on the dial, behind what the dial shows (the clockwork's balance wheel; owner,
//! 2026-12-17, the dial takes part in this one preset only). Drawn by the living deck's own canvas
//! ([`Canvas`]), of whose frame the dial sees the middle 240x240; the content gets the same soft shadow
//! as the icons on the keys.
//!
//! A face with a picture over the whole dial (a cover, a photo, the weather) stays as it is.

use std::collections::HashMap;
use std::time::Duration;

use resvg::tiny_skia::Pixmap;

use super::canvas::{Canvas, KeyPlace, cast, down_for, shade};
use super::profile::{Effects, Layer};
use super::render::{DIAL_PX, PANEL_H, PANEL_W, Renderer};

/// A layer of the keys and its scene for the dial.
const SCENES: &[(&str, &str)] = &[("clockwork", "clockworkdial")];
/// Pictures of the dial at most this often: the balance swings smoothly at 20 a second.
pub const EVERY: Duration = Duration::from_millis(50);

/// Faces kept at most: one round of Mochi at rest.
const KEPT: usize = 480;

const D: usize = DIAL_PX as usize;
const W: usize = PANEL_W as usize;
const H: usize = PANEL_H as usize;
/// Where the dial sits in the canvas' frame.
const X: usize = (W - D) / 2;
const Y: usize = (H - D) / 2;

/// What the dial shows over the scene, without its ground.
struct Face {
    /// Of its SVG.
    hash: u64,
    drawn: Pixmap,
    /// Its shadow on the scene (`canvas::shade`).
    shadow: Vec<(u32, u16)>,
}

pub struct DialScene {
    layer: Layer,
    canvas: Canvas,
    /// The face drawn last: one that stands still is drawn once.
    face: Option<Face>,
    /// The faces of a loop, packed (about 10 KB each).
    kept: HashMap<u64, Vec<u8>>,
}

/// The dial's layer for these effects, with the options of the keys' layer; None for the others.
pub fn layer_of(fx: &Effects) -> Option<Layer> {
    fx.stack().into_iter().find_map(|l| SCENES.iter().find(|(k, _)| *k == l.kind).map(|(_, dial)| Layer { kind: (*dial).to_string(), ..l }))
}

impl DialScene {
    /// None without a graphics card, as on the keys.
    pub fn new(layer: Layer) -> Option<Self> {
        let canvas = Canvas::of(std::slice::from_ref(&layer))?;
        Some(Self { layer, canvas, face: None, kept: HashMap::new() })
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
    /// when the face covers the dial itself. `comes_back`: a face of a loop (Mochi at rest), drawn once
    /// and kept packed.
    pub fn draw(&mut self, renderer: &Renderer, svg: &str, rotation: i32, comes_back: bool) -> Option<Pixmap> {
        let face = see_through(svg, rotation)?;
        let hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            face.hash(&mut h);
            h.finish()
        };
        if self.face.as_ref().is_none_or(|f| f.hash != hash) {
            let drawn = match self.kept.get(&hash).and_then(|png| Pixmap::decode_png(png).ok()) {
                Some(p) => p,
                None => {
                    let p = renderer.pixmap(&face).ok()?;
                    if comes_back && let Ok(png) = p.encode_png() {
                        if self.kept.len() >= KEPT {
                            self.kept.clear();
                        }
                        self.kept.insert(hash, png);
                    }
                    p
                }
            };
            let cover: Vec<u8> = drawn.data().as_chunks::<4>().0.iter().map(|p| p[3]).collect();
            self.face = Some(Face { hash, shadow: shade(&cover, D, D), drawn });
        }
        // where the keys are, for a press's place: the panel's own grid
        let keys: Vec<KeyPlace> = (0..15).map(|i| KeyPlace { x: (i % 5) as f32 * 100.0, y: (i / 5) as f32 * 99.0, w: 79.0, h: 75.0 }).collect();
        self.canvas.step(&keys, down_for(0));
        let mut frame = [0u8, 0, 0, 255].repeat(W * H);
        self.canvas.under(&mut frame);
        let mut seen: Vec<u8> = (0..D).flat_map(|y| ((y + Y) * W + X) * 4..((y + Y) * W + X + D) * 4).map(|i| frame[i]).collect();
        let face = self.face.as_ref()?;
        cast(&mut seen, &face.shadow);
        let mut out = Pixmap::new(DIAL_PX, DIAL_PX)?;
        let put = out.data_mut().as_chunks_mut::<4>().0;
        for (i, (under, ink)) in seen.as_chunks::<4>().0.iter().zip(face.drawn.data().as_chunks::<4>().0).enumerate() {
            let (x, y) = turned(i % D, i / D, rotation);
            let keep = 255 - u32::from(ink[3]);
            // the content's colours come multiplied by its alpha
            let mix = |c: usize| (u32::from(ink[c]) + u32::from(under[c]) * keep / 255).min(255) as u8;
            put[y * D + x] = [mix(0), mix(1), mix(2), 255];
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
    let at = svg.find(&full)?;
    let end = at + svg[at..].find("/>")? + 2;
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
                super::super::pet::dial_svg(&super::super::pet::Pet::load(std::path::Path::new("no such folder")), super::super::pet::Mood::Happy, 0.3, std::time::Instant::now(), rotation),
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
    fn a_turn_moves_the_corners_clockwise() {
        assert_eq!(turned(0, 0, 90), (D - 1, 0));
        assert_eq!(turned(0, 0, 180), (D - 1, D - 1));
        assert_eq!(turned(0, 0, 270), (0, D - 1));
        assert_eq!(turned(5, 7, 0), (5, 7));
    }

    #[test]
    fn only_the_clockwork_has_a_scene_for_the_dial() {
        let fx = |kind: &str| Effects { layers: vec![Layer { kind: kind.into(), strength: Some(30), ..Layer::default() }], ..Effects::default() };
        assert!(layer_of(&fx("circuit")).is_none());
        let l = layer_of(&fx("clockwork")).expect("the balance");
        assert_eq!((l.kind.as_str(), l.strength), ("clockworkdial", Some(30)), "with the user's own options");
    }

    #[test]
    fn both_scenes_of_the_clockwork_move_without_a_press() {
        // left out of the list of scenes that always move, the keys stood still between presses: 1.2
        // pictures a second instead of 25 (2026-12-17)
        for kind in ["clockwork", "clockworkdial"] {
            let Some(mut c) = Canvas::of(&[Layer { kind: kind.into(), ..Layer::default() }]) else { return }; // no card here
            assert!(c.step(&[], down_for(0)) && c.busy(), "{kind}");
        }
    }

    #[test]
    fn the_scene_moves_behind_a_face_that_stands_still() {
        let Some(mut scene) = DialScene::new(Layer { kind: "clockworkdial".into(), ..Layer::default() }) else { return }; // no card here
        let svg = render::time_dial_svg(&Look::default(), "16:05", Some("16.12"), None, 0);
        let r = Renderer::default();
        let a = scene.draw(&r, &svg, 0, false).expect("a picture");
        std::thread::sleep(Duration::from_millis(120));
        let b = scene.draw(&r, &svg, 0, false).expect("a picture");
        if super::super::gpu::frames_comparable() {
            assert_ne!(a.data(), b.data(), "the balance swings");
            assert!(a.data().as_chunks::<4>().0.iter().any(|p| p[0] > 60), "something is drawn");
        }
        let white = |p: &Pixmap| p.data().as_chunks::<4>().0.iter().filter(|c| c[0] > 225 && c[1] > 220 && c[2] > 225).count();
        assert!(white(&a) > 400, "the time is read over it");
    }
}
