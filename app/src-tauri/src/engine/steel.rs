//! The dial's steel face (the owner's pick of 2026-12-23, "stal"; the plain one is `faces.rs`): one instrument in two views, a
//! fluted wheel of blackened steel that turns under a light that stands still. [`level`] looks at it from above (a volume, a
//! brightness), [`choice`] from the front, as a turntable with the things to choose from on it.
//!
//! Its metal is worked out pixel by pixel (a slope for every point, a room to mirror, the light of its own lamps), because the room
//! stands still while the thing turns: that is what a drawing cannot do. The words and the ground stay SVG. The metal is not
//! written into the SVG: the picture is kept here under a number and the renderer takes it by `steel:<number>` ([`picture`]),
//! so a face that stands still is painted once and its SVG stays short.

use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};

use super::faces;
use super::profile::Look;
use super::render::{self, DEFAULT_BG, Renderer, dial_chord, escape, fit, font_family};
use super::solid;

/// A level while it is turned and at rest: the volume of the computer, of a program, a light's brightness.
pub struct Level<'a> {
    pub name: &'a str,
    /// Its icon ([`render::dial_mark`]).
    pub mark: &'a str,
    /// The colour of its group, a hue in degrees.
    pub hue: f32,
    /// A ground the user picked, or none.
    pub ground: Option<&'a str>,
    /// 0..=1, where the picture stands now: it follows `wanted` softly.
    pub value: f32,
    /// Where the hand has put it.
    pub wanted: f32,
    /// The word of a mute ("muted"), when it is.
    pub muted: Option<&'a str>,
    /// Seconds since the mute went on or off (large when long ago).
    pub since_mute: f32,
    /// Seconds since the last notch of the knob (large at rest).
    pub since: f32,
    /// How fast it is turned now, notches a second, negative to the left; dies away softly.
    pub speed: f32,
    /// How many degrees the module is turned: 0, 90, 180, 270.
    pub rotation: i32,
}

pub struct Item {
    pub name: String,
    pub mark: String,
    pub hue: f32,
}

/// How the table of a choice is made: `Fluted` belongs to the steel face, `Smooth` to the plain one (the owner,
/// 2026-12-27: something between the steel one and the plain face, in 3D but with less detail; he picked the smooth one).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Edge {
    /// A steel edge with flutes and a slit for each thing, a grooved record on top.
    Fluted,
    /// The same body, smooth: black glass, a polished edge, one light in front.
    Smooth,
}

/// One of several: which speakers, which profile, which mode of a knob, which input of the monitor.
pub struct Choice<'a> {
    pub edge: Edge,
    pub items: &'a [Item],
    pub ground: Option<&'a str>,
    /// Where the picture stands between them: 1.0 = on the second, 1.4 = on its way to the third. It goes round: 4.6 of 5 is on
    /// its way to the first, and it may run on past the last one or below nought.
    pub at: f32,
    /// The one that is chosen.
    pub chosen: usize,
    pub since: f32,
    pub speed: f32,
    pub rotation: i32,
}

const N: usize = 240;
const C: f32 = 120.0;
type V3 = [f32; 3];

fn hsl(h: f32, s: f32, l: f32) -> V3 {
    let a = s * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}
fn hex(c: V3) -> String {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}
fn mix(a: V3, b: V3, t: f32) -> V3 {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn unit(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|c| c / l)
}
/// An angle in degrees brought to -180..180.
fn turn(a: f32) -> f32 {
    if (-180.0..=180.0).contains(&a) {
        a
    } else if (-540.0..540.0).contains(&a) {
        a - 360.0 * a.signum()
    } else {
        (a + 180.0).rem_euclid(360.0) - 180.0
    }
}
/// A length; `hypot` is ten times slower.
fn long(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// The room, as a polished slope mirrors it: a wide window up on the left, a thin lamp on the right, a dark floor.
fn room(n: V3) -> f32 {
    let r = [2.0 * n[2] * n[0], 2.0 * n[2] * n[1], 2.0 * n[2] * n[2] - 1.0];
    let window = (r[0] * -0.50 + r[1] * -0.74 + r[2] * 0.45).max(0.0);
    let lamp = (r[0] * 0.82 + r[1] * 0.26 + r[2] * 0.51).max(0.0);
    let (w2, l4) = (window * window, lamp.powi(4));
    0.07 + 0.06 * (0.5 - 0.5 * r[1]) + 1.05 * w2 * w2 * window + 0.42 * l4 * l4 * l4
}

/// Some rows of a picture being made: premultiplied, light may be added to it.
struct Band {
    w: usize,
    /// The first row, and how many.
    y0: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Band {
    /// Every pixel by `f`: its number in the whole picture, what is there.
    fn paint(&mut self, f: impl Fn(usize, &mut [f32; 4])) {
        let from = self.y0 * self.w;
        self.px.iter_mut().enumerate().for_each(|(i, p)| f(from + i, p));
    }
    /// The rows of this band between two heights.
    fn rows(&self, from: f32, to: f32) -> std::ops::Range<usize> {
        (from.max(self.y0 as f32) as usize)..(to.clamp(0.0, (self.y0 + self.h) as f32) as usize)
    }
}

/// Two threads: four are no faster on a quiet computer and wait for one another on a busy one.
const BANDS: usize = 2;

/// A finished picture: its rows as a PNG wants them.
struct Picture {
    w: usize,
    h: usize,
    raw: Vec<u8>,
}

impl Picture {
    /// Made by `f` in bands, each on a thread of its own.
    fn new(w: usize, h: usize, f: impl Fn(&mut Band) + Sync) -> Self {
        let line = 1 + w * 4;
        let mut raw = vec![0u8; line * h];
        let rows = h.div_ceil(BANDS);
        let paint = |k: usize, out: &mut [u8]| {
            let h = out.len() / line;
            let mut band = Band { w, y0: k * rows, h, px: vec![[0.0; 4]; w * h] };
            f(&mut band);
            for (y, (row, out)) in band.px.chunks(w).zip(out.chunks_mut(line)).enumerate() {
                for (x, (p, o)) in row.iter().zip(out[1..].as_chunks_mut::<4>().0).enumerate() {
                    // light with nothing under it: as much cover as it is bright
                    let a = p[3].max(p[0]).max(p[1]).max(p[2]).min(1.0);
                    if a >= 0.003 {
                        // half a step of noise, so dark slopes do not fall into bands
                        let d = NOISE[(y % 4) * 4 + x % 4];
                        let k = 255.0 / a;
                        *o = [(p[0] * k + d) as u8, (p[1] * k + d) as u8, (p[2] * k + d) as u8, (a * 255.0 + 0.5) as u8];
                    }
                }
            }
        };
        std::thread::scope(|s| {
            let mut bands = raw.chunks_mut(rows * line).enumerate();
            let first = bands.next();
            for (k, out) in bands {
                let paint = &paint;
                s.spawn(move || paint(k, out));
            }
            if let Some((k, out)) = first {
                paint(k, out);
            }
        });
        Picture { w, h, raw }
    }
    /// As a PNG that is not squeezed: squeezing and opening it again would cost as much as painting it.
    fn png(&self) -> Vec<u8> {
        let raw = &self.raw;
        let blocks = raw.len().div_ceil(65535);
        let mut png = Vec::with_capacity(raw.len() + blocks * 5 + 80);
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        chunk(&mut png, b"IHDR", 13, |p| {
            p.extend_from_slice(&(self.w as u32).to_be_bytes());
            p.extend_from_slice(&(self.h as u32).to_be_bytes());
            p.extend_from_slice(&[8, 6, 0, 0, 0]);
        });
        chunk(&mut png, b"IDAT", raw.len() + blocks * 5 + 6, |p| {
            p.extend_from_slice(&[0x78, 0x01]);
            for (i, block) in raw.chunks(65535).enumerate() {
                p.push(u8::from(i + 1 == blocks));
                p.extend_from_slice(&(block.len() as u16).to_le_bytes());
                p.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
                p.extend_from_slice(block);
            }
            let (mut one, mut two) = (1u32, 0u32);
            for part in raw.chunks(5552) {
                part.iter().for_each(|b| {
                    one += *b as u32;
                    two += one;
                });
                (one, two) = (one % 65521, two % 65521);
            }
            p.extend_from_slice(&(two << 16 | one).to_be_bytes());
        });
        chunk(&mut png, b"IEND", 0, |_| ());
        png
    }
}

/// The pictures of the faces drawn last, by what is on them.
static MADE: Mutex<VecDeque<(u64, Arc<Vec<u8>>)>> = Mutex::new(VecDeque::new());
/// A shutter that moves is a second picture over the wheel, two dials may stand side by side, and the window asks for one, too. An
/// SVG is drawn right after it is made; the tests make many at once.
const MADE_KEPT: usize = if cfg!(test) { 500 } else { 12 };

/// The picture an SVG of this file names by `steel:<number>`.
pub fn picture(href: &str) -> Option<Arc<Vec<u8>>> {
    let id: u64 = href.strip_prefix("steel:")?.parse().ok()?;
    MADE.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == id).map(|(_, p)| p.clone())
}

/// A picture `w` px a side with its corner at `at`, `at`, painted unless `id` is kept from before.
fn image(out: &mut String, id: u64, at: usize, w: usize, paint: impl Fn(&mut Band) + Sync) {
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    match made.iter().position(|(k, _)| *k == id) {
        // what is used stays
        Some(i) => {
            let kept = made.remove(i).expect("just found");
            made.push_back(kept);
        }
        None => {
            made.push_back((id, Arc::new(Picture::new(w, w, paint).png())));
            if made.len() > MADE_KEPT {
                made.pop_front();
            }
        }
    }
    let _ = write!(out, r#"<image href="steel:{id}" x="{at}" y="{at}" width="{w}" height="{w}" image-rendering="optimizeSpeed"/>"#);
}

fn number(of: &[f32], more: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    // a thousandth is less than a pixel anywhere on the dial
    of.iter().for_each(|v| ((v * 2000.0).round() as i64).hash(&mut h));
    more.hash(&mut h);
    h.finish()
}

const NOISE: [f32; 16] = [0.0, 0.5, 0.125, 0.625, 0.75, 0.25, 0.875, 0.375, 0.1875, 0.6875, 0.0625, 0.5625, 0.9375, 0.4375, 0.8125, 0.3125];

/// A PNG chunk with its checksum, eight bytes at a time.
fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], len: usize, data: impl FnOnce(&mut Vec<u8>)) {
    static T: LazyLock<Vec<[u32; 256]>> = LazyLock::new(|| {
        let mut t = vec![[0u32; 256]; 8];
        for (i, first) in t[0].iter_mut().enumerate() {
            *first = (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 });
        }
        for k in 1..8 {
            for i in 0..256 {
                t[k][i] = t[0][(t[k - 1][i] & 255) as usize] ^ (t[k - 1][i] >> 8);
            }
        }
        t
    });
    png.extend_from_slice(&(len as u32).to_be_bytes());
    let from = png.len();
    png.extend_from_slice(kind);
    data(png);
    let mut c = !0u32;
    let (eights, rest) = png[from..].as_chunks::<8>();
    for b in eights {
        let lo = c ^ u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        c = T[7][(lo & 255) as usize]
            ^ T[6][(lo >> 8 & 255) as usize]
            ^ T[5][(lo >> 16 & 255) as usize]
            ^ T[4][(lo >> 24) as usize]
            ^ T[3][b[4] as usize]
            ^ T[2][b[5] as usize]
            ^ T[1][b[6] as usize]
            ^ T[0][b[7] as usize];
    }
    for b in rest {
        c = T[0][((c ^ *b as u32) & 255) as usize] ^ (c >> 8);
    }
    png.extend_from_slice(&(!c).to_be_bytes());
}

fn over(p: &mut [f32; 4], c: V3, a: f32) {
    for i in 0..3 {
        p[i] = c[i] * a + p[i] * (1.0 - a);
    }
    p[3] = a + p[3] * (1.0 - a);
}
fn add(p: &mut [f32; 4], c: V3, k: f32) {
    for i in 0..3 {
        p[i] += c[i] * k;
    }
}

/// The lamps' light at the foot of the glass.
static HOW: LazyLock<Vec<f32>> = LazyLock::new(|| (0..N * N).map(|i| (1.0 - long((i % N) as f32 + 0.5 - C, (i / N) as f32 + 0.5 - 245.0) / 149.0).max(0.0)).collect());

/// The edge of the glass over it all.
fn glass_edge(cv: &mut Band) {
    let (from, to) = (cv.y0 * N, (cv.y0 + cv.h) * N);
    for i in EDGE.iter().filter(|i| (from..to).contains(*i)) {
        let (r, a) = POLAR[*i];
        let up = 0.5 + 0.5 * a.to_radians().cos();
        let k = (1.3 - (r - 118.6).abs()).clamp(0.0, 1.0) * (0.03 + 0.31 * smooth(0.70, 1.0, up) + 0.07 * smooth(0.7, 0.0, up));
        over(&mut cv.px[*i - from], [1.0; 3], k);
    }
}
static EDGE: LazyLock<Vec<usize>> = LazyLock::new(|| (0..N * N).filter(|i| (POLAR[*i].0 - 118.6).abs() < 1.3).collect());

/// For each pixel its distance from the middle and its angle, clockwise from the top.
static POLAR: LazyLock<Vec<(f32, f32)>> = LazyLock::new(|| {
    (0..N * N)
        .map(|i| {
            let (x, y) = ((i % N) as f32 + 0.5 - C, (i / N) as f32 + 0.5 - C);
            (x.hypot(y), x.atan2(-y).to_degrees())
        })
        .collect()
});

// --- the icons, as pixels ---

/// Each kept size of an icon to the next larger one.
const STEP: f32 = 0.84;
/// The largest kept size, px a side: what a solid icon is made at.
const LARGEST: usize = 168;
/// An icon in many sizes: it is made smaller without a flicker.
#[derive(Default)]
struct Mips {
    /// Where the drawing ends at its foot, 0..=1 of its box.
    low: f32,
    of: Vec<(usize, Vec<[f32; 4]>)>,
}

/// `body`: the icon as SVG in a box of [`LARGEST`] px ([`render::dial_mark`]); empty for none.
fn mark(renderer: &Renderer, body: &str) -> Arc<Mips> {
    static KEPT: LazyLock<Mutex<HashMap<u64, Arc<Mips>>>> = LazyLock::new(Default::default);
    if body.is_empty() {
        return Arc::default();
    }
    let key = number(&[], body);
    if let Some(m) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return m.clone();
    }
    let n = LARGEST as u32;
    let made = renderer.pixmap(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{n}" height="{n}" viewBox="0 0 {n} {n}">{body}</svg>"#)).ok().and_then(|p| {
        let whole = image::Rgba32FImage::from_raw(n, n, p.data().iter().map(|v| f32::from(*v) / 255.0).collect())?;
        Some(
            (0..=12)
                .map(|k| {
                    let side = (n as f32 * STEP.powi(k)).round() as u32;
                    let small = image::imageops::resize(&whole, side, side, image::imageops::FilterType::Triangle);
                    (side as usize, small.pixels().map(|p| p.0).collect::<Vec<_>>())
                })
                .collect::<Vec<_>>(),
        )
    });
    let of = made.unwrap_or_default();
    let made = Arc::new(Mips { low: lowest(&of), of });
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    // some 380 KB each
    if kept.len() >= 24 {
        kept.clear();
    }
    kept.insert(key, made.clone());
    made
}

fn bilinear(m: &(usize, Vec<[f32; 4]>), u: f32, v: f32) -> [f32; 4] {
    let n = m.0 as i32;
    let (x, y) = (u * n as f32 - 0.5, v * n as f32 - 0.5);
    // down, not towards nought: a call to `floor` costs more than the rest
    let (x0, y0) = ((x + 8.0) as i32 - 8, (y + 8.0) as i32 - 8);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    // the drawing never touches the edge of its box
    if x0 < 0 || y0 < 0 || x0 + 1 >= n || y0 + 1 >= n {
        return [0.0; 4];
    }
    let g = |x: i32, y: i32| m.1[(y * n + x) as usize];
    let (a, b, c, d) = (g(x0, y0), g(x0 + 1, y0), g(x0, y0 + 1), g(x0 + 1, y0 + 1));
    [0, 1, 2, 3].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
}

/// An icon in the middle of (`cx`, `cy`), `size` px a side; `shade` takes a row (0 top, 1 foot) and gives light and cover.
#[allow(clippy::too_many_arguments)] // one call per icon, each number its own thing
fn put(cv: &mut Band, m: &Mips, cx: f32, cy: f32, size: f32, soft: f32, flip: bool, shade: impl Fn(f32) -> (f32, f32)) {
    let m = &m.of;
    if m.is_empty() || size < 2.0 {
        return;
    }
    let side = size * solid::ROOM;
    // the kept size that is a little larger than what is wanted
    let lod = (side * 0.5f32.powf(soft) / m[0].0 as f32).log(STEP).clamp(0.0, (m.len() - 1) as f32);
    let level = &m[(lod + 0.1) as usize];
    let (x0, y0) = (cx - side / 2.0, cy - side / 2.0);
    for y in cv.rows(y0.floor(), (y0 + side).ceil()) {
        let v = (y as f32 + 0.5 - y0) / side;
        let (light, cover) = shade(v);
        if cover <= 0.003 {
            continue;
        }
        let v = if flip { 1.0 - v } else { v };
        for x in (x0.floor().max(0.0) as usize)..((x0 + side).ceil().clamp(0.0, cv.w as f32) as usize) {
            let u = (x as f32 + 0.5 - x0) / side;
            let s = bilinear(level, u, v);
            if s[3] > 0.003 {
                let p = &mut cv.px[(y - cv.y0) * cv.w + x];
                let k = s[3] * cover;
                for i in 0..3 {
                    p[i] = s[i] * light * cover + p[i] * (1.0 - k);
                }
                p[3] = k + p[3] * (1.0 - k);
            }
        }
    }
}

// --- words and ground ---

fn text(x: f32, y: f32, size: f32, fill: &str, opacity: f32, weight: u32, content: &str) -> String {
    let o = if opacity < 0.995 { format!(r#" fill-opacity="{opacity:.3}""#) } else { String::new() };
    format!(r#"<text x="{x:.2}" y="{y:.2}" font-family="{}" font-weight="{weight}" font-size="{size:.2}" fill="{fill}"{o} text-anchor="middle">{}</text>"#, font_family(), escape(content))
}

/// The whole picture: the ground in the tone of `h` on its way to `to`, on it `body`, the edge of the glass.
fn page(ground: Option<&str>, (h, to, f): (f32, f32, f32), id: &str, wheel: bool, body: &str, rotation: i32) -> String {
    let tone = |s: f32, l: f32| hex(mix(hsl(h, s, l), hsl(to, s, l), f));
    let (top, mid, low) = match ground {
        // a colour the user picked stays the ground's colour, as on the plain faces
        Some(bg) => (render::mix(bg, "#ffffff", 0.10), bg.to_string(), render::mix(bg, "#000000", 0.42)),
        None => (tone(0.27, 0.13), tone(0.25, 0.072), tone(0.22, 0.035)),
    };
    let id = format!("{id}{}", &top[1..]);
    // the wheel hides the middle: only what is seen is painted
    let plates = if wheel { &[(0, 0, 240, 50), (0, 190, 240, 50), (0, 50, 50, 140), (190, 50, 50, 140)][..] } else { &[(0, 0, 240, 240)][..] };
    let plates: String = plates.iter().map(|(x, y, w, h)| format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="url(#na{id})"/>"#)).collect();
    let mut out = String::with_capacity(body.len() + 1200);
    let _ = write!(
        out,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240" viewBox="0 0 240 240"><g transform="rotate({rotation} 120 120)">{g0}<defs><radialGradient id="na{id}" gradientUnits="userSpaceOnUse" cx="120" cy="72" r="204"><stop offset="0" stop-color="{top}"/><stop offset="0.55" stop-color="{mid}"/><stop offset="1" stop-color="{low}"/></radialGradient></defs>{plates}{g1}"##,
        g0 = faces::GROUND.0,
        g1 = faces::GROUND.1,
    );
    out += body;
    out += "</g></svg>";
    out
}

const DIM: &str = "#b9b6c6";

// --- level: the wheel from above ---

/// The scale: fifty notches on three quarters of the round, a slot for each.
const FROM: f32 = -135.0;
const NOTCH: f32 = 5.4;
const SLOT_R: f32 = 110.0;
/// The wheel: its foot, the top of its slope, its inner edge.
const FOOT: f32 = 101.5;
const LAND: f32 = 90.0;
const WELL: f32 = 82.0;
const FLUTES: f32 = 36.0;

/// How far the hand's last push still swings the wheel, in degrees: a click at a slow notch, a sway after a spin.
fn sway(since: f32, speed: f32) -> f32 {
    let s = since - 0.07;
    if !(0.0..0.7).contains(&s) {
        return 0.0;
    }
    let pushed = speed * (since / 0.14).exp();
    pushed.signum() * (0.9 + 4.2 * smooth(6.0, 40.0, pushed.abs())) * (s * 19.0).sin() * (-s / 0.11).exp()
}

/// The ground of a look, when it is one the user picked.
pub fn ground(look: &Look) -> Option<&str> {
    look.bg.as_deref().filter(|bg| super::leds::parse_hex(bg).is_some() && ![DEFAULT_BG, super::house::BG].contains(bg))
}

pub fn level(renderer: &Renderer, l: &Level) -> String {
    let red = 352.0;
    // the shutter: 0 open, 1 shut; the lamps go out before it shuts and come back as it opens
    let t = l.since_mute;
    let shut = if l.muted.is_some() { smooth(0.03, 0.34, t) } else { 1.0 - smooth(0.0, 0.32, t) };
    let lamps = if l.muted.is_some() { 1.0 - smooth(0.0, 0.16, t) } else { 1.0 };
    let filled = if l.muted.is_some() { 1.0 } else { smooth(0.06, 0.50, t) };

    let (value, wanted) = (l.value.clamp(0.0, 1.0), l.wanted.clamp(0.0, 1.0));
    // against a stop the wheel gives a little and springs back
    let push = |end: bool| if end { (l.speed.abs() / 22.0).min(1.0) } else { 0.0 };
    let (top, bottom) = (push(wanted >= 0.999 && l.speed > 0.0), push(wanted <= 0.001 && l.speed < 0.0));
    let at = FROM + value * 270.0 + if wanted > 0.001 && wanted < 0.999 { sway(l.since, l.speed) } else { (top - bottom) * 4.0 };
    // how far it turns while one picture is taken
    let smear = ((wanted - value) * 270.0 / 0.055 / 24.0 * 0.6).clamp(-50.0, 50.0);

    let gone = if l.muted.is_some() { smooth(0.0, 0.25, t) } else { 1.0 - smooth(0.0, 0.25, t) };
    let foot = mix(hsl(l.hue, 0.90, 0.58), hsl(red, 0.90, 0.58), gone).map(|v| v * (0.24 - 0.12 * gone));
    let wheel = wheel(l.hue, red, at, smear, value, wanted, lamps, filled, top, bottom, l.muted.is_some(), foot);
    let dark = l.muted.is_some() && shut > 0.995;
    let shown = smooth(0.93, 1.0, shut);
    let whose = mark(renderer, l.mark);
    let crossed = if shut > 0.0 { mark(renderer, &render::dial_mark(&Look { icon: Some("volume-x".into()), icon_color: Some(hex(hsl(red, 0.78, 0.70))), ..Look::default() })) } else { Arc::default() };
    let leaves = |b: &mut Band, c: f32| {
        shutter(b, c, shut, red);
        if shown > 0.0 {
            put(b, &crossed, c, c - 24.0, 62.0 * (0.86 + 0.14 * shown), 0.0, false, |_| (1.0, shown));
        }
    };
    let mut body = String::new();
    let id = number(&[l.hue, at, smear, value, wanted, lamps, filled, top, bottom, gone, if dark { shown } else { 0.0 }], (l.mark, l.muted.is_some(), dark));
    image(&mut body, id, 0, N, |b| {
        wheel(b);
        if dark {
            // shut for good: one picture is enough
            leaves(b, C);
        } else {
            put(b, &whose, C, 64.0, 29.0, 0.0, false, |_| (1.0, 1.0));
        }
        glass_edge(b);
    });
    let room_for = |y: f32, r: f32| 2.0 * (r * r - (y - C) * (y - C)).max(1.0).sqrt();
    let name = |y: f32, size: f32, o: f32| {
        let (rows, px) = fit(l.name, size, size * 0.74, room_for(y, WELL) - 14.0, false);
        text(C, y, px, DIM, o, 600, &rows[0])
    };
    if !dark {
        // what the hand has set, so every notch counts at once
        let digits = ((wanted * 100.0).round() as i32).to_string();
        let (px, y) = if digits.len() == 3 { (76.0, 144.0) } else { (84.0, 147.0) };
        body += &text(C - 1.0, y, px, "#ffffff", 1.0, 500, &digits);
        body += &name(171.0, 18.0, 1.0);
    }
    if shut > 0.005 {
        if !dark {
            // over the number, which it shuts away
            let side = 2 * (WELL as usize + 1);
            image(&mut body, number(&[shut, shown], "shutter"), N / 2 - side / 2, side, |b| leaves(b, side as f32 / 2.0));
        }
        if let Some(word) = l.muted.filter(|_| shown > 0.02) {
            let (rows, px) = fit(word, 25.0, 16.0, room_for(152.0, WELL) - 16.0, false);
            body += &text(C, 150.0, px, "#ffffff", shown, 600, &rows[0]);
            body += &name(172.0, 16.0, shown);
        }
    }
    page(l.ground, (l.hue, red, gone), "l", true, &body, l.rotation)
}

/// What of the wheel's place never moves, for each pixel.
#[derive(Clone, Copy, Default)]
struct Place {
    r: f32,
    a: f32,
    sin: f32,
    cos: f32,
    /// The plate: the wheel's shadow, how much light spills there, the slot there with its lip, its cut and its bright heart.
    shade: f32,
    spill: f32,
    slot: usize,
    lip: f32,
    cut: f32,
    core: f32,
    /// The wheel: its slope, its inner edge, its foot, the light on the flat land.
    slope: f32,
    inner: f32,
    foot: f32,
    land: f32,
    /// The well: how much of its colour is out of the shadow, the window's breath.
    open: f32,
    sheen: f32,
}
static PLACE: LazyLock<Vec<Place>> = LazyLock::new(|| {
    (0..N * N)
        .map(|i| {
            let (r, a) = POLAR[i];
            let (sin, cos) = (((i % N) as f32 + 0.5 - C) / r, -((i / N) as f32 + 0.5 - C) / r);
            let mut o = Place { r, a, sin, cos, ..Place::default() };
            if r > FOOT - 1.0 {
                o.shade = 0.70 * smooth(FOOT + 9.0, FOOT - 1.0, r + 2.5 * (cos * 0.6 - sin * 0.5));
                o.spill = (-((r - SLOT_R) / 6.5).powi(2)).exp() * 0.44 + 0.07;
                let k = (a - FROM) / NOTCH;
                let n = k.round();
                if (0.0..=50.0).contains(&n) {
                    o.slot = n as usize;
                    let tall = if o.slot.is_multiple_of(5) { 5.8 } else { 4.6 };
                    let (dx, dy) = (((k - n) * NOTCH).to_radians().abs() * r - 2.9 + 2.2, (r - SLOT_R).abs() - tall + 2.2);
                    let sdf = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - 2.2;
                    let lip = (0.5 - (sdf - 1.1)).clamp(0.0, 1.0) * (0.5 + sdf).clamp(0.0, 1.0);
                    o.lip = lip * 0.13 * (-cos * (r - SLOT_R).signum()).max(0.0) + lip * 0.03;
                    o.cut = (0.5 - sdf).clamp(0.0, 1.0);
                    o.core = smooth(0.2, -2.2, sdf);
                }
            }
            if r > WELL - 0.5 {
                o.slope = smooth(LAND - 0.8, LAND + 1.2, r);
                o.inner = 1.0 - smooth(WELL + 1.2, WELL + 3.0, r);
                o.foot = smooth(FOOT - 2.2, FOOT, r);
                // turned metal: light gathers in two fans that stay where the window is
                let fan = (a + 34.0).to_radians().cos().powi(2).powi(5) * 0.42 + (a - 62.0).to_radians().cos().powi(2).powi(14) * 0.16;
                let grain = 1.0 + 0.10 * ((r * 2.6).sin() * (r * 1.31 + 1.0).sin());
                o.land = (0.085 + fan * grain) * (1.0 - o.slope) * (1.0 - o.inner);
            } else {
                // dark glass under the edge's shadow, a breath of the window on it
                let from_window = -sin * 0.56 + cos * 0.83;
                o.open = 1.0 - 0.85 * (-(WELL - r) / (5.0 + 6.0 * from_window.max(0.0))).exp();
                o.sheen = smooth(10.0, -70.0, r * -cos) * 0.040;
            }
            o
        })
        .collect()
});

#[allow(clippy::too_many_arguments)]
fn wheel(hue: f32, red: f32, at: f32, smear: f32, value: f32, wanted: f32, lamps: f32, filled: f32, top: f32, bottom: f32, muted: bool, glow: V3) -> impl Fn(&mut Band) + Sync {
    let lamp_hue = |q: f32| hue + if (15.0..100.0).contains(&hue) { -24.0 } else { 34.0 } * (1.0 - q);
    // each slot's light: on up to the wheel, half awake up to where the hand is
    let slot: [f32; 51] = std::array::from_fn(|i| {
        let q = i as f32 / 50.0;
        let on = ((value * filled - q) * 50.0 + 1.0).clamp(0.0, 1.0);
        let ahead = ((wanted * filled - q) * 50.0 + 1.0).clamp(0.0, 1.0);
        let on = if wanted <= 0.001 && value < 0.01 { 0.0 } else { on.max(ahead * 0.55) };
        // the last ones are the brightest: that is where one looks
        let near = 1.0 - smooth(0.0, 0.35, value - q);
        on * (0.84 + 0.16 * near) * (1.0 + 0.35 * top)
    });
    let heat: [f32; 51] = std::array::from_fn(|i| 0.30 + 0.45 * (1.0 - smooth(0.0, 0.30, (value - i as f32 / 50.0).abs())));
    let ember = if muted { 1.0 - lamps } else { 0.0 };
    let tones: [V3; 51] = std::array::from_fn(|i| mix(hsl(lamp_hue(i as f32 / 50.0), 0.96, 0.60), hsl(red, 0.45, 0.42), ember));
    let lit = move |i: usize| slot[i] * (lamps + 0.20 * ember);
    // the light round the edge, by the degree
    let mut round = vec![[0f32; 3]; 360];
    for (i, tone) in tones.iter().enumerate() {
        let k = lit(i);
        if k > 0.01 {
            let a = FROM + i as f32 * NOTCH;
            for d in -16..=16 {
                let b = (a.round() as i32 + d).rem_euclid(360) as usize;
                let g = (-(turn(b as f32 - a) / 5.5).powi(2)).exp() * 0.62 * k;
                (0..3).for_each(|c| round[b][c] += tone[c] * g);
            }
        }
    }
    let around = move |a: f32| {
        let a = if a < 0.0 { a + 360.0 } else { a };
        let i = a as usize;
        let f = a - i as f32;
        let i = i % 360;
        let (p, q) = (round[i], round[(i + 1) % 360]);
        [0, 1, 2].map(|c| p[c] + (q[c] - p[c]) * f)
    };
    // a turning edge blurs: its flutes flatten, its mark is drawn out
    let blur = {
        let x = (FLUTES * smear.abs() / 2.0).to_radians();
        if x < 0.01 { 1.0 } else { (x.sin() / x).abs().min(1.0) * (-smear.abs() / 14.0).exp() }
    };
    let base = mix(hsl(hue, 0.30, 0.060), hsl(red, 0.18, 0.05), ember);
    let mark_wide = 3.3;
    let (way, reach) = (smear.signum(), smear.abs() * 1.6);
    let smear = smear.abs();
    let mark_tone = mix(hsl(hue, 0.95, 0.70), hsl(red, 0.75, 0.62), ember);
    let mark_light = 0.55 + 0.45 * lamps - 0.15 * (smear / 30.0).min(1.0);

    move |b: &mut Band| {
        b.paint(|i, p| {
            let o = &PLACE[i];
            let Place { r, a, sin, cos, slope, inner, .. } = *o;
            if r > 120.5 {
                return;
            }
            // the plate: the light that spills on it, the wheel's shadow, the slots
            if r > FOOT - 1.0 {
                add(p, glow, HOW[i]);
                over(p, [0.0; 3], o.shade);
                add(p, around(a), o.spill);
                if o.lip + o.cut > 0.0 {
                    // a cut in the plate: dark, its lower lip in the light
                    add(p, [0.8, 0.85, 0.9], o.lip);
                    over(p, [0.015, 0.017, 0.02], o.cut * 0.62);
                    let k = lit(o.slot);
                    if k > 0.0 {
                        over(p, mix(tones[o.slot], [1.0; 3], heat[o.slot] * o.core * (1.0 - 0.8 * ember)).map(|v| v * k.min(1.15)), o.cut * k.min(1.0));
                    }
                }
                if a.abs() > 134.0 && a.abs() < 148.0 {
                    // the two stops
                    for (side, hit) in [(-1.0f32, bottom), (1.0, top)] {
                        let d = turn(a - side * (135.0 + 6.2)).to_radians() * r;
                        let e = r - SLOT_R;
                        let q = long(d, e);
                        if q < 9.0 {
                            let cover = (4.4 - q).clamp(0.0, 1.0);
                            let (dx, dy) = (d * cos + e * sin, d * sin - e * cos);
                            let nn = unit([dx / 4.4, dy / 4.4, 0.75]);
                            over(p, [0.0; 3], 0.5 * (1.0 - smooth(3.0, 7.0, q)));
                            over(p, [0.9, 0.95, 1.0].map(|v| v * (0.14 + 0.85 * room(nn))), cover);
                            add(p, mark_tone, hit * (0.75 * cover + 0.5 * (1.0 - smooth(3.0, 9.0, q))));
                        }
                    }
                }
            }
            if r > FOOT + 0.5 {
                return;
            }
            let cover = (FOOT + 0.5 - r).clamp(0.0, 1.0);
            let own = turn(a - at);
            let steel = [0.90, 0.95, 1.0];
            if r > WELL - 0.5 {
                // the slope with its flutes, the flat land on top, the polished edge towards the well
                let ph = (own * FLUTES).to_radians();
                let (fs, fc) = ph.sin_cos();
                let across = (fs + 0.60 * fs * fc) * blur * 0.62;
                let out = slope * (0.62 + 0.9 * o.foot) - inner * 1.1;
                let n = unit([sin * out + cos * across * slope, -cos * out + sin * across * slope, 1.0]);
                let hollow = 1.0 - slope * 0.42 * blur * (0.5 + 0.5 * fc);
                let mirror = room(n) * (slope * 0.40 + inner * 0.80);
                let lum = (o.land + mirror) * hollow;
                let mut c = steel.map(|v| v * lum);
                // its own lamps on the slope
                let l = around(a);
                let k = slope * (0.20 + 0.80 * smooth(LAND, FOOT, r)) * hollow * (0.75 + 0.25 * across.abs()) + (1.0 - slope) * 0.10;
                (0..3).for_each(|i| c[i] += l[i] * k * 0.80);
                // the mark: a slit through the wheel, light comes out of it
                let dx = own.to_radians() * r;
                let (qx, qy) = ((dx.abs() - mark_wide + 2.0).max(0.0), ((r - 91.8).abs() - 7.6 + 2.0).max(0.0));
                let sdf = long(qx, qy) - 2.0;
                let halo = if sdf > 26.0 { 0.0 } else { (-(sdf.max(0.0) / 5.0)).exp() * 0.42 * mark_light };
                let behind = -dx * way;
                let tail = if behind > 0.0 && reach > 2.0 { (1.0 - behind / (reach.to_radians() * r)).max(0.0).powi(2) * (0.5 - (qy - 2.0)).clamp(0.0, 1.0) * 0.75 } else { 0.0 };
                (0..3).for_each(|i| c[i] += mark_tone[i] * (halo + tail));
                let edge = (0.5 - (sdf - 1.0)).clamp(0.0, 1.0);
                c = c.map(|v| v * (1.0 - 0.7 * edge * (1.0 - tail)));
                let slit = (0.5 - sdf).clamp(0.0, 1.0);
                c = mix(c, mix(mark_tone, [1.0; 3], 0.90 * (1.0 - 0.75 * ember)), slit * mark_light);
                over(p, c.map(|v| v * (r - WELL + 0.5).clamp(0.0, 1.0)), cover);
            } else {
                // the well
                let depth = WELL - r;
                let mut c = base.map(|v| (v + o.sheen) * o.open);
                // the mark shines a little way in
                let d = own.to_radians() * r;
                let k = if depth > 34.0 || d.abs() > 36.0 { 0.0 } else { (-(d / 15.0).powi(2) - (depth / 14.0).powi(2)).exp() * 0.26 * mark_light };
                (0..3).for_each(|i| c[i] += mark_tone[i] * k);
                over(p, c, 0.97);
            }
        })
    }
}

/// Nine steel leaves over the well (its middle at `c`, `c`), `shut` of the way closed.
fn shutter(b: &mut Band, c: f32, shut: f32, red: f32) {
    const LEAVES: usize = 9;
    let side = b.w;
    let hole = (1.0 - shut) * (WELL + 8.0);
    let twist = 46.0 * shut;
    let steel = mix([0.90, 0.93, 1.0], hsl(red, 0.6, 0.66), 0.22);
    b.paint(|i, p| {
        let (x, y) = ((i % side) as f32 + 0.5 - c, (i / side) as f32 + 0.5 - c);
        let r = long(x, y);
        if r > WELL + 0.5 {
            return;
        }
        // the leaves are bowed: the straight edges bend with the distance
        let bend = (twist - 30.0 * (r / WELL)).to_radians();
        let (s, k) = bend.sin_cos();
        let (u, v) = (x * k - y * s, x * s + y * k);
        let away: [f32; LEAVES] = std::array::from_fn(|n| {
            let (s, k) = LEAF[n];
            u * k + v * s - hole
        });
        let Some(n) = (0..LEAVES).find(|n| away[*n] > 0.0 && away[(n + LEAVES - 1) % LEAVES] <= 0.0) else {
            return;
        };
        let leaf = |n: usize| {
            let (own, over_it) = (away[n], (-away[(n + LEAVES - 1) % LEAVES]).max(0.0));
            let (ls, lk) = LEAF[n];
            // the leaf's own direction on the screen
            let (dx, dy) = (lk * k + ls * s, -lk * s + ls * k);
            let facing = (-dx * 0.56 - dy * 0.83) * 0.5 + 0.5;
            let lip = 1.0 - smooth(1.0, 2.4, own);
            let shadow = (-over_it / 8.0).exp();
            let far = (own / 70.0).min(1.0);
            (0.090 + 0.150 * facing * facing * (1.0 - 0.45 * far) + 0.03 * far) * (1.0 - 0.66 * shadow) + lip * (0.08 + 0.26 * facing * facing)
        };
        let below = (n + 1) % LEAVES;
        let k_own = away[n].clamp(0.0, 1.0);
        let shine = if away[below] > 0.0 {
            let under = leaf(below) * 0.4;
            under + (leaf(n) - under) * k_own
        } else {
            leaf(n)
        };
        // darker under the word, so it stands clear of the edges
        let word = 1.0 - 0.52 * smooth(24.0, 12.0, (y - 26.0).abs()) * smooth(74.0, 50.0, x.abs());
        let rim = (-(WELL - r) / 7.0).exp();
        let cover = if away[below] > 0.0 { 1.0 } else { k_own } * (WELL + 0.5 - r).clamp(0.0, 1.0);
        over(p, steel.map(|v| v * shine * word * (1.0 - 0.8 * rim)), cover);
    });
}
static LEAF: LazyLock<[(f32, f32); 9]> = LazyLock::new(|| std::array::from_fn(|n| (n as f32 * 40.0).to_radians().sin_cos()));

// --- choice: the same wheel as a turntable, seen from the front ---

/// The table's middle, its half width and half depth, the height of its edge, where on it things stand.
const TABLE: (f32, f32, f32, f32, f32) = (103.0, 109.0, 50.0, 13.0, 0.73);

/// How far round the table its neighbour stands when there are more than two, in degrees: the owner's pick, steel with two neighbours,
/// one at each side and nothing behind. Whole flutes, so the edge does not jump where the round closes.
const BESIDE: f32 = 80.0;

pub fn choice(renderer: &Renderer, c: &Choice) -> String {
    if c.items.is_empty() {
        return page(c.ground, (0.0, 0.0, 0.0), "c", false, "", c.rotation);
    }
    let n = c.items.len();
    let hue_at = |i: usize| c.items[i % n].hue;
    // the light goes from one thing's colour to the next one's
    let (a, f) = (c.at.floor().rem_euclid(n as f32) as usize % n, c.at.rem_euclid(1.0));
    let f = smooth(0.25, 0.75, f);
    let tone = |s: f32, l: f32| mix(hsl(hue_at(a), s, l), hsl(hue_at(a + 1), s, l), f);
    let settle = |d: f32| 1.0 - smooth(0.0, 0.45, d.abs());
    // two stand across from each other, so they never look like three
    let step = if n > 2 { BESIDE } else { 360.0 / n as f32 };
    let away = |i: usize| {
        let d = (i as f32 - c.at).rem_euclid(n as f32);
        if d > n as f32 / 2.0 { d - n as f32 } else { d }
    };
    let sway = sway(c.since, c.speed) * 0.55;
    let (cy, ax, by, _, stand) = TABLE;
    let nearest = (0..n).map(|i| away(i).abs()).fold(9.0, f32::min);
    let foot = tone(0.90, 0.58).map(|v| v * 0.22);
    let table = table(c.edge, tone(0.92, 0.62), -c.at * step - sway, step, settle(nearest), foot);
    // from the back to the front
    let mut order: Vec<(f32, usize)> = (0..n).map(|i| (away(i) * step - sway, i)).filter(|(a, _)| a.abs() <= if n > 2 { 1.46 * BESIDE + 8.0 } else { 181.0 }).collect();
    order.sort_by(|x, y| x.0.to_radians().cos().total_cmp(&y.0.to_radians().cos()));
    let marks: Vec<Arc<Mips>> = c.items.iter().enumerate().map(|(i, item)| if order.iter().any(|(_, o)| *o == i) { mark(renderer, &item.mark) } else { Arc::default() }).collect();
    let mut body = String::new();
    let seen: Vec<(i64, &str)> = order.iter().map(|(deg, i)| ((deg * 100.0).round() as i64, c.items[*i].mark.as_str())).collect();
    let id = number(&[c.at.rem_euclid(n as f32), sway, hue_at(a), hue_at(a + 1), f], (seen, c.edge));
    image(&mut body, id, 0, N, |b| {
        table(b);
        for &(deg, i) in &order {
            let (sin, cos) = deg.to_radians().sin_cos();
            let near = (0.5 + 0.5 * cos).powf(2.6);
            let size = if n == 2 { 42.0 + 44.0 * near } else { 37.0 + 49.0 * near };
            let (x, foot) = (C + ax * stand * sin * (0.90 + 0.10 * near), cy + by * stand * cos);
            let light = if n == 2 { 0.64 + 0.36 * near } else { 0.50 + 0.50 * near };
            let seen = if n > 2 { 1.0 - smooth(1.12, 1.46, deg.abs() / BESIDE) } else { 1.0 };
            let m = &marks[i];
            let soft = 0.5 * (1.0 - near);
            // its foot is where its drawing ends, not its box
            let low = m.low;
            let y = foot - (low - 0.5) * size * solid::ROOM;
            shadow(b, x, foot, size, seen * 0.8);
            let mirrored = foot + (low - 0.5) * size * solid::ROOM;
            let edge = |x: f32| cy + by * (1.0 - ((x - C) / ax).powi(2)).max(0.0).sqrt();
            let (side, top) = (size * solid::ROOM, mirrored - size * solid::ROOM / 2.0);
            put(b, m, x, mirrored, size, soft + 1.0, true, |v| {
                let yy = top + v * side;
                (light, if yy > foot && yy < edge(x) { 0.40 * seen * (1.0 - (yy - foot) / (size * 0.42)).max(0.0) } else { 0.0 })
            });
            put(b, m, x, y, size, soft, false, |_| (light, seen));
        }
        glass_edge(b);
    });
    let d = away(c.chosen.min(n - 1));
    let o = 1.0 - smooth(0.12, 0.62, d.abs());
    if o > 0.01 {
        let (rows, px) = fit(&c.items[c.chosen.min(n - 1)].name, 25.0, 17.0, 2.0 * dial_chord(200.0) - 14.0, false);
        body += &text(C + d * 40.0, 200.0, px, "#ffffff", o, 600, &rows[0]);
    }
    page(c.ground, (hue_at(a), hue_at(a + 1), f), "c", false, &body, c.rotation)
}

/// Where a drawing ends at its foot, 0..=1 of its box: its shadow under it does not count.
fn lowest(m: &[(usize, Vec<[f32; 4]>)]) -> f32 {
    let Some((n, px)) = m.first() else { return 0.9 };
    (0..*n)
        .rev()
        .find(|y| {
            (0..*n).any(|x| {
                let p = px[y * n + x];
                p[3] > 0.9 && p[0] + p[1] + p[2] > 0.9
            })
        })
        .map_or(0.9, |y| (y + 1) as f32 / *n as f32)
}

fn shadow(cv: &mut Band, x: f32, foot: f32, size: f32, k: f32) {
    let (rx, ry) = (size * 0.52, size * 0.13);
    for y in cv.rows(foot - ry * 1.4, foot + ry * 1.4) {
        for i in (x - rx * 1.4).max(0.0) as usize..((x + rx * 1.4) as usize).min(N) {
            let q = ((i as f32 + 0.5 - x) / rx).powi(2) + ((y as f32 + 0.5 - foot) / ry).powi(2);
            let p = &mut cv.px[(y - cv.y0) * N + i];
            let keep = 1.0 - k * (-q * 1.8).exp();
            (0..3).for_each(|c| p[c] *= keep);
        }
    }
}

/// What of the table never moves, for each pixel: under the edge and over it, a grey, how much of the lamp's colour, the cover.
struct Still {
    behind: f32,
    /// The upright edge there: how far down, how far out at its foot.
    wall: Option<(f32, f32)>,
    grey: f32,
    tint: f32,
    cover: f32,
}
static STILL: LazyLock<Vec<Still>> = LazyLock::new(|| still(Edge::Fluted));
static STILL_SMOOTH: LazyLock<Vec<Still>> = LazyLock::new(|| still(Edge::Smooth));

fn still(kind: Edge) -> Vec<Still> {
    let (cy, ax, by, wall, _) = TABLE;
    let fluted = kind == Edge::Fluted;
    (0..N * N)
        .map(|i| {
            let (x, y) = ((i % N) as f32 + 0.5 - C, (i / N) as f32 + 0.5);
            let u = x / ax;
            let (v, w) = ((y - cy) / by, (y - wall - cy) / by);
            let r = u.hypot(v);
            // px outwards from the table's edge
            let px = |r: f32, v: f32| (r - 1.0) / ((u / ax).hypot(v / by) / r.max(1e-4)).max(1e-5);
            let (top, foot) = (px(r, v), px(u.hypot(w), w));
            // the light behind the one in front, and from under the table on the ground
            let mut behind = (-(x / 62.0).powi(2) - ((y - 88.0) / 60.0).powi(2)).exp() * 0.20;
            if foot > -1.0 && y > cy {
                behind += (-(foot.max(0.0)) / 9.0).exp() * (0.25 + 0.75 * (-(x / 60.0).powi(2)).exp()) * 0.42 * smooth(cy, cy + 34.0, y);
            }
            let edge = (top > -0.5 && foot < 0.5 && y > cy).then_some((top, foot));
            let deep = -top;
            // glass: black, the window in two fans, the lit one's light in it
            let a = u.atan2(-v).to_degrees();
            let fan = (a + 34.0).to_radians().cos().powi(2).powi(4) * 0.12 + (a - 62.0).to_radians().cos().powi(2).powi(10) * 0.07;
            let pool = (-(x / 58.0).powi(2) - ((y - cy - 34.0) / 26.0).powi(2)).exp();
            let ring = if fluted { 1.0 + 0.25 * (r * 62.0).sin() } else { 1.15 };
            // the polished edge and the groove inside it
            let bevel = if fluted { smooth(3.4, 2.4, deep) } else { smooth(2.2, 1.0, deep) * 0.8 };
            let dark = if fluted { 1.0 - 0.7 * smooth(5.6, 4.6, deep) * (1.0 - bevel) } else { 1.0 };
            let nn = unit([u * 0.9, v * 0.9, 0.8]);
            let shine = 0.10 + 0.72 * room(nn);
            let g = (-(x / 70.0).powi(2)).exp() * smooth(cy, cy + by, y) * 0.35;
            Still {
                behind,
                wall: edge,
                grey: (0.022 + fan * r * ring) * dark * (1.0 - bevel) + shine * bevel,
                tint: (0.16 * pool + 0.02) * dark * (1.0 - bevel) + g * bevel,
                cover: (0.5 - top).clamp(0.0, 1.0),
            }
        })
        .collect()
}

/// The table of black glass with its edge, turned by `at` degrees; `lit`: how much the front lamp burns.
fn table(kind: Edge, tone: V3, at: f32, step: f32, lit: f32, glow: V3) -> impl Fn(&mut Band) + Sync {
    let (_, ax, _, wall, _) = TABLE;
    let still: &'static [Still] = match kind {
        Edge::Fluted => &STILL,
        Edge::Smooth => &STILL_SMOOTH,
    };
    let steel = [0.92, 0.96, 1.0];
    move |b: &mut Band| {
        b.paint(|i, p| {
            let s = &still[i];
            add(p, glow, HOW[i]);
            add(p, tone, s.behind);
            if let Some((top, foot)) = s.wall.filter(|_| kind != Edge::Fluted) {
                // a smooth edge: the room in it from side to side, darker towards its foot, the light of the one in front in its middle
                let x = (i % N) as f32 + 0.5 - C;
                let u = x / ax;
                let down = (top / wall).clamp(0.0, 1.0);
                let near = (-(x / 54.0).powi(2)).exp() * (0.45 + 0.55 * lit);
                let lum = (0.035 + room(unit([u * 0.95, 0.12, 0.8])) * 0.42) * (1.0 - 0.62 * down);
                // one soft band of light, a third of the way down
                let band = (-((down - 0.36) / 0.20).powi(2)).exp() * near;
                let c = [0, 1, 2].map(|k| steel[k] * lum + tone[k] * (0.10 + 0.16 * near) + (tone[k] * 0.75 + 0.25) * band * 0.72);
                over(p, c, (0.5 - foot).clamp(0.0, 1.0));
            } else if let Some((top, foot)) = s.wall {
                // the edge, upright: flutes that turn
                let x = (i % N) as f32 + 0.5 - C;
                let u = x / ax;
                let own = -u.clamp(-1.0, 1.0).asin().to_degrees() - at;
                let ph = (own * FLUTES).to_radians();
                let (fs, fc) = ph.sin_cos();
                let across = (fs + 0.60 * fs * fc) * 0.55;
                let nn = unit([u * 0.9 + across, 0.10, 0.85]);
                let down = (top / wall).clamp(0.0, 1.0);
                let lum = (0.05 + room(nn) * 0.72) * (1.0 - 0.45 * (0.5 + 0.5 * fc)) * (1.0 - 0.55 * down);
                let mut c = steel.map(|v| v * lum);
                let g = (0.12 + 0.5 * down * down) * (0.3 + 0.7 * (-(x / 70.0).powi(2)).exp());
                (0..3).for_each(|k| c[k] += tone[k] * g);
                // a slit for each thing; the front one burns
                let near = turn(own - ((own / step + 1000.5) as i32 - 1000) as f32 * step);
                let dx = (near.to_radians() * ax * (1.0 - u * u).max(0.0).sqrt()).abs();
                let front = (-(x / 16.0).powi(2)).exp() * lit;
                let (qx, qy) = ((dx - 6.0).max(0.0), ((top - wall * 0.5).abs() - 0.6).max(0.0));
                let sdf = long(qx, qy) - 2.0;
                c = mix(c, [0.02; 3], (1.5 - sdf).clamp(0.0, 1.0) * 0.8);
                (0..3).for_each(|k| c[k] += tone[k] * front * (-(sdf.max(0.0)) / 5.0).exp() * 0.55);
                c = mix(c, mix(tone, [1.0; 3], 0.80 * front), (0.5 - sdf).clamp(0.0, 1.0) * (0.12 + 0.88 * front));
                over(p, c, (0.5 - foot).clamp(0.0, 1.0));
            }
            if s.cover > 0.0 {
                over(p, [0, 1, 2].map(|k| steel[k] * s.grey + tone[k] * s.tint), s.cover);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::house;

    fn icon(name: &str, hue: f32) -> String {
        render::dial_mark(&Look { icon: Some(name.into()), icon_color: Some(house::icon_color(hue)), ..Look::default() })
    }

    fn at(mark: &str, value: f32) -> Level<'_> {
        Level { name: "Spotify", mark, hue: 190.0, ground: None, value, wanted: value, muted: None, since_mute: 9.0, since: 9.0, speed: 0.0, rotation: 0 }
    }

    fn items(n: usize) -> Vec<Item> {
        [
            ("My deck", "layers", 250.0),
            ("Music sorter", "music", 160.0),
            ("Photoshop", "image", 210.0),
            ("Streaming", "video", 350.0),
            ("Fun", "sparkles", 45.0),
            ("Six", "globe", 90.0),
            ("Seven", "mic", 120.0),
        ][..n]
            .iter()
            .map(|(name, i, hue)| Item { name: name.to_string(), mark: icon(i, *hue), hue: *hue })
            .collect()
    }

    fn picked(items: &[Item], at: f32) -> Choice<'_> {
        Choice { edge: Edge::Fluted, items, ground: None, at, chosen: at.round().rem_euclid(items.len() as f32) as usize % items.len(), since: 9.0, speed: 0.0, rotation: 0 }
    }

    #[test]
    fn a_wheel_that_stands_still_is_painted_once() {
        let (r, mark) = (Renderer::default(), icon("volume-2", 190.0));
        let one = level(&r, &at(&mark, 0.42));
        assert!(one.len() < 3000, "the metal is not in the SVG: {}", one.len());
        assert_eq!(one, level(&r, &Level { since: 30.0, since_mute: 40.0, ..at(&mark, 0.42) }));
        assert_ne!(one, level(&r, &at(&mark, 0.44)));
        let href = one.split_once("steel:").and_then(|(_, rest)| rest.split_once('"')).map(|(id, _)| format!("steel:{id}")).unwrap();
        assert!(picture(&href).is_some() && picture("steel:1").is_none() && picture("C:/a.png").is_none());
    }

    #[test]
    fn the_number_stands_clear_of_the_wheel() {
        let (r, lum) = (Renderer::default(), |p: &[u8]| {
            let l = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * l(p[0]) + 0.7152 * l(p[1]) + 0.0722 * l(p[2])
        });
        for hue in [0.0, 45.0, 120.0, 190.0, 300.0] {
            for value in [0.0, 0.5, 1.0] {
                let svg = level(&r, &Level { hue, ..at("", value) });
                // the face without its words
                let (from, to) = (svg.find("<text").unwrap(), svg.rfind("</text>").unwrap() + 7);
                let bare = r.pixmap(&format!("{}{}", &svg[..from], &svg[to..])).unwrap();
                let brightest = (96..150).flat_map(|y| (62..178).map(move |x| (y * 240 + x) * 4)).map(|i| lum(&bare.data()[i..])).fold(0.0, f32::max);
                assert!(1.05 / (brightest + 0.05) > 10.0, "hue {hue} at {value}: {brightest}");
            }
        }
    }

    #[test]
    fn a_turned_module_gets_the_same_picture_turned() {
        let (r, mark) = (Renderer::default(), icon("volume-2", 190.0));
        let draw = |rotation| {
            let svg = level(&r, &Level { rotation, ..at(&mark, 0.7) });
            let (from, to) = (svg.find("<text").unwrap(), svg.rfind("</text>").unwrap() + 7);
            r.pixmap(&format!("{}{}", &svg[..from], &svg[to..])).unwrap()
        };
        let (flat, turned) = (draw(0), draw(90));
        let far = (0..240usize * 240)
            .filter(|i| {
                let (x, y) = (i % 240, i / 240);
                let (a, b) = (&flat.data()[i * 4..i * 4 + 3], &turned.data()[(x * 240 + 239 - y) * 4..]);
                (0..3).any(|c| a[c].abs_diff(b[c]) > 6)
            })
            .count();
        assert!(far < 60, "{far} pixels differ");
    }

    #[test]
    fn of_many_only_the_neighbours_are_seen() {
        let r = Renderer::default();
        let of = items(5);
        // how much of the left side a neighbour covers, against a table with nothing on it
        let bare: Vec<Item> = items(5).into_iter().map(|i| Item { mark: String::new(), ..i }).collect();
        for at in [0.0, 4.0, -1.0, 7.0] {
            let (with, without) = (r.pixmap(&choice(&r, &picked(&of, at))).unwrap(), r.pixmap(&choice(&r, &picked(&bare, at))).unwrap());
            let other = |xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
                ys.flat_map(|y| xs.clone().map(move |x| (y * 240 + x) * 4)).filter(|i| (0..3).any(|c| with.data()[i + c].abs_diff(without.data()[i + c]) > 25)).count()
            };
            assert!(other(0..70, 40..130) > 150 && other(170..240, 40..130) > 150, "a neighbour at each side, {at}: {} {}", other(0..70, 40..130), other(170..240, 40..130));
            assert_eq!(other(70..170, 40..56), 0, "nothing behind the one in front, {at}");
        }
        // the round goes on past its end without a jump
        let same = |a: f32, b: f32| choice(&r, &picked(&of, a)).replace(|c: char| c.is_ascii_digit(), "") == choice(&r, &picked(&of, b)).replace(|c: char| c.is_ascii_digit(), "");
        assert!(same(1.0, 6.0) && same(0.0, -5.0));
        for n in 1..=7 {
            assert!(r.pixmap(&choice(&r, &picked(&items(n), 0.4))).is_ok(), "{n}");
        }
        assert!(r.pixmap(&choice(&r, &Choice { edge: Edge::Smooth, items: &[], ground: None, at: 0.0, chosen: 0, since: 9.0, speed: 0.0, rotation: 0 })).is_ok());
    }

    /// A choice in motion, picture by picture at 30 a second, one folder an edge: `HUBDECK_OUT=<dir> cargo test -p hubdeck
    /// choice_film -- --ignored`.
    #[test]
    #[ignore = "writes pictures"]
    fn choice_film() {
        let out = std::path::PathBuf::from(std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT"));
        render::set_icon_material("enamel");
        let r = Renderer::default();
        let of: Vec<Item> = [("Speakers", "volume-2", 190.0), ("Headset", "headphones", 190.0), ("BenQ EW277HDR", "monitor", 190.0), ("Music", "music", 160.0), ("Streaming", "video", 350.0)]
            .iter()
            .map(|(name, i, hue)| Item { name: name.to_string(), mark: icon(i, *hue), hue: *hue })
            .collect();
        for (name, edge) in [("fluted", Edge::Fluted), ("smooth", Edge::Smooth)] {
            let dir = out.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            // the hand: a notch, a notch, two quick ones, one back
            let (hand, mut at, mut goal, mut since) = ([0.9, 2.1, 3.3, 3.45, 5.0], 0.0f32, 0.0f32, 9.0f32);
            for n in 0..195 {
                let t = n as f32 / 30.0;
                for (i, h) in hand.iter().enumerate() {
                    if (t - h).abs() < 1.0 / 60.0 {
                        goal += if i == 4 { -1.0 } else { 1.0 };
                        since = 0.0;
                    }
                }
                at += (goal - at) * (1.0 - (-1.0f32 / 30.0 / 0.11).exp());
                since += 1.0 / 30.0;
                let svg = choice(&r, &Choice { edge, items: &of, ground: None, at, chosen: goal.rem_euclid(5.0) as usize, since, speed: 0.0, rotation: 0 });
                r.pixmap(&svg).unwrap().save_png(dir.join(format!("{n:04}.png"))).unwrap();
            }
        }
        render::set_icon_material("line");
    }

    /// Sheets to look at and what a picture costs: `HUBDECK_OUT=<dir> cargo test --release -p hubdeck steel_sheets -- --ignored --nocapture`.
    #[test]
    #[ignore = "writes pictures"]
    fn steel_sheets() {
        let out = std::path::PathBuf::from(std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT"));
        let r = Renderer::default();
        let sheet = |name: &str, svgs: Vec<String>| {
            let cols = 6u32;
            let mut all = image::RgbaImage::from_pixel(cols * 250, (svgs.len() as u32).div_ceil(cols) * 250, image::Rgba([40, 40, 44, 255]));
            for (i, svg) in svgs.iter().enumerate() {
                let mut one = image::RgbaImage::from_raw(240, 240, r.pixmap(svg).unwrap().data().to_vec()).unwrap();
                one.enumerate_pixels_mut().filter(|(x, y, _)| (*x as f32 - 119.5).hypot(*y as f32 - 119.5) > 120.0).for_each(|(_, _, p)| p.0 = [40, 40, 44, 255]);
                image::imageops::replace(&mut all, &one, i64::from(i as u32 % cols * 250 + 5), i64::from(i as u32 / cols * 250 + 5));
            }
            all.save(out.join(name)).unwrap();
        };
        let mark = icon("volume-2", 190.0);
        let mut levels: Vec<String> = [0.0, 0.08, 0.42, 0.8, 1.0].iter().map(|v| level(&r, &at(&mark, *v))).collect();
        levels.push(level(&r, &Level { value: 0.3, wanted: 0.6, since: 0.0, speed: 40.0, ..at(&mark, 0.0) }));
        levels.extend([0.05, 0.15, 0.25, 0.32, 9.0].iter().map(|t| level(&r, &Level { muted: Some("wyciszone"), since_mute: *t, ..at(&mark, 0.42) })));
        levels.push(level(&r, &Level { since_mute: 0.2, name: "Światło w salonie", ..at(&mark, 0.42) }));
        sheet("level.png", levels);
        let mut picks = Vec::new();
        for (n, steps) in [(2, [0.0, 0.3, 0.5, 0.7, 1.0, 1.5]), (3, [0.0, 0.3, 0.5, 0.7, 1.0, 2.0]), (5, [0.0, 0.3, 0.5, 0.7, 1.0, 4.0])] {
            let of = items(n);
            picks.extend(steps.iter().map(|a| choice(&r, &picked(&of, *a))));
        }
        sheet("choice.png", picks);
        let time = |name: &str, svg: &dyn Fn(f32) -> String| {
            let mut ms: Vec<f64> = (0..150)
                .map(|i| {
                    let started = std::time::Instant::now();
                    r.pixmap(&svg(i as f32 / 150.0)).unwrap();
                    started.elapsed().as_secs_f64() * 1e3
                })
                .skip(10)
                .collect();
            ms.sort_by(f64::total_cmp);
            println!("{name:16} fastest tenth {:.2} ms, middle {:.2}, mean {:.2}", ms[14], ms[70], ms.iter().sum::<f64>() / 140.0);
        };
        let of = items(5);
        let look = Look { icon: Some("volume-2".into()), icon_color: Some(house::icon_color(190.0)), ..Look::default() };
        for _ in 0..2 {
            time("plain level", &|v| render::dial_svg(&look, Some((Some(v), "Spotify")), 0));
            time("steel level", &|v| level(&r, &at(&mark, v)));
            time("steel, still", &|_| level(&r, &at(&mark, 0.5)));
            time("steel, muting", &|v| level(&r, &Level { muted: Some("muted"), since_mute: 0.05 + v * 0.28, ..at(&mark, 0.5) }));
            time("steel choice", &|v| choice(&r, &picked(&of, v)));
        }
        let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/demo/dialStyles.json");
        std::fs::write(demo, serde_json::to_string(&render::dial_face_samples()).unwrap()).unwrap();
    }
}
