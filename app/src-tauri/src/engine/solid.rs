//! An icon as a solid object: any line drawing (Lucide, a game's silhouette) gets height, a material and
//! light (owner's pick on a before / after page, 2026-12-21: enamel, with a choice in the
//! app). What the strokes enclose becomes the body, a region inside that a part of its own; both
//! and the strokes are blown up like balloons (`-lap(u) = 1` inside, `sqrt(2u)` is a round tube on a stroke
//! and a soft dome on a body), lit from the upper left. The prototype: `private/ab/session61/look/mat.py`.
//! Drawn once per icon, colour, material and size, then kept.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use resvg::{tiny_skia, usvg};

/// The side of the working picture; the icon's 24 units stand in 28 (room for the shadow).
const N: usize = 168;
/// The lengths below were set on a picture of 240.
const S: f32 = N as f32 / 240.0;
/// The drawing's box is 28 units wide, so an icon of `size` is a picture of `size * ROOM`.
pub const ROOM: f32 = 28.0 / 24.0;
/// Pictures kept (about 10 KB each).
const KEPT: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Material {
    /// The plain line drawing, as before 0.3.0.
    Line,
    Enamel,
    Glass,
    Clay,
}

impl Material {
    pub fn of(name: &str) -> Self {
        match name {
            "line" => Material::Line,
            "glass" => Material::Glass,
            "clay" => Material::Clay,
            _ => Material::Enamel,
        }
    }
}

type Kept = Mutex<HashMap<(String, String, Material, u32, Option<bool>), Option<Arc<str>>>>;
static PICTURES: std::sync::LazyLock<Kept> = std::sync::LazyLock::new(Default::default);

/// The icon `name` (its SVG `body`; `filled`: a silhouette on a 512 grid, else strokes on a 24 grid) in
/// `color` as a PNG data URI of `px` pixels a side; None when it cannot be drawn so. `lit`: on a key
/// with a state; false: a lamp that is off, its lines there and its body dark.
pub fn picture(name: &str, body: &'static str, filled: bool, color: &str, material: Material, px: u32, lit: Option<bool>) -> Option<Arc<str>> {
    let key = (name.to_string(), color.to_string(), material, px, lit);
    if let Some(p) = PICTURES.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return p.clone();
    }
    let made = draw(&Drawing::of(name, body, filled, lit.is_some()), color, material, px, lit == Some(false))
        .map(|png| Arc::from(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))));
    let mut kept = PICTURES.lock().unwrap_or_else(|e| e.into_inner());
    if kept.len() >= KEPT {
        kept.clear();
    }
    kept.insert(key, made.clone());
    made
}

/// What an icon is made from.
struct Drawing {
    /// Strokes of 2 on a 24 grid (`filled`: a silhouette on a 512 grid): what they enclose is the body.
    base: &'static str,
    filled: bool,
    /// Strokes so wide that they are a body themselves, with a rim of their own; over the base.
    bars: &'static str,
    wide: f32,
    /// The bars cut a clear gap into the base (what is crossed out).
    cut: bool,
}

impl Drawing {
    /// `state`: on a key that shows whether something is on.
    fn of(name: &str, body: &'static str, filled: bool, state: bool) -> Self {
        let own = Drawing { base: body, filled, bars: "", wide: 0.0, cut: false };
        match REDRAWN.iter().find(|r| state && r.0 == name) {
            Some((_, How::Over(w), base, bars)) => Drawing { base, bars, wide: *w, ..own },
            Some((_, How::Cut(w), base, bars)) => Drawing { base, bars, wide: *w, cut: true, ..own },
            None => own,
        }
    }
}

/// How an icon of thin strokes gets a body.
enum How {
    /// Another base, with these bars over it.
    Over(f32),
    /// The same, the bars cut into the base.
    Cut(f32),
}

const SLASH: &str = r#"<path d="M3.2 3.2 20.8 20.8"/>"#;
/// name, how, base, bars. Only on keys with a state, which needs a body to be lit or empty; everywhere else the icons of
/// thin strokes stay as Lucide draws them (the owner's pick of 2026-12-21, "Zostaje stare", after 37 of them were drawn
/// anew: `git show eb0b1b95:app/src-tauri/src/engine/solid.rs`).
const REDRAWN: &[(&str, How, &str, &str)] = &[
    // the bulb and its socket closed
    ("lightbulb", How::Over(3.4), r#"<path d="M9 16.4c-.2-1.6-.9-2.6-1.8-3.6A7 7 0 1 1 19 8.6c0 1.6-.6 3-1.7 4.2-1 1-1.6 2-1.8 3.6z" transform="translate(-.2 0)"/>"#, r#"<path d="M9.8 20.6h4.4"/>"#),
    ("mic-off", How::Cut(3.4), r#"<path d="M12 18.6v3M8.4 21.8h7.2M19 10v1.6a7 7 0 0 1-14 0V10"/><rect x="8.4" y="1.8" width="7.2" height="13" rx="3.6"/>"#, SLASH),
];

/// The same for a page of icons in the window, which keeps them itself: the deck's own stay kept here.
pub fn once(name: &str, body: &'static str, filled: bool, color: &str, material: Material, px: u32) -> Option<String> {
    draw(&Drawing::of(name, body, filled, false), color, material, px, false).map(|png| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

type Plane = Vec<f32>;
type Rgb = [f32; 3];

/// The strokes (0..=1) and, for each pixel, what it is.
struct Shape {
    line: Plane,
    hard: Vec<bool>,
    /// How deep a pixel that is no stroke lies: 0 outside, 1 the body, 2 and more a part in it.
    level: Vec<u8>,
    /// The strokes and all they enclose.
    solid: Vec<bool>,
}

fn raster(svg: &str) -> Option<Plane> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut pm = tiny_skia::Pixmap::new(N as u32, N as u32)?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pm.as_mut());
    Some(pm.data().as_chunks::<4>().0.iter().map(|p| p[3] as f32 / 255.0).collect())
}

/// A silhouette's rim, so wide (as on a picture of 240): the stroke of a shape that has none.
fn rim(whole: &[f32], wide: f32) -> Plane {
    let inside: Vec<bool> = whole.iter().map(|v| *v > 0.5).collect();
    whole.iter().zip(distance(&inside)).map(|(v, d)| v * (1.0 - smooth((wide - 1.5) * S, wide * S, d))).collect()
}

fn strokes(body: &str, wide: f32) -> Option<Plane> {
    raster(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{N}" height="{N}" viewBox="-2 -2 28 28"><g fill="none" stroke="#fff" stroke-width="{wide}" stroke-linecap="round" stroke-linejoin="round">{body}</g></svg>"##
    ))
}

fn shape(of: &Drawing) -> Option<Shape> {
    let line = if of.filled {
        // a silhouette: its rim is the stroke, what is left inside is the body
        rim(&raster(&format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{N}" height="{N}" viewBox="-43 -43 598 598"><g fill="#fff">{}</g></svg>"##, of.base))?, 7.0)
    } else {
        strokes(of.base, 2.0)?
    };
    if of.bars.is_empty() {
        return regions(line);
    }
    let bars = strokes(of.bars, of.wide)?;
    let away = distance(&bars.iter().map(|v| *v <= 0.5).collect::<Vec<_>>());
    // a wide bar has room for a wide rim, which is what reads on a light scene
    let edge = rim(&bars, 2.4 * of.wide + 1.4);
    let base = regions(line.clone());
    let line = if of.cut {
        // the base ends a clear gap before the bar, with an edge of its own
        const GAP: f32 = 7.0 * S;
        const EDGE: f32 = 9.0 * S;
        let whole = base.as_ref()?;
        (0..N * N).map(|p| if whole.solid[p] { line[p].max(1.0 - smooth(GAP + EDGE - S, GAP + EDGE, away[p])) } else { line[p] } * smooth(GAP - S, GAP, away[p])).collect::<Plane>()
    } else {
        line.iter().zip(&bars).map(|(l, b)| l * (1.0 - b)).collect()
    };
    let mut out = regions(line.iter().zip(&edge).map(|(l, e)| l.max(*e)).collect())?;
    // what bars enclose together (the hole of a chain's link) is no body
    #[allow(clippy::needless_range_loop)] // the index reads several arrays
    for p in 0..N * N {
        if bars[p] <= 0.5 && !out.hard[p] && base.as_ref().is_none_or(|b| !b.solid[p]) {
            (out.level[p], out.solid[p]) = (0, false);
        } else if bars[p] > 0.5 && !out.hard[p] {
            out.level[p] = 1;
        }
    }
    Some(out)
}

/// What the strokes enclose, and how deep.
fn regions(line: Plane) -> Option<Shape> {
    let hard: Vec<bool> = line.iter().map(|v| *v > 0.5).collect();
    if !hard.iter().any(|h| *h) {
        return None;
    }
    // the regions between the strokes
    let mut region = vec![usize::MAX; N * N];
    let mut sizes = Vec::new();
    for start in 0..N * N {
        if hard[start] || region[start] != usize::MAX {
            continue;
        }
        let id = sizes.len();
        let mut todo = vec![start];
        region[start] = id;
        let mut n = 0;
        while let Some(p) = todo.pop() {
            n += 1;
            let (x, y) = (p % N, p / N);
            for (ok, q) in [(x > 0, p.wrapping_sub(1)), (x + 1 < N, p + 1), (y > 0, p.wrapping_sub(N)), (y + 1 < N, p + N)] {
                if ok && !hard[q] && region[q] == usize::MAX {
                    region[q] = id;
                    todo.push(q);
                }
            }
        }
        sizes.push(n);
    }
    // across one stroke from the outside lies the body, across one more a part in it
    let beside = neighbours(&region);
    let mut deep = vec![u8::MAX; sizes.len()];
    deep[0] = 0;
    let mut todo = std::collections::VecDeque::from([0]);
    while let Some(k) = todo.pop_front() {
        for &(a, b) in &beside {
            let r = if a == k {
                b
            } else if b == k {
                a
            } else {
                continue;
            };
            if deep[r] == u8::MAX && sizes[r] as f32 >= 15.0 * S * S {
                deep[r] = deep[k] + 1;
                todo.push_back(r);
            }
        }
    }
    let level: Vec<u8> = region.iter().map(|r| if *r == usize::MAX || deep[*r] == u8::MAX { 0 } else { deep[*r] }).collect();
    let solid = region.iter().map(|r| *r != 0).collect();
    Some(Shape { line, hard, level, solid })
}

/// The pairs of regions with one stroke between them: every stroke pixel takes the region it lies nearest to,
/// and two regions that meet inside a stroke no wider than one line are neighbours.
fn neighbours(region: &[usize]) -> std::collections::BTreeSet<(usize, usize)> {
    const ACROSS: f32 = 21.0 * S;
    let mut own = region.to_vec();
    let mut far: Plane = region.iter().map(|r| if *r == usize::MAX { 1e6 } else { 0.0 }).collect();
    let near = [(-1i32, 0i32, 1.0f32), (0, -1, 1.0), (-1, -1, 1.414), (1, -1, 1.414)];
    for _ in 0..2 {
        for sign in [1i32, -1] {
            for i in 0..N * N {
                let p = if sign > 0 { i } else { N * N - 1 - i };
                if far[p] == 0.0 {
                    continue;
                }
                for (dx, dy, step) in near {
                    let (x, y) = ((p % N) as i32 + dx * sign, (p / N) as i32 + dy * sign);
                    if (0..N as i32).contains(&x) && (0..N as i32).contains(&y) {
                        let q = y as usize * N + x as usize;
                        if far[q] + step < far[p] {
                            far[p] = far[q] + step;
                            own[p] = own[q];
                        }
                    }
                }
            }
        }
    }
    let mut pairs = std::collections::BTreeSet::new();
    for p in 0..N * N {
        for q in [p + 1, p + N] {
            if q < N * N && (q != p + 1 || q % N != 0) && own[p] != own[q] && own[p].max(own[q]) != usize::MAX && far[p] + far[q] <= ACROSS {
                pairs.insert((own[p].min(own[q]), own[p].max(own[q])));
            }
        }
    }
    pairs
}

/// How far each set pixel lies from the nearest one that is not set (Euclidean, Felzenszwalb).
fn distance(set: &[bool]) -> Plane {
    const FAR: f32 = 1e9;
    let mut d: Plane = set.iter().map(|s| if *s { FAR } else { 0.0 }).collect();
    let mut row = vec![0.0; N];
    let mut pass = |get: &dyn Fn(usize) -> usize, d: &mut Plane| {
        let (mut v, mut z) = ([0usize; N], [0f32; N + 1]);
        for (i, r) in row.iter_mut().enumerate() {
            *r = d[get(i)];
        }
        let mut k = 0;
        z[0] = -FAR;
        z[1] = FAR;
        for q in 1..N {
            loop {
                let p = v[k];
                let s = ((row[q] + (q * q) as f32) - (row[p] + (p * p) as f32)) / (2 * q - 2 * p) as f32;
                if s <= z[k] && k > 0 {
                    k -= 1;
                } else {
                    if s > z[k] {
                        k += 1;
                    }
                    v[k] = q;
                    z[k] = if k == 0 { -FAR } else { s };
                    z[k + 1] = FAR;
                    break;
                }
            }
        }
        k = 0;
        for q in 0..N {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            let p = v[k];
            d[get(q)] = (q as f32 - p as f32).powi(2) + row[p];
        }
    };
    for x in 0..N {
        pass(&|i| i * N + x, &mut d);
    }
    for y in 0..N {
        pass(&|i| y * N + i, &mut d);
    }
    d.iter().map(|v| v.min(FAR).sqrt()).collect()
}

/// A Gaussian blur, near enough: three box passes (`sigma` as on a picture of 240, like every length given below).
fn blur(a: &[f32], sigma: f32) -> Plane {
    let sigma = sigma * S;
    let mut a = a.to_vec();
    let w = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let r = ((w - 1.0) / 2.0).max(0.0);
    let (whole, part) = (r.floor() as i32, r.fract());
    let norm = 1.0 / (2.0 * r + 1.0);
    let mut line = vec![0.0; N];
    for _ in 0..3 {
        for vertical in [false, true] {
            for j in 0..N {
                let at = |i: i32| {
                    let i = i.clamp(0, N as i32 - 1) as usize;
                    if vertical { i * N + j } else { j * N + i }
                };
                let mut sum: f32 = (-whole..=whole).map(|i| a[at(i)]).sum();
                for (i, l) in line.iter_mut().enumerate() {
                    let i = i as i32;
                    *l = (sum + part * (a[at(i - whole - 1)] + a[at(i + whole + 1)])) * norm;
                    sum += a[at(i + whole + 1)] - a[at(i - whole)];
                }
                for (i, l) in line.iter().enumerate() {
                    a[at(i as i32)] = *l;
                }
            }
        }
    }
    a
}

/// The mask blown up like a balloon, at most `most` high.
fn inflate(mask: &[bool], most: f32) -> Plane {
    let most = most * S;
    const H: usize = N / 2;
    let set: Vec<bool> = (0..H * H).map(|i| mask[(i / H * 2) * N + i % H * 2]).collect();
    let mut u = vec![0f32; H * H];
    // over-relaxation, red and black by turns; only where the shape is, and past what can be seen after 60 whole rounds
    let inside: [Vec<usize>; 2] = [0, 1].map(|c| (0..H * H).filter(|i| set[*i] && (1..H - 1).contains(&(i % H)) && (1..H - 1).contains(&(i / H)) && (i % H + i / H) % 2 == c).collect());
    for round in 0..120 {
        for &i in &inside[round % 2] {
            let want = (u[i - 1] + u[i + 1] + u[i - H] + u[i + H] + 4.0) * 0.25;
            u[i] += 1.88 * (want - u[i]);
        }
    }
    (0..N * N)
        .map(|p| {
            if !mask[p] {
                return 0.0;
            }
            let (x, y) = ((p % N) as f32 / 2.0, (p / N) as f32 / 2.0);
            let (x0, y0) = ((x as usize).min(H - 2), (y as usize).min(H - 2));
            let (tx, ty) = (x - x0 as f32, y - y0 as f32);
            let at = |x: usize, y: usize| u[y * H + x];
            let v = (at(x0, y0) * (1.0 - tx) + at(x0 + 1, y0) * tx) * (1.0 - ty) + (at(x0, y0 + 1) * (1.0 - tx) + at(x0 + 1, y0 + 1) * tx) * ty;
            most * ((2.0 * v.max(0.0)).sqrt() / most).tanh()
        })
        .collect()
}

fn normals(h: &[f32], soft: f32) -> Vec<Rgb> {
    let h = blur(h, soft);
    (0..N * N)
        .map(|p| {
            let (x, y) = (p % N, p / N);
            let at = |x: usize, y: usize| h[y.min(N - 1) * N + x.min(N - 1)];
            unit([-(at(x + 1, y) - at(x.saturating_sub(1), y)) / 2.0, -(at(x, y + 1) - at(x, y.saturating_sub(1))) / 2.0, 1.0])
        })
        .collect()
}

fn unit(v: Rgb) -> Rgb {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    v.map(|c| c / l)
}

/// Light from `l` on a slope: what it spreads and what it mirrors.
fn lit(n: Rgb, l: Rgb, sharp: f32) -> (f32, f32) {
    let l = unit(l);
    let h = unit([l[0], l[1], l[2] + 1.0]);
    let dot = |a: Rgb, b: Rgb| (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(0.0, 1.0);
    (dot(n, l), dot(n, h).powf(sharp))
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hsl(h: f32, s: f32, l: f32) -> Rgb {
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let a = s * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

fn to_hsl(c: Rgb) -> (f32, f32, f32) {
    let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d < 1e-4 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4);
    let h = if max == c[0] {
        ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if max == c[1] {
        (c[2] - c[0]) / d + 2.0
    } else {
        (c[0] - c[1]) / d + 4.0
    };
    (h * 60.0, s.min(1.0), l)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// The picture so far: colour and cover, not premultiplied.
struct Paint {
    c: Vec<Rgb>,
    a: Plane,
}

impl Paint {
    fn over(&mut self, p: usize, c: Rgb, k: f32) {
        let k = k.clamp(0.0, 1.0);
        let a = k + self.a[p] * (1.0 - k);
        if a > 1e-5 {
            self.c[p] = [0, 1, 2].map(|i| (c[i].clamp(0.0, 1.0) * k + self.c[p][i] * self.a[p] * (1.0 - k)) / a);
        }
        self.a[p] = a;
    }
}

/// A plane as it lies `down` pixels lower.
fn lower(a: &[f32], down: usize) -> Plane {
    let down = (down as f32 * S).round() as usize;
    (0..N * N).map(|p| if p >= down * N { a[p - down * N] } else { 0.0 }).collect()
}

fn plane(m: impl Iterator<Item = bool>) -> Plane {
    m.map(|b| if b { 1.0 } else { 0.0 }).collect()
}

fn grown(m: &[bool], by: f32) -> Vec<bool> {
    let out: Vec<bool> = m.iter().map(|b| !b).collect();
    distance(&out).iter().map(|d| *d <= by * S).collect()
}

fn draw(of: &Drawing, color: &str, material: Material, px: u32, off: bool) -> Option<Vec<u8>> {
    let hex = color.strip_prefix('#').filter(|h| h.len() == 6)?;
    let ch = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok().map(|v| v as f32 / 255.0);
    let (hue, sat, light) = to_hsl([ch(0)?, ch(2)?, ch(4)?]);
    // the house colours are 0.75 / 0.70: brighter and darker ones move the whole picture with them
    let (sat, k) = ((sat * 1.07).min(0.85), (light / 0.70).clamp(0.35, 1.3));
    let tone = |dh: f32, s: f32, l: f32| hsl(hue + dh, sat * s, (l * k).min(0.97));
    // a body with no light in it; the lines over it keep the hue and stay readable
    let dark = |c: Rgb| if off { mix([0.02, 0.02, 0.03], c, 0.12) } else { c };
    let faint = |c: Rgb| if off { mix(c.map(|v| v * 0.9), [0.7, 0.7, 0.74], 0.25) } else { c };
    let sh = shape(of)?;
    let mut out = Paint { c: vec![[0.0; 3]; N * N], a: vec![0.0; N * N] };
    let inner: Vec<bool> = sh.level.iter().map(|l| *l > 0).collect();
    let part = blur(&plane(sh.level.iter().map(|l| *l > 1)), 0.6);
    let down = |p: usize| (p / N) as f32 / (N - 1) as f32;
    let shadow = |out: &mut Paint, of: &[f32], by: usize, soft: f32, k: f32| {
        for (p, v) in blur(&lower(of, by), soft).iter().enumerate() {
            out.a[p] = (v * k).clamp(0.0, 1.0);
        }
    };
    match material {
        Material::Line => return None,
        Material::Enamel => {
            // without a colour the body was a dark grey, as old chrome: white is porcelain
            let (lift, fall) = if sat < 0.12 { (0.30, 0.30) } else { (0.0, 0.0) };
            shadow(&mut out, &plane(sh.solid.iter().copied()), 10, 8.0, 0.75);
            let near = lower(&blur(&plane(sh.hard.iter().copied()), 4.5), 3);
            let bed: Vec<bool> = grown(&inner, 4.0).iter().zip(&sh.solid).map(|(a, b)| *a && *b).collect();
            let n = normals(&inflate(&bed, 17.0).iter().map(|h| h * 0.55).collect::<Plane>(), 1.5);
            let cover = blur(&plane(sh.level.iter().map(|l| *l == 1)), 0.5);
            for p in 0..N * N {
                if cover[p] < 0.004 && part[p] < 0.004 {
                    continue;
                }
                let (d, s) = lit(n[p], [-0.45, -0.8, 1.0], 26.0);
                let sheen = smooth(0.62, 0.18, down(p) + 0.12 * ((p % N) as f32 / N as f32 * 2.0 - 1.0));
                let c = mix(tone(0.0, 1.0, if of.wide > 0.0 { 0.62 } else { 0.56 } + lift * (1.0 - 0.2 * down(p))), tone(12.0, 1.0, if of.wide > 0.0 { 0.38 } else { 0.30 } + fall), down(p))
                    .map(|v| v * (0.55 + 0.6 * d) * (1.0 - 0.55 * near[p]) + s * 0.5 + sheen * 0.13);
                out.over(p, dark(c), cover[p]);
                out.over(p, dark(tone(-14.0, 0.9, 0.80).map(|v| v * (0.62 + 0.5 * d) * (1.0 - 0.45 * near[p]))), part[p]);
            }
            let n = normals(&inflate(&sh.hard, 15.0), 1.0);
            #[allow(clippy::needless_range_loop)] // the index reads several arrays
            for p in 0..N * N {
                if sh.line[p] > 0.0 {
                    let (d, s) = lit(n[p], [-0.5, -0.9, 0.9], 18.0);
                    let mirror = smooth(-0.75, -0.15, n[p][1]) * smooth(0.35, -0.1, n[p][1]);
                    let c = mix(tone(0.0, 0.7, 0.50), tone(0.0, 1.1, 0.90), (0.15 + 0.95 * d).min(1.0)).map(|v| v + s * 0.55 + mirror * 0.12);
                    out.over(p, faint(c), sh.line[p]);
                }
            }
        }
        Material::Glass => {
            let pane = grown(&sh.solid, 6.5);
            let cover = blur(&plane(pane.iter().copied()), 0.6);
            shadow(&mut out, &cover, 10, 9.0, 0.7);
            let edge = distance(&pane);
            let slim = blur(&plane(distance(&sh.hard).iter().map(|d| *d > 2.25 * S)), 0.5);
            let under = lower(&blur(&slim, 3.0), 3);
            let n = normals(&inflate(&pane, 12.0), 1.1);
            for p in 0..N * N {
                if cover[p] < 0.004 {
                    continue;
                }
                let (x, y) = ((p % N) as f32 / (N - 1) as f32, down(p));
                let (_, _) = lit(n[p], [-0.45, -0.9, 0.75], 22.0);
                // light gathers at the far side of thick glass
                let pool = (-(((x - 0.62) / 0.34).powi(2) + ((y - 0.80) / 0.28).powi(2))).exp() * 0.55;
                let rim = (-((edge[p] / S - 2.5) / 1.6).powi(2)).exp();
                let (up, low) = ((-n[p][1] * 0.9 - n[p][0] * 0.35).clamp(0.0, 1.0) * 0.95, (n[p][1] * 0.8 + n[p][0] * 0.3).clamp(0.0, 1.0) * 0.75);
                let band = smooth(0.50, 0.44, y + 0.10 * (x * 3.1).sin()) * smooth(1.5, 8.0, edge[p] / S) * 0.10;
                let (base, glow, back) = (mix(tone(-16.0, 1.0, 0.60), tone(30.0, 1.0, 0.34), (0.75 * y + 0.25 * x).min(1.0)), tone(8.0, 1.15, 0.55), tone(20.0, 1.1, 0.72));
                let c = [0, 1, 2].map(|i| (base[i] + glow[i] * pool + rim * up + back[i] * rim * low + band) * (1.0 - 0.42 * under[p]));
                out.over(p, dark(c), cover[p] * 0.96);
                out.over(p, faint([1.0 - 0.07 * y; 3]), slim[p]);
            }
        }
        Material::Clay => {
            let whole = grown(&sh.solid, 4.0);
            let cover = blur(&plane(whole.iter().copied()), 0.6);
            shadow(&mut out, &cover, 13, 9.0, 0.75);
            let (deep, mid) = (distance(&sh.solid), distance(&sh.hard));
            let rim_of = distance(&whole);
            // only what is drawn well inside is pressed in; the outline is the body's own edge
            let groove = blur(&plane((0..N * N).map(|p| sh.hard[p] && deep[p] > 20.0 * S && mid[p] > 1.5 * S)), 1.5);
            let lift = blur(&part, 3.5);
            let h: Plane = inflate(&whole, 26.0).iter().enumerate().map(|(p, h)| h * 0.85 + (lift[p] * 6.0 - groove[p] * 7.5) * S).collect();
            let n = normals(&h, 1.7);
            for p in 0..N * N {
                if cover[p] < 0.004 {
                    continue;
                }
                let (d, soft) = lit(n[p], [-0.35, -0.75, 1.0], 16.0);
                let (_, hot) = lit(n[p], [-0.25, -1.0, 0.42], 40.0);
                let below = n[p][1].clamp(0.0, 1.0).powf(1.5) * 0.42;
                let (base, bounce) = (mix(tone(-12.0, 1.0, 0.70), tone(16.0, 0.95, 0.52), down(p)), tone(38.0, 1.1, 0.62));
                let c = [0, 1, 2].map(|i| (base[i] * (0.50 + 0.58 * d) + soft * 0.20 + hot * 0.45 + bounce[i] * below) * (1.0 - 0.38 * groove[p]));
                let c = mix(c, tone(-6.0, 0.6, 0.92).map(|v| v * (0.58 + 0.46 * d)), part[p]);
                // clay has no lines of its own: its edge stays light
                let c = if off { mix(dark(c), faint(c), 1.0 - smooth(7.0 * S, 13.0 * S, rim_of[p])) } else { c };
                out.over(p, c, cover[p]);
            }
        }
    }
    let img = image::RgbaImage::from_fn(N as u32, N as u32, |x, y| {
        let p = y as usize * N + x as usize;
        // premultiplied while it is made smaller: no dark fringe
        let v = |i: usize| (out.c[p][i] * out.a[p] * 255.0).round() as u8;
        image::Rgba([v(0), v(1), v(2), (out.a[p] * 255.0).round() as u8])
    });
    let mut img = if px as usize == N { img } else { image::imageops::resize(&img, px, px, image::imageops::FilterType::Triangle) };
    for p in img.pixels_mut() {
        if p[3] > 0 {
            for i in 0..3 {
                p[i] = (p[i] as u32 * 255 / p[3] as u32).min(255) as u8;
            }
        }
    }
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(name: &str) -> &'static str {
        super::super::render::icon_body(name).expect(name)
    }

    #[test]
    fn what_a_stroke_encloses_is_the_body_and_a_ring_in_it_a_part() {
        let at = |s: &Shape, x: f32, y: f32| s.level[((y + 2.0) / 28.0 * N as f32) as usize * N + ((x + 2.0) / 28.0 * N as f32) as usize];
        let camera = shape(&Drawing::of("camera", lines("camera"), false, false)).unwrap();
        assert_eq!((at(&camera, 5.0, 16.0), at(&camera, 12.0, 13.0), at(&camera, 0.0, 0.0)), (1, 2, 0));
        let plus = shape(&Drawing { base: lines("plus"), filled: false, bars: "", wide: 0.0, cut: false }).unwrap();
        assert!(plus.level.iter().all(|l| *l == 0), "nothing enclosed");
        // a bulb is open at its foot: on a key with a state it is closed, so it can be lit or empty
        let bulb = |state| shape(&Drawing::of("lightbulb", lines("lightbulb"), false, state)).unwrap();
        assert_eq!((at(&bulb(false), 12.0, 8.0), at(&bulb(true), 12.0, 8.0)), (0, 1));
        // what is crossed out ends before the bar: outside again between the two
        let off = shape(&Drawing::of("mic-off", lines("mic-off"), false, true)).unwrap();
        assert_eq!((at(&off, 12.0, 12.0), at(&off, 1.0, 20.0)), (1, 0));
    }

    #[test]
    fn distances_are_true() {
        let set: Vec<bool> = (0..N * N).map(|p| ((p % N) as f32 - 80.0).hypot((p / N) as f32 - 90.0) < 40.0).collect();
        let d = distance(&set);
        assert!((d[90 * N + 80] - 40.0).abs() < 1.0 && (d[90 * N + 100] - 20.0).abs() < 1.0 && d[0] == 0.0, "{} {}", d[90 * N + 80], d[90 * N + 100]);
    }

    #[test]
    fn a_stroke_blown_up_is_a_round_tube() {
        let set: Vec<bool> = (0..N * N).map(|p| (p / N).abs_diff(80) <= 8 && (20..148).contains(&(p % N))).collect();
        let h = inflate(&set, 1000.0);
        let top = h[80 * N + 84];
        assert!((7.0..10.5).contains(&top), "{top}");
    }

    /// Every built-in icon in every material, and what one costs:
    /// `HUBDECK_SHEET=<dir> cargo test --release -p hubdeck solid_sheet -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn solid_sheet() {
        let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
        std::fs::create_dir_all(&dir).unwrap();
        for m in [Material::Enamel, Material::Glass, Material::Clay] {
            let mut sheet = image::RgbaImage::from_pixel(16 * 100, 7 * 100, image::Rgba([27, 26, 32, 255]));
            let started = std::time::Instant::now();
            for (i, (name, _)) in super::super::icons::ICONS.iter().enumerate() {
                let color = super::super::house::icon_color((i * 37 % 360) as f32);
                let png = draw(&Drawing::of(name, lines(name), false, false), &color, m, 92, false).unwrap_or_else(|| panic!("{name}"));
                image::imageops::overlay(&mut sheet, &image::load_from_memory(&png).unwrap(), (i % 16 * 100 + 4) as i64, (i / 16 * 100 + 4) as i64);
            }
            println!("{m:?}: {:.1} ms an icon", started.elapsed().as_secs_f64() * 1000.0 / super::super::icons::ICONS.len() as f64);
            sheet.save(dir.join(format!("{m:?}.png"))).unwrap();
        }
    }
}
