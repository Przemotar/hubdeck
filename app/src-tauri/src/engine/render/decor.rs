//! A key's ground, patterns, built-in motions, badge and label effects.

use super::*;

/// Black behind an outline key.
pub(super) const OUTLINE_FILL: &str = "#0c0b10";

/// The gradient's ends for a CSS angle (0 toward the top, 90 toward the right), in the key's box.
pub(super) fn gradient_ends(angle: u16) -> (f32, f32, f32, f32) {
    let (sin, cos) = (angle as f32).to_radians().sin_cos();
    let r = |v: f32| (v * 1000.0).round() / 1000.0;
    (r(0.5 - 0.5 * sin), r(0.5 + 0.5 * cos), r(0.5 + 0.5 * sin), r(0.5 - 0.5 * cos))
}

pub(super) const GLASS: &str = r##"<defs><linearGradient id="kglass" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.34"/><stop offset="0.46" stop-color="#fff" stop-opacity="0.07"/><stop offset="0.5" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.22"/></linearGradient></defs>"##;
pub(super) const MATTE: &str = r##"<defs><radialGradient id="kmatte" cx="0.5" cy="0.42" r="0.75"><stop offset="0.55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.38"/></radialGradient></defs>"##;

/// A key's background for its style, and what goes over the content (the glass or matte finish).
pub(super) fn key_background(look: &Look, s: f32, bg: &str) -> (String, String) {
    let glass = || {
        format!(
            r##"{GLASS}<rect width="{s}" height="{s}" fill="url(#kglass)"/><rect x="1" y="1" width="{w}" height="{w}" rx="8" fill="none" stroke="#fff" stroke-opacity="0.22" stroke-width="1.5"/>"##,
            w = s - 2.0
        )
    };
    let finish = match look.gloss.as_deref() {
        Some("glass") => glass(),
        Some("matte") => format!(r#"{MATTE}<rect width="{s}" height="{s}" fill="url(#kmatte)"/>"#),
        _ => String::new(),
    };
    match look.style.as_deref() {
        Some("gradient") => {
            let (top, bottom) = match look.bg2.as_ref().map(|c| color(Some(c), "")).filter(|c| !c.is_empty()) {
                Some(end) => (bg.to_string(), end),
                None => (mix(bg, "#ffffff", 0.22), mix(bg, "#000000", 0.38)),
            };
            let angle = look.angle.unwrap_or(180) % 360;
            let (x1, y1, x2, y2) = gradient_ends(angle);
            let id = format!("kg{}{}{angle}", &top[1..], &bottom[1..]);
            (
                format!(
                    r#"<defs><linearGradient id="{id}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient></defs><rect width="{s}" height="{s}" fill="url(#{id})"/>"#
                ),
                finish,
            )
        }
        // the old style: a flat key with the glass finish
        Some("glass") => (format!(r#"<rect width="{s}" height="{s}" fill="{bg}"/>"#), if finish.is_empty() { glass() } else { finish }),
        Some("outline") => (
            format!(r#"<rect width="{s}" height="{s}" fill="{OUTLINE_FILL}"/><rect x="3.5" y="3.5" width="{w}" height="{w}" rx="10" fill="none" stroke="{bg}" stroke-width="3"/>"#, w = s - 7.0),
            finish,
        ),
        // HubDeck's own dark key: lit from above, a breath of the icon's colour behind it
        _ if material() != Material::Line
            && finish.is_empty()
            && look.skin.is_none()
            && (look.icon.as_deref().is_some_and(|i| !i.trim().is_empty()) || look.image.is_some() || look.face)
            && [DEFAULT_BG, super::super::house::BG].contains(&bg) =>
        {
            let (top, low) = (mix(bg, "#ffffff", 0.07), mix(bg, "#000000", 0.22));
            let tone = color(look.icon_color.as_ref(), DEFAULT_FG);
            let id = format!("{}{}", &bg[1..], &tone[1..]);
            (
                format!(
                    r##"<defs><linearGradient id="kd{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{low}"/></linearGradient><radialGradient id="kt{id}" cx="0.5" cy="0.42" r="0.46"><stop offset="0" stop-color="{tone}" stop-opacity="0.17"/><stop offset="0.5" stop-color="{tone}" stop-opacity="0.06"/><stop offset="1" stop-color="{tone}" stop-opacity="0"/></radialGradient></defs><rect width="{s}" height="{s}" fill="url(#kd{id})"/><rect width="{s}" height="{s}" fill="url(#kt{id})"/>"##
                ),
                finish,
            )
        }
        _ => (format!(r#"<rect width="{s}" height="{s}" fill="{bg}"/>"#), finish),
    }
}

/// The clear edge of a label placed at the top or the bottom, key px (a frame takes 2 more).
pub(super) const LABEL_EDGE: f32 = 7.0;
/// How far a label's letters reach above its baseline, and its tails below it, in em (IBM Plex
/// Sans SemiBold, measured on "Play" and "Lubię to": `label_margins`).
pub(super) const CAP: f32 = 0.70;
pub(super) const TAIL: f32 = 0.24;

/// From one stripe to the next, px.
pub(super) const STRIPE: f32 = 18.0;
/// A cell of the honeycomb from its centre to a corner, px.
pub(super) const HEX: f32 = 8.0;

/// The repeat of the noise pattern, px.
pub(super) const NOISE_CELL: f32 = 24.0;

/// The patterns a key's background can carry (`Look::pattern`). The window offers stripes and hex; the others were
/// hardly to be seen on the deck and stay for the keys that have them (the great review, 2026-12-22).
pub const PATTERNS: &[&str] = &["stripes", "dots", "grid", "noise", "waves", "hex"];

/// A key's built-in motion (`Look::motion`). The window offers pulse, shine, sparks and sweep; glow is drawn as pulse and
/// sparkle as sparks, the others stay for the keys and skins that have them.
pub const MOTIONS: &[&str] = &["slide", "pulse", "shine", "glow", "sweep", "sparkle", "flow", "film", "glitch", "flicker", "sparks"];

/// Where a motion is in its cycle of `steps` sixteenths of a second, 0..1. The engine gives `t` in
/// whole sixteenths (`Engine::current_frame`), so the same point of a cycle draws the same picture.
pub(super) fn cycle(t: f32, steps: u32) -> f32 {
    ((t * 16.0).round() as u32 % steps) as f32 / steps as f32
}

/// How far a sliding pattern has moved at `t` seconds: a whole pixel every quarter second (4 px a
/// second, so it drifts, never rushes), round its repeat (18 px stripes, 72 px hex, 9 px dots and grid, 24 px
/// noise): few different pictures, each kept in the tile cache, and no blur of half pixels.
pub(super) fn slide_offset(pattern: &str, t: f32) -> f32 {
    let repeat = match pattern {
        "stripes" => STRIPE,
        "noise" => NOISE_CELL,
        "waves" => 18.0,
        "hex" => HEX * 9.0,
        _ => 9.0,
    };
    ((t * 4.0).floor() % repeat).max(0.0)
}

/// A pattern over a key's background in `fg`, `opacity` 0..=1, moved `offset` px right, cut to the
/// key (the stripes run past its edge, and the panel's tiles show a little around each key);
/// empty for an unknown one.
pub(super) fn key_pattern(name: &str, s: f32, fg: &str, opacity: f32, offset: f32) -> String {
    let drawn = pattern_body(name, s, fg, opacity);
    if drawn.is_empty() {
        return drawn;
    }
    // moving: every pattern repeats and reaches one repeat past the left edge, so a shift right
    // never shows a gap
    let moved = if offset > 0.0 { format!(r#"<g transform="translate({offset} 0)">{drawn}</g>"#) } else { drawn };
    // strongest at the edges and fading to nothing behind the icon, so the icon and the label
    // stay clean (owner, 2026-10-25: the patterns looked cheap, flat over the whole key)
    format!(
        r##"<svg width="{s}" height="{s}" viewBox="0 0 {s} {s}"><defs><radialGradient id="kfadeg" cx="0.5" cy="0.45" r="0.62"><stop offset="0.24" stop-color="#1c1c1c"/><stop offset="0.86" stop-color="#fff"/></radialGradient><linearGradient id="kfadel" x1="0" y1="0" x2="0" y2="1"><stop offset="0.62" stop-color="#000" stop-opacity="0"/><stop offset="0.86" stop-color="#000" stop-opacity="0.7"/></linearGradient><mask id="kfade"><rect width="{s}" height="{s}" fill="url(#kfadeg)"/><rect width="{s}" height="{s}" fill="url(#kfadel)"/></mask></defs><g mask="url(#kfade)">{moved}</g></svg>"##
    )
}

/// A broken signal: how often it tears and for how long, sixteenths of a second.
pub(super) const GLITCH: u32 = 40;
pub(super) const GLITCH_BURST: u32 = 4;

/// A breath and the time from one shine to the next, sixteenths of a second.
pub(super) const PULSE: u32 = 64;
pub(super) const SHINE: u32 = 64;

/// How much later than the first key's the motion of key `i` is, s: a shine runs over the whole deck, sparks and the light round
/// the edge are not at the same place on every key. Whole sixteenths, so the pictures of a cycle stay the same few.
pub fn motion_delay(motion: Option<&str>, i: usize) -> f32 {
    let (col, row) = ((i % 5) as f32, (i / 5) as f32);
    match motion {
        Some("shine") => (col * 2.0 + row * 2.0) / 16.0,
        Some("sparks" | "sparkle") => ((i * 19) % 48) as f32 / 16.0,
        Some("sweep") => ((i * 7) % 48) as f32 / 16.0,
        _ => 0.0,
    }
}

/// 0 -> 1 -> 0 over a cycle, smoothly (a breath).
pub(super) fn breath(p: f32) -> f32 {
    0.5 - 0.5 * (p * std::f32::consts::TAU).cos()
}

/// 0 -> 1 with a soft start and end.
pub(super) fn ease(p: f32) -> f32 {
    0.5 - 0.5 * (p.clamp(0.0, 1.0) * std::f32::consts::PI).cos()
}

/// A key's built-in motion as what goes under its content and what goes over it, in the key's
/// accent (its icon color): only these layers are drawn again each frame, the label never (owner,
/// 2026-10-25: top quality and as light as can be).
///
/// The four the window offers were drawn anew for the great review (2026-12-22): seen from half a metre, never over the label.
pub(super) fn key_motion(look: &Look, s: f32, accent: &str) -> (String, String) {
    if look.t <= 0.0 {
        return (String::new(), String::new());
    }
    let c = s / 2.0;
    let t = look.t;
    let clip = |inner: String| format!(r#"<svg width="{s}" height="{s}" viewBox="0 0 {s} {s}">{inner}</svg>"#);
    match look.motion.as_deref() {
        // the key breathes: it dims, and a light in its colour rises behind the icon (4 s)
        Some("pulse" | "glow") => {
            let b = breath(cycle(t, PULSE));
            // under an icon of the same colour it stays darker than the icon
            let own = color(look.icon_color.as_ref(), &color(look.fg.as_ref(), DEFAULT_FG)) == accent;
            let (light, most) = if own { (mix(accent, "#000000", 0.12), 0.40) } else { (mix(accent, "#ffffff", 0.15), 0.72) };
            (
                format!(
                    r##"<defs><radialGradient id="kpulse" cx="0.5" cy="0.42" r="{r:.3}"><stop offset="0" stop-color="{light}" stop-opacity="{core:.3}"/><stop offset="0.45" stop-color="{light}" stop-opacity="{half:.3}"/><stop offset="1" stop-color="{light}" stop-opacity="0"/></radialGradient></defs><rect width="{s}" height="{s}" fill="#000" fill-opacity="{dark:.3}"/><rect width="{s}" height="{s}" fill="url(#kpulse)"/>"##,
                    r = 0.50 + 0.20 * b,
                    core = 0.08 + most * b,
                    half = 0.04 + most * 0.55 * b,
                    dark = 0.30 * (1.0 - b) + 0.04
                ),
                String::new(),
            )
        }
        // a broad glint across the key, then a rest (every 4 s); from key to key it runs over the whole deck ([`motion_delay`])
        Some("shine") => {
            let p = cycle(t, SHINE) * SHINE as f32 / 15.0;
            if p >= 1.0 {
                return (String::new(), String::new());
            }
            let x = -40.0 + ease(p) * (s + 62.0);
            (
                String::new(),
                clip(format!(
                    r##"<defs><linearGradient id="kshine" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="0.3" stop-color="#fff" stop-opacity="0.16"/><stop offset="0.62" stop-color="#fff" stop-opacity="0.55"/><stop offset="0.72" stop-color="#fff" stop-opacity="0.2"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><g transform="rotate(22 {c} {c})"><rect x="{x:.1}" y="-30" width="26" height="{h}" fill="url(#kshine)"/><rect x="{x2:.1}" y="-30" width="3" height="{h}" fill="#fff" fill-opacity="0.2"/></g>"##,
                    h = s + 60.0,
                    x2 = x + 30.0
                )),
            )
        }
        // a thin line round the key and a light running along it with a long tail (every 3 s)
        Some("sweep") => {
            // inside the key's edge (a stroke on the edge itself is half cut off)
            let (inset, rx) = (2.6, 9.0);
            let w = s - 2.0 * inset;
            let perimeter = 4.0 * w - (8.0 - 2.0 * std::f32::consts::PI) * rx;
            let at = cycle(t, 48) * perimeter;
            let line = |color: &str, opacity: f32, width: f32, dash: String| {
                format!(r##"<rect x="{inset}" y="{inset}" width="{w}" height="{w}" rx="{rx}" fill="none" stroke="{color}" stroke-opacity="{opacity:.3}" stroke-width="{width}"{dash}/>"##)
            };
            // a piece of the line `len` long that ends `back` px behind the head
            let piece = |len: f32, back: f32| format!(r#" stroke-dasharray="{len:.1} {:.1}" stroke-dashoffset="{:.1}""#, perimeter - len, -(at - back - len).rem_euclid(perimeter));
            // the tail: pieces that begin where the last one ended, each fainter
            const TAIL: usize = 18;
            const LONG: f32 = 5.6;
            let tail: String = (0..TAIL)
                .map(|k| (k, (1.0 - k as f32 / TAIL as f32).powf(1.6)))
                .map(|(k, o)| line(&mix("#ffffff", accent, (k as f32 / 5.0).min(1.0)), o, 1.2 + 1.0 * o, piece(LONG + 0.3, k as f32 * LONG)))
                .collect();
            (
                String::new(),
                line(accent, 0.24, 1.2, String::new())
                    + &[(7.0, 0.10), (5.2, 0.14), (3.6, 0.22)].iter().map(|(wide, o)| line(accent, *o, *wide, piece(16.0, 0.0) + r#" stroke-linecap="round""#)).collect::<String>()
                    + &tail,
            )
        }
        // the background's colors flow round (every 6 s)
        Some("flow") => {
            let bg = color(look.bg.as_ref(), DEFAULT_BG);
            let (a, b) = match look.bg2.as_ref().map(|c| color(Some(c), "")).filter(|c| !c.is_empty()) {
                Some(end) => (bg.clone(), end),
                None => (mix(&bg, "#ffffff", 0.25), mix(&bg, "#000000", 0.35)),
            };
            let angle = (cycle(t, 96) * 360.0).round() as u16 % 360;
            let (x1, y1, x2, y2) = gradient_ends(angle);
            (
                format!(
                    r#"<defs><linearGradient id="kflow" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient></defs><rect width="{s}" height="{s}" fill="url(#kflow)"/>"#
                ),
                String::new(),
            )
        }
        // an old projector: the light flickers, a scratch and dust jump from frame to frame
        // (a 1.5 s loop of 24 pictures, so the tile cache keeps them)
        Some("film") => {
            let n = (t * 16.0).round() as u32 % 24;
            let light = (rand(n, 1) - 0.5) * 0.14;
            let (tone, o) = if light > 0.0 { ("#fff", light) } else { ("#000", -light) };
            let mut over = format!(r#"<rect width="{s}" height="{s}" fill="{tone}" fill-opacity="{o:.3}"/>"#);
            if rand(n, 2) < 0.6 {
                let x = 6.0 + rand(n, 3) * (s - 12.0);
                over += &format!(r##"<path d="M{x:.1} 0Q{bend:.1} 36 {x:.1} {s}" stroke="#000" stroke-opacity="0.3" stroke-width="0.7" fill="none"/>"##, bend = x + (rand(n, 4) - 0.5) * 4.0);
            }
            for k in 0..3 {
                let (x, y, r) = (rand(n, 10 + k) * s, rand(n, 20 + k) * s, 0.5 + rand(n, 30 + k) * 0.9);
                over += &format!(r##"<circle cx="{x:.1}" cy="{y:.1}" r="{r:.2}" fill="#000" fill-opacity="0.5"/>"##);
            }
            (String::new(), over)
        }
        // a broken signal: a bright bar rolls down the screen; every 2.5 s a burst of torn
        // colored bands for a quarter second
        Some("glitch") => {
            let roll = cycle(t, 64) * (s + 20.0) - 10.0;
            let mut over = format!(
                r##"<defs><linearGradient id="kroll" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="0.5" stop-color="#fff" stop-opacity="0.07"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><rect y="{y:.1}" width="{s}" height="12" fill="url(#kroll)"/>"##,
                y = roll - 6.0
            );
            let step = (t * 16.0).round() as u32 % GLITCH;
            if step < GLITCH_BURST {
                for k in 0..3u32 {
                    // over the icon, never over the label
                    let y = 2.0 + rand(step, 40 + k) * 42.0;
                    let h = 1.2 + rand(step, 50 + k) * 2.6;
                    let x = (rand(step, 60 + k) - 0.5) * 16.0;
                    let tint = ["#ff2bd6", "#21f5ff", accent][k as usize];
                    over += &format!(r#"<rect x="{x:.1}" y="{y:.1}" width="{s}" height="{h:.1}" fill="{tint}" fill-opacity="0.45"/>"#);
                }
            }
            (String::new(), clip(over))
        }
        // a neon tube that hums and now and then stutters (every 4 s)
        Some("flicker") => {
            let step = (t * 16.0).round() as u32 % 64;
            let dark = match step {
                5 | 8 => 0.5,
                6 => 0.25,
                _ => 0.03 * breath(cycle(t, 16)),
            };
            (String::new(), format!(r##"<rect width="{s}" height="{s}" fill="#000" fill-opacity="{dark:.3}"/>"##))
        }
        // sparks thrown up from behind the icon, gone before they reach the edge (3 s); sparkle is the same in the key's colour
        Some(kind @ ("sparks" | "sparkle")) => {
            let at = cycle(t, 48);
            // its own on every key
            let own = look.label.iter().chain(&look.icon).flat_map(|v| v.bytes()).fold(17u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
            let (halo, core) = if kind == "sparks" { ("#ff9a3c".to_string(), "#fff0c8") } else { (mix(accent, "#ffffff", 0.25), "#ffffff") };
            const LIFE: f32 = 0.52;
            let sparks: String = (0..7u32)
                .filter_map(|k| {
                    let born = (k as f32 + 0.6 * rand(own, k)) / 7.0;
                    let p = (at - born).rem_euclid(1.0) / LIFE;
                    (p < 1.0).then(|| {
                        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                        let (from, out, up) = (3.0 + 7.0 * rand(own, 20 + k), 14.0 + 15.0 * rand(own, 40 + k), 30.0 + 16.0 * rand(own, 60 + k));
                        let place = |p: f32| (c + side * (from + out * p.powf(0.8)), 38.0 - up * (p * 1.5 - 0.62 * p * p));
                        let ((x, y), (tx, ty)) = (place(p), place((p - 0.07).max(0.0)));
                        let o = (p * 9.0).min(1.0) * (1.0 - ((p - 0.5) * 2.0).clamp(0.0, 1.0));
                        let r = 2.35 - 1.05 * p;
                        format!(
                            r##"<circle cx="{x:.1}" cy="{y:.1}" r="{glow:.1}" fill="url(#kspark)" fill-opacity="{o:.2}"/><path d="M{tx:.1} {ty:.1}L{x:.1} {y:.1}" stroke="{halo}" stroke-opacity="{tail:.2}" stroke-width="{r:.1}" stroke-linecap="round"/><circle cx="{x:.1}" cy="{y:.1}" r="{r:.2}" fill="{core}" fill-opacity="{o:.2}"/>"##,
                            glow = r * 3.4,
                            tail = o * 0.7
                        )
                    })
                })
                .collect();
            (
                clip(format!(
                    r##"<defs><radialGradient id="kspark"><stop offset="0" stop-color="{halo}" stop-opacity="0.75"/><stop offset="1" stop-color="{halo}" stop-opacity="0"/></radialGradient></defs>{sparks}"##
                )),
                String::new(),
            )
        }
        _ => (String::new(), String::new()),
    }
}

/// A fixed number 0..1 for picture `n` and slot `k`: the same frame always draws the same.
pub(super) fn rand(n: u32, k: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b) ^ 0x27d4_eb2f;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

pub(super) fn pattern_body(name: &str, s: f32, fg: &str, opacity: f32) -> String {
    let body = match name {
        // broad diagonal bands, as wide as the ground between them
        "stripes" => (-1..10).map(|i| format!("M{} -4l-{l} {l}", i as f32 * STRIPE, l = s + 8.0)).collect::<String>(),
        "grid" => (-1..9).map(|i| format!("M{v} 0V{s}M-9 {v}H{s}", v = i as f32 * 9.0)).collect::<String>(),
        "dots" | "noise" | "hex" => String::new(),
        // soft waves, 9 px apart, one wave every 18 px across
        "waves" => (-1..9).map(|i| format!("M-18 {}{}", i as f32 * 9.0 + 4.5, "q4.5 -3.2 9 0t9 0".repeat(6))).collect::<String>(),
        _ => return String::new(),
    };
    match name {
        "stripes" => format!(r#"<path d="{body}" stroke="{fg}" stroke-opacity="{opacity}" stroke-width="{w:.2}"/>"#, w = STRIPE * std::f32::consts::FRAC_1_SQRT_2 / 2.0),
        "grid" => format!(r#"<path d="{body}" stroke="{fg}" stroke-opacity="{opacity}" stroke-width="1"/>"#),
        "waves" => format!(r#"<path d="{body}" fill="none" stroke="{fg}" stroke-opacity="{opacity}" stroke-width="1.6" stroke-linecap="round"/>"#),
        // a honeycomb of flat-top cells with a gap between them, some of them full (repeats every six columns)
        "hex" => {
            let cell = |cx: f32, cy: f32, r: f32| {
                let pts: Vec<String> = (0..6).map(|k| (k as f32 * 60.0).to_radians()).map(|a| format!("{:.1} {:.1}", cx + r * a.cos(), cy + r * a.sin())).collect();
                format!("M{}Z", pts.join("L"))
            };
            let (mut thin, mut half, mut full) = (String::new(), String::new(), String::new());
            for (col, row) in (-7i32..8).flat_map(|c| (-1i32..7).map(move |r| (c, r))) {
                let high = 3f32.sqrt() * HEX;
                let (cx, cy) = (col as f32 * 1.5 * HEX, row as f32 * high + if col.rem_euclid(2) == 1 { high / 2.0 } else { 0.0 });
                match rand(col.rem_euclid(6) as u32 * 31 + (row + 1) as u32, 7) {
                    v if v < 0.2 => full += &cell(cx, cy, HEX - 0.9),
                    v if v < 0.45 => half += &cell(cx, cy, HEX - 0.9),
                    _ => thin += &cell(cx, cy, HEX - 1.4),
                }
            }
            format!(
                r#"<path d="{full}" fill="{fg}" fill-opacity="{opacity}"/><path d="{half}" fill="{fg}" fill-opacity="{:.3}"/><path d="{thin}" fill="none" stroke="{fg}" stroke-opacity="{:.3}" stroke-width="1"/>"#,
                opacity * 0.5,
                opacity * 0.6
            )
        }
        "dots" => {
            let d: String =
                (0..8).flat_map(|r| (-1..8).map(move |c| (r, c))).map(|(r, c)| format!("M{} {}h0", c as f32 * 9.0 + 4.5 + if r % 2 == 1 { 4.5 } else { 0.0 }, r as f32 * 9.0 + 4.5)).collect();
            format!(r#"<path d="{d}" stroke="{fg}" stroke-opacity="{opacity}" stroke-width="3" stroke-linecap="round"/>"#)
        }
        // the same speckles every time (a fixed sequence), so a key never flickers between frames
        _ => {
            let mut x: u32 = 0x9e37_79b9;
            let mut next = || {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x % 1000) as f32 / 1000.0
            };
            // 30 specks in a 24 px cell, repeated over the key (and a cell past its left edge for
            // the slide): it reads as noise, and moving it repeats every 24 px (24 pictures)
            let cell: Vec<(f32, f32)> = (0..30).map(|_| (next() * NOISE_CELL, next() * NOISE_CELL)).collect();
            let d: String = (-1..4)
                .flat_map(|cx| (0..3).map(move |cy| (cx as f32 * NOISE_CELL, cy as f32 * NOISE_CELL)))
                .flat_map(|(ox, oy)| cell.iter().map(move |(x, y)| format!("M{:.1} {:.1}h1.4v1.4h-1.4z", ox + x, oy + y)))
                .collect();
            format!(r#"<path d="{d}" fill="{fg}" fill-opacity="{opacity}"/>"#)
        }
    }
}

/// What the icon editor adds on top of a key: a frame in the ring color and the badge.
pub(super) fn key_extras(look: &Look, s: f32) -> String {
    let mut out = String::new();
    if look.unset {
        let tone = color(look.icon_color.as_ref(), DEFAULT_FG);
        out += &format!(
            r#"<rect x="3.5" y="3.5" width="{w}" height="{w}" rx="9" fill="none" stroke="{tone}" stroke-opacity="0.6" stroke-width="1.6" stroke-dasharray="5 4.4" stroke-linecap="round"/>"#,
            w = s - 7.0
        );
    }
    if let Some(ring) = look.ring.as_ref().map(|c| color(Some(c), "")).filter(|c| !c.is_empty()) {
        // the frame and a thin echo of it inside, for depth
        out += &format!(
            r#"<rect x="2" y="2" width="{w}" height="{w}" rx="9" fill="none" stroke="{ring}" stroke-width="3"/><rect x="5.5" y="5.5" width="{w2}" height="{w2}" rx="6.5" fill="none" stroke="{ring}" stroke-opacity="0.35" stroke-width="1"/>"#,
            w = s - 4.0,
            w2 = s - 11.0
        );
    }
    if let Some((one, w)) = badge(look) {
        let fill = color(look.badge_color.as_ref(), "#e5484d");
        let (x, y) = (s - 4.0 - w, 4.0);
        // a dark edge parts it from any background, a light top gives it a little body
        out += &format!(
            r##"<rect x="{x}" y="{y}" width="{w}" height="18" rx="9" fill="{fill}" stroke="#000" stroke-opacity="0.35" stroke-width="1.5"/><rect x="{x1}" y="{y1}" width="{w1}" height="7" rx="3.5" fill="#fff" fill-opacity="0.18"/>"##,
            x1 = x + 3.0,
            y1 = y + 2.0,
            w1 = w - 6.0
        );
        out += &text(x + w / 2.0, y + 13.0, BADGE_PX, "#ffffff", &one);
    }
    out
}

pub(super) const BADGE_PX: f32 = 10.5;

/// A key's badge text (at most 3 characters) and the width of its pill.
pub(super) fn badge(look: &Look) -> Option<(String, f32)> {
    let one: String = look.badge.as_deref().map(str::trim).filter(|b| !b.is_empty())?.chars().take(3).collect();
    let w = (text_width(&one, BADGE_PX) + 8.0).max(18.0);
    Some((one, w))
}

/// A key label drawn by `draw` (in the color it is given) with the look's text effect: `shadow` a
/// soft dark copy under it, `outline` a dark edge; with none, the dark edge only where `edge` asks
/// for it (a label over an icon or a picture).
pub(super) fn label_effect(shift: (i8, i8), effect: Option<&str>, edge: bool, fg: &str, draw: impl Fn(&str) -> String) -> String {
    const EDGE: &str = r##" stroke="#000" stroke-opacity="0.55" stroke-width="2.4" stroke-linejoin="round" paint-order="stroke""##;
    let drawn = label_drawn(effect, edge, fg, draw, EDGE);
    if shift == (0, 0) { drawn } else { format!(r#"<g transform="translate({} {})">{drawn}</g>"#, shift.0, shift.1) }
}

pub(super) fn label_drawn(effect: Option<&str>, edge: bool, fg: &str, draw: impl Fn(&str) -> String, edge_style: &str) -> String {
    match effect {
        Some("shadow") => format!(r#"<g opacity="0.5" transform="translate(0.6 1.1)">{}</g>{}"#, draw("#000000"), draw(fg)),
        Some("outline") => format!(r##"<g stroke="#000" stroke-opacity="0.85" stroke-width="2.8" stroke-linejoin="round" paint-order="stroke">{}</g>"##, draw(fg)),
        // under an icon on a scene: dark close to the letters, thinner further out; not seen on a dark key
        Some("soft") if rgb(fg).is_some_and(|(r, g, b)| u32::from(r) + u32::from(g) + u32::from(b) < 330) => draw(fg),
        Some("soft") => format!(
            r##"<g stroke="#000" stroke-linejoin="round"><g stroke-opacity="0.16" stroke-width="5.4">{0}</g><g stroke-opacity="0.24" stroke-width="3.4" transform="translate(0 0.5)">{0}</g><g stroke-opacity="0.5" stroke-width="1.6" transform="translate(0 0.6)">{0}</g></g>{1}"##,
            draw("none"),
            draw(fg)
        ),
        None if edge => format!("<g{edge_style}>{}</g>", draw(fg)),
        _ => draw(fg),
    }
}
