//! Mochi 2.0, how it moves and how it is drawn (owner's pick, 2026-12-21, on the condition that it costs no more than
//! the first one). The numbers of its acting are carried over line by line from `private/ab/session61/mochi/mochi.mjs`;
//! the pictures of its body and clothes were rendered there in Blender.
//!
//! How a frame comes to be:
//!   1. [`shown`]: a flat record of numbers ([`Pose`]): where the body is, how it is squashed, what the face does. Mood
//!      first, then music, then the moment, each blended over the one before; and what light, what clothes.
//!   2. [`Painter`]: room, shadow, body, face, clothes, things in the air, straight onto the pixels.
//!
//! As an SVG a frame took 12-23 ms: the room's and the body's big soft gradients, which hardly change. Here the room is
//! drawn once for each mood and the body once for each mood and shape, then only copied; what moves is small.
//!
//! [`Stage`] is what the engine holds: it eases from what was shown last and keeps the step of the music.
//! Everything is in dial pixels. The body stands on y = 196, its middle at x = 120.

use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::Instant;

use resvg::tiny_skia::{Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, Point, RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform};

use super::render::DIAL_PX;

/// How it feels, from its needs, the time of day and the computer (locked = asleep).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mood {
    Happy,
    Hungry,
    Sad,
    Sleepy,
    Asleep,
}

/// A small piece of acting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Act {
    Pet,
    Feed,
    /// It hops the way the dial turned.
    Play,
    Yawn,
    /// The user is back.
    Greet,
    /// Out of its sleep, with a stretch and a yawn.
    Wake,
}

impl Act {
    /// How long it takes.
    pub fn seconds(self) -> f64 {
        match self {
            Act::Pet | Act::Yawn => 2.4,
            Act::Feed => 3.4,
            Act::Play => 1.3,
            Act::Greet => 3.0,
            Act::Wake => 2.2,
        }
    }
}

/// What it wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wear {
    Santa,
    Scarf,
    Crown,
    Wreath,
    Straw,
    Acorn,
    Witch,
    /// While it dances, instead of the others.
    Headphones,
}

const WEARS: [Wear; 8] = [Wear::Santa, Wear::Scarf, Wear::Crown, Wear::Wreath, Wear::Straw, Wear::Acorn, Wear::Witch, Wear::Headphones];

impl Wear {
    /// Where it holds on (y on the body at rest), how much of the squash it takes (across, down), how loosely it sits.
    fn fit(self) -> (f64, f64, f64, f64) {
        match self {
            Wear::Santa => (104.0, 0.85, 0.35, 1.0),
            Wear::Crown => (98.0, 0.7, 0.25, 0.5),
            Wear::Wreath => (106.0, 0.9, 0.5, 0.35),
            Wear::Straw => (138.0, 1.0, 0.95, 0.12),
            Wear::Acorn => (112.0, 0.9, 0.6, 0.3),
            Wear::Witch => (98.0, 0.7, 0.35, 0.8),
            Wear::Scarf => (178.0, 1.0, 0.75, 0.12),
            Wear::Headphones => (140.0, 0.55, 0.95, 0.1),
        }
    }
}

/// What it wears on its own: month 1..=12, day 1..=31.
pub fn outfit_for(month: u32, day: u32) -> Wear {
    match (month, day) {
        (12, 31) | (1, ..=6) => Wear::Crown,
        (12, _) => Wear::Santa,
        (1 | 2, _) => Wear::Scarf,
        (3..=5, _) => Wear::Wreath,
        (6..=8, _) => Wear::Straw,
        (10, 20..) => Wear::Witch,
        _ => Wear::Acorn,
    }
}

/// What the outfit param means on a day: `auto` (and nothing set) goes by the date, `none` is nothing.
pub fn outfit_of(value: &str, month: u32, day: u32) -> Option<Wear> {
    match value {
        "none" => None,
        "santa" => Some(Wear::Santa),
        "scarf" => Some(Wear::Scarf),
        "crown" => Some(Wear::Crown),
        "wreath" => Some(Wear::Wreath),
        "straw" => Some(Wear::Straw),
        "acorn" => Some(Wear::Acorn),
        "witch" => Some(Wear::Witch),
        "headphones" => Some(Wear::Headphones),
        _ => Some(outfit_for(month, day)),
    }
}

// ---------------------------------------------------------------- the pictures

/// A picture rendered in Blender, at two pixels to one of the dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Body(Shape),
    Wear(Wear),
    /// With so many bites taken.
    Cookie(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    Rest,
    Squash,
    Stretch,
    Asleep,
}

impl Part {
    /// The file (lossless WebP) and where its corner is on the dial.
    fn file(self) -> (&'static [u8], f64, f64) {
        macro_rules! webp {
            ($n:literal) => {
                include_bytes!(concat!("../../assets/mochi/", $n, ".webp")).as_slice()
            };
        }
        match self {
            Part::Body(Shape::Rest) => (webp!("body"), 54.0, 75.0),
            Part::Body(Shape::Squash) => (webp!("squash"), 40.0, 103.0),
            Part::Body(Shape::Stretch) => (webp!("stretch"), 61.0, 51.0),
            Part::Body(Shape::Asleep) => (webp!("asleep"), 44.0, 95.0),
            Part::Wear(Wear::Santa) => (webp!("santa"), 63.0, 32.0),
            Part::Wear(Wear::Scarf) => (webp!("scarf"), 44.0, 145.0),
            Part::Wear(Wear::Crown) => (webp!("crown"), 78.0, 55.0),
            Part::Wear(Wear::Wreath) => (webp!("wreath"), 54.0, 75.0),
            Part::Wear(Wear::Straw) => (webp!("straw"), 52.0, 53.0),
            Part::Wear(Wear::Acorn) => (webp!("acorn"), 51.0, 36.0),
            Part::Wear(Wear::Witch) => (webp!("witch"), 49.0, 28.0),
            Part::Wear(Wear::Headphones) => (webp!("headphones"), 33.0, 62.0),
            Part::Cookie(0) => (webp!("cookie0"), 97.0, 96.0),
            Part::Cookie(1) => (webp!("cookie1"), 97.0, 96.0),
            Part::Cookie(_) => (webp!("cookie2"), 106.0, 96.0),
        }
    }
}

/// The middle of the whole cookie in its picture's place, the point a bitten one turns about, too.
const COOKIE: (f64, f64) = (120.25, 119.0);

/// A body's left and right edge, from crown to foot at the same 25 steps of height, so that two shapes can be mixed.
struct Outline {
    top: f64,
    left: [f64; 25],
    right: [f64; 25],
}

/// The ground it stands on.
const FOOT: f64 = 196.0;

static REST_EDGE: Outline = Outline {
    top: 75.5,
    left: [113.0, 109.5, 102.0, 94.5, 88.0, 81.0, 76.0, 71.0, 67.5, 64.0, 61.5, 59.5, 58.0, 56.5, 55.5, 55.0, 55.0, 55.5, 57.0, 59.5, 64.5, 72.5, 84.0, 98.0, 107.0],
    right: [127.0, 130.5, 138.0, 145.0, 152.0, 158.5, 164.0, 169.0, 173.0, 176.0, 179.0, 181.0, 182.5, 184.0, 185.0, 185.5, 186.0, 185.0, 184.0, 181.5, 176.5, 168.0, 156.0, 141.0, 132.0],
};
static SQUASH_EDGE: Outline = Outline {
    top: 104.0,
    left: [111.0, 106.5, 101.0, 93.5, 86.5, 79.0, 72.5, 66.5, 61.0, 56.5, 52.0, 48.0, 45.0, 43.0, 41.5, 41.0, 41.5, 43.0, 45.5, 50.5, 58.5, 68.5, 82.5, 94.5, 104.5],
    right: [128.5, 133.0, 138.5, 146.0, 153.5, 161.0, 167.5, 173.5, 179.0, 183.5, 188.0, 192.0, 195.5, 197.5, 199.5, 200.0, 199.5, 198.5, 195.5, 190.5, 182.0, 171.5, 156.5, 144.0, 133.5],
};
static STRETCH_EDGE: Outline = Outline {
    top: 51.0,
    left: [115.5, 112.0, 104.0, 97.5, 91.5, 86.0, 81.5, 77.5, 74.5, 72.0, 70.0, 68.0, 66.5, 65.0, 63.5, 62.5, 62.0, 61.5, 62.0, 63.5, 67.0, 73.0, 83.0, 99.0, 107.5],
    right: [124.5, 128.0, 136.0, 142.5, 148.5, 154.0, 158.5, 162.5, 165.5, 168.0, 170.5, 172.5, 174.0, 175.5, 177.0, 178.0, 179.0, 179.0, 178.5, 177.5, 174.0, 168.0, 157.5, 140.5, 131.5],
};
static ASLEEP_EDGE: Outline = Outline {
    top: 95.5,
    left: [115.0, 109.5, 103.5, 94.5, 89.0, 82.0, 76.5, 71.0, 66.0, 62.0, 58.0, 54.5, 51.5, 49.0, 46.5, 45.0, 44.5, 45.0, 46.5, 50.0, 58.0, 66.5, 83.0, 94.5, 105.0],
    right: [124.5, 130.0, 136.5, 145.0, 150.5, 158.0, 163.5, 169.0, 174.0, 178.5, 182.0, 185.5, 189.0, 192.0, 194.0, 195.5, 196.5, 196.0, 194.5, 191.0, 183.0, 174.0, 156.5, 144.0, 133.5],
};

/// How big a shape is at rest: width, height and where its middle is.
#[derive(Clone, Copy)]
struct Size {
    w: f64,
    h: f64,
    mid: f64,
}

impl Shape {
    fn edge(self) -> &'static Outline {
        match self {
            Shape::Rest => &REST_EDGE,
            Shape::Squash => &SQUASH_EDGE,
            Shape::Stretch => &STRETCH_EDGE,
            Shape::Asleep => &ASLEEP_EDGE,
        }
    }

    fn size(self) -> Size {
        let o = self.edge();
        let (l, r) = (o.left.iter().copied().fold(f64::MAX, f64::min), o.right.iter().copied().fold(f64::MIN, f64::max));
        Size { w: r - l, h: FOOT - o.top, mid: (l + r) / 2.0 }
    }
}

// ---------------------------------------------------------------- small mathematics

fn lerp(a: f64, b: f64, w: f64) -> f64 {
    a + (b - a) * w
}
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
fn fall(a: f64, b: f64, x: f64) -> f64 {
    1.0 - smooth(a, b, x)
}
/// Up from a to b, down from c to d.
fn hill(a: f64, b: f64, c: f64, d: f64, x: f64) -> f64 {
    smooth(a, b, x) * fall(c, d, x)
}
/// A throw.
fn arc(a: f64, b: f64, x: f64) -> f64 {
    let u = (x - a) / (b - a);
    if u <= 0.0 || u >= 1.0 { 0.0 } else { 4.0 * u * (1.0 - u) }
}
/// Jelly after a knock.
fn ring(x: f64, f: f64, d: f64) -> f64 {
    if x <= 0.0 { 0.0 } else { (-d * x).exp() * (TAU * f * x).sin() }
}
fn hash(i: usize) -> f64 {
    let x = (i as f64 * 127.1 + 11.7).sin() * 43758.5453;
    x - x.floor()
}
/// Keys (time, value): holds each value, then moves to the next one in `d` seconds, a little past it and back.
fn track(u: f64, keys: &[(f64, f64)], d: f64) -> f64 {
    let mut v = keys[0].1;
    for &(at, to) in &keys[1..] {
        let x = (u - at) / d;
        if x <= 0.0 {
            break;
        }
        let (c, k) = (x.min(1.0), 1.4);
        v = lerp(v, to, 1.0 + (k + 1.0) * (c - 1.0).powi(3) + k * (c - 1.0).powi(2));
    }
    v
}
fn blink(u: f64, at: f64) -> f64 {
    hill(at, at + 0.07, at + 0.11, at + 0.24, u)
}

// ---------------------------------------------------------------- the pose

macro_rules! pose {
    ($($(#[$doc:meta])* $f:ident: $v:expr,)*) => {
        /// The body and the face in numbers.
        #[derive(Debug, Clone, Copy, PartialEq)]
        struct Pose { $($(#[$doc])* $f: f64,)* }
        const REST: Pose = Pose { $($f: $v,)* };
        impl Pose {
            /// Towards `b` by `w`.
            fn mix(&mut self, b: &Pose, w: f64) { $(self.$f = lerp(self.$f, b.$f, w);)* }
        }
    };
}
pose! {
    /// Scale about its foot.
    sx: 1.0,
    sy: 1.0,
    /// Pixels at the crown; degrees.
    lean: 0.0,
    rot: 0.0,
    x: 0.0,
    y: 0.0,
    /// 0 the waking body, 1 the slumped, moonlit one.
    sleep: 0.0,
    /// The face travels round the body: radians, pixels down.
    turn: 0.0,
    nod: 0.0,
    /// The eyes' size; upper lid down, lower lid up (0..1); the wink of one eye; the sad slant.
    eye: 1.0,
    up: 0.0,
    lo: 0.0,
    wink: 0.0,
    tilt: 0.0,
    /// More light in the eyes.
    wet: 0.0,
    brow: 0.0,
    brow_t: 0.0,
    brow_y: 0.0,
    /// The mouth: half width, corners up, middle, arcs, wave, open, down.
    mw: 7.6,
    mc: 2.2,
    mm: -1.4,
    md: 4.6,
    ms: 0.0,
    mo: 0.0,
    my: 0.0,
    blush: 0.55,
    puff_l: 0.0,
    puff_r: 0.0,
    /// 0 the light of the mood, 1 the happy light.
    warm: 0.0,
}

/// Moves some of a pose's numbers towards a target by `w`.
macro_rules! to {
    ($p:ident, $w:expr; $($f:ident: $v:expr),+ $(,)?) => {{
        let w: f64 = $w;
        if w > 0.0 {
            let w = w.min(1.0);
            $($p.$f = lerp($p.$f, $v, w);)+
        }
    }};
}

#[derive(Clone, Copy)]
struct Mouth {
    mw: f64,
    mc: f64,
    mm: f64,
    md: f64,
    ms: f64,
    mo: f64,
}
const CAT: Mouth = Mouth { mw: 7.6, mc: 2.2, mm: -1.4, md: 4.6, ms: 0.0, mo: 0.0 };
const SMILE: Mouth = Mouth { mw: 7.5, mc: 2.6, mm: 2.6, md: 2.8, ms: 0.0, mo: 0.0 };
const LAUGH: Mouth = Mouth { mw: 9.2, mc: 3.0, mm: -0.6, md: 1.6, ms: 0.0, mo: 10.0 };
const ROUND: Mouth = Mouth { mw: 4.6, mc: -0.5, mm: -4.4, md: -4.6, ms: 0.0, mo: 6.5 };
const WAVE: Mouth = Mouth { mw: 7.4, mc: 0.0, mm: 0.0, md: 0.0, ms: 4.6, mo: 0.0 };
const FROWN: Mouth = Mouth { mw: 7.4, mc: -2.2, mm: -1.9, md: -2.0, ms: 0.0, mo: 0.0 };

impl Pose {
    /// Squash (+) or stretch (-), keeping its volume.
    fn press(&mut self, q: f64) {
        self.sy *= 1.0 - q;
        self.sx *= 1.0 + q * 0.72;
    }
    fn mouth(&mut self, m: Mouth, w: f64) {
        to!(self, w; mw: m.mw, mc: m.mc, mm: m.mm, md: m.md, ms: m.ms, mo: m.mo);
    }
    /// Eyes shut from below, as in a real smile.
    fn joy(&mut self, w: f64) {
        to!(self, w; up: 0.0, lo: 1.0, brow: 0.0, tilt: 0.0);
    }
    fn shut(&mut self, w: f64) {
        to!(self, w; up: 1.0, lo: 0.0);
    }
    fn blush_to(&mut self, v: f64, w: f64) {
        to!(self, w; blush: v);
    }
    fn blinks(&mut self, u: f64, at: &[f64]) {
        for &a in at {
            self.up = self.up.max(blink(u, a));
        }
    }
}

/// Seconds of the kept loop at rest; every mood is a loop of exactly this long.
pub const LOOP: f64 = 16.8;

fn happy(p: &mut Pose, u: f64, look: f64) {
    let b = (TAU * u / 4.2 - 0.6 * (TAU * u / 4.2).sin()).sin(); // in quickly, out slowly
    p.press(-0.016 * b);
    let g = track(u, &[(0.0, 0.0), (1.6, -0.75), (3.3, 0.8), (4.6, 0.0), (8.1, 0.0), (12.6, 0.35), (13.3, 0.0)], 0.26);
    p.turn += 0.20 * g + 0.24 * look;
    p.lean += 3.4 * track(u, &[(0.0, 0.0), (1.72, -1.0), (3.42, 1.0), (4.72, 0.0)], 0.5) + 3.0 * look;
    p.nod += track(u, &[(0.0, 0.0), (1.6, 1.5), (3.3, -2.5), (4.6, 0.0)], 0.26);
    p.blinks(u, &[1.56, 3.27, 5.7, 5.98, 9.7, 12.55, 16.2]);
    // a wiggle: gathers itself, shakes three times, settles
    let w = u - 6.5;
    p.press(0.07 * hill(0.0, 0.16, 0.2, 0.36, w) - 0.03 * hill(0.24, 0.4, 0.8, 1.1, w));
    p.lean += 9.0 * hill(0.18, 0.34, 0.7, 1.35, w) * (TAU * 2.7 * (w - 0.18)).sin();
    let j = hill(0.14, 0.24, 1.0, 1.16, w);
    p.joy(j);
    p.blush_to(0.9, j);
    // a look at you: comes closer, eyes wide
    let v = hill(8.1, 8.4, 9.5, 9.95, u);
    p.press(0.05 * hill(8.0, 8.12, 8.16, 8.3, u) - 0.035 * v);
    p.eye += 0.09 * v;
    p.rot += 3.2 * v;
    p.nod -= 1.5 * v;
    p.blush += 0.2 * v;
    p.mouth(SMILE, v);
    // a tiny yawn
    let y = hill(10.4, 10.85, 11.35, 11.6, u);
    p.press(-0.05 * y + 0.05 * hill(11.35, 11.6, 11.7, 12.2, u));
    p.shut(hill(10.4, 10.6, 11.6, 11.85, u));
    p.mouth(Mouth { mw: 4.4, mo: 8.0, ..ROUND }, y);
    // hums to itself and sways
    let h = hill(13.4, 13.9, 15.4, 16.1, u);
    p.lean += 7.0 * h * (TAU * (u - 13.4) / 1.35).sin();
    p.rot += 1.6 * h * (TAU * (u - 13.4) / 1.35 - 0.5).sin();
    p.press(0.02 * h * (2.0 * TAU * (u - 13.4) / 1.35).cos());
    let j = hill(13.4, 13.6, 15.7, 15.9, u);
    p.joy(j);
    p.blush_to(0.8, j);
}

fn hungry(p: &mut Pose, u: f64, look: f64) {
    let c = u.rem_euclid(8.4);
    p.press(0.025 - 0.014 * (TAU * u / 4.2).sin());
    p.mouth(WAVE, 1.0);
    to!(p, 1.0; brow: 1.0, brow_t: 0.55, wet: 1.0, blush: 0.45);
    p.eye = 1.08;
    // up to the thought of a cookie, back to you, and again
    let g = track(c, &[(0.0, 0.0), (0.7, 1.0), (3.0, 0.0), (5.6, 1.0), (7.4, 0.0)], 0.28);
    p.turn += 0.22 * g + 0.2 * look;
    p.nod += -4.0 * g;
    p.lean += 3.0 * g;
    p.brow_y = -1.5 * (1.0 - g);
    p.blinks(c, &[0.66, 2.96, 5.0, 7.36]);
    // the stomach: two small rumbles go through it
    let r = hill(3.7, 3.8, 4.1, 4.3, c) + 0.7 * hill(4.45, 4.5, 4.7, 4.9, c);
    p.x += 1.1 * r * (TAU * 8.0 * c).sin();
    p.press(0.045 * r);
    p.nod += 2.5 * r;
    p.ms += 1.6 * r * (TAU * 5.0 * c).sin();
    to!(p, r; up: 0.18);
}

fn sad(p: &mut Pose, u: f64, look: f64) {
    let c = u.rem_euclid(8.4);
    p.press(0.075 - 0.01 * (TAU * u / 4.2).sin());
    p.mouth(FROWN, 1.0);
    to!(p, 1.0; brow: 1.0, brow_t: 0.95, tilt: 0.85, up: 0.2, wet: 1.0, blush: 0.35);
    let g = track(c, &[(0.0, 0.0), (2.6, 1.0), (5.4, 0.0)], 0.5); // looks down, then up at you, hoping
    p.turn += -0.10 * (1.0 - g) + 0.14 * look;
    p.nod += 4.0 - 5.0 * g;
    p.lean += -5.0 + 3.0 * g;
    p.eye = 1.02 + 0.05 * g;
    p.brow_y = -1.2 * g;
    // a sigh
    p.press(-0.05 * hill(5.7, 6.4, 6.6, 7.6, c));
    p.mo = 1.2 * hill(6.5, 6.7, 7.1, 7.5, c);
    p.nod += 1.5 * hill(6.6, 7.4, 7.8, 8.3, c);
    p.mm += 0.5 * (TAU * 3.0 * c).sin() * hill(3.4, 3.7, 4.6, 5.0, c);
    p.blinks(c, &[2.5, 5.3, 7.9]);
}

fn sleepy(p: &mut Pose, u: f64, look: f64) {
    let c = u.rem_euclid(8.4); // sinks, nods off, starts, sinks again
    let (n, st) = (smooth(0.8, 5.2, c) * fall(5.3, 5.5, c), c - 5.3);
    p.press(0.03 - 0.014 * (TAU * u / 4.2).sin() + 0.075 * n);
    p.lean += 11.0 * n;
    p.rot += 3.5 * n;
    p.nod += 7.0 * n;
    p.turn += 0.1 * n + 0.16 * look;
    p.press(-0.07 * hill(0.0, 0.12, 0.14, 0.5, st) - 0.05 * ring(st, 2.6, 5.0));
    p.y -= 3.0 * arc(0.03, 0.22, st);
    p.up = (lerp(0.5, 1.0, smooth(1.2, 5.0, c)) + 0.04 * (TAU * c / 2.1).sin()).clamp(0.0, 1.0);
    if st > 0.0 {
        p.up = lerp(1.0, 0.12, smooth(0.0, 0.12, st));
    }
    if st > 0.7 {
        p.up = lerp(0.12, 0.5, smooth(0.7, 2.6, st));
    }
    p.blinks(c, &[6.5, 7.3]);
    p.mouth(SMILE, 1.0);
    to!(p, 1.0; blush: 0.5, tilt: 0.5, brow: 0.7, brow_t: 0.6, brow_y: -1.0 - 2.5 * n, mw: 5.4, mc: 1.4, mo: 2.6 * n);
}

fn asleep(p: &mut Pose, u: f64) {
    let c = u.rem_euclid(5.6) / 5.6;
    let b = if c < 0.42 { smooth(0.0, 0.42, c) } else { fall(0.46, 1.0, c) };
    p.sleep = 1.0;
    p.press(0.02 - 0.055 * b);
    p.nod += 1.5 - 2.0 * b;
    p.up = 1.0;
    p.blush = 0.5;
    p.lean += 2.0 * b;
    p.mouth(Mouth { mw: 3.5, mc: 0.0, mm: -2.6, md: -2.6, ms: 0.0, mo: 3.4 + 1.6 * (1.0 - b) }, 1.0);
    p.my = 1.0;
}

// ---- music: a pattern of 16 steps, four to a move (bop; side step; roll; jump, crouch, spin, ta-da). Every step
// lands exactly on a beat; in most songs on every second one ([`STEP`]).

const STEP_X: [f64; 16] = [0.0, 0.0, 0.0, 0.0, -9.0, 9.0, -9.0, 9.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
const STEP_LEAN: [f64; 16] = [-10.0, 10.0, -10.0, 10.0, -10.0, 10.0, -10.0, 10.0, -5.0, 5.0, -5.0, 5.0, 0.0, 0.0, 0.0, 0.0];
/// How high it goes after this beat.
const STEP_HOP: [f64; 16] = [9.0, 9.0, 9.0, 11.0, 15.0, 15.0, 15.0, 9.0, 2.0, 2.0, 2.0, 4.0, 27.0, 6.0, 17.0, 6.0];
/// How hard this beat lands.
const STEP_HIT: [f64; 16] = [1.0, 1.0, 1.0, 1.0, 0.8, 0.8, 0.8, 0.8, 0.6, 0.6, 0.6, 0.9, 1.1, 1.35, 1.0, 1.2];

/// The music it dances to now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Music {
    /// Steps since the dance began.
    pub pos: f64,
    /// Seconds from step to step.
    pub period: f64,
    /// The sound in sixteen bands from the bass up, 0..1.
    pub bands: [f32; 16],
}

impl Music {
    /// The step of the pattern (0..16) and how far into it, `back` seconds ago.
    fn at(&self, back: f64) -> (usize, f64) {
        let pos = self.pos - back / self.period;
        let k = (pos + 1e-6).floor();
        (k.rem_euclid(16.0) as usize, (pos - k).clamp(0.0, 1.0))
    }
    fn bass(&self) -> f64 {
        (self.bands[..4].iter().map(|b| f64::from(*b)).sum::<f64>() / 4.0).clamp(0.0, 1.0)
    }
}

fn dance(p: &mut Pose, m: &Music, back: f64) {
    let (k, f) = m.at(back);
    // a hop takes as long as a hop does; in a longer step it stands until then, gathering itself on the beat between
    let hop = m.period.min(HOP);
    let (stands, since) = (1.0 - hop / m.period, f * m.period / 0.5);
    let whole = f;
    let f = ((f - stands) / (1.0 - stands)).clamp(0.0, 1.0);
    let (n, amp, quick) = ((k + 1) % 16, 0.72 + 0.6 * m.bass(), (hop / 0.5).clamp(0.62, 1.15));
    let (go, air, land) = (smooth(0.1, 0.92, f), arc(0.12, 0.96, f), ((f - 0.86) / 0.14).clamp(0.0, 1.0));
    let hit = lerp(STEP_HIT[k] * (-6.5 * since).exp() * (5.0 * since).cos(), STEP_HIT[n], land * land);
    *p = Pose { blush: 0.75, warm: 0.75, ..REST };
    let gather = smooth(0.05, 0.3, stands) * hill(stands - 0.2, stands, stands + 0.02, stands + 0.14, whole);
    p.press(0.075 * amp * gather);
    p.nod += 2.4 * amp * gather;
    p.press(amp * (0.15 * hit - (0.05 + 0.004 * STEP_HOP[k]) * air * quick));
    p.y -= STEP_HOP[k] * air * amp * quick;
    p.x += lerp(STEP_X[k], STEP_X[n], go) * lerp(0.7, 1.0, amp);
    p.lean += lerp(STEP_LEAN[k], STEP_LEAN[n], go) * amp;
    p.rot += (lerp(STEP_X[k], STEP_X[n], go) * 0.45) * amp;
    p.nod += 3.5 * hit * amp;
    match k / 4 {
        0 => p.mouth(LAUGH, 0.35 + 0.3 * hit),
        1 => {
            p.turn += 0.018 * lerp(STEP_X[k], STEP_X[n], go);
            p.mouth(LAUGH, 0.8);
        }
        2 => {
            let q = k as f64 - 8.0 + whole;
            let a = PI * q;
            p.lean += 13.0 * amp * a.sin() * smooth(0.0, 0.3, q) * fall(3.5, 4.0, q);
            p.press(0.05 * amp * (2.0 * TAU * whole).cos());
            p.rot += 3.0 * (a - 0.6).sin();
            p.joy(hill(0.0, 0.3, 3.6, 3.9, q));
        }
        _ => {
            p.mouth(LAUGH, if k == 13 { 0.4 } else { 1.0 });
            match k {
                12 => p.eye += 0.12 * air,
                14 => p.turn += TAU * smooth(0.06, 0.94, f),
                15 => p.joy(hill(0.0, 0.12, 0.8, 0.98, whole)),
                _ => {}
            }
        }
    }
    if k < 12 && k % 8 == 3 {
        p.up = p.up.max(hill(0.3, 0.45, 0.5, 0.75, whole));
    }
}

// ---- moments: `a` = seconds since it began

/// When the teeth meet.
const BITE: [f64; 3] = [0.86, 1.3, 1.78];

fn pet(p: &mut Pose, a: f64) {
    let (on, rub) = (hill(0.14, 0.34, 1.75, 2.1, a), hill(0.35, 0.6, 1.5, 1.8, a));
    p.press(-0.05 * hill(0.0, 0.1, 0.12, 0.24, a)); // rises to meet the hand,
    p.press(0.17 * hill(0.14, 0.36, 1.55, 1.8, a) + 0.05 * ring(a - 0.3, 2.4, 4.0)); // melts under it,
    p.lean += 9.0 * rub * (TAU * 1.55 * (a - 0.35)).sin();
    p.nod += 3.0 * on + 1.5 * rub * (TAU * 3.1 * (a - 0.35)).cos();
    p.turn += 0.12 * rub * (TAU * 1.55 * (a - 0.42)).sin();
    p.press(-0.11 * ring(a - 1.72, 2.1, 4.4)); // and springs back
    to!(p, hill(0.0, 0.06, 0.12, 0.2, a); eye: 1.08, nod: -4.0, up: 0.0, lo: 0.0, brow: 0.0, tilt: 0.0);
    let j = hill(0.14, 0.26, 1.95, 2.25, a);
    p.joy(j);
    to!(p, j; blush: 1.15, warm: 1.0);
    p.mouth(Mouth { mo: 5.5, mw: 7.6, ..LAUGH }, hill(0.3, 0.45, 1.7, 2.1, a));
}

fn feed(p: &mut Pose, a: f64) {
    p.mix(&Pose { warm: 1.0, ..REST }, hill(0.0, 0.15, 3.0, 3.4, a));
    let see = hill(0.02, 0.2, 0.6, 0.75, a);
    p.eye += 0.14 * see;
    p.turn += 0.3 * hill(0.02, 0.22, 1.95, 2.15, a);
    p.nod += 3.0 * hill(0.3, 0.5, 1.9, 2.1, a);
    p.press(-0.07 * hill(0.02, 0.2, 0.4, 0.6, a) + 0.05 * ring(a - 0.16, 2.8, 5.0));
    p.mouth(ROUND, see);
    for b in BITE {
        // back, wide open, snap
        let x = a - b;
        let snap = hill(-0.15, 0.0, 0.05, 0.3, x);
        p.lean += -6.0 * hill(-0.3, -0.2, -0.16, -0.06, x) + 13.0 * snap;
        p.x += 5.0 * snap;
        p.press(-0.06 * hill(-0.3, -0.1, -0.06, 0.0, x) + 0.11 * hill(-0.05, 0.03, 0.05, 0.24, x));
        let w = hill(-0.26, -0.1, -0.03, 0.03, x);
        p.mouth(Mouth { mw: 8.6, mo: 13.0, ..LAUGH }, w);
        to!(p, w; my: -1.5);
        to!(p, hill(-0.03, 0.03, 0.12, 0.28, x); lo: 0.55);
    }
    let ate = smooth(BITE[0], BITE[0] + 0.1, a);
    let full = ate * lerp(0.55, 1.0, smooth(BITE[1], BITE[2] + 0.1, a)) * fall(2.52, 2.66, a);
    let ch = (TAU * 3.3 * a).sin();
    let chew = hill(0.98, 1.02, 1.1, 1.16, a).max(hill(1.42, 1.46, 1.54, 1.6, a)).max(hill(1.9, 1.96, 2.42, 2.5, a));
    p.puff_l = full * (0.75 + 0.35 * ch * chew);
    p.puff_r = full * (0.75 - 0.35 * ch * chew);
    p.press(0.022 * chew * ch);
    p.nod += 1.2 * chew * ch;
    p.mouth(Mouth { mw: 4.4 + 1.2 * ch, mc: 0.6, mm: 1.0, md: 1.4 + ch, ms: 1.2 * ch, mo: 0.0 }, chew.max(hill(1.9, 1.95, 2.5, 2.6, a)));
    p.blush += 0.35 * full;
    // the swallow goes down through it, then: happy
    p.press(-0.10 * hill(2.42, 2.54, 2.56, 2.66, a) + 0.12 * hill(2.58, 2.68, 2.7, 2.84, a) - 0.09 * ring(a - 2.76, 2.6, 5.0));
    p.nod += -4.0 * hill(2.42, 2.54, 2.58, 2.7, a);
    p.shut(hill(2.4, 2.5, 2.58, 2.68, a));
    let j = hill(2.66, 2.76, 3.1, 3.3, a);
    p.joy(j);
    p.blush_to(1.1, j);
    p.mouth(Mouth { mo: 7.0, ..LAUGH }, hill(2.7, 2.8, 3.05, 3.3, a));
    p.y -= 5.0 * arc(2.78, 3.0, a);
}

fn play(p: &mut Pose, a: f64, dir: f64) {
    let (d, v) = (if dir < 0.0 { -1.0 } else { 1.0 }, dir.abs().clamp(0.6, 3.0));
    let high = 15.0 + 6.0 * v;
    let out = track(a, &[(0.0, 0.0), (0.12, 1.0), (0.6, 0.25), (0.96, 0.0)], 0.34);
    // gathers, leaning away
    p.press(0.15 * hill(-0.02, 0.07, 0.08, 0.16, a));
    p.lean -= 7.0 * d * hill(-0.02, 0.07, 0.09, 0.2, a);
    p.x += d * (15.0 + 3.0 * v) * out;
    p.y -= high * arc(0.11, 0.5, a) + 0.4 * high * arc(0.6, 0.86, a);
    p.press(-0.13 * hill(0.1, 0.17, 0.22, 0.42, a));
    p.rot += d * (11.0 + 2.0 * v) * arc(0.1, 0.5, a) - d * 6.0 * arc(0.58, 0.88, a);
    p.press(0.19 * hill(0.47, 0.51, 0.53, 0.62, a) + 0.10 * hill(0.84, 0.88, 0.9, 1.0, a) - 0.07 * ring(a - 0.9, 2.9, 6.0));
    p.lean += d * 7.0 * ring(a - 0.5, 2.2, 5.0);
    p.turn += if v > 2.2 { d * TAU * smooth(0.12, 0.5, a) } else { d * 0.3 * hill(0.02, 0.14, 0.5, 0.8, a) };
    let w = hill(0.0, 0.08, 1.05, 1.3, a);
    to!(p, w; up: 0.0, lo: 0.0, brow: 0.0, tilt: 0.0, eye: 1.08, blush: 0.85, warm: 1.0);
    p.mouth(LAUGH, w * (0.7 + 0.3 * arc(0.1, 0.5, a)));
    to!(p, hill(0.47, 0.51, 0.58, 0.68, a); lo: 0.95);
}

fn yawn(p: &mut Pose, a: f64) {
    let (y, w) = (hill(0.2, 0.85, 1.35, 1.6, a), hill(0.0, 0.2, 1.9, 2.4, a));
    p.press(0.05 * hill(0.0, 0.15, 0.2, 0.4, a) - 0.12 * hill(0.25, 0.95, 1.35, 1.55, a) + 0.09 * hill(1.42, 1.62, 1.7, 2.2, a) + 0.03 * ring(a - 1.6, 1.9, 4.0));
    p.lean += -5.0 * y + 0.7 * y * (TAU * 7.0 * a).sin();
    p.nod += -6.0 * y + 3.0 * hill(1.45, 1.65, 1.8, 2.3, a);
    p.shut(hill(0.15, 0.45, 1.8, 2.15, a));
    p.mouth(Mouth { mw: 7.4, mc: -1.0, mm: -7.0, md: -7.0, ms: 0.0, mo: 13.0 }, y);
    to!(p, y; brow: 0.8, brow_t: 0.4, brow_y: -3.0);
    p.wet += w;
    p.blush_to(0.7, w);
}

fn greet(p: &mut Pose, a: f64) {
    p.mix(&Pose { warm: 1.0, ..REST }, hill(0.0, 0.12, 2.7, 3.0, a));
    // there you are! a start,
    p.press(-0.09 * hill(0.04, 0.14, 0.2, 0.4, a) + 0.04 * ring(a - 0.1, 3.0, 6.0));
    p.eye += 0.17 * hill(0.02, 0.12, 0.42, 0.56, a);
    p.mouth(ROUND, hill(0.03, 0.12, 0.34, 0.46, a));
    p.y -= 3.0 * arc(0.06, 0.24, a);
    // down, and up with all it has; again, lower
    p.press(0.21 * hill(0.36, 0.54, 0.57, 0.65, a));
    p.press(-0.17 * hill(0.58, 0.67, 0.74, 0.92, a));
    p.y -= 33.0 * arc(0.6, 1.08, a) + 16.0 * arc(1.18, 1.5, a);
    p.press(0.23 * hill(1.05, 1.09, 1.11, 1.2, a) - 0.09 * arc(1.18, 1.46, a) + 0.14 * hill(1.47, 1.51, 1.53, 1.64, a));
    p.rot += -7.0 * arc(0.62, 1.08, a) + 7.0 * arc(1.18, 1.5, a);
    // waves with its whole body
    let w = hill(1.55, 1.75, 2.25, 2.65, a);
    p.lean += 17.0 * w * (TAU * 1.95 * (a - 1.55)).sin();
    p.rot += 5.0 * w * (TAU * 1.95 * (a - 1.62)).sin();
    p.press(0.04 * w * (TAU * 3.9 * (a - 1.55)).cos());
    p.turn += 0.1 * w * (TAU * 1.95 * (a - 1.5)).sin();
    p.press(-0.05 * ring(a - 2.5, 2.0, 5.0));
    p.mouth(Mouth { mo: 11.0, ..LAUGH }, hill(0.55, 0.65, 2.4, 2.8, a));
    p.joy(hill(0.7, 0.78, 1.02, 1.1, a).max(hill(1.6, 1.7, 2.45, 2.6, a)));
    p.blush_to(1.05, hill(0.4, 0.7, 2.4, 2.9, a));
}

fn wake(p: &mut Pose, a: f64) {
    let awake = *p;
    *p = REST;
    asleep(p, 0.0);
    p.mix(&awake, smooth(0.3, 0.62, a));
    p.press(0.05 * hill(0.2, 0.42, 0.5, 0.66, a) - 0.17 * hill(0.55, 0.85, 1.1, 1.28, a) + 0.1 * hill(1.18, 1.32, 1.36, 1.55, a) - 0.05 * ring(a - 1.4, 2.6, 5.0));
    p.up = lerp(1.0, 0.62, hill(0.12, 0.2, 0.3, 0.4, a)) * fall(1.2, 1.34, a) + p.up * smooth(1.34, 1.5, a);
    p.lo = 0.0;
    p.wink = 0.38 * hill(0.12, 0.2, 0.3, 0.4, a);
    p.lean += 0.8 * (TAU * 8.0 * a).sin() * hill(0.7, 0.85, 1.05, 1.15, a);
    p.lean += 9.0 * hill(1.35, 1.45, 1.6, 1.95, a) * (TAU * 3.6 * (a - 1.35)).sin();
    p.blinks(a, &[1.62]);
    p.mouth(Mouth { mo: 4.0, ..CAT }, hill(0.6, 0.8, 1.15, 1.3, a));
}

/// What decides a frame.
#[derive(Debug, Clone, Copy)]
pub struct State {
    /// Seconds in the loop at rest.
    pub t: f64,
    pub mood: Mood,
    /// What it does, for how long already, and which way (the detents of a turn).
    pub act: Option<(Act, f64, f64)>,
    /// Where it looks, -1..1.
    pub look: f64,
    pub music: Option<Music>,
    pub outfit: Option<Wear>,
}

impl State {
    fn acting(&self) -> Option<(Act, f64, f64)> {
        self.act.filter(|(a, age, _)| *age < a.seconds()).map(|(a, age, d)| (a, age.max(0.0), d))
    }
    /// The music, unless it sleeps through it.
    fn dancing(&self) -> Option<&Music> {
        self.music.as_ref().filter(|_| self.mood != Mood::Asleep)
    }
}

/// The pose `back` seconds ago; the difference to now makes hats and cheeks trail behind.
fn pose(s: &State, back: f64) -> Pose {
    let mut p = REST;
    let (u, look) = ((s.t - back).rem_euclid(LOOP), s.look.clamp(-1.0, 1.0));
    match s.mood {
        Mood::Happy => happy(&mut p, u, look),
        Mood::Hungry => hungry(&mut p, u, look),
        Mood::Sad => sad(&mut p, u, look),
        Mood::Sleepy => sleepy(&mut p, u, look),
        Mood::Asleep => asleep(&mut p, u),
    }
    let act = s.acting();
    if let Some(m) = s.dancing() {
        let mut d = p;
        dance(&mut d, m, back);
        p.mix(&d, act.map_or(1.0, |(a, age, _)| smooth(a.seconds() - 0.4, a.seconds(), age)));
    }
    if let Some((what, age, dir)) = act {
        let a = (age - back).max(0.0);
        match what {
            Act::Pet => pet(&mut p, a),
            Act::Feed => feed(&mut p, a),
            Act::Play => play(&mut p, a, dir),
            Act::Yawn => yawn(&mut p, a),
            Act::Greet => greet(&mut p, a),
            Act::Wake => wake(&mut p, a),
        }
    }
    p
}

/// All a frame shows, in numbers that can be blended: a change of mood, of clothes or of what it does is eased from the
/// last frame shown, whatever that was ([`Stage`]).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    p: Pose,
    /// How far the body was from here 70 ms ago: x, y, lean.
    drag: (f64, f64, f64),
    /// How much of each mood's light there is, and of what floats in it, by [`Mood`].
    light: [f64; 5],
    k: [f64; 5],
    /// How much of each piece of clothing is on, in the order of [`WEARS`].
    wear: [f64; 8],
    /// The music in the air, and how much of it.
    music: Option<Music>,
    air: f64,
}

fn shown(s: &State) -> Shown {
    let (mut p, q) = (pose(s, 0.0), pose(s, 0.07));
    let dancing = s.dancing();
    if s.outfit == Some(Wear::Straw) && dancing.is_none() {
        p.turn = 0.42 * p.turn.sin(); // behind glasses the head turns less, and never right round
    }
    let (warm, mood) = (p.warm.clamp(0.0, 1.0), s.mood as usize);
    let dawn = s.acting().map_or(1.0, |(a, age, _)| if a == Act::Wake { smooth(0.15, 1.1, age) } else { 1.0 });
    let glow = if s.mood == Mood::Asleep { warm * 0.4 } else { warm };
    let (mut light, mut k) = ([0.0; 5], [0.0; 5]);
    light[mood] += dawn * (1.0 - glow);
    light[0] += dawn * glow;
    light[4] += 1.0 - dawn;
    k[mood] += dawn * (1.0 - warm);
    k[0] += dawn * warm;
    k[4] += 1.0 - dawn;
    let mut wear = [0.0; 8];
    if let Some(w) = if dancing.is_some() { Some(Wear::Headphones) } else { s.outfit } {
        wear[w as usize] = 1.0;
    }
    Shown { p, drag: (q.x - p.x, q.y - p.y, q.lean - p.lean), light, k, wear, music: dancing.copied(), air: if dancing.is_some() { 1.0 } else { 0.0 } }
}

impl Shown {
    fn mix(&self, b: &Shown, w: f64) -> Shown {
        let near = |a: f64| (a + PI).rem_euclid(TAU) - PI;
        // a spin that is cut short goes on the short way
        let mut p = Pose { turn: near(self.p.turn), ..self.p };
        p.mix(&Pose { turn: p.turn + near(b.p.turn - p.turn), ..b.p }, w);
        Shown {
            p,
            drag: (lerp(self.drag.0, b.drag.0, w), lerp(self.drag.1, b.drag.1, w), lerp(self.drag.2, b.drag.2, w)),
            light: std::array::from_fn(|i| lerp(self.light[i], b.light[i], w)),
            k: std::array::from_fn(|i| lerp(self.k[i], b.k[i], w)),
            wear: std::array::from_fn(|i| lerp(self.wear[i], b.wear[i], w)),
            music: b.music.or(self.music),
            air: lerp(self.air, b.air, w),
        }
    }
}

// ---------------------------------------------------------------- light

/// The light of a mood. Wall: middle, half way, edge. Lamp: what falls in from the upper left. Pool: on the floor.
/// Through: light that went through the body. On: how much of it the body takes; dim: a veil over everything.
struct Light {
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
    lamp: [f64; 3],
    pool: [f64; 3],
    through: [f64; 3],
    shade: [f64; 3],
    on: f64,
    dim: f64,
}

/// By [`Mood`].
static LIGHT: [Light; 5] = [
    Light {
        a: [84.0, 62.0, 158.0],
        b: [44.0, 32.0, 92.0],
        c: [18.0, 13.0, 42.0],
        lamp: [214.0, 188.0, 255.0],
        pool: [150.0, 116.0, 255.0],
        through: [255.0, 120.0, 226.0],
        shade: [40.0, 14.0, 110.0],
        on: 0.0,
        dim: 0.0,
    },
    Light {
        a: [150.0, 88.0, 42.0],
        b: [84.0, 46.0, 26.0],
        c: [32.0, 17.0, 13.0],
        lamp: [255.0, 206.0, 128.0],
        pool: [255.0, 168.0, 84.0],
        through: [255.0, 132.0, 110.0],
        shade: [92.0, 24.0, 40.0],
        on: 0.62,
        dim: 0.0,
    },
    Light {
        a: [52.0, 86.0, 134.0],
        b: [28.0, 48.0, 84.0],
        c: [11.0, 19.0, 38.0],
        lamp: [148.0, 204.0, 255.0],
        pool: [104.0, 158.0, 232.0],
        through: [126.0, 134.0, 255.0],
        shade: [14.0, 28.0, 92.0],
        on: 0.64,
        dim: 0.03,
    },
    Light {
        a: [44.0, 42.0, 112.0],
        b: [22.0, 22.0, 66.0],
        c: [7.0, 8.0, 28.0],
        lamp: [176.0, 196.0, 255.0],
        pool: [104.0, 110.0, 226.0],
        through: [142.0, 104.0, 255.0],
        shade: [10.0, 8.0, 62.0],
        on: 0.46,
        dim: 0.09,
    },
    Light {
        a: [34.0, 36.0, 104.0],
        b: [16.0, 18.0, 58.0],
        c: [5.0, 6.0, 24.0],
        lamp: [182.0, 204.0, 255.0],
        pool: [92.0, 104.0, 224.0],
        through: [124.0, 100.0, 255.0],
        shade: [8.0, 8.0, 54.0],
        on: 0.08,
        dim: 0.06,
    },
];

/// Less of a light than this is not worth its pixels.
const LEAST: f64 = 0.002;

fn mixed(weights: &[f64; 5], of: impl Fn(&Light) -> [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| weights.iter().zip(&LIGHT).map(|(w, l)| w * of(l)[i]).sum())
}
fn mixed_one(weights: &[f64; 5], of: impl Fn(&Light) -> f64) -> f64 {
    weights.iter().zip(&LIGHT).map(|(w, l)| w * of(l)).sum()
}
fn between(a: [f64; 3], b: [f64; 3], w: f64) -> [f64; 3] {
    std::array::from_fn(|i| lerp(a[i], b[i], w))
}
fn rgb(c: [f64; 3]) -> u32 {
    c.iter().fold(0, |n, v| n << 8 | v.round().clamp(0.0, 255.0) as u32)
}

// ---------------------------------------------------------------- paint

/// A gradient's stop: where, the colour (0xrrggbb), how opaque.
type Stop = (f32, u32, f32);

/// A gradient in a shape's own box (0..1 across and down).
struct Grad<'a> {
    place: Place,
    stops: &'a [Stop],
    /// Its colours in a row, for a round shape ([`round`]).
    table: OnceLock<Disc>,
}
impl<'a> Grad<'a> {
    const fn new(place: Place, stops: &'a [Stop]) -> Self {
        Self { place, stops, table: OnceLock::new() }
    }
}
enum Place {
    /// Middle and radius.
    Round(f32, f32, f32),
    /// From the top down.
    Down,
}
enum Ink<'a> {
    Flat(u32),
    Grad(&'a Grad<'a>),
}

const CENTRE: Place = Place::Round(0.5, 0.5, 0.5);
const LINE: u32 = 0x260f52;
const PALE: u32 = 0xf3e4ff;
const WHITE: u32 = 0xffffff;

static BALL: Grad = Grad::new(Place::Round(0.42, 0.3, 0.75), &[(0.0, 0x2c1656, 1.0), (0.55, 0x170a34, 1.0), (1.0, 0x0b0420, 1.0)]);
static IRIS: Grad = Grad::new(Place::Round(0.5, 0.62, 0.5), &[(0.0, 0xb78bff, 0.95), (0.45, 0x7a4bf0, 0.6), (1.0, 0x4a22b8, 0.0)]);
static GLINT: Grad = Grad::new(Place::Round(0.4, 0.35, 0.65), &[(0.0, WHITE, 1.0), (0.7, WHITE, 0.96), (1.0, 0xe9dcff, 0.75)]);
static LID: Grad = Grad::new(Place::Down, &[(0.0, WHITE, 0.05), (0.3, WHITE, 0.26), (0.62, 0x4a21b0, 0.05), (1.0, 0x4a21b0, 0.34)]);
static PUFF: Grad = Grad::new(Place::Round(0.36, 0.28, 0.72), &[(0.0, 0xffe3fb, 0.85), (0.3, 0xe9b8ff, 0.5), (0.62, 0xa268ff, 0.12), (0.86, 0x5a22c8, 0.42), (1.0, 0x5a22c8, 0.0)]);
static MAW: Grad = Grad::new(Place::Down, &[(0.0, 0x2a0a38, 1.0), (1.0, 0x6d1648, 1.0)]);
static TONGUE: Grad = Grad::new(Place::Round(0.45, 0.2, 0.75), &[(0.0, 0xff9db4, 1.0), (1.0, 0xee5586, 1.0)]);
static TEAR: Grad = Grad::new(Place::Round(0.36, 0.7, 0.7), &[(0.0, WHITE, 0.95), (0.4, 0xbfe4ff, 0.85), (1.0, 0x5a9bf0, 0.8)]);
static HEART_INK: Grad = Grad::new(Place::Round(0.34, 0.26, 0.85), &[(0.0, 0xffc2da, 1.0), (0.3, 0xff7fae, 1.0), (0.7, 0xf0427f, 1.0), (1.0, 0xb01c62, 1.0)]);
static BUBBLE: Grad = Grad::new(Place::Round(0.36, 0.28, 0.8), &[(0.0, WHITE, 1.0), (0.5, 0xf4eeff, 1.0), (0.82, 0xcfc0f6, 1.0), (1.0, 0xa893e6, 1.0)]);
static MOON: Grad = Grad::new(Place::Round(0.3, 0.25, 0.9), &[(0.0, 0xfffbe6, 1.0), (0.45, 0xffe08a, 1.0), (1.0, 0xf0a13c, 1.0)]);
static SOAP: Grad = Grad::new(CENTRE, &[(0.0, 0xcfe0ff, 0.08), (0.62, 0xb9ccff, 0.16), (0.88, 0xcfd6ff, 0.5), (0.97, WHITE, 0.75), (1.0, WHITE, 0.15)]);
static NOTES: [Grad; 3] = [
    Grad::new(Place::Round(0.32, 0.25, 0.95), &[(0.0, WHITE, 1.0), (0.35, 0x7ff0e0, 1.0), (1.0, 0x1f9fae, 1.0)]),
    Grad::new(Place::Round(0.32, 0.25, 0.95), &[(0.0, WHITE, 1.0), (0.35, 0xffd76a, 1.0), (1.0, 0xee8a2a, 1.0)]),
    Grad::new(Place::Round(0.32, 0.25, 0.95), &[(0.0, WHITE, 1.0), (0.35, 0xff8fc4, 1.0), (1.0, 0xc93a92, 1.0)]),
];
static SOCKET: LazyLock<Disc> = LazyLock::new(|| Disc::new(&[(0.6, 0x3a1691, 0.55), (0.82, 0x3a1691, 0.2), (1.0, 0x3a1691, 0.0)]));
static BLUSH: LazyLock<Disc> = LazyLock::new(|| Disc::new(&[(0.0, 0xff6fae, 0.88), (0.45, 0xff78b8, 0.5), (1.0, 0xff86c8, 0.0)]));

fn color(c: u32, a: f32) -> Color {
    let part = |shift: u32| (c >> shift & 255) as f32 / 255.0;
    Color::from_rgba(part(16), part(8), part(0), a.clamp(0.0, 1.0)).unwrap_or(Color::TRANSPARENT)
}
fn stops_of(stops: &[Stop]) -> Vec<GradientStop> {
    stops.iter().map(|(o, c, a)| GradientStop::new(*o, color(*c, *a))).collect()
}
impl Grad<'_> {
    /// `box_`: from 0..1 to the shape's own box.
    fn shader(&self, box_: Transform) -> Option<Shader<'static>> {
        match self.place {
            Place::Round(x, y, r) => RadialGradient::new(Point::from_xy(x, y), 0.0, Point::from_xy(x, y), r, stops_of(self.stops), SpreadMode::Pad, box_),
            Place::Down => LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, 1.0), stops_of(self.stops), SpreadMode::Pad, box_),
        }
    }
}
fn paint(ink: &Ink, a: f64, path: &Path) -> Option<Paint<'static>> {
    let shader = match ink {
        Ink::Flat(c) => Shader::SolidColor(color(*c, a as f32)),
        Ink::Grad(g) => {
            let b = path.compute_tight_bounds()?;
            let mut s = g.shader(Transform::from_row(b.width(), 0.0, 0.0, b.height(), b.left(), b.top()))?;
            if a < 1.0 {
                s.apply_opacity(a as f32);
            }
            s
        }
    };
    Some(Paint { shader, anti_alias: true, ..Paint::default() })
}

/// A round soft spot whose light only depends on the way from its middle, as a table over that way squared: big ones
/// are most of a frame's pixels, and a gradient shader costs ten times as much for each.
struct Disc([u32; Disc::N]);

impl Disc {
    const N: usize = 1024;

    fn new(stops: &[Stop]) -> Self {
        Self(std::array::from_fn(|i| {
            let r = ((i as f32 + 0.5) / Self::N as f32).sqrt();
            let at = stops.iter().position(|s| s.0 >= r).unwrap_or(stops.len() - 1);
            let (a, b) = (&stops[at.saturating_sub(1)], &stops[at]);
            let w = if b.0 > a.0 { ((r - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 1.0 };
            let alpha = a.2 + (b.2 - a.2) * w;
            let part = |shift: u32| ((a.1 >> shift & 255) as f32 * (1.0 - w) + (b.1 >> shift & 255) as f32 * w) * alpha;
            u32::from_le_bytes([part(16), part(8), part(0), alpha * 255.0].map(|v| v.round().clamp(0.0, 255.0) as u8))
        }))
    }

    /// The colour at a way squared; past the last stop it stays.
    #[inline(always)]
    fn at(&self, far: f32) -> u32 {
        self.0[((far * Self::N as f32) as usize).min(Self::N - 1)]
    }

    /// One colour that fades out: (how far, how opaque).
    fn fading(c: [f64; 3], stops: &[(f32, f32)]) -> Self {
        let c = rgb(c);
        Self::new(&stops.iter().map(|(o, a)| (*o, c, *a)).collect::<Vec<_>>())
    }
}

/// The colours of the light in a frame, for what moves in it.
struct Lamps {
    mote: Disc,
    through: Disc,
    dark: Disc,
}

impl Lamps {
    fn new(l: &[f64; 5]) -> Self {
        Self {
            mote: mote(mixed(l, |l| l.lamp)),
            through: Disc::fading(mixed(l, |l| l.through), &[(0.0, 0.8), (0.5, 0.28), (1.0, 0.0)]),
            dark: Disc::fading(mixed(l, |l| l.c).map(|v| v * 0.4), &[(0.0, 0.92), (0.55, 0.6), (1.0, 0.0)]),
        }
    }
}

fn mote(lamp: [f64; 3]) -> Disc {
    Disc::fading(lamp, &[(0.0, 0.9), (0.35, 0.4), (1.0, 0.0)])
}

// pixels as numbers: red in the lowest byte, two channels to a multiplication

const LANES: u32 = 0x00ff_00ff;
/// Rounds a product of two lanes to the nearest instead of down.
const HALF: u32 = 0x0080_0080;
/// A pixel times `a` / 256.
#[inline(always)]
fn times(p: u32, a: u32) -> u32 {
    (((p & LANES) * a + HALF) >> 8 & LANES) | (((p >> 8 & LANES) * a + HALF) & !LANES)
}
/// Between two pixels, `f` / 256 of the way.
#[inline(always)]
fn way(a: u32, b: u32, f: u32) -> u32 {
    let g = 256 - f;
    (((a & LANES) * g + (b & LANES) * f + HALF) >> 8 & LANES) | (((a >> 8 & LANES) * g + (b >> 8 & LANES) * f + HALF) & !LANES)
}
/// `s` (multiplied by its alpha) over `d`.
#[inline(always)]
fn over(d: &mut [u8; 4], s: u32) {
    let a = s >> 24;
    // 255 counts as 256, so that an opaque pixel covers; no lane is more than its alpha, so the sum fits
    *d = s.wrapping_add(times(u32::from_le_bytes(*d), 256 - (a + (a >> 7)))).to_le_bytes();
}

fn flat(c: u32) -> u32 {
    u32::from_le_bytes([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
}

/// A picture ready to be drawn: its pixels with an empty edge round them, and how they lie on the dial.
struct Sprite {
    px: Vec<u32>,
    w: usize,
    h: usize,
    place: Transform,
}

impl Sprite {
    /// `place`: from the pixmap's pixels to the dial's.
    fn new(p: &Pixmap, place: Transform) -> Self {
        let (w, h) = (p.width() as usize + 2, p.height() as usize + 2);
        let mut px = vec![0; w * h];
        for (y, row) in p.data().chunks_exact((w - 2) * 4).enumerate() {
            for (to, c) in px[(y + 1) * w + 1..].iter_mut().zip(row.as_chunks::<4>().0) {
                *to = u32::from_le_bytes(*c);
            }
        }
        Self { px, w, h, place: place.pre_translate(-1.0, -1.0) }
    }

    /// One of Blender's pictures, its corner at (x, y), two pixels to one.
    fn double(p: &Pixmap, x: f64, y: f64) -> Self {
        Self::new(p, Transform::from_row(0.5, 0.0, 0.0, 0.5, x as f32, y as f32))
    }
}

/// The part of a line of pixels in which `at + i * step` stays within `0..to`.
fn within(at: f32, step: f32, to: f32, span: (i32, i32)) -> (i32, i32) {
    if step.abs() < 1e-6 {
        return if at >= 0.0 && at < to { span } else { (0, 0) };
    }
    let (a, b) = (-at / step, (to - at) / step);
    (span.0.max(a.min(b).ceil() as i32), span.1.min(a.max(b).ceil() as i32))
}

const D: usize = DIAL_PX as usize;

/// The dial's rows and columns that a box touches after `to`: from and to a row, from and to a column.
fn touched(to: &Transform, x0: f32, y0: f32, x1: f32, y1: f32) -> (usize, usize, i32, i32) {
    let mut c = [Point::from_xy(x0, y0), Point::from_xy(x1, y0), Point::from_xy(x0, y1), Point::from_xy(x1, y1)];
    to.map_points(&mut c);
    let least = |f: fn(&Point) -> f32| c.iter().map(f).fold(f32::MAX, f32::min).floor().clamp(0.0, D as f32);
    let most = |f: fn(&Point) -> f32| c.iter().map(f).fold(f32::MIN, f32::max).ceil().clamp(0.0, D as f32);
    (least(|p| p.y) as usize, most(|p| p.y) as usize, least(|p| p.x) as i32, most(|p| p.x) as i32)
}

/// Draws a picture where `to` puts it, `alpha` 0..1, cut to `cut`. Between its pixels it takes the four nearest: at two
/// pixels to one that is their mean.
fn blit(out: &mut Pixmap, s: &Sprite, to: Transform, alpha: f64, cut: Option<&Mask>) {
    let alpha = (alpha * 256.0).round().clamp(0.0, 256.0) as u32;
    let to = to.pre_concat(s.place);
    let Some(back) = to.invert().filter(|_| alpha > 0) else { return };
    let (y0, y1, x0, x1) = touched(&to, 0.0, 0.0, s.w as f32, s.h as f32);
    let px = out.data_mut().as_chunks_mut::<4>().0;
    let fixed = |v: f32| (v * 65536.0) as i32;
    for y in y0..y1 {
        // the picture's place under the row's first pixel, from middle to middle
        let mid = y as f32 + 0.5;
        let (u, v) = (0.5 * back.sx + mid * back.kx + back.tx - 0.5, 0.5 * back.ky + mid * back.sy + back.ty - 0.5);
        let span = within(v, back.ky, s.h as f32 - 1.01, within(u, back.sx, s.w as f32 - 1.01, (x0, x1)));
        if span.0 >= span.1 {
            continue;
        }
        let (du, dv) = (fixed(back.sx), fixed(back.ky));
        let (mut u, mut v) = (fixed(u + span.0 as f32 * back.sx), fixed(v + span.0 as f32 * back.ky));
        let row = y * D + span.0 as usize..y * D + span.1 as usize;
        let cut = cut.map(|m| &m.data()[row.clone()]);
        for (i, d) in px[row].iter_mut().enumerate() {
            let at = (v.max(0) >> 16) as usize * s.w + (u.max(0) >> 16) as usize;
            let (fx, fy) = ((u >> 8 & 255) as u32, (v >> 8 & 255) as u32);
            (u, v) = (u + du, v + dv);
            let Some(near) = s.px.get(at..at + s.w + 2) else { continue };
            let (a, b, c, e) = (near[0], near[1], near[s.w], near[s.w + 1]);
            if a | b | c | e == 0 {
                continue;
            }
            let mut p = way(way(a, b, fx), way(c, e, fx), fy);
            if alpha < 256 {
                p = times(p, alpha);
            }
            if let Some(cut) = cut {
                let m = u32::from(cut[i]);
                p = times(p, m + (m >> 7));
            }
            over(d, p);
        }
    }
}

/// Draws a soft spot: every pixel by its way from the middle; `to` puts the circle of radius 1 where it goes.
fn soft(out: &mut Pixmap, disc: &Disc, to: Transform, alpha: f64) {
    let alpha = (alpha * 256.0).round().clamp(0.0, 256.0) as u32;
    let Some(back) = to.invert().filter(|_| alpha > 0) else { return };
    let (y0, y1, x0, x1) = touched(&to, -1.0, -1.0, 1.0, 1.0);
    let px = out.data_mut().as_chunks_mut::<4>().0;
    let [sx, kx, ky, sy, tx, ty] = [back.sx, back.kx, back.ky, back.sy, back.tx, back.ty].map(f64::from);
    // along a row the way squared is a + 2 b x + c x x: two sums a pixel, in whole numbers of 2^-40
    let c = sx * sx + ky * ky;
    let whole = |v: f64| (v * (1u64 << 40) as f64) as i64;
    for y in y0..y1 {
        let mid = y as f64 + 0.5;
        let (u, v) = (0.5 * sx + mid * kx + tx, 0.5 * ky + mid * sy + ty);
        let (a, b) = (u * u + v * v, u * sx + v * ky);
        let inside = b * b - c * (a - 1.0);
        if inside <= 0.0 {
            continue;
        }
        let half = inside.sqrt();
        let (from, to) = (x0.max(((-b - half) / c).ceil() as i32), x1.min(((-b + half) / c).ceil() as i32));
        if from >= to {
            continue;
        }
        let x = f64::from(from);
        let (mut far, mut step, bend) = (whole(a + (2.0 * b + c * x) * x), whole(2.0 * b + c * (2.0 * x + 1.0)), whole(2.0 * c));
        for d in &mut px[y * D + from as usize..y * D + to as usize] {
            let s = disc.0[(far >> 30) as usize & (Disc::N - 1)];
            (far, step) = (far + step, step + bend);
            over(d, times(s, alpha));
        }
    }
}

/// What a round shape is filled with: a colour, or a gradient of the shape's box.
enum Fill<'a> {
    Flat(u32),
    Grad(&'a Disc, &'a Place),
}

/// Draws a round shape with a clean edge; `to` puts the circle of radius 1 where it goes. A path's edges are most of what
/// a small ellipse costs (12 us for one of 3 pixels, 42 us for an eye, and a face has twenty): here a pixel at the edge
/// is covered by how far it is from it.
fn round(out: &mut Pixmap, fill: Fill, to: Transform, alpha: f64, cut: Option<&Mask>) {
    let alpha = (alpha * 256.0).round().clamp(0.0, 256.0) as u32;
    let Some(back) = to.invert().filter(|_| alpha > 0) else { return };
    // one pixel of the dial in the circle's own measure, where it is the longest
    let pixel = back.sx.hypot(back.ky).max(back.kx.hypot(back.sy));
    let (reach, whole) = (1.0 + 0.8 * pixel, (1.0 - 0.8 * pixel).max(0.0).powi(2));
    let (y0, y1, x0, x1) = touched(&to, -reach, -reach, reach, reach);
    let px = out.data_mut().as_chunks_mut::<4>().0;
    let c = back.sx * back.sx + back.ky * back.ky;
    for y in y0..y1 {
        let mid = y as f32 + 0.5;
        let (u, v) = (0.5 * back.sx + mid * back.kx + back.tx, 0.5 * back.ky + mid * back.sy + back.ty);
        let b = u * back.sx + v * back.ky;
        let inside = b * b - c * (u * u + v * v - reach * reach);
        if inside <= 0.0 {
            continue;
        }
        let half = inside.sqrt();
        let (from, to) = (x0.max(((-b - half) / c).ceil() as i32), x1.min(((-b + half) / c).ceil() as i32));
        if from >= to {
            continue;
        }
        let row = y * D + from as usize..y * D + to as usize;
        let cut = cut.map(|m| &m.data()[row.clone()]);
        for (i, d) in px[row].iter_mut().enumerate() {
            let x = (from + i as i32) as f32;
            let (u, v) = (u + x * back.sx, v + x * back.ky);
            let far = u * u + v * v;
            let p = match &fill {
                Fill::Flat(c) => *c,
                Fill::Grad(t, Place::Round(cx, cy, r)) => {
                    let (gu, gv) = (u - (2.0 * cx - 1.0), v - (2.0 * cy - 1.0));
                    t.at((gu * gu + gv * gv) / (4.0 * r * r))
                }
                Fill::Grad(t, Place::Down) => {
                    let down = (v + 1.0) * 0.5;
                    t.at(down * down)
                }
            };
            let mut a = alpha;
            if far > whole {
                // how fast the way squared grows from pixel to pixel
                let steep = 2.0 * (u * back.sx + v * back.ky).hypot(u * back.kx + v * back.sy);
                a = (a as f32 * (0.5 - (far - 1.0) / steep).clamp(0.0, 1.0)) as u32;
            }
            if let Some(cut) = cut {
                a = a * u32::from(cut[i]) / 255;
            }
            over(d, times(p, a));
        }
    }
}

/// How strong the veil of a dark mood is at each pixel, of 65535.
static VEIL: LazyLock<Vec<u16>> = LazyLock::new(|| {
    let far = |v: usize, middle: f64| ((v as f64 + 0.5 - middle) / 124.0).powi(2);
    (0..D * D)
        .map(|i| {
            let r = (far(i % D, 120.0) + far(i / D, 130.0)).sqrt();
            let a = if r < 0.62 { lerp(1.0, 0.9, r / 0.62) } else { lerp(0.9, 0.0, ((r - 0.62) / 0.38).min(1.0)) };
            (a * 65535.0) as u16
        })
        .collect()
});

/// Lays a colour thinly over the whole picture.
fn veil(out: &mut Pixmap, c: [f64; 3], dim: f64) {
    let (dim, c) = ((dim * 65536.0) as u32, [c[0], c[1], c[2], 255.0].map(|v| (v * 256.0) as u16));
    let of = |v: u16, a: u16| ((u32::from(v) * u32::from(a)) >> 16) as u16;
    for (d, a) in out.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(VEIL.iter()) {
        let a = ((u32::from(*a) * dim) >> 16) as u16;
        for i in 0..4 {
            let v = u16::from(d[i]) << 8;
            d[i] = ((v - of(v, a) + of(c[i], a) + 128) >> 8) as u8;
        }
    }
}

/// Draws a straight thin line with round ends, `w` wide.
fn streak(out: &mut Pixmap, from: (f64, f64), to: (f64, f64), w: f64, c: u32, alpha: f64) {
    let c = flat(c);
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = (dx * dx + dy * dy).max(1e-6);
    let near = |a: f64, b: f64| (a.min(b) - w).floor().clamp(0.0, D as f64) as usize..(a.max(b) + w).ceil().clamp(0.0, D as f64) as usize;
    let px = out.data_mut().as_chunks_mut::<4>().0;
    for y in near(from.1, to.1) {
        for x in near(from.0, to.0) {
            let (ax, ay) = (x as f64 + 0.5 - from.0, y as f64 + 0.5 - from.1);
            let along = ((ax * dx + ay * dy) / long).clamp(0.0, 1.0);
            let cover = (w / 2.0 + 0.5 - (ax - along * dx).hypot(ay - along * dy)).clamp(0.0, w.min(1.0));
            let a = (cover * alpha * 256.0) as u32;
            if a > 0 {
                over(&mut px[y * D + x], times(c, a));
            }
        }
    }
}

const HERE: Transform = Transform { sx: 1.0, kx: 0.0, ky: 0.0, sy: 1.0, tx: 0.0, ty: 0.0 };

fn at(x: f64, y: f64) -> Transform {
    Transform::from_translate(x as f32, y as f32)
}
fn turned(t: Transform, degrees: f64) -> Transform {
    t.pre_concat(Transform::from_rotate(degrees as f32))
}
fn scaled(t: Transform, x: f64, y: f64) -> Transform {
    t.pre_scale(x as f32, y as f32)
}
fn oval(x: f64, y: f64, rx: f64, ry: f64) -> Option<Path> {
    PathBuilder::from_oval(Rect::from_ltrb((x - rx) as f32, (y - ry) as f32, (x + rx) as f32, (y + ry) as f32)?)
}

/// A path from point to point.
struct Pen(PathBuilder);
impl Pen {
    fn at(x: f64, y: f64) -> Self {
        let mut b = PathBuilder::new();
        b.move_to(x as f32, y as f32);
        Self(b)
    }
    fn line(mut self, x: f64, y: f64) -> Self {
        self.0.line_to(x as f32, y as f32);
        self
    }
    fn quad(mut self, cx: f64, cy: f64, x: f64, y: f64) -> Self {
        self.0.quad_to(cx as f32, cy as f32, x as f32, y as f32);
        self
    }
    fn cubic(mut self, a: (f64, f64), b: (f64, f64), x: f64, y: f64) -> Self {
        self.0.cubic_to(a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32, x as f32, y as f32);
        self
    }
    /// Along a circle round `c`, from its angle `a` by `sweep` (radians); the pen is there already.
    fn round(mut self, c: (f64, f64), r: f64, a: f64, sweep: f64) -> Self {
        let n = (sweep.abs() / (PI / 4.0)).ceil().max(1.0);
        let step = sweep / n;
        let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
        for i in 0..n as usize {
            let (a, b) = (a + step * i as f64, a + step * (i + 1) as f64);
            let (p, q) = ((c.0 + r * a.cos(), c.1 + r * a.sin()), (c.0 + r * b.cos(), c.1 + r * b.sin()));
            self = self.cubic((p.0 - k * a.sin(), p.1 + k * a.cos()), (q.0 + k * b.sin(), q.1 - k * b.cos()), q.0, q.1);
        }
        self
    }
    fn close(mut self) -> Option<Path> {
        self.0.close();
        self.0.finish()
    }
    fn open(self) -> Option<Path> {
        self.0.finish()
    }
}

static HEART: LazyLock<Option<Path>> = LazyLock::new(|| {
    Pen::at(0.0, 9.0)
        .cubic((-4.0, 5.0), (-12.0, 1.0), -12.0, -5.0)
        .cubic((-12.0, -11.0), (-4.0, -13.0), 0.0, -7.0)
        .cubic((4.0, -13.0), (12.0, -11.0), 12.0, -5.0)
        .cubic((12.0, 1.0), (4.0, 5.0), 0.0, 9.0)
        .close()
});
static HEART_RIM: LazyLock<Option<Path>> = LazyLock::new(|| {
    Pen::at(-9.6, -4.4).cubic((-9.4, 0.0), (-4.0, 3.4), 0.0, 7.0).cubic((4.0, 3.4), (9.4, 0.0), 9.6, -4.4).cubic((9.4, 1.0), (3.0, 3.4), 0.0, 5.0).cubic((-3.0, 3.4), (-9.4, 1.0), -9.6, -4.4).close()
});
/// Between two horns: the long way round a circle of 11.8 and back along one of 9.6.
static CRESCENT: LazyLock<Option<Path>> = LazyLock::new(|| {
    let (p, q): ((f64, f64), (f64, f64)) = ((4.0, -11.5), (11.2, 5.4));
    let half = (q.0 - p.0).hypot(q.1 - p.1) / 2.0;
    // both circles' middles lie on the line across the horns, one on each side
    let middle = |r: f64, side: f64| {
        let d = side * (r * r - half * half).sqrt() / (2.0 * half);
        ((p.0 + q.0) / 2.0 + d * (q.1 - p.1), (p.1 + q.1) / 2.0 - d * (q.0 - p.0))
    };
    let angle = |c: (f64, f64), to: (f64, f64)| (to.1 - c.1).atan2(to.0 - c.0);
    let (big, small) = (middle(11.8, -1.0), middle(9.6, 1.0));
    let long = -(angle(big, p) - angle(big, q)).rem_euclid(TAU);
    let back = (angle(small, p) - angle(small, q)).rem_euclid(TAU);
    Pen::at(p.0, p.1).round(big, 11.8, angle(big, p), long).round(small, 9.6, angle(small, q), back).close()
});
static NOTE: LazyLock<Option<Path>> =
    LazyLock::new(|| Pen::at(2.6, 5.4).line(2.6, -10.5).cubic((6.0, -9.4), (10.4, -7.6), 8.6, -1.2).cubic((8.2, -4.2), (6.0, -5.2), 5.0, -5.4).line(5.0, 5.4).close());

/// A small thing drawn once, two pixels to one, round its own middle: as a picture a heart costs a tenth of its paths.
fn glyph(draw: impl Fn(&mut Frame, Transform)) -> Sprite {
    const HALF_WIDE: f64 = 16.0;
    let (mut p, mut clip) = (blank(), Mask::new(1, 1).expect("a size"));
    draw(&mut Frame { out: &mut p, clip: &mut clip }, scaled(at(2.0 * HALF_WIDE, 2.0 * HALF_WIDE), 2.0, 2.0));
    let mut small = Pixmap::new(64, 64).expect("a size");
    for (to, from) in small.data_mut().as_chunks_mut::<{ 64 * 4 }>().0.iter_mut().zip(p.data().as_chunks::<{ D * 4 }>().0) {
        to.copy_from_slice(&from[..64 * 4]);
    }
    Sprite::double(&small, -HALF_WIDE, -HALF_WIDE)
}
static HEART_SPRITE: LazyLock<Sprite> = LazyLock::new(|| {
    glyph(|f, to| {
        f.fill(&HEART, Ink::Grad(&HEART_INK), 1.0, to, false);
        f.fill(&HEART_RIM, Ink::Flat(0xffa9cf), 0.4, to, false);
        f.tilted(-5.6, -6.2, 2.9, 1.9, -28.0, WHITE, 0.92, to);
        f.ell(5.4, -7.4, 1.5, 0.9, Ink::Flat(WHITE), 0.55, to);
    })
});
static MOON_SPRITE: LazyLock<Sprite> = LazyLock::new(|| {
    glyph(|f, to| {
        f.fill(&CRESCENT, Ink::Grad(&MOON), 1.0, to, false);
        f.tilted(-5.4, -3.8, 1.8, 3.2, 24.0, WHITE, 0.55, to);
        f.ell(-3.0, 6.4, 1.5, 1.1, Ink::Flat(0xd98a2e), 0.35, to);
        f.ell(-7.0, 3.0, 1.0, 0.8, Ink::Flat(0xd98a2e), 0.3, to);
    })
});
static NOTE_SPRITES: [LazyLock<Sprite>; 3] = [LazyLock::new(|| note(0)), LazyLock::new(|| note(1)), LazyLock::new(|| note(2))];
fn note(i: usize) -> Sprite {
    glyph(|f, to| {
        f.fill(&NOTE, Ink::Grad(&NOTES[i]), 1.0, to, false);
        f.ell(0.0, 0.0, 5.2, 4.0, Ink::Grad(&NOTES[i]), 1.0, turned(to.pre_concat(at(0.0, 6.0)), -20.0));
        f.ell(-1.8, 4.4, 1.5, 0.9, Ink::Flat(WHITE), 0.9, to);
    })
}

/// Things made once and used again, the last `cap` of them used.
struct Kept<K, V> {
    cap: usize,
    items: VecDeque<(K, Arc<V>)>,
}
impl<K: PartialEq, V> Kept<K, V> {
    fn new(cap: usize) -> Self {
        Self { cap, items: VecDeque::new() }
    }
    fn get(&mut self, key: K, make: impl FnOnce() -> V) -> Arc<V> {
        let item = match self.items.iter().position(|(k, _)| *k == key).and_then(|i| self.items.remove(i)) {
            Some(it) => it,
            None => (key, Arc::new(make())),
        };
        let made = item.1.clone();
        self.items.truncate(self.cap - 1);
        self.items.push_front(item);
        made
    }
}

/// A picture's file as pixels.
fn decoded(file: &[u8]) -> Pixmap {
    let img = image::load_from_memory(file).map(|i| i.to_rgba8()).unwrap_or_default();
    let mut p = Pixmap::new(img.width().max(1), img.height().max(1)).expect("a size");
    for (to, from) in p.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(img.as_raw().as_chunks::<4>().0) {
        let a = u32::from(from[3]);
        let m = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
        *to = [m(from[0]), m(from[1]), m(from[2]), from[3]];
    }
    p
}

/// The box the user's own body picture stands in at full size, on the ground: width and height.
pub const BOX: (f64, f64) = (152.0, 140.0);

/// How the user's own body picture sits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// 1.0 = as big as [`BOX`].
    pub size: f64,
    pub x: f64,
    pub y: f64,
}

/// A body picture of the user's own, ready to be drawn.
struct Picture {
    sprite: Sprite,
    /// Where on the dial it is not see-through, at full size: left, top, right.
    seen: (f64, f64, f64),
}

/// The body in a frame.
struct Body {
    w: f64,
    h: f64,
    /// Its width against Mochi's at rest.
    wide: f64,
}

/// Which shapes make the body now: one, or the second (so much of it) over the first and the edge of both between them.
struct Layers {
    first: Shape,
    second: Option<(Shape, f64)>,
    w: f64,
}

fn layers(p: &Pose) -> Layers {
    let mix = |towards: Shape, w: f64| match w {
        ..0.02 => Layers { first: Shape::Rest, second: None, w },
        0.98.. => Layers { first: towards, second: None, w },
        _ => Layers { first: Shape::Rest, second: Some((towards, smooth(0.0, 0.45, w))), w },
    };
    if p.sleep > 0.02 {
        return mix(Shape::Asleep, p.sleep);
    }
    let q = if p.sy < 1.0 { fall(0.82, 0.95, p.sy) } else { 0.0 };
    if q > 0.0 { mix(Shape::Squash, q) } else { mix(Shape::Stretch, smooth(1.05, 1.17, p.sy)) }
}

/// The edge of a body `w` wide and `h` high, `mix` of the way to a shape. `exact`: to cut it out by; else a hair inside
/// it, for the light of the room.
fn edge(w: f64, h: f64, towards: Shape, mix: f64, exact: bool) -> Option<Path> {
    let (b, za, zb) = (towards.edge(), Shape::Rest.size(), towards.size());
    let point = |right: bool, i: usize| {
        let f = (1.0 - (PI * i as f64 / 24.0).cos()) / 2.0;
        let of = |o: &Outline, z: Size| ((if right { o.right[i] } else { o.left[i] }) - z.mid) / z.w;
        let (inset, lift) = match (exact, i) {
            (true, 0) => (1.0, -0.7),
            (true, 24) => (1.0, 0.6),
            (true, _) => (1.0, 0.0),
            (false, ..3) => (0.992, 0.6),
            (false, 22..) => (0.992, -0.7),
            _ => (0.992, 0.0),
        };
        (120.0 + lerp(of(&REST_EDGE, za), of(b, zb), mix) * w * inset, FOOT - h * (1.0 - f) + lift)
    };
    let step = if exact { 1 } else { 2 };
    let pts: Vec<(f64, f64)> = (0..=24).step_by(step).map(|i| point(true, i)).chain((0..=24).rev().step_by(step).map(|i| point(false, i))).collect();
    let n = pts.len();
    let mid = |i: usize| ((pts[i % n].0 + pts[(i + 1) % n].0) / 2.0, (pts[i % n].1 + pts[(i + 1) % n].1) / 2.0);
    let mut pen = Pen::at(mid(0).0, mid(0).1);
    for i in 1..=n {
        let m = mid(i);
        pen = pen.quad(pts[i % n].0, pts[i % n].1, m.0, m.1);
    }
    pen.close()
}

/// Draws Mochi, and keeps what hardly changes. All of it is bounded: 5 rooms (0.2 MB each), 10 pictures, 8 bodies in a
/// mood's light, 4 in a mixed one and 3 lit up by music (0.1-0.3 MB each).
struct Painter {
    parts: Kept<Part, Sprite>,
    lit: Kept<(Shape, usize), Sprite>,
    mixes: Kept<(Shape, [u8; 5]), Sprite>,
    glow: Kept<Shape, Sprite>,
    rooms: Kept<usize, Pixmap>,
    lamps: Option<([f64; 5], Arc<Lamps>)>,
    /// The light of the last frame, and the room in it when it is mixed of several.
    light: [f64; 5],
    mixed: Option<([f64; 5], Pixmap)>,
    /// The user's own body picture, the one used last.
    picture: Option<(String, Arc<Picture>)>,
    clip: Mask,
    /// The frame drawn last; the next one is drawn over it.
    out: Pixmap,
}

impl Default for Painter {
    fn default() -> Self {
        Self {
            parts: Kept::new(10),
            lit: Kept::new(8),
            mixes: Kept::new(4),
            glow: Kept::new(3),
            rooms: Kept::new(5),
            lamps: None,
            light: [0.0; 5],
            mixed: None,
            picture: None,
            clip: Mask::new(DIAL_PX, DIAL_PX).expect("a size"),
            out: blank(),
        }
    }
}

fn blank() -> Pixmap {
    Pixmap::new(DIAL_PX, DIAL_PX).expect("a size")
}

impl Painter {
    fn part(&mut self, part: Part) -> Arc<Sprite> {
        self.parts.get(part, || {
            let (file, x, y) = part.file();
            Sprite::double(&decoded(file), x, y)
        })
    }

    /// The still part of a mood's room: its wall, the lamp's beams, the moon at night, the pool of light on the floor.
    fn room(&mut self, mood: usize) -> Arc<Pixmap> {
        let clip = &mut self.clip;
        self.rooms.get(mood, || {
            let l = &LIGHT[mood];
            let mut room = blank();
            let mut f = Frame { out: &mut room, clip };
            let wall = [(0.0, rgb(l.a), 1.0), (0.3, rgb(between(l.a, l.b, 0.42)), 1.0), (0.6, rgb(l.b), 1.0), (0.82, rgb(between(l.b, l.c, 0.62)), 1.0), (1.0, rgb(l.c), 1.0)];
            let middle = Point::from_xy(112.0, 112.0);
            if let Some(shader) = RadialGradient::new(middle, 0.0, middle, 142.0, stops_of(&wall), SpreadMode::Pad, HERE) {
                let all = Rect::from_xywh(0.0, 0.0, DIAL_PX as f32, DIAL_PX as f32).expect("a size");
                f.out.fill_rect(all, &Paint { shader, ..Paint::default() }, HERE, None);
            }
            let lamp = rgb(l.lamp);
            let beam = [(0.0, lamp, 0.17), (0.4, lamp, 0.1), (0.75, lamp, 0.03), (1.0, lamp, 0.0)];
            let beam = Grad::new(CENTRE, &beam);
            // as faint as these a table of whole colours shows its steps
            f.fill(&oval(0.0, 0.0, 58.0, 178.0), Ink::Grad(&beam), 1.0, turned(at(74.0, 74.0), -34.0), false);
            f.fill(&oval(0.0, 0.0, 26.0, 150.0), Ink::Grad(&beam), 0.8, turned(at(58.0, 66.0), -31.0), false);
            if mood >= Mood::Sleepy as usize {
                f.soft(&mote(l.lamp), 48.0, 62.0, 44.0, 44.0, 0.5, HERE);
                f.moon(48.0, 62.0, 0.95, 0.96, HERE);
            }
            let pool = rgb(l.pool);
            let pool = [(0.0, pool, 0.62), (0.45, pool, 0.3), (1.0, pool, 0.0)];
            f.fill(&oval(120.0, 203.0, 112.0, 27.0), Ink::Grad(&Grad::new(CENTRE, &pool)), 0.85, HERE, false);
            room
        })
    }

    /// A shape of the body with a mood's light on it.
    fn lit(&mut self, shape: Shape, mood: usize) -> Arc<Sprite> {
        let l = &LIGHT[mood];
        if l.on <= 0.0 {
            return self.part(Part::Body(shape));
        }
        self.lit.get((shape, mood), || {
            let (file, x, y) = Part::Body(shape).file();
            let mut p = decoded(file);
            let z = shape.size();
            let to = Transform::from_scale(2.0, 2.0).pre_translate((z.mid - 120.0 - x) as f32, -y as f32);
            let mut put = |path: &Option<Path>, place: Place, stops: &[Stop], a: f64| {
                if let Some(path) = path
                    && let Some(paint) = paint(&Ink::Grad(&Grad::new(place, stops)), a, path)
                {
                    p.fill_path(path, &paint, FillRule::Winding, to, None);
                }
            };
            // inside the edge: the dusk side, the lit side, what went through
            let (lamp, through, shade) = (rgb(l.lamp), rgb(l.through), rgb(l.shade));
            let edge = edge(z.w, z.h, shape, 1.0, false);
            put(&edge, Place::Round(0.28, 0.12, 1.05), &[(0.35, shade, 0.0), (0.75, shade, 0.5), (1.0, shade, 0.85)], 0.9 * l.on);
            put(&edge, Place::Round(0.3, 0.14, 0.95), &[(0.0, lamp, 0.95), (0.4, lamp, 0.42), (0.75, lamp, 0.0)], 0.85 * l.on);
            put(&edge, Place::Round(0.72, 0.8, 0.5), &[(0.0, through, 0.55), (0.6, through, 0.16), (1.0, through, 0.0)], 0.75 * l.on);
            put(&oval(120.0 - 0.13 * z.w, FOOT - 0.68 * z.h, 9.0, 10.0), CENTRE, &[(0.0, WHITE, 0.85), (0.5, WHITE, 0.5), (1.0, WHITE, 0.0)], 0.8 * l.on);
            Sprite::double(&p, x, y)
        })
    }

    /// A shape of the body in a light mixed of several moods' that stays.
    fn mix(&mut self, shape: Shape, of: &[f64; 5], lights: &[(usize, f64)]) -> Arc<Sprite> {
        let key = (shape, of.map(|w| (w * 255.0) as u8));
        if self.mixes.items.iter().all(|(k, _)| *k != key) {
            let all: Vec<_> = lights.iter().map(|(mood, w)| (self.lit(shape, *mood), (w * 256.0).round() as u32)).collect();
            self.mixes.get(key, || {
                let first = &all[0].0;
                let mut px = first.px.clone();
                for (s, f) in &all[1..] {
                    for (d, v) in px.iter_mut().zip(&s.px) {
                        *d = way(*d, *v, *f);
                    }
                }
                Sprite { px, w: first.w, h: first.h, place: first.place }
            });
        }
        self.mixes.get(key, || unreachable!("made above"))
    }

    /// What the music lights up on a shape's far side, at its fullest.
    fn glow(&mut self, shape: Shape) -> Arc<Sprite> {
        self.glow.get(shape, || {
            let (z, through) = (shape.size(), rgb(LIGHT[0].through));
            let mut p = blank();
            let stops = [(0.0, through, 0.55), (0.6, through, 0.16), (1.0, through, 0.0)];
            let g = Grad::new(Place::Round(0.72, 0.8, 0.5), &stops);
            if let Some(path) = edge(z.w, z.h, shape, 1.0, false)
                && let Some(paint) = paint(&Ink::Grad(&g), 1.0, &path)
            {
                p.fill_path(&path, &paint, FillRule::Winding, at(z.mid - 120.0, 0.0), None);
            }
            Sprite::new(&p, HERE)
        })
    }

    /// The user's own body picture, made ready once ([`Stage::draw`]); false when it cannot be read: tried again at the
    /// next frame (gone, or still being written).
    fn own(&mut self, name: &str, make: impl FnOnce(&str) -> Option<Pixmap>) -> bool {
        if self.picture.as_ref().is_some_and(|(n, _)| n == name) {
            return true;
        }
        let Some(p) = make(name) else { return false };
        let (x, y) = (120.0 - BOX.0 / 2.0, FOOT - BOX.1);
        let (w, mut l, mut t, mut r) = (p.width() as usize, usize::MAX, usize::MAX, 0);
        for (i, _) in p.data().as_chunks::<4>().0.iter().enumerate().filter(|(_, c)| c[3] > 100) {
            (l, t, r) = (l.min(i % w), t.min(i / w), r.max(i % w + 1));
        }
        let seen = if r == 0 { (x, y, x + BOX.0) } else { (x + l as f64 / 2.0, y + t as f64 / 2.0, x + r as f64 / 2.0) };
        self.picture = Some((name.to_string(), Arc::new(Picture { sprite: Sprite::double(&p, x, y), seen })));
        true
    }

    /// One frame. `fit`: the body is the user's own picture. `room`: false over a scene of the living deck, which is its
    /// room then; the pixels are empty where nothing is.
    fn draw(&mut self, sh: &Shown, s: &State, fit: Option<Fit>, room: bool) -> &Pixmap {
        let (p, u, l) = (&sh.p, s.t.rem_euclid(LOOP), &sh.light);
        let act = s.acting();
        let own = fit.and_then(|f| self.picture.as_ref().map(|(_, p)| (p.clone(), f)));

        // the light that stays the same from frame to frame (a sad Mochi that dances is lit up by three quarters) is
        // mixed once
        let steady = self.light == *l;
        self.light = *l;
        let lights: Vec<(usize, f64)> = {
            let mut sum = 0.0;
            // each over the ones before it
            l.iter().copied().enumerate().filter(|(_, w)| *w > LEAST).map(|(mood, w)| (mood, w / (sum += w, sum).1)).collect()
        };
        // the room: the kept ones of the moods whose light there is, mixed
        if !room {
            self.out.fill(Color::TRANSPARENT);
        } else if let Some((_, mix)) = self.mixed.as_ref().filter(|(of, _)| of == l) {
            self.out.data_mut().copy_from_slice(mix.data());
        } else {
            for (mood, w) in &lights {
                let r = self.room(*mood);
                let f = (w * 256.0).round() as u16;
                if f == 256 {
                    self.out.data_mut().copy_from_slice(r.data());
                } else {
                    for (d, v) in self.out.data_mut().iter_mut().zip(r.data()) {
                        *d = ((u16::from(*d) * (256 - f) + u16::from(*v) * f + 128) >> 8) as u8;
                    }
                }
            }
            if steady && lights.len() > 1 {
                self.mixed = Some((*l, self.out.clone()));
            }
        }
        if self.lamps.as_ref().is_none_or(|(of, _)| of != l) {
            self.lamps = Some((*l, Arc::new(Lamps::new(l))));
        }
        let lamps = self.lamps.as_ref().expect("made").1.clone();

        // the body in this frame: its size, and the pictures that make it. Over the user's own picture the face stays
        // where it is on Mochi: they set the picture under it
        let b = {
            let (z, zs, sleep) = (Shape::Rest.size(), Shape::Asleep.size(), if own.is_some() { 0.0 } else { p.sleep });
            let w = lerp(z.w, zs.w, sleep) * p.sx;
            Body { w, h: lerp(z.h, zs.h, sleep) * p.sy, wide: w / z.w }
        };
        let look = layers(p);
        let stand = turned(at(120.0 + p.x, FOOT + p.y), p.rot).pre_concat(Transform::from_skew(-(p.lean / b.h.max(40.0)) as f32, 0.0)).pre_translate(-120.0, -FOOT as f32);
        let sounds = sh.music.as_ref().filter(|_| sh.air > 0.004);
        let mut bodies: Vec<(Arc<Sprite>, Size, f64)> = Vec::new();
        if own.is_none() {
            for (shape, a) in std::iter::once((look.first, 1.0)).chain(look.second) {
                if steady && lights.len() > 1 {
                    bodies.push((self.mix(shape, l, &lights), shape.size(), a));
                } else {
                    bodies.extend(lights.iter().map(|(mood, w)| (self.lit(shape, *mood), shape.size(), a * w)));
                }
            }
            if let Some(m) = sounds {
                let shape = look.second.map_or(look.first, |s| s.0);
                bodies.push((self.glow(shape), shape.size(), sh.air * (0.5 * m.bass() * (-4.0 * m.at(0.0).1).exp() + 0.1)));
            }
        }
        let clothes: Vec<(Wear, f64, Arc<Sprite>)> = WEARS.iter().zip(sh.wear).filter(|(_, a)| *a > 0.004).map(|(w, a)| (*w, a, self.part(Part::Wear(*w)))).collect();
        let bites = act.filter(|(what, a, _)| *what == Act::Feed && *a < BITE[2]).map(|(_, a, _)| BITE.iter().filter(|b| a >= **b).count() as u8);
        let cookie = bites.or((sh.k[1] > 0.02).then_some(0)).map(|n| self.part(Part::Cookie(n)));

        let mut f = Frame { out: &mut self.out, clip: &mut self.clip };
        let wide = own.as_ref().map_or(1.0, |(o, fit)| ((o.seen.2 - o.seen.0) * fit.size / Shape::Rest.size().w).clamp(0.4, 1.6));
        f.surroundings(sh, u, &lamps, room, p.sx * lerp(1.0, 1.15, p.sleep) * wide);
        if let Some(m) = sounds {
            f.sparks(m, sh.air, &lamps);
        }
        if let Some((o, fit)) = &own {
            let to = scaled(stand.pre_translate(120.0, FOOT as f32), p.sx, p.sy).pre_translate(fit.x as f32, fit.y as f32);
            blit(f.out, &o.sprite, scaled(to, fit.size, fit.size).pre_translate(-120.0, -FOOT as f32), 1.0, None);
            f.soft(&lamps.mote, 120.0 - b.w * 0.14, FOOT - b.h * 0.62, b.w * 0.3, b.h * 0.32, 0.35 * mixed_one(l, |l| l.on), stand);
        }
        if let Some((towards, _)) = look.second.filter(|_| own.is_none()) {
            f.clip_to(&edge(b.w, b.h, towards, look.w, true), stand);
        }
        for (sprite, c, a) in &bodies {
            let to = scaled(stand.pre_translate(120.0, FOOT as f32), b.w / c.w, b.h / c.h).pre_translate(-c.mid as f32, -FOOT as f32);
            blit(f.out, sprite, to, *a, look.second.is_some().then_some(&*f.clip));
        }
        f.face(p, &b, sh.drag, stand);
        f.tear(u.rem_euclid(8.4), smooth(0.3, 0.6, sh.k[2]), p, &b, stand);
        for (wear, a, sprite) in &clothes {
            f.dress(*wear, *a, sprite, sh, &b, own.as_ref().map(|(o, fit)| (o.as_ref(), fit)), stand);
        }

        // what is in the air
        if room {
            let dim = mixed_one(l, |l| l.dim);
            if dim > 0.004 {
                veil(f.out, mixed(l, |l| l.shade), dim);
            }
        }
        if let Some(m) = sounds {
            f.notes(m, sh.air);
        }
        if let Some((what, a, dir)) = act {
            f.moment(what, a, dir, s.mood == Mood::Hungry, &lamps, bites.and(cookie.as_deref()));
        }
        let waking = act.filter(|(what, ..)| *what == Act::Wake);
        if p.sleep > 0.5 || waking.is_some() {
            // the sleep bubble: breath by breath, then it bursts
            f.bubble(waking.map_or(u.rem_euclid(5.6), |(_, a, _)| 4.9 + a), b.h);
        }
        if !matches!(act, Some((Act::Feed, ..))) {
            f.thought(&sh.k, u, cookie.as_deref());
        }
        &self.out
    }
}

/// A frame being drawn.
struct Frame<'a> {
    out: &'a mut Pixmap,
    clip: &'a mut Mask,
}

#[allow(clippy::too_many_arguments)] // places and sizes, as in an SVG's attributes
impl Frame<'_> {
    fn fill(&mut self, path: &Option<Path>, ink: Ink, a: f64, to: Transform, clipped: bool) {
        if a > 0.004
            && let Some(path) = path
            && let Some(paint) = paint(&ink, a, path)
        {
            self.out.fill_path(path, &paint, FillRule::Winding, to, clipped.then_some(&*self.clip));
        }
    }
    fn stroke(&mut self, path: &Option<Path>, c: u32, w: f64, a: f64, to: Transform) {
        if a > 0.004
            && let Some(path) = path
            && let Some(paint) = paint(&Ink::Flat(c), a, path)
        {
            let stroke = Stroke { width: w as f32, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
            self.out.stroke_path(path, &paint, &stroke, to, None);
        }
    }
    fn ell(&mut self, x: f64, y: f64, rx: f64, ry: f64, ink: Ink, a: f64, to: Transform) {
        self.ell_in(x, y, rx, ry, ink, a, to, false);
    }
    fn ell_in(&mut self, x: f64, y: f64, rx: f64, ry: f64, ink: Ink, a: f64, to: Transform, clipped: bool) {
        if a > 0.004 && rx > 0.05 && ry > 0.05 {
            let fill = match ink {
                Ink::Flat(c) => Fill::Flat(flat(c)),
                Ink::Grad(g) => Fill::Grad(g.table.get_or_init(|| Disc::new(g.stops)), &g.place),
            };
            round(self.out, fill, scaled(to.pre_concat(at(x, y)), rx, ry), a, clipped.then_some(&*self.clip));
        }
    }
    /// The same, turned about its own middle.
    fn tilted(&mut self, x: f64, y: f64, rx: f64, ry: f64, degrees: f64, c: u32, a: f64, to: Transform) {
        self.ell(0.0, 0.0, rx, ry, Ink::Flat(c), a, turned(to.pre_concat(at(x, y)), degrees));
    }
    fn soft(&mut self, disc: &Disc, x: f64, y: f64, rx: f64, ry: f64, a: f64, to: Transform) {
        if a > 0.004 && rx > 0.05 && ry > 0.05 {
            soft(self.out, disc, scaled(to.pre_concat(at(x, y)), rx, ry), a);
        }
    }
    /// A drawn line that swells in its middle and runs out at its ends, as a brush would leave it: from (-x, l) to
    /// (x, r) past (0, cy).
    fn brush(&mut self, x: f64, l: f64, r: f64, cy: f64, w: f64, c: u32, a: f64, to: Transform) {
        // see-through, the fill and its outline would show where they overlap: one wider fill instead
        let half = if a < 1.0 { w * 1.21 } else { w };
        let path = Pen::at(-x, l).quad(0.0, cy - half, x, r).quad(0.0, cy + half, -x, l).close();
        self.fill(&path, Ink::Flat(c), a, to, false);
        if a >= 1.0 {
            self.stroke(&path, c, w * 0.42, 1.0, to);
        }
    }
    fn heart(&mut self, x: f64, y: f64, k: f64, r: f64, a: f64, to: Transform) {
        self.glyph(&HEART_SPRITE, x, y, k, r, a, to);
    }
    fn moon(&mut self, x: f64, y: f64, k: f64, a: f64, to: Transform) {
        self.glyph(&MOON_SPRITE, x, y, k, 0.0, a, to);
    }
    fn note(&mut self, x: f64, y: f64, k: f64, r: f64, i: usize, a: f64) {
        self.glyph(&NOTE_SPRITES[i % 3], x, y, k, r, a, HERE);
    }
    fn glyph(&mut self, s: &Sprite, x: f64, y: f64, k: f64, r: f64, a: f64, to: Transform) {
        if k > 0.01 {
            blit(self.out, s, scaled(turned(to.pre_concat(at(x, y)), r), k, k), a, None);
        }
    }
    fn clip_to(&mut self, path: &Option<Path>, to: Transform) {
        self.clip.clear();
        if let Some(p) = path {
            self.clip.fill_path(p, FillRule::Winding, true, to);
        }
    }

    // ---- the room

    /// What moves in the room behind it, and its shadow (`w`: how wide the body is against rest).
    fn surroundings(&mut self, sh: &Shown, u: f64, lamps: &Lamps, room: bool, w: f64) {
        let (p, turns) = (&sh.p, |k: usize| u / LOOP * k as f64);
        let night = sh.k[3] + sh.k[4];
        if night > 0.01 {
            // stars that take turns
            for i in 0..13 {
                let (x, y, r) = (22.0 + 196.0 * hash(i), 26.0 + 104.0 * hash(i + 40), 0.8 + 0.7 * hash(i + 9));
                if (x - 48.0).powi(2) + (y - 62.0).powi(2) > 420.0 {
                    self.ell(x, y, r, r, Ink::Flat(0xdfe6ff), night * (0.42 + 0.38 * (TAU * (turns(2 + i % 4) + hash(i + 3))).sin()), HERE);
                }
            }
        }
        if sh.k[2] > 0.01 {
            // rain on the far side of a window
            for i in 0..16 {
                let f = (turns(9 + (i % 5) * 2) + hash(i)).rem_euclid(1.0);
                let (x, y, l) = (16.0 + 208.0 * hash(i + 20), -20.0 + 214.0 * f, 9.0 + 8.0 * hash(i + 5));
                streak(self.out, (x, y), (x - l * 0.12, y + l), 0.9 + 0.7 * hash(i + 8), 0xa9d2ff, sh.k[2] * 0.34 * hill(0.0, 0.1, 0.86, 1.0, f));
            }
        }
        let dust = sh.k[0] + sh.k[1];
        if dust > 0.01 {
            // slow dust in the lamp light, some of it out of focus
            for i in 0..9 {
                let a = TAU * (turns(1 + i % 2) + hash(i));
                let (r, o) = if i % 3 == 0 { (9.0, 0.16) } else { (2.6, 0.62) };
                self.soft(&lamps.mote, 30.0 + 180.0 * hash(i + 2) + 7.0 * a.sin(), 34.0 + 120.0 * hash(i + 14) + 6.0 * a.cos(), r, r, dust * o * (0.6 + 0.4 * (a * 2.0 + i as f64).sin()), HERE);
            }
        }
        // on the floor: what the body lets through, its shadow
        let h = (-p.y / 34.0).clamp(0.0, 1.0);
        if room {
            self.soft(&lamps.through, 146.0 + p.x, 203.0, 74.0 * w, 17.0, 0.55 * (1.0 - 0.5 * h), HERE);
        }
        self.soft(&lamps.dark, 121.0 + p.x, 198.5, 76.0 * w * (1.0 - 0.24 * h), 11.0 * (1.0 - 0.3 * h), 0.72 * (1.0 - 0.6 * h), HERE);
        self.soft(&lamps.dark, 120.0 + p.x, 195.5, 60.0 * w * (1.0 - 0.3 * h), 5.5, 0.95 * (1.0 - h).powi(2), HERE);
    }

    /// Music in the air behind it: sixteen sparks hold the shape of the sound.
    fn sparks(&mut self, m: &Music, a: f64, lamps: &Lamps) {
        let f = m.at(0.0).1;
        let r = 10.0 * (-5.0 * f).exp();
        self.soft(&lamps.through, 120.0, 128.0, 104.0 + r, 96.0 + r, a * (0.16 + 0.42 * m.bass()) * (0.45 + 0.55 * (-4.0 * f).exp()), HERE);
        for (i, v) in m.bands.iter().enumerate() {
            let v = f64::from(*v).clamp(0.0, 1.0);
            let (q, r) = (PI * (1.06 + 0.88 * (i as f64 + 0.5) / 16.0), 88.0 + 17.0 * v);
            let (x, y) = (120.0 + r * q.cos(), 134.0 + r * q.sin() * 1.08);
            self.soft(if i % 3 == 1 { &lamps.through } else { &lamps.mote }, x, y, 4.0 + 9.0 * v, 4.0 + 9.0 * v, a * (0.25 + 0.75 * v), HERE);
            self.ell(x, y, 1.0 + 1.6 * v, 1.0 + 1.6 * v, Ink::Flat(WHITE), a * (0.35 + 0.65 * v), HERE);
        }
    }

    // ---- the face

    fn eye(&mut self, x: f64, y: f64, kx: f64, p: &Pose, side: f64, stand: Transform) {
        if kx < 0.12 {
            return;
        }
        let up = (p.up - if side < 0.0 { p.wink } else { 0.0 }).clamp(0.0, 1.0);
        let lo = (p.lo * (1.0 - up)).clamp(0.0, 1.0);
        let open = 1.0 - up - lo;
        let (rx, ry) = (10.6 * p.eye * kx, 13.6 * p.eye * (0.5 + 0.5 * p.sy));
        let to = stand.pre_concat(at(x, y));
        if open < 0.13 {
            // shut: a smile from below, or a lid that came down
            let (b, d, m, w, lid) = if up > lo { (1.0, 4.0, 4.0, rx * 1.04, 0.2) } else { (-1.0, 5.4, 1.5, rx * 1.1, 0.1) };
            let (e, c) = (m - b * d * 0.6, m + b * d * 1.6);
            self.ell(0.0, -ry * 0.05, rx * 1.12, ry * 0.86, Ink::Grad(&LID), lid, to);
            self.brush(w, e + 1.7, e + 1.7, c + 1.7, 2.7, PALE, 0.36, to);
            self.brush(w, e, e, c, 3.1, LINE, 1.0, to);
            return;
        }
        let (yu, bu) = (-ry * 1.12 + 2.1 * ry * up, lerp(-3.4, 3.4, up));
        let (yl, bl) = (ry * 1.12 - 2.1 * ry * lo, lerp(2.4, -5.5, lo));
        let (r, t) = (rx * 1.4, -side * p.tilt * 4.2);
        // the dent it sits in
        self.soft(&SOCKET, 0.0, ry * 0.04, rx * 1.36, ry * 1.3, 0.8 * open * open, to);
        if up > 0.06 {
            self.ell(0.0, 0.0, rx * 1.06, ry * 1.04, Ink::Grad(&LID), 0.55 * smooth(0.05, 0.3, up), to);
        }
        // a wide open eye lies whole between its lids
        let lids = up > 0.01 || lo > 0.01 || p.tilt > 0.01;
        if lids {
            let path = Pen::at(-r, yu - bu + t).quad(0.0, yu + bu, r, yu - bu - t).line(r, yl - bl).quad(0.0, yl + bl, -r, yl - bl).close();
            self.clip_to(&path, to);
        }
        let gx = p.turn.sin() * 5.0;
        self.ell_in(0.0, 1.5, rx, ry, Ink::Flat(0xf0dcff), 0.42, to, lids);
        self.ell_in(0.0, 0.0, rx, ry, Ink::Grad(&BALL), 1.0, to, lids);
        self.ell_in(gx * 0.6, ry * 0.42, rx * 0.78, ry * 0.52, Ink::Grad(&IRIS), 0.95, to, lids);
        let rim = Pen::at(-rx * 0.62, ry * 0.66).quad(0.0, ry * 1.12, rx * 0.62, ry * 0.66).quad(0.0, ry * 0.98, -rx * 0.62, ry * 0.66).close();
        self.fill(&rim, Ink::Flat(0xe3c8ff), 0.7, to, lids);
        self.ell_in(gx, ry * 0.3 * up, rx * 0.38, ry * 0.33, Ink::Grad(&GLINT), 1.0, turned(to.pre_concat(at(-rx * 0.3, -ry * 0.4)), -18.0), lids);
        self.ell_in(rx * 0.36 + gx, ry * 0.3, rx * (0.15 + 0.05 * p.wet), ry * (0.13 + 0.05 * p.wet), Ink::Flat(WHITE), 0.92, to, lids);
        self.ell_in(-rx * 0.42 + gx, ry * 0.42, rx * 0.12, ry * 0.09, Ink::Flat(WHITE), 0.75 * p.wet, to, lids);
        if up > 0.1 {
            let q = rx * (1.0 - (yu / ry).powi(2)).max(0.05).sqrt() + 0.9;
            let e = |v: f64| yu - bu * (v * v) + bu * 0.5 * (1.0 - v * v) - t * v + 0.4;
            self.brush(q, e(-q / r), e(q / r), yu + bu * 0.9 - 0.6, 2.5, LINE, smooth(0.1, 0.2, up), to);
        }
        if lo > 0.12 {
            let q = rx * (1.0 - (yl / ry).powi(2)).max(0.05).sqrt() + 0.6;
            let f = q / r;
            let e = yl + bl * (1.0 - 2.0 * f * f) * 0.5 - bl * 0.5 * f * f;
            self.brush(q, e, e, yl + bl * 0.9, 1.5, 0x5a2bb8, 0.6 * smooth(0.12, 0.35, lo), to);
        }
    }

    fn mouth(&mut self, x: f64, y: f64, kx: f64, p: &Pose, stand: Transform) {
        if kx < 0.15 {
            return;
        }
        let (w, to) = (p.mw * kx, stand.pre_concat(at(x, y)));
        let lip = || Pen::at(-w, -p.mc).quad(-w * 0.5, p.md + p.ms, 0.0, p.mm).quad(w * 0.5, p.md - p.ms, w, -p.mc);
        if p.mo <= 0.5 {
            let lip = lip().open();
            self.stroke(&lip, PALE, 2.1, 0.36, to.pre_concat(at(0.0, 1.6)));
            self.stroke(&lip, LINE, 2.7, 1.0, to);
            return;
        }
        let (d, low, side) = (p.mo, p.mo + p.md * 0.6, p.mo * 0.75 + p.md * 0.5);
        let shape = lip().cubic((w * 0.98, side), (w * 0.55, low), 0.0, low).cubic((-w * 0.55, low), (-w * 0.98, side), -w, -p.mc).close();
        self.fill(&shape, Ink::Flat(PALE), 0.3, to.pre_concat(at(0.0, 1.5)), false);
        self.fill(&shape, Ink::Grad(&MAW), 1.0, to, false);
        self.stroke(&shape, LINE, 2.0, 1.0, to);
        self.clip_to(&shape, to);
        self.ell_in(0.0, d * 1.02 + p.md * 0.6, w * 0.72, d * 0.52, Ink::Grad(&TONGUE), 1.0, to, true);
        self.ell_in(-w * 0.16, d * 0.72 + p.md * 0.6, w * 0.22, d * 0.09, Ink::Flat(WHITE), 0.5, to, true);
        self.stroke(&lip().open(), LINE, 2.6, fall(3.0, 7.0, d), to);
    }

    /// Features sit on the round of the body: their place is an angle, and the turn of the head moves them round it.
    fn face(&mut self, p: &Pose, b: &Body, drag: (f64, f64, f64), stand: Transform) {
        let up = |f: f64| FOOT - b.h * f + p.nod + drag.1 * 0.35;
        let put = |a: f64| {
            let th = a + p.turn;
            (th.cos() > 0.05).then(|| (120.0 + 63.0 * b.wide * th.sin() + drag.0 * 0.25, th.cos() / a.cos()))
        };
        for (side, puff) in [(-1.0, p.puff_l), (1.0, p.puff_r)] {
            let Some((x, c)) = put(0.655 * side) else { continue };
            let y = up(0.372);
            if puff > 0.02 {
                let s = 0.75 + 0.35 * puff;
                self.ell(x + side * 1.5, y + 1.0, 15.0 * c * s, 12.5 * s, Ink::Grad(&PUFF), (puff * 1.3).min(1.0), stand);
            }
            let s = 1.0 + 0.15 * p.blush;
            self.soft(&BLUSH, x, y + 0.5, 12.5 * c * s, 8.0 * s, (p.blush * 0.95).clamp(0.0, 1.0), stand);
            self.ell(x - 3.0, y - 2.6, 2.6 * c, 1.2, Ink::Flat(WHITE), 0.3 * p.blush.clamp(0.0, 1.0), stand);
        }
        if let Some((x, c)) = put(0.0) {
            self.mouth(x, up(0.325) + p.my, c, p, stand);
        }
        for side in [-1.0, 1.0] {
            let Some((x, c)) = put(0.362 * side) else { continue };
            let y = up(0.487);
            self.eye(x, y, c, p, side, stand);
            if p.brow > 0.02 {
                let (w, by, t) = (6.0 * c, y - 18.5 * p.eye + p.brow_y, side * p.brow_t * 3.4);
                self.stroke(&Pen::at(x - w, by - t).quad(x, by - 2.6, x + w, by + t).open(), 0x4a1fa6, 3.1, 0.85 * p.brow, stand);
            }
        }
    }

    /// A tear wells up at the lid, lets go, runs down the round of the cheek. `c`: seconds in its cycle.
    fn tear(&mut self, c: f64, a: f64, p: &Pose, b: &Body, stand: Transform) {
        let f = c - 3.4;
        if a <= 0.0 || !(0.0..=2.5).contains(&f) {
            return;
        }
        let r = (f - 1.05).max(0.0);
        let run = 27.0 * smooth(0.0, 1.25, r);
        let x = 120.0 + 63.0 * b.wide * (0.40 + p.turn).sin() + 2.0 + 0.12 * run;
        let y = FOOT - b.h * 0.487 + p.nod + 11.0 + run;
        let q = (1.2 + 2.6 * smooth(0.0, 1.0, f)) * fall(1.1, 1.4, r);
        if q < 0.2 {
            return;
        }
        let top = y - q * 1.9 * (1.0 + 0.35 * hill(0.0, 0.2, 0.6, 1.0, r));
        let drop = Pen::at(x, top)
            .cubic((x + q * 0.5, y - q * 0.9), (x + q, y - q * 0.3), x + q, y + q * 0.25)
            .cubic((x + q, y + q * 1.4), (x - q, y + q * 1.4), x - q, y + q * 0.25)
            .cubic((x - q, y - q * 0.3), (x - q * 0.5, y - q * 0.9), x, top)
            .close();
        self.fill(&drop, Ink::Grad(&TEAR), a, stand, false);
        self.ell(x - q * 0.34, y - q * 0.1, q * 0.26, q * 0.4, Ink::Flat(WHITE), 0.95 * a, stand);
    }

    /// A piece of clothing, `a` of the way on. `own`: on the user's own body picture.
    fn dress(&mut self, wear: Wear, a: f64, sprite: &Sprite, sh: &Shown, b: &Body, own: Option<(&Picture, &Fit)>, stand: Transform) {
        let (hold, across, down, loose) = wear.fit();
        let (z, p, drag) = (Shape::Rest.size(), &sh.p, sh.drag);
        let (mut w, mut h, mut x) = (b.w, b.h, 120.0);
        if let Some((o, fit)) = own {
            // it is as wide as what is seen of the picture; a hat sits by its top, as low as the eyes let it; what is on
            // the face stays with the face
            w = ((o.seen.2 - o.seen.0) * fit.size * p.sx).clamp(b.w * 0.75, b.w * 1.4);
            if !matches!(wear, Wear::Straw | Wear::Headphones) {
                x += ((o.seen.0 + o.seen.2) / 2.0 - 120.0) * fit.size + fit.x;
                if wear != Wear::Scarf {
                    h = (((FOOT - o.seen.1) * fit.size - fit.y).min(168.0) * p.sy).max(b.h * 0.9);
                }
            }
        }
        let (kx, ky) = (1.0 + (w / z.w - 1.0) * across, 1.0 + (h / z.h - 1.0) * down);
        let glide = match wear {
            Wear::Straw => 9.0,
            Wear::Scarf => 1.0,
            _ => 2.5,
        } * p.turn.sin();
        // put on from above, taken off the same way
        let lift = 14.0 * (1.0 - a) * (1.0 - a);
        let y = FOOT - h * (FOOT - hold) / z.h - lift + drag.1.clamp(-9.0, 5.0) * 0.45 * loose;
        let to = turned(stand.pre_concat(at(x + glide + drag.0 * 0.3 * loose, y)), (drag.0 * 0.75 + drag.2 * 0.55).clamp(-12.0, 12.0) * loose);
        blit(self.out, sprite, scaled(to, kx, ky).pre_translate(-120.0, -hold as f32), a, None);
    }

    // ---- things in the air

    /// Notes rise with the louder bands: one is born on every beat and lives four.
    fn notes(&mut self, m: &Music, a: f64) {
        let (k, p) = m.at(0.0);
        for i in 0..4 {
            let (age, born) = (p + i as f64, (k + 16 - i) % 16);
            let (side, v, f) = (if born % 2 == 1 { 1.0 } else { -1.0 }, f64::from(m.bands[born * 5 % 16]).clamp(0.0, 1.0), age / 4.0);
            let x = 120.0 + side * (96.0 - 34.0 * f * f + 4.0 * (TAU * f * 1.2 + born as f64).sin());
            let k = (1.0 + 0.45 * v) * smooth(0.0, 0.18, age) * (1.0 + 0.5 * ring(age * m.period, 3.0, 6.0));
            self.note(x, 122.0 - 88.0 * f, k, side * 9.0 + 11.0 * (PI * age).sin(), born, a * fall(0.62, 1.0, f) * (0.7 + 0.3 * v));
        }
    }

    /// What it wants, in a thought with a picture and no words (owner, 2026-10-16). `k`: how much of each mood.
    fn thought(&mut self, k: &[f64; 5], u: f64, cookie: Option<&Sprite>) {
        let most = k[1].max(k[2]).max(k[3]);
        if most < 0.02 {
            return;
        }
        let size = lerp(0.5, 1.0, most) * (1.0 + 0.012 * (TAU * u / 2.1).sin());
        let beat = 1.0 + 0.07 * (TAU * u / 1.4).sin().max(0.0).powi(3);
        let (bob, a) = (1.8 * (TAU * u / 4.2).sin(), smooth(0.0, 0.6, most));
        let (x, y) = (184.0, 57.0 + bob);
        let to = scaled(at(x, 78.0), size, size).pre_translate(-x as f32, -78.0);
        for (x, y, r) in [(163.0, 97.0 + 0.4 * bob, 3.4), (170.0, 87.0 + 0.7 * bob, 5.4), (x, y, 24.0)] {
            self.ell(x, y, r, r * 0.97, Ink::Grad(&BUBBLE), a, to);
            self.tilted(x - r * 0.38, y - r * 0.46, r * 0.3, r * 0.17, -34.0, WHITE, 0.95 * a, to);
        }
        if k[1] >= most {
            self.ell(x + 1.0, y + 14.0, 15.0, 4.0, Ink::Flat(0x6a4a9e), 0.22 * a, to);
            if let Some(c) = cookie {
                let to = scaled(turned(to.pre_concat(at(x, y - 0.5)), 6.0 * (TAU * u / 4.2).sin()), 0.74 * beat, 0.74 * beat);
                blit(self.out, c, to.pre_translate(-COOKIE.0 as f32, -COOKIE.1 as f32), a, None);
            }
        } else if k[2] >= most {
            self.heart(x, y + 1.5, 1.2 * beat, 0.0, a, to);
        } else {
            self.moon(x, y, 1.16 * (0.5 + 0.5 * beat), a, to);
        }
        self.fingertip(if k[1] >= most { 2 } else { i32::from(k[2] >= most) }, u, a, to);
    }
    /// How to give it what it wants, beside the thought and without words (owner's pick, 2026-10-16): a fingertip that taps
    /// once (a press), twice (a double press), or stays down while a ring fills (0: a hold); on the loop's grid.
    fn fingertip(&mut self, taps: i32, u: f64, a: f64, to: Transform) {
        let p = (u % (LOOP / 8.0)) / (LOOP / 8.0);
        let (x, y) = (208.0, 106.0);
        let mut down = 0.0f64;
        for i in 0..taps {
            let from = 0.06 + 0.2 * f64::from(i);
            down = down.max(hill(from, from + 0.04, from + 0.06, from + 0.11, p));
            // the tap runs out as a ring
            let q = (p - from - 0.05) / 0.24;
            if (0.0..1.0).contains(&q) {
                let r = 7.5 + q * 11.0;
                self.stroke(&oval(x, y, r, r), PALE, 2.4 * (1.0 - 0.5 * q), 0.9 * (1.0 - q) * a, to);
            }
        }
        if taps == 0 {
            down = hill(0.06, 0.1, 0.78, 0.84, p);
            let filled = ((p - 0.1) / 0.64).clamp(0.0, 1.0);
            if filled > 0.01 {
                self.stroke(&Pen::at(x, y - 13.0).round((x, y), 13.0, -PI / 2.0, TAU * filled).open(), PALE, 3.0, 0.95 * fall(0.78, 0.88, p) * a, to);
            }
        }
        let r = lerp(7.4, 5.8, down);
        self.ell(x, y + 1.4, r + 0.6, r + 0.4, Ink::Flat(0x1b0d3a), 0.30 * a, to);
        self.ell(x, y, r, r, Ink::Grad(&BUBBLE), a, to);
    }

    /// The bubble at a sleeper's mouth, `c` seconds into its breath; it bursts at 5.
    fn bubble(&mut self, c: f64, h: f64) {
        let r = 11.0 * smooth(0.5, 4.9, c) * (1.0 + 0.05 * (TAU * c / 1.4).sin());
        let (x, y) = (127.0 + r * 0.92, FOOT - h * 0.325 + 2.0 + r * 0.12);
        if c > 0.5 && c < 5.0 {
            self.ell(x, y, r, r * (1.0 + 0.03 * (TAU * c / 0.7).sin()), Ink::Grad(&SOAP), 1.0, HERE);
            self.tilted(x - r * 0.4, y - r * 0.45, r * 0.26, r * 0.15, -38.0, WHITE, 0.95, HERE);
            self.ell(x + r * 0.42, y + r * 0.46, r * 0.1, r * 0.08, Ink::Flat(WHITE), 0.7, HERE);
        }
        let f = (c - 5.0) / 0.34;
        if f > 0.0 && f < 1.0 {
            for i in 0..8 {
                let (q, r, s) = (TAU * (i as f64 + 0.3) / 8.0, 11.0 + 9.0 * f.sqrt(), 1.5 * (1.0 - f * 0.6));
                self.ell(137.0 + r * q.cos(), FOOT - h * 0.3 + r * q.sin() + 5.0 * f * f, s, s, Ink::Flat(0xe6eeff), 0.95 * (1.0 - f), HERE);
            }
        }
    }

    /// Hearts, the cookie and its crumbs, the light its landing knocks up. `a`: seconds since the moment began; `wish`:
    /// it was hungry, the cookie comes out of its thought.
    fn moment(&mut self, what: Act, a: f64, dir: f64, wish: bool, lamps: &Lamps, cookie: Option<&Sprite>) {
        let pop = |f: f64, from: f64, s: f64, beats: f64, d: f64| smooth(0.0, from, f) * (1.0 + 0.45 * ring(f * s, beats, d));
        match what {
            Act::Pet => {
                for (i, (t0, x, k)) in [(0.32, -34.0, 1.0), (0.62, 38.0, 1.25), (0.92, -48.0, 1.1), (1.2, 24.0, 0.85), (1.45, 52.0, 1.0)].into_iter().enumerate() {
                    let (f, n) = ((a - t0) / 1.05, i as f64);
                    if f > 0.0 && f < 1.0 {
                        let y = 104.0 - 20.0 * hash(i) - 56.0 * (1.0 - (1.0 - f).powf(1.7));
                        self.heart(120.0 + x + 5.0 * (TAU * f * 1.1 + n * 2.0).sin(), y, k * pop(f, 0.16, 1.05, 3.2, 6.0), 14.0 * (TAU * f * 0.9 + n).sin(), fall(0.68, 1.0, f), HERE);
                    }
                }
            }
            Act::Feed => {
                let (x0, gone) = (1.0 - smooth(0.0, 0.42, a), smooth(BITE[2] - 0.13, BITE[2] + 0.01, a));
                if let Some(sprite) = cookie {
                    let shake = |k: f64, beats: f64, d: f64| BITE.iter().map(|b| k * ring(a - b, beats, d)).sum::<f64>();
                    // the cookie it thought of drops out of the thought; else it is handed in from the side
                    let (from, down, roll, small) = if wish { (13.0 * x0, 106.0 * (1.0 - (1.0 - x0).powi(2)), -18.0, lerp(0.98, 0.74, x0)) } else { (100.0 * x0 * x0, 34.0 * x0, -60.0, 0.98) };
                    let x = lerp(171.0 + from + shake(4.0, 4.0, 9.0), 143.0, gone);
                    let y = lerp(163.0 - down + 13.0 * ring(a - 0.36, 2.2, 6.0) + 1.4 * (TAU * a * 1.3).sin(), 161.0, gone);
                    let k = lerp(small, 0.22, gone);
                    let to = scaled(turned(at(x, y), roll * x0 + shake(13.0, 3.2, 7.0)), k, k);
                    blit(self.out, sprite, to.pre_translate(-COOKIE.0 as f32, -COOKIE.1 as f32), 1.0, None);
                }
                if wish && a < 0.3 {
                    for i in 0..10 {
                        let (q, r, f) = (TAU * i as f64 / 10.0, 22.0 + 16.0 * (a / 0.3).sqrt(), 1.0 - a / 0.3);
                        self.ell(184.0 + r * q.cos(), 57.0 + r * q.sin(), 3.4 * f, 3.4 * f, Ink::Flat(0xf4eeff), f, HERE);
                    }
                }
                for (j, b) in BITE.into_iter().enumerate() {
                    let f = a - b;
                    if f > 0.0 && f < 0.62 {
                        for i in 0..7 {
                            let x = 146.0 + (-62.0 + 120.0 * hash(i + 7 * j)) * f;
                            let y = 158.0 + (-8.0 - 105.0 * hash(i * 3 + 30 + j)) * f + 0.5 * 330.0 * f * f;
                            let (y, r, a) = (y.min(200.0 + 4.0 * hash(i)), 1.1 + 1.3 * hash(i + 3), fall(0.42, 0.62, f));
                            self.ell(x, y, r, r * 0.85, Ink::Flat(0xb06a2c), a, HERE);
                            self.ell(x - r * 0.25, y - r * 0.3, r * 0.6, r * 0.45, Ink::Flat(0xffd08a), a, HERE);
                        }
                    }
                }
                let f = (a - 2.74) / 0.64;
                if f > 0.0 && f < 1.0 {
                    self.heart(163.0 + 4.0 * (5.0 * f).sin(), 92.0 - 26.0 * f, 1.15 * smooth(0.0, 0.2, f) * (1.0 + 0.4 * ring(f * 0.64, 3.4, 7.0)), 12.0, fall(0.65, 1.0, f), HERE);
                }
            }
            Act::Play | Act::Greet => {
                // it lands: the light on the floor is knocked up
                let hits = if what == Act::Play { [(0.5, if dir < 0.0 { -16.0 } else { 16.0 }, 1.0), (0.86, 4.0, 0.6)] } else { [(1.08, 0.0, 1.3), (1.5, 0.0, 0.9)] };
                for (t0, x, k) in hits {
                    let f = (a - t0) / 0.42;
                    if f > 0.0 && f < 1.0 {
                        for i in 0..6 {
                            let (d, q) = (if i < 3 { -1.0 } else { 1.0 }, (i % 3) as f64 / 2.0);
                            let r = (6.0 + 5.0 * hash(i + 2)) * k * (0.55 + 0.8 * f);
                            let (x, y) = (120.0 + x + d * (60.0 + (10.0 + 26.0 * q) * k * f.sqrt()), 198.0 - (2.0 + 13.0 * hash(i + 11)) * k * f * (1.7 - f));
                            self.soft(&lamps.mote, x, y, r, r * 0.62, 0.6 * (1.0 - f) * (1.0 - f * 0.3), HERE);
                        }
                    }
                }
                if what == Act::Greet {
                    for (t0, x, k) in [(0.72, -58.0, 1.0), (0.8, 60.0, 1.2), (1.75, -46.0, 0.9), (1.95, 50.0, 1.0_f64)] {
                        let (f, side) = ((a - t0) / 0.95, if x > 0.0 { 16.0 } else { -16.0 });
                        if f > 0.0 && f < 1.0 {
                            self.heart(120.0 + x * (1.0 + 0.25 * f), 98.0 - 44.0 * f + 8.0 * f * f, k * pop(f, 0.16, 1.0, 3.2, 6.0), side + 8.0 * (TAU * f).sin(), fall(0.66, 1.0, f), HERE);
                        }
                    }
                }
            }
            Act::Yawn | Act::Wake => {}
        }
    }
}

// ---------------------------------------------------------------- the step of the music

/// What is heard now ([`super::beat`]).
#[derive(Debug, Clone, Copy)]
pub struct Heard {
    pub bands: [f32; 16],
    /// Seconds since the last beat heard.
    pub since_beat: f64,
    /// The tempo the listener is sure of: seconds from beat to beat, and since the last beat of it.
    pub grid: Option<(f64, f64)>,
}

/// No more than one step in so long: on every beat (96 to 169 hops a minute on the owner's songs) it "jumps mega fast"
/// (his words, 2026-12-21), so over 88 beats a minute it steps on every second one.
const STEP: f64 = 60.0 / 88.0;

/// A hop, from the ground to the ground.
const HOP: f64 = 0.62;

/// Another tempo counts once it has been heard for so long, seconds: in quiet parts the beats alone gave 98, 159 and
/// 182 a minute in a song of 140.
const NEW_TEMPO: f64 = 4.0;

/// Keeps the step: a place in the pattern that only ever goes on, pulled gently to the beat that is heard.
#[derive(Debug, Default)]
struct Dancer {
    /// Steps danced so far; None while it does not dance.
    pos: Option<f64>,
    /// Seconds from step to step.
    period: f64,
    /// Another tempo than the one danced to, and since when it is heard.
    other: Option<(f64, f64)>,
    /// When it was last asked, and the music last heard (seconds).
    at: f64,
    heard: f64,
    bands: [f32; 16],
    /// When the last beats were heard.
    beats: VecDeque<f64>,
    /// The tempo in them, a beat on it, and how many beats in a row said so.
    guess: Option<(f64, f64, u32)>,
    /// When there was a tempo last.
    sure: f64,
}

/// So long before the beat it starts, for the way to the deck: drawing, the encoder, USB and the dial's own decoder.
const LEAD: f64 = 0.045;

/// So long it dances on through a part of the song without a beat, seconds.
const BREAK: f64 = 8.0;

/// The tempo in a few beats heard (their times in seconds): the period between 70 and 180 a minute that most of the
/// gaps between them are whole times of, and a beat on it. None when they keep no step. Beats missed or doubled do not
/// throw it off: real music gave gaps of 472, 929, 290 and 871 ms (2026-10-19).
fn tempo_of(beats: &VecDeque<f64>) -> Option<(f64, f64)> {
    let last = *beats.back()?;
    if beats.len() < 8 {
        return None;
    }
    let on = |period: f64| {
        let (mut s, mut c) = (0.0, 0.0);
        for b in beats {
            let a = TAU * (b - last) / period;
            (s, c) = (s + a.sin(), c + a.cos());
        }
        let n = beats.len() as f64;
        // how well they agree, 0..1, and where they fall against the last one
        ((s * s + c * c).sqrt() / n, s.atan2(c) / TAU * period)
    };
    // a gentle lean towards 120 a minute, against half and double tempo
    let score = |period: f64| on(period).0 - 0.12 * (period / 0.5).log2().abs();
    let best = (0..=250).map(|i| lerp(60.0 / 180.0, 60.0 / 70.0, f64::from(i) / 250.0)).max_by(|a, b| score(*a).total_cmp(&score(*b)))?;
    let (sure, off) = on(best);
    (sure > 0.76).then_some((best, last + off))
}

impl Dancer {
    /// The music at `now` (seconds), or None when there is none to dance to. It begins once there is a tempo (talk has
    /// none) and goes on through a break in it.
    fn step(&mut self, now: f64, heard: Option<&Heard>) -> Option<Music> {
        let past = (now - self.at).clamp(0.0, 0.5);
        self.at = now;
        let Some(h) = heard else {
            // one breath of quiet is not the end of the song
            if now - self.heard > 0.6 {
                (self.pos, self.beats, self.guess, self.other) = (None, VecDeque::new(), None, None);
            }
            let pos = self.pos.as_mut()?;
            *pos += past / self.period;
            self.bands = self.bands.map(|b| b * 0.8);
            return Some(Music { pos: *pos, period: self.period, bands: self.bands });
        };
        (self.heard, self.bands) = (now, h.bands);
        let beat = now - h.since_beat;
        if h.since_beat < 1.0 && self.beats.back().is_none_or(|b| beat - b > 0.12) {
            self.beats.push_back(beat);
            while self.beats.len() > 10 || self.beats.front().is_some_and(|b| now - b > 7.0) {
                self.beats.pop_front();
            }
            let times = |period: f64| self.guess.filter(|g| (g.0 - period).abs() < period * 0.04).map_or(1, |g| g.2 + 1);
            self.guess = tempo_of(&self.beats).map(|(period, beat)| (period, beat, times(period)));
        }
        // the listener's own tempo; while it is not sure of one, the one the beats themselves keep
        let guess = self.guess.filter(|g| g.2 >= 4 && now - g.1 < 2.0);
        let tempo = h.grid.or(guess.map(|(period, beat, _)| (period, now - beat)));
        if let Some((mut beat, since)) = tempo.filter(|t| t.0 > 0.1 && t.0 < 3.0) {
            // the pattern is made for up to 88 steps a minute
            let mut beats = 1.0;
            while beat > 2.0 * STEP {
                beat /= 2.0;
            }
            while beat * beats < STEP {
                beats *= 2.0;
            }
            self.sure = now;
            let same = |a: f64, b: f64| (a - b).abs() < b * 0.06;
            // the song's own tempo, also where it is heard at half or double time
            let folded = [1.0, 2.0, 0.5].into_iter().find(|k| same(beat * beats * k, self.period));
            let step = match (self.pos, folded) {
                (Some(_), Some(k)) => {
                    self.other = None;
                    Some((beat * beats * k, beats * k))
                }
                (None, _) => Some((beat * beats, beats)),
                // another song, or a wrong guess: not at once
                _ => {
                    let from = self.other.filter(|(o, _)| same(beat, *o)).map_or(now, |(_, from)| from);
                    self.other = Some((beat, from));
                    (now - from >= NEW_TEMPO).then_some((beat * beats, beats))
                }
            };
            let Some((period, beats)) = step else {
                self.pos = self.pos.map(|pos| pos + past / self.period);
                return Some(Music { pos: self.pos?, period: self.period, bands: self.bands });
            };
            (self.period, self.other) = (period, None);
            let step = past / period;
            // which beat of the step it is stays as it began: the beats heard do not tell
            let there = (since + LEAD) / beat;
            self.pos = Some(match self.pos {
                None => there.rem_euclid(1.0) / beats,
                Some(pos) => {
                    let of = beats.max(1.0);
                    let off = ((there - (pos + step) * of + 0.5).rem_euclid(1.0) - 0.5) / of;
                    // never back: a move that began goes on
                    pos + step + (off * (past * 4.0).min(1.0)).max(-0.6 * step)
                }
            });
        } else if now - self.sure > BREAK {
            self.pos = None;
        } else if let Some(pos) = self.pos.as_mut() {
            *pos += past / self.period;
        }
        Some(Music { pos: self.pos?, period: self.period, bands: self.bands })
    }
}

// ---------------------------------------------------------------- the stage

/// What the engine wants to see now.
pub struct Wish<'a> {
    /// Seconds in the loop at rest ([`super::pet::loop_clock`]).
    pub t: f64,
    pub mood: Mood,
    pub look: f32,
    /// What it does, since when, and which way.
    pub act: Option<(Act, Instant, f64)>,
    pub outfit: Option<Wear>,
    /// What is heard, while it may dance.
    pub heard: Option<Heard>,
    /// The user's own body picture, by name.
    pub body: Option<(&'a str, Fit)>,
}

/// A frame to be drawn ([`Stage::draw`]).
pub struct Plan {
    state: State,
    shown: Shown,
    body: Option<(String, Fit)>,
    /// It is at rest: a frame of the loop, by this number, the same each time round.
    pub rest: Option<u64>,
}

/// What a change of is eased.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Now {
    mood: Mood,
    act: Option<Instant>,
    outfit: Option<Wear>,
    dances: bool,
}

/// Mochi on the dial: what it showed last, and the way from there to what it shows next.
#[derive(Default)]
pub struct Stage {
    painter: Painter,
    dancer: Dancer,
    began: Option<Instant>,
    now: Option<Now>,
    last: Option<(Shown, Instant)>,
    /// From what, since when, for how long.
    ease: Option<(Shown, Instant, f64)>,
    /// Something moves that is not the loop at rest.
    live: bool,
}

/// A new mood, music or piece of clothing comes in this long; a new moment starts at once, with the jump taken off.
const EASE: f64 = 0.3;
const EASE_ACT: f64 = 0.12;

impl Stage {
    /// Whether the last frame was no frame of the kept loop: the next one is drawn, too.
    pub fn live(&self) -> bool {
        self.live
    }

    pub fn plan(&mut self, wish: &Wish, at: Instant) -> Plan {
        let since = |from: Instant| at.saturating_duration_since(from).as_secs_f64();
        let clock = since(*self.began.get_or_insert(at)) + 10.0;
        // it sleeps through music
        let music = if wish.mood == Mood::Asleep { self.dancer.step(clock, None) } else { self.dancer.step(clock, wish.heard.as_ref()) };
        let act = wish.act.map(|(a, from, dir)| (a, since(from), dir)).filter(|(a, age, _)| *age < a.seconds());
        let state = State { t: wish.t, mood: wish.mood, act, look: f64::from(wish.look), music, outfit: wish.outfit };
        let now = Now { mood: wish.mood, act: act.and(wish.act).map(|(_, from, _)| from), outfit: wish.outfit, dances: state.dancing().is_some() };
        if let (Some(before), Some((last, when))) = (self.now, self.last)
            && before != now
            && since(when) < 0.5
        {
            // a moment that ran to its end is back where the mood is
            let over = Now { act: None, ..before } == now;
            let quick = Now { act: now.act, ..before } == now;
            if !over {
                self.ease = Some((last, at, if quick { EASE_ACT } else { EASE }));
            }
        }
        self.now = Some(now);
        let mut shown = shown(&state);
        self.ease = self.ease.filter(|(_, from, long)| since(*from) < *long);
        if let Some((from, start, long)) = &self.ease {
            shown = from.mix(&shown, smooth(0.0, *long, since(*start)));
        }
        self.last = Some((shown, at));
        self.live = self.ease.is_some() || now.act.is_some() || now.dances;
        let rest = (!self.live).then(|| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            ((wish.t * 1000.0).round() as u64, wish.mood, wish.look.to_bits(), wish.outfit).hash(&mut h);
            if let Some((name, f)) = &wish.body {
                (name, f.size.to_bits(), f.x.to_bits(), f.y.to_bits()).hash(&mut h);
            }
            h.finish()
        });
        Plan { state, shown, body: wish.body.map(|(n, f)| (n.to_string(), f)), rest }
    }

    /// The frame's pixels. `room`: false over a scene of the living deck (empty where nothing is). `own`: draws the
    /// user's own body picture by name, two pixels to one in [`BOX`], standing on its bottom edge.
    pub fn draw(&mut self, plan: &Plan, room: bool, own: impl FnOnce(&str) -> Option<Pixmap>) -> &Pixmap {
        // a picture that is gone: Mochi's own body
        let fit = plan.body.as_ref().filter(|(name, _)| self.painter.own(name, own)).map(|(_, f)| *f);
        self.painter.draw(&plan.shown, &plan.state, fit, room)
    }
}

/// One frame by itself, for a picture in the window.
pub fn still(state: &State, body: Option<(&str, Fit)>, own: impl FnOnce(&str) -> Option<Pixmap>) -> Pixmap {
    let plan = Plan { state: *state, shown: shown(state), body: body.map(|(n, f)| (n.to_string(), f)), rest: None };
    Stage::default().draw(&plan, true, own).clone()
}

/// The picture turned clockwise by 0, 90, 180 or 270 degrees, as the dial is mounted.
pub fn upright(p: &Pixmap, rotation: i32) -> std::borrow::Cow<'_, Pixmap> {
    let place: fn(usize, usize) -> (usize, usize) = match rotation.rem_euclid(360) {
        90 => |x, y| (D - 1 - y, x),
        180 => |x, y| (D - 1 - x, D - 1 - y),
        270 => |x, y| (y, D - 1 - x),
        _ => return std::borrow::Cow::Borrowed(p),
    };
    let mut out = blank();
    let to = out.data_mut().as_chunks_mut::<4>().0;
    for (i, c) in p.data().as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = place(i % D, i / D);
        to[y * D + x] = *c;
    }
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const ALL: [Mood; 5] = [Mood::Happy, Mood::Hungry, Mood::Sad, Mood::Sleepy, Mood::Asleep];
    const ACTS: [Act; 6] = [Act::Pet, Act::Feed, Act::Play, Act::Yawn, Act::Greet, Act::Wake];

    fn wish(t: f64, mood: Mood) -> Wish<'static> {
        Wish { t, mood, look: 0.0, act: None, outfit: None, heard: None, body: None }
    }
    fn heard(since_beat: f64, grid: Option<(f64, f64)>) -> Option<Heard> {
        Some(Heard { bands: [0.5; 16], since_beat, grid })
    }

    #[test]
    fn it_dresses_by_the_date() {
        for (month, day, wear) in [
            (12, 1, Wear::Santa),
            (12, 30, Wear::Santa),
            (12, 31, Wear::Crown),
            (1, 1, Wear::Crown),
            (1, 6, Wear::Crown),
            (1, 7, Wear::Scarf),
            (2, 28, Wear::Scarf),
            (3, 1, Wear::Wreath),
            (5, 31, Wear::Wreath),
            (6, 1, Wear::Straw),
            (8, 31, Wear::Straw),
            (9, 1, Wear::Acorn),
            (10, 19, Wear::Acorn),
            (10, 20, Wear::Witch),
            (10, 31, Wear::Witch),
            (11, 30, Wear::Acorn),
        ] {
            assert_eq!(outfit_for(month, day), wear, "{month}-{day}");
        }
        assert_eq!((outfit_of("", 12, 24), outfit_of("auto", 12, 24)), (Some(Wear::Santa), Some(Wear::Santa)));
        assert_eq!((outfit_of("none", 12, 24), outfit_of("scarf", 12, 24)), (None, Some(Wear::Scarf)));
    }

    #[test]
    fn every_offered_piece_of_clothing_is_one() {
        let pet = super::super::actions::catalog().into_iter().find(|a| a.id == super::super::pet::ACTION).unwrap();
        let of = |key: &str| match pet.params.iter().find(|p| p.key == key).map(|p| &p.kind) {
            Some(super::super::actions::ParamKind::Select { options }) => options.iter().map(|o| o.0.clone()).collect::<Vec<_>>(),
            _ => panic!("{key}"),
        };
        let worn: std::collections::HashSet<_> = of("outfit").iter().filter(|o| !["auto", "none"].contains(&o.as_str())).map(|o| outfit_of(o, 9, 1).unwrap()).collect();
        assert_eq!(worn.len(), WEARS.len(), "all eight, each by its own name");
        assert_eq!(of("dance"), ["on", "off"]);
    }

    #[test]
    fn its_rest_repeats_to_the_pixel_after_420_frames() {
        let (mut stage, now) = (Stage::default(), Instant::now());
        for mood in ALL {
            for t in [0.0, 4.32, 11.0] {
                // the loop's clock gives the same number a round later; the pose does not depend on it
                let a = shown(&State { t, mood, act: None, look: 0.4, music: None, outfit: None }).p;
                let b = shown(&State { t: t + LOOP, mood, act: None, look: 0.4, music: None, outfit: None }).p;
                assert!((a.sx - b.sx).abs() + (a.lean - b.lean).abs() + (a.up - b.up).abs() + (a.nod - b.nod).abs() < 1e-6, "{mood:?} at {t}");
            }
            // round the seam it goes on: the last frame and the first are neighbours
            let step = |t: f64| shown(&State { t, mood, act: None, look: 0.0, music: None, outfit: None }).p;
            let (a, b) = (step(LOOP - 0.04), step(0.0));
            assert!((a.sy - b.sy).abs() < 0.01 && (a.lean - b.lean).abs() < 0.5 && (a.nod - b.nod).abs() < 0.8, "{mood:?}");
        }
        // drawn again after other frames: the same number and the same pixels
        let calm = |stage: &mut Stage, at: Instant| {
            let plan = stage.plan(&wish(4.32, Mood::Sad), at);
            (plan.rest, stage.draw(&plan, true, |_| None).clone())
        };
        let first = calm(&mut stage, now);
        assert!(first.0.is_some());
        let plan = stage.plan(&Wish { act: Some((Act::Pet, now, 1.0)), ..wish(4.36, Mood::Sad) }, now + Duration::from_millis(500));
        assert!(plan.rest.is_none() && stage.live(), "a moment is no frame of the loop");
        stage.draw(&plan, true, |_| None);
        let again = calm(&mut stage, now + Duration::from_secs(60));
        assert!(first.0 == again.0 && first.1.data() == again.1.data());
        // another moment, mood, look or outfit is another frame
        let mut key = |w: Wish| {
            stage.now = None;
            stage.plan(&w, now + Duration::from_secs(90)).rest.unwrap()
        };
        let keys = [
            key(wish(4.32, Mood::Sad)),
            key(wish(4.36, Mood::Sad)),
            key(wish(4.32, Mood::Happy)),
            key(Wish { look: 0.3, ..wish(4.32, Mood::Sad) }),
            key(Wish { outfit: Some(Wear::Crown), ..wish(4.32, Mood::Sad) }),
            key(Wish { body: Some(("a.png", Fit { size: 1.0, x: 0.0, y: 0.0 })), ..wish(4.32, Mood::Sad) }),
        ];
        assert_eq!(keys.iter().collect::<std::collections::HashSet<_>>().len(), keys.len());
        assert_eq!(Some(keys[0]), first.0);
    }

    #[test]
    fn finds_the_tempo_in_a_few_beats() {
        for bpm in [72.0, 90.0, 120.0, 128.0, 174.0] {
            let period = 60.0 / bpm;
            // beats 3 and 6 were missed, one was heard twice as fast, all of them a little off
            let beats: VecDeque<f64> = [0.0, 1.0, 2.0, 4.0, 5.0, 5.5, 7.0, 8.0, 9.0, 10.0].iter().enumerate().map(|(i, b)| 7.0 + b * period + 0.008 * (i as f64 * 2.4).sin()).collect();
            let (found, beat) = tempo_of(&beats).unwrap_or_else(|| panic!("{bpm}"));
            // the hit between two beats fits twice as fast, too: a slow song may be danced to at double time
            let period = if found < period * 0.75 { period / 2.0 } else { period };
            assert!((found - period).abs() < period * 0.02, "{bpm}: {:.1}", 60.0 / found);
            let off = ((beat - 7.0) / period).rem_euclid(1.0);
            assert!(off.min(1.0 - off) < 0.06, "{bpm}: a beat on its grid, {off:.2}");
        }
        // talk: hits at any time keep no step for long
        let (mut d, mut at, mut last) = (Dancer::default(), 10.0, 10.0);
        let danced = (0..3000)
            .filter(|i| {
                at += 0.04;
                if hash(*i) < 0.05 {
                    last = at;
                }
                d.step(at, heard(at - last, None).as_ref()).is_some()
            })
            .count();
        println!("talk: {danced} of 3000");
        assert!(danced < 300, "{danced} of 3000 frames");
    }

    /// A song of `period` heard for `seconds` from `from`, 25 frames a second; where the dance is at each.
    fn dance_to(d: &mut Dancer, from: f64, seconds: f64, period: f64, grid: bool) -> Vec<(f64, Option<f64>)> {
        (0..(seconds * 25.0) as usize)
            .map(|i| {
                let t = from + i as f64 * 0.04;
                let since = (t - from).rem_euclid(period);
                (t, d.step(t, heard(since, grid.then_some((period, since))).as_ref()).map(|m| m.pos))
            })
            .collect()
    }

    #[test]
    fn it_lands_on_the_beat_and_never_steps_back() {
        for grid in [true, false] {
            let mut d = Dancer::default();
            let mut frames = dance_to(&mut d, 10.0, 12.0, 0.5, grid);
            assert!(grid == frames[0].1.is_some(), "with a tempo at once, from the beats once they keep one");
            // the song changes, half a beat off
            frames.extend(dance_to(&mut d, 22.21, 12.0, 0.4, grid));
            let danced: Vec<(f64, f64)> = frames.iter().filter_map(|(t, p)| p.map(|p| (*t, p))).collect();
            assert!(danced.len() > 400, "{}", danced.len());
            assert!(danced.windows(2).all(|w| w[1].1 >= w[0].1 - 1e-9), "never back");
            for (from, to, start, period) in [(18.0, 22.0, 10.0, 0.5), (32.0, 34.2, 22.21, 0.4)] {
                for (t, pos) in danced.iter().filter(|(t, _)| *t > from && *t < to) {
                    // two beats to a step at these tempos
                    let off = (2.0 * pos - (t - start + LEAD) / period + 0.5).rem_euclid(1.0) - 0.5;
                    assert!(off.abs() < 0.09, "grid {grid}, {t:.2}: {off:.2} of a beat off");
                }
            }
        }
    }

    #[test]
    fn it_steps_at_most_88_times_a_minute_and_a_wrong_guess_does_not_hurry_it() {
        for bpm in [72.0, 86.0, 95.0, 120.0, 140.0, 174.0] {
            let mut d = Dancer::default();
            let frames = dance_to(&mut d, 10.0, 20.0, 60.0 / bpm, true);
            let danced = frames.last().unwrap().1.unwrap() - frames[0].1.unwrap();
            let hops = danced * 3.0;
            assert!((40.0..=89.0).contains(&hops), "{bpm}: {hops:.0} a minute");
            let beats = bpm / hops;
            assert!((beats - beats.round()).abs() < 0.05, "{bpm}: a step on every {beats:.2}. beat");
            // three seconds of another tempo, as quiet parts gave, change nothing
            dance_to(&mut d, 30.0, 3.0, 60.0 / (bpm * 1.3), true);
            assert!((d.period - beats.round() * 60.0 / bpm).abs() < 0.01, "{bpm}: still its own step");
            // a new song does
            dance_to(&mut d, 33.0, 8.0, 60.0 / (bpm * 1.3), true);
            let beats = d.period * bpm * 1.3 / 60.0;
            assert!((beats - beats.round()).abs() < 0.01, "{bpm}: the new song's");
        }
    }

    #[test]
    fn it_dances_only_to_music() {
        let (mut stage, start) = (Stage::default(), Instant::now());
        let mut frame = 0;
        let mut run = |stage: &mut Stage, seconds: f64, mood: Mood, period: Option<f64>| {
            let mut last = None;
            for _ in 0..(seconds * 25.0) as usize {
                frame += 1;
                let t = f64::from(frame) * 0.04;
                let heard = period.and_then(|p| heard(t.rem_euclid(p), Some((p, t.rem_euclid(p)))));
                last = Some(stage.plan(&Wish { heard, outfit: Some(Wear::Santa), ..wish(t.rem_euclid(LOOP), mood) }, start + Duration::from_millis(40 * frame as u64)));
            }
            last.unwrap()
        };
        let calm = run(&mut stage, 1.0, Mood::Happy, None);
        assert!(calm.rest.is_some() && calm.state.music.is_none());
        let p = run(&mut stage, 1.0, Mood::Happy, Some(0.5));
        assert!(p.state.dancing().is_some() && stage.live() && p.rest.is_none());
        assert_eq!((p.shown.wear[Wear::Headphones as usize], p.shown.wear[Wear::Santa as usize]), (1.0, 0.0), "headphones instead of the hat");
        // the music ends: back to the kept loop, in its hat, within a second and a half
        let p = run(&mut stage, 1.5, Mood::Happy, None);
        assert!(p.rest.is_some() && !stage.live());
        assert_eq!(p.shown.wear[Wear::Santa as usize], 1.0);
        // asleep it does not hear it
        run(&mut stage, 1.0, Mood::Asleep, Some(0.5));
        assert!(run(&mut stage, 1.0, Mood::Asleep, Some(0.5)).rest.is_some());
    }

    #[test]
    fn a_change_is_eased_from_what_was_shown() {
        let (mut stage, start) = (Stage::default(), Instant::now());
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut shots = Vec::new();
        // turned hard, stopped in the middle of its spin by a press, then sad, then dressed
        for f in 0..100u64 {
            let ms = f * 40;
            let act = if ms < 200 {
                None
            } else if ms < 520 {
                Some((Act::Play, at(200), 3.0))
            } else {
                Some((Act::Pet, at(520), 1.0))
            };
            let (mood, outfit) = (if ms < 3200 { Mood::Happy } else { Mood::Sad }, (ms >= 3600).then_some(Wear::Crown));
            shots.push(stage.plan(&Wish { act, outfit, ..wish(ms as f64 / 1000.0, mood) }, at(ms)).shown);
        }
        // the first frame after each change is where the last one was
        for f in [13, 80, 90] {
            let (a, b) = (&shots[f - 1], &shots[f]);
            let turn = (a.p.turn - b.p.turn + PI).rem_euclid(TAU) - PI;
            assert!((a.p.x - b.p.x).abs() < 0.01 && (a.p.y - b.p.y).abs() < 0.01 && turn.abs() < 0.01, "frame {f}");
            assert!((a.light[2] - b.light[2]).abs() < 0.01 && b.wear[Wear::Crown as usize] < 0.01);
        }
        let last = shots.last().unwrap();
        assert!(last.light[2] == 1.0 && last.wear[Wear::Crown as usize] > 0.9);
        // half way there is half of each
        assert!((0.2..0.8).contains(&shots[84].light[2]), "{}", shots[84].light[2]);
    }

    #[test]
    fn what_it_keeps_is_bounded() {
        let (mut stage, mut now) = (Stage::default(), Instant::now());
        for (i, mood) in ALL.iter().cycle().take(15).enumerate() {
            for act in ACTS {
                let from = now;
                for age in [300, 900, 1200] {
                    now = from + Duration::from_millis(age);
                    let plan = stage.plan(&Wish { act: Some((act, from, 1.0)), outfit: Some(WEARS[i % 8]), heard: heard(0.1, Some((0.5, 0.1))), ..wish(i as f64, *mood) }, now);
                    stage.draw(&plan, i % 2 == 0, |_| None);
                }
            }
        }
        let p = &stage.painter;
        assert!(p.parts.items.len() <= 10 && p.lit.items.len() <= 8 && p.mixes.items.len() <= 4 && p.glow.items.len() <= 3 && p.rooms.items.len() <= 5);
        let weight = |s: &Sprite| s.px.len() * 4;
        let all: usize = p.parts.items.iter().map(|i| weight(&i.1)).sum::<usize>()
            + p.lit.items.iter().map(|i| weight(&i.1)).sum::<usize>()
            + p.mixes.items.iter().map(|i| weight(&i.1)).sum::<usize>()
            + p.glow.items.iter().map(|i| weight(&i.1)).sum::<usize>()
            + (p.rooms.items.len() + 2) * D * D * 4;
        println!("kept: {} KB", all / 1024);
        assert!(all < 9 << 20, "{all}");
    }

    #[test]
    fn over_a_scene_it_has_no_room() {
        for mood in ALL {
            let mut stage = Stage::default();
            let plan = stage.plan(&Wish { outfit: Some(Wear::Scarf), ..wish(1.0, mood) }, Instant::now());
            let p = stage.draw(&plan, false, |_| None);
            let px = p.data().as_chunks::<4>().0;
            assert_eq!(px[0], [0; 4], "{mood:?}: its corner is empty");
            assert!(px.iter().filter(|c| c[3] > 200).count() > 9000, "{mood:?}: its body is there");
            assert!(px.iter().filter(|c| c[3] == 0).count() > 15000, "{mood:?}: the scene shows");
            assert!(px.iter().all(|c| c[..3].iter().all(|v| *v <= c[3])), "{mood:?}: colours multiplied by their alpha");
        }
        // with its room every pixel is filled
        let p = still(&State { t: 1.0, mood: Mood::Sad, act: None, look: 0.0, music: None, outfit: None }, None, |_| None);
        assert!(p.data().as_chunks::<4>().0.iter().all(|c| c[3] == 255));
    }

    #[test]
    fn the_dial_is_turned_without_loss() {
        let p = still(&State { t: 1.0, mood: Mood::Happy, act: None, look: 0.0, music: None, outfit: None }, None, |_| None);
        let mut q = p.clone();
        for _ in 0..4 {
            q = upright(&q, 90).into_owned();
        }
        assert!(p.data() == q.data() && upright(&p, 180).data() == upright(&upright(&p, 90), 90).data());
        let (a, b) = (p.data().as_chunks::<4>().0, upright(&p, 90).into_owned());
        assert_eq!(b.data().as_chunks::<4>().0[239], a[0], "clockwise: the top left corner goes to the top right");
    }

    /// Every mood, moment, step and piece of clothing in one picture:
    /// `HUBDECK_OUT=<png> cargo test -p hubdeck mochi_sheet -- --ignored`.
    #[test]
    #[ignore]
    fn mochi_sheet() {
        let calm = State { t: 0.6, mood: Mood::Happy, act: None, look: 0.0, music: None, outfit: None };
        let mut shots: Vec<State> = ALL.iter().flat_map(|mood| [1.6, 4.4].map(|t| State { t, mood: *mood, ..calm })).collect();
        shots.extend(ACTS.iter().flat_map(|a| [0.15, 0.3, 0.45, 0.65].map(|f| State { act: Some((*a, f * a.seconds(), 1.0)), ..calm })));
        shots.extend((0..32).map(|k| State { music: Some(Music { pos: f64::from(k) * 0.5 + [0.02, 0.18][k as usize % 2], period: 0.92, bands: [0.6; 16] }), ..calm }));
        shots.extend(WEARS.iter().map(|w| State { outfit: Some(*w), ..calm }));
        let cols = 8;
        let mut out = Pixmap::new(cols * 248, (shots.len() as u32).div_ceil(cols) * 248).unwrap();
        for (i, s) in shots.iter().enumerate() {
            let (x, y) = (i as u32 % cols * 248, i as u32 / cols * 248);
            out.draw_pixmap(x as i32, y as i32, still(s, None, |_| None).as_ref(), &resvg::tiny_skia::PixmapPaint::default(), HERE, None);
        }
        out.save_png(std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT")).unwrap();
    }

    /// How long a frame takes to draw and encode (release: `--release -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn mochi_frame_time() {
        let base = Instant::now();
        let cases = [
            ("rest", Mood::Happy, None, false),
            ("sad", Mood::Sad, None, false),
            ("pet", Mood::Happy, Some(Act::Pet), false),
            ("feed", Mood::Hungry, Some(Act::Feed), false),
            ("dance", Mood::Happy, None, true),
        ];
        for (label, mood, act, dances) in cases {
            let mut stage = Stage::default();
            let (mut all, mut worst) = (Duration::ZERO, Duration::ZERO);
            for f in 0..60u32 {
                let (t, now) = (f64::from(f) * 0.04, base + Duration::from_millis(40) * f);
                let started = Instant::now();
                let heard = heard(t % 0.5, Some((0.5, t % 0.5))).filter(|_| dances);
                let plan = stage.plan(&Wish { act: act.map(|a| (a, base, 1.0)), outfit: Some(Wear::Santa), heard, ..wish(t, mood) }, now);
                super::super::render::encode_jpeg(stage.draw(&plan, true, |_| None), super::super::render::DIAL_QUALITY).unwrap();
                (all, worst) = (all + started.elapsed(), worst.max(started.elapsed()));
            }
            println!("{label}: {:?} a frame, the longest {worst:?}", all / 60);
        }
    }

    /// Real songs through the listener and the dance, faster than they play (mono 48 kHz f32 files in a folder):
    /// `HUBDECK_SONGS=<folder> cargo test --release -p hubdeck mochi_dances_to_songs -- --ignored --nocapture`.
    /// Hops a minute are what the eye sees; the tempo is of the listener's grid (G) or of the beats alone (b).
    #[test]
    #[ignore]
    fn mochi_dances_to_songs() {
        let dir = std::env::var("HUBDECK_SONGS").expect("HUBDECK_SONGS");
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|f| Some(f.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "f32")).collect();
        files.sort();
        let songs: Vec<_> = files
            .into_iter()
            .map(|path| {
                std::thread::spawn(move || {
                    let sound: Vec<f32> = std::fs::read(&path).unwrap().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
                    let (start, mut ears, mut d) = (Instant::now(), super::super::beat::Detector::new(48_000), Dancer::default());
                    let (mut last, mut frame, mut hops, mut danced, mut sure, mut frames) = (-9.0f64, 0.0, 0.0, 0, 0, 0);
                    let (mut before, mut paces) = (None::<f64>, Vec::<(char, i32, u32)>::new());
                    for (i, block) in sound.as_chunks::<480>().0.iter().enumerate() {
                        let t = 10.0 + i as f64 * 0.01;
                        let at = start + Duration::from_millis(10 * i as u64);
                        if ears.feed(block, at).beat {
                            last = t;
                        }
                        if t < frame {
                            continue;
                        }
                        (frame, frames) = (t + 0.04, frames + 1);
                        let grid = ears.tempo().map(|g| (f64::from(g.period_ms) / 1000.0, at.saturating_duration_since(g.anchor).as_secs_f64()));
                        let m = d.step(t, Some(&Heard { bands: [0.5; 16], since_beat: t - last, grid }));
                        sure += u32::from(grid.is_some());
                        if let Some(m) = m {
                            danced += 1;
                            hops += before.map_or(0.0, |b| m.pos - b);
                            let pace = (if grid.is_some() { 'G' } else { 'b' }, (60.0 / m.period).round() as i32);
                            match paces.last_mut() {
                                Some(p) if (p.1 - pace.1).abs() <= 2 => p.2 += 1,
                                _ => paces.push((pace.0, pace.1, 1)),
                            }
                        }
                        before = m.map(|m| m.pos);
                    }
                    let seconds = f64::from(danced) * 0.04;
                    let paces: Vec<String> = paces.iter().filter(|p| p.2 > 12).map(|p| format!("{}{}x{:.0}s", p.0, p.1, f64::from(p.2) * 0.04)).collect();
                    format!(
                        "{:28} danced {:3.0} %, sure {:3.0} %, {:4.0} hops a minute | {}",
                        path.file_stem().unwrap().to_string_lossy(),
                        100.0 * f64::from(danced) / f64::from(frames),
                        100.0 * f64::from(sure) / f64::from(frames),
                        hops / seconds.max(0.04) * 60.0,
                        paces.join(" ")
                    )
                })
            })
            .collect();
        for song in songs {
            println!("{}", song.join().unwrap());
        }
    }
}
