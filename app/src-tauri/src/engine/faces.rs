//! The round screen's faces (the owner's picks on a before / after page, 2026-12-21; the drafts:
//! `private/ab/session61/look/dials.mjs`): each kind of thing has a face of its own, on glass in the
//! action's colour. Plain SVG for resvg and for the window; gradients only, a blur filter costs the
//! processor (KNOWLEDGE, session 10).

use std::fmt::Write as _;

use super::profile::Look;
use super::render::{DEFAULT_BG, DEFAULT_FG, DIAL_PX, color, dial_chord, escape, fit, font_family, mix, solid_mark};

const C: f32 = DIAL_PX as f32 / 2.0;
/// The ground is between these, so a scene can be put in its place (`dialscene.rs`).
pub const GROUND: (&str, &str) = ("<!--ground-->", "<!--/ground-->");
const DIM: &str = "#aeabba";
const WHITE: &str = "#ffffff";

/// A colour as SVG takes it: hue, saturation and lightness in percent.
pub(super) fn hsl(h: f32, s: f32, l: f32) -> String {
    let (s, l) = (s / 100.0, l / 100.0);
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", f(0.0), f(8.0), f(4.0))
}

/// The hue of a look's icon, or of its action's group.
pub fn hue(look: &Look, group: f32) -> f32 {
    look.icon_color.as_deref().and_then(super::house::hue_of).unwrap_or(group)
}

/// The face's own hue, unless the user gave the icon a colour that is not its group's (`group`).
pub fn hue_of_its_own(look: &Look, group: f32, own: f32) -> f32 {
    let h = hue(look, own);
    if (h - group).abs() < 1.5 { own } else { h }
}

fn at(r: f32, degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (C + r * sin, C - r * cos)
}

fn arc(r: f32, from: f32, to: f32) -> String {
    let ((x, y), (u, v)) = (at(r, from), at(r, to.min(from + 359.9)));
    format!("M{x:.2} {y:.2}A{r} {r} 0 {} 1 {u:.2} {v:.2}", i32::from(to - from > 180.0))
}

fn t(x: f32, y: f32, size: f32, fill: &str, weight: u32, content: &str) -> String {
    format!(r#"<text x="{x:.2}" y="{y:.2}" font-family="{}" font-weight="{weight}" font-size="{size:.2}" fill="{fill}" text-anchor="middle">{}</text>"#, font_family(), escape(content))
}

/// A line of text that fits the round screen at its height, `inset` px clear of the edge.
fn line(y: f32, size: f32, fill: &str, weight: u32, inset: f32, content: &str) -> String {
    let (rows, px) = fit(content, size, size * 0.78, 2.0 * (dial_chord(y - size * 0.3).min(dial_chord(y)) - inset), false);
    t(C, y, px, fill, weight, &rows[0])
}

/// A face on its ground. A key colour the user picked stays the ground's colour; HubDeck's own dark takes the tone of `h`.
fn face(look: &Look, h: f32, glow: f32, body: &str, rotation: i32) -> String {
    let bg = color(look.bg.as_ref(), DEFAULT_BG);
    let own = ![DEFAULT_BG, super::house::BG].contains(&bg.as_str());
    let (top, mid, low) = if own { (mix(&bg, "#ffffff", 0.10), bg.clone(), mix(&bg, "#000000", 0.42)) } else { (hsl(h, 27.0, 17.0), hsl(h, 25.0, 8.5), hsl(h, 22.0, 4.0)) };
    // black stays black: the screensaver's clock
    let glow = if bg == "#000000" {
        0.0
    } else if own {
        glow * 0.4
    } else {
        glow
    };
    let (top, mid, low) = if bg == "#000000" { (bg.clone(), bg.clone(), bg) } else { (top, mid, low) };
    let light = hsl(h, 90.0, 58.0);
    let rim = if glow == 0.0 { "" } else { r#"<circle cx="120" cy="120" r="118.6" fill="none" stroke="url(#fr)" stroke-width="1.6"/>"# };
    // ids of its own by colour: the window shows several dials on one page
    let id = format!("{}{}", &mid[1..], (h.rem_euclid(360.0)) as i32);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{DIAL_PX}" height="{DIAL_PX}" viewBox="0 0 {DIAL_PX} {DIAL_PX}"><g transform="rotate({rotation} {C} {C})">{g0}<defs><radialGradient id="fa{id}" cx="0.5" cy="0.3" r="0.85"><stop offset="0" stop-color="{top}"/><stop offset="0.55" stop-color="{mid}"/><stop offset="1" stop-color="{low}"/></radialGradient><radialGradient id="fb{id}" cx="0.5" cy="1.02" r="0.62"><stop offset="0" stop-color="{light}" stop-opacity="{glow}"/><stop offset="1" stop-color="{light}" stop-opacity="0"/></radialGradient></defs><rect width="{DIAL_PX}" height="{DIAL_PX}" fill="url(#fa{id})"/><rect width="{DIAL_PX}" height="{DIAL_PX}" fill="url(#fb{id})"/>{g1}{body}<defs><linearGradient id="fr" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.34"/><stop offset="0.3" stop-color="#fff" stop-opacity="0.03"/><stop offset="1" stop-color="#fff" stop-opacity="0.1"/></linearGradient></defs>{rim}</g></svg>"##,
        g0 = GROUND.0,
        g1 = GROUND.1,
    )
}

/// The groove a lit arc runs in.
pub(super) fn track(r: f32, from: f32, to: f32, w: f32) -> String {
    let d = arc(r, from, to);
    format!(
        r##"<path d="{d}" fill="none" stroke="#000" stroke-opacity="0.42" stroke-width="{}" stroke-linecap="round"/><path d="{d}" fill="none" stroke="#fff" stroke-opacity="0.08" stroke-width="{w}" stroke-linecap="round"/>"##,
        w + 2.0
    )
}

/// A lit tube all the way round: no end, so no bead.
fn hoop(r: f32, h: f32, h2: f32, much: f32, w: f32) -> String {
    let mut all = tube_of(r, 0.0, 359.9, h, h2, much, w);
    all.truncate(all.find("<circle").unwrap_or(all.len()));
    all
}

/// A lit tube: a halo of wider, fainter strokes, the tube from `h2` to `h`, a hot line in it, a bead at its end.
pub(super) fn tube(r: f32, from: f32, to: f32, h: f32, h2: f32, w: f32) -> String {
    tube_of(r, from, to, h, h2, 1.0, w)
}

/// [`tube`] with `much` of its colour, 0 for white light.
fn tube_of(r: f32, from: f32, to: f32, h: f32, h2: f32, much: f32, w: f32) -> String {
    let hsl = |h: f32, s: f32, l: f32| hsl(h, s * much, l);
    let to = to.max(from + 0.2);
    let d = arc(r, from, to);
    let mut out = format!(
        r#"<defs><linearGradient id="ft{0}" x1="0" y1="1" x2="1" y2="0"><stop offset="0" stop-color="{1}"/><stop offset="1" stop-color="{2}"/></linearGradient></defs>"#,
        h as i32,
        hsl(h2, 92.0, 58.0),
        hsl(h, 92.0, 72.0)
    );
    let halo = hsl(h + 14.0, 95.0, 62.0);
    for (wider, o) in [(24.0, 0.035), (17.0, 0.05), (12.0, 0.08), (6.0, 0.13)] {
        let _ = write!(out, r#"<path d="{d}" fill="none" stroke="{halo}" stroke-opacity="{o}" stroke-width="{}" stroke-linecap="round"/>"#, w + wider);
    }
    let (x, y) = at(r, to);
    let _ = write!(
        out,
        r##"<path d="{d}" fill="none" stroke="url(#ft{})" stroke-width="{w}" stroke-linecap="round"/><path d="{}" fill="none" stroke="#fff" stroke-opacity="0.42" stroke-width="{:.2}" stroke-linecap="round"/><circle cx="{x:.2}" cy="{:.2}" r="{:.2}" fill="#000" fill-opacity="0.35"/><circle cx="{x:.2}" cy="{y:.2}" r="{:.2}" fill="#fff"/><circle cx="{x:.2}" cy="{y:.2}" r="{:.2}" fill="{}"/>"##,
        h as i32,
        arc(r + w * 0.2, from, to),
        w * 0.2,
        y + 1.5,
        w * 0.92,
        w * 0.86,
        w * 0.42,
        hsl(h, 85.0, 60.0)
    );
    out
}

/// A stroke across the ring at `a` degrees.
fn tick(r1: f32, r2: f32, a: f32, stroke: &str, opacity: f32, w: f32) -> String {
    let ((x, y), (u, v)) = (at(r1, a), at(r2, a));
    format!(r#"<path d="M{x:.2} {y:.2}L{u:.2} {v:.2}" stroke="{stroke}" stroke-opacity="{opacity:.3}" stroke-width="{w}" stroke-linecap="round"/>"#)
}

/// A volume or any other level of 0..=1, with its icon under it; `muted`: grey-red, the crossed speaker.
pub fn level(look: &Look, v: f32, caption: &str, icon: Option<(&str, &str)>, muted: Option<&str>, h: f32, rotation: i32) -> String {
    let (from, to, r, w) = (-135.0, 135.0, 101.0, 11.0);
    let v = v.clamp(0.0, 1.0);
    let mut body = track(r, from, to, w);
    if let Some(word) = muted {
        body += &solid_mark("volume-x", C - 41.0, 62.0, 82.0, &hsl(350.0, 75.0, 70.0));
        body += &line(176.0, 19.0, WHITE, 600, 34.0, caption);
        body += &line(212.0, 14.0, &hsl(350.0, 90.0, 78.0), 600, 6.0, word);
        return face(look, 350.0, 0.30, &body, rotation);
    }
    body += &tube(r, from, from + (to - from) * v, h, h + 34.0, w);
    body += &t(C, 139.0, 76.0, WHITE, 500, &format!("{}", (v * 100.0).round() as i32));
    body += &line(168.0, 18.0, DIM, 600, 34.0, caption);
    if let Some((name, tone)) = icon {
        body += &solid_mark(name, C - 15.5, 193.0, 31.0, tone);
    }
    face(look, h, 0.30, &body, rotation)
}

/// A value with a middle: its arc grows from the top to the side it stands on.
pub fn axis(look: &Look, v: f32, caption: &str, icon: Option<(&str, &str)>, h: f32, rotation: i32) -> String {
    let at = (v.clamp(0.0, 1.0) - 0.5) * 270.0;
    let mut body = track(101.0, -135.0, 135.0, 11.0) + &tube(101.0, at.min(0.0), at.max(0.0), h, h + 34.0, 11.0);
    // the middle, to be seen on both sides of it
    body += r##"<rect x="118.5" y="9" width="3" height="20" rx="1.5" fill="#fff" fill-opacity="0.85"/>"##;
    body += &t(C, 139.0, 70.0, WHITE, 500, &format!("{}", (at / 1.35).round() as i32));
    body += &line(168.0, 18.0, DIM, 600, 34.0, caption);
    if let Some((name, tone)) = icon {
        body += &solid_mark(name, C - 15.5, 193.0, 31.0, tone);
    }
    face(look, h, 0.30, &body, rotation)
}

/// A level nobody told yet: the same face, its arc empty.
pub fn no_level(look: &Look, caption: &str, icon: Option<(&str, &str)>, h: f32, rotation: i32) -> String {
    let mut body = track(101.0, -135.0, 135.0, 11.0) + &t(C, 137.0, 70.0, DIM, 500, "–") + &line(168.0, 18.0, DIM, 600, 34.0, caption);
    if let Some((name, tone)) = icon {
        body += &solid_mark(name, C - 15.5, 193.0, 31.0, tone);
    }
    face(look, h, 0.30, &body, rotation)
}

/// Something with nothing to show yet: its icon, its name, a quiet line on what would bring it to life.
pub fn waiting(look: &Look, mark: impl Fn(f32, f32, f32) -> String, name: &str, says: &str, h: f32, rotation: i32) -> String {
    let body = mark(C - 41.0, 42.0, 82.0) + &line(159.0, 26.0, WHITE, 600, 18.0, name) + &line(184.0, 16.5, DIM, 500, 20.0, says);
    face(look, h, 0.30, &body, rotation)
}

/// A load in percent, with the last minutes as a landscape at the foot; warmer when it is high.
pub fn load(look: &Look, v: Option<f32>, caption: &str, sub: Option<&str>, history: &[f32], h: f32, rotation: i32) -> String {
    let says = v.map(|v| (format!("{}", (v * 100.0).round() as i32), "%"));
    rate(look, v, says, caption, sub, history, h, rotation)
}

/// The same for what has no hundred percent: `v` is its share of the most it was lately, and much of it is no alarm.
#[allow(clippy::too_many_arguments)]
pub fn rate(look: &Look, v: Option<f32>, says: Option<(String, &str)>, caption: &str, sub: Option<&str>, history: &[f32], h: f32, rotation: i32) -> String {
    let now = v.unwrap_or(0.0).clamp(0.0, 1.0);
    let alarms = says.as_ref().is_some_and(|(_, unit)| *unit == "%");
    let h = if !alarms {
        h
    } else if now > 0.85 {
        8.0
    } else if now > 0.6 {
        38.0
    } else {
        h
    };
    let mut body = String::new();
    // about thirty points, each the mean of its samples: the shape stays readable
    let n = 30.min(history.len());
    if n > 2 {
        let points: Vec<f32> = (0..n)
            .map(|i| {
                let part = &history[i * history.len() / n..((i + 1) * history.len() / n).max(i * history.len() / n + 1)];
                (part.iter().sum::<f32>() / part.len() as f32 / 100.0).clamp(0.0, 1.0)
            })
            .collect();
        let (x, y) = (|i: usize| 6.0 + 228.0 * i as f32 / (n - 1) as f32, |v: f32| 230.0 - v * 82.0);
        let mut d = format!("M{:.1} {:.1}", x(0), y(points[0]));
        for i in 1..n {
            let m = (x(i - 1) + x(i)) / 2.0;
            let _ = write!(d, "C{m:.1} {:.1} {m:.1} {1:.1} {2:.1} {1:.1}", y(points[i - 1]), y(points[i]), x(i));
        }
        let (tone, low) = (hsl(h, 92.0, 62.0), hsl(h + 30.0, 92.0, 50.0));
        let _ = write!(
            body,
            r##"<defs><linearGradient id="fl{k}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{tone}" stop-opacity="0.62"/><stop offset="1" stop-color="{low}" stop-opacity="0.04"/></linearGradient><linearGradient id="fm{k}" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{tone}" stop-opacity="0.15"/><stop offset="1" stop-color="{light}"/></linearGradient></defs><path d="{d}V240H6Z" fill="url(#fl{k})"/><path d="{d}" fill="none" stroke="{tone}" stroke-opacity="0.18" stroke-width="9"/><path d="{d}" fill="none" stroke="url(#fm{k})" stroke-width="3.4" stroke-linecap="round"/>"##,
            k = h as i32,
            light = hsl(h, 95.0, 80.0)
        );
    }
    for i in 0..60 {
        let q = i as f32 / 60.0;
        body += &if v.is_some() && q < now { tick(112.0, 105.0, q * 360.0, &hsl(h + 20.0 * q, 92.0, 68.0), 1.0, 2.8) } else { tick(112.0, 105.0, q * 360.0, WHITE, 0.13, 2.8) };
    }
    body += &line(58.0, 16.0, DIM, 600, 20.0, caption);
    match says {
        Some((number, unit)) => {
            let w = super::render::text_width(&number, 62.0);
            // a longer unit is smaller, and the two together stay in the middle
            let (size, aside, gap) = if alarms { (27.0, 12.0, 16.0) } else { (19.0, 27.0, 27.0) };
            body += &t(C - aside, 112.0, 62.0, WHITE, 500, &number);
            body += &t(C - aside + w / 2.0 + gap, 112.0, size, &hsl(h, 90.0, 80.0), 600, unit);
        }
        None => body += &t(C, 112.0, 62.0, WHITE, 500, "…"),
    }
    if let Some(sub) = sub {
        body += &line(135.0, 15.0, &hsl(h, 80.0, 82.0), 500, 20.0, sub);
    }
    face(look, h, 0.12, &body, rotation)
}

/// A temperature on a scale from cold blue to hot red, 20 to 100 °C, with a word for it.
pub fn heat(look: &Look, degrees: Option<f32>, caption: &str, polish: bool, rotation: i32) -> String {
    let (low, high) = (20.0, 100.0);
    let v = degrees.map_or(0.0, |d| ((d - low) / (high - low)).clamp(0.0, 1.0));
    let tone = |x: f32| 210.0 - 205.0 * x;
    let h = tone(v);
    let mut body = String::new();
    for i in 0..44 {
        let x = i as f32 / 43.0;
        let a = -130.0 + 260.0 * x;
        if degrees.is_some() && x <= v {
            body += &tick(107.0, 88.0, a, &hsl(tone(x), 95.0, 62.0), 0.22, 9.0);
            body += &tick(107.0, 88.0, a, &hsl(tone(x), 92.0, 64.0), 1.0, 4.0);
        } else {
            body += &tick(103.0, 95.0, a, &hsl(tone(x), 40.0, 60.0), 0.20, 4.0);
        }
    }
    body += &line(70.0, 16.0, DIM, 600, 40.0, caption);
    match degrees {
        Some(d) => {
            let number = format!("{}", d.round() as i32);
            let w = super::render::text_width(&number, 74.0);
            body += &t(C - 5.0, 142.0, 74.0, WHITE, 500, &number);
            body += &t(C - 5.0 + w / 2.0 + 13.0, 126.0, 44.0, &hsl(h, 95.0, 74.0), 600, "°");
            let word = match (d > 85.0, d > 65.0, polish) {
                (true, _, true) => "gorąco",
                (true, _, false) => "hot",
                (_, true, true) => "ciepło",
                (_, true, false) => "warm",
                (_, _, true) => "w normie",
                _ => "normal",
            };
            body += &line(172.0, 16.0, &hsl(h, 90.0, 78.0), 600, 30.0, word);
        }
        None => body += &t(C, 142.0, 62.0, WHITE, 500, "…"),
    }
    body += &t(56.0, 214.0, 12.0, DIM, 600, "20°");
    body += &t(184.0, 214.0, 12.0, DIM, 600, "100°");
    face(look, h, 0.28, &body, rotation)
}

/// `23:58` or `9:05 PM` in its parts; None for any other text.
fn clock_parts(main: &str) -> Option<(&str, &str, Option<&str>)> {
    let (time, half) = main.split_once(' ').map_or((main, None), |(a, b)| (a, Some(b)));
    let (h, m) = time.split_once(':')?;
    let digits = |s: &str, n: std::ops::RangeInclusive<usize>| n.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    (digits(h, 1..=2) && digits(m, 2..=2) && half.is_none_or(|p| ["AM", "PM"].contains(&p))).then_some((h, m, half))
}

/// A digital clock: the seconds round the edge with a tail behind them, a colon that beats, digits in cells of
/// one width so nothing moves when a minute turns. None when `main` is no time of day.
pub fn clock(look: &Look, main: &str, second: Option<&str>, seconds: f32, beat: bool, h: f32, rotation: i32) -> Option<String> {
    let (hours, minutes, half) = clock_parts(main)?;
    let mut body = String::new();
    for i in 0..60 {
        let behind = seconds - i as f32;
        let q = i as f32 / 60.0;
        body += &if behind >= 0.0 { tick(113.0, 104.0, q * 360.0, &hsl(h + 30.0 * q, 92.0, 72.0), (1.0 - behind / 30.0).max(0.34), 2.8) } else { tick(113.0, 104.0, q * 360.0, WHITE, 0.12, 2.8) };
    }
    let (x, y) = at(108.5, seconds * 6.0);
    let _ = write!(body, r##"<circle cx="{x:.2}" cy="{y:.2}" r="13" fill="{}" fill-opacity="0.16"/><circle cx="{x:.2}" cy="{y:.2}" r="5.4" fill="#fff"/>"##, hsl(h, 95.0, 70.0));
    let (px, cell) = (69.0, 41.0);
    // an hour of one digit: the whole moves to the middle
    let shift = if hours.len() == 1 { -cell / 2.0 } else { 0.0 };
    for (i, d) in hours.chars().rev().enumerate() {
        body += &t(C - 13.0 - cell * (i as f32 + 0.5) + shift, 143.0, px, WHITE, 600, &d.to_string());
    }
    for (i, d) in minutes.chars().enumerate() {
        body += &t(C + 13.0 + cell * (i as f32 + 0.5) + shift, 143.0, px, WHITE, 600, &d.to_string());
    }
    let cx = C + shift;
    let _ = write!(
        body,
        r#"<defs><radialGradient id="fc"><stop offset="0" stop-color="{0}" stop-opacity="0.55"/><stop offset="0.45" stop-color="{0}" stop-opacity="0.2"/><stop offset="1" stop-color="{0}" stop-opacity="0"/></radialGradient></defs>"#,
        hsl(h, 95.0, 74.0)
    );
    for y in [106.0, 132.0] {
        if beat {
            let _ = write!(body, r##"<circle cx="{cx}" cy="{y}" r="15.6" fill="url(#fc)"/>"##);
        }
        let _ = write!(body, r##"<circle cx="{cx}" cy="{y}" r="4.6" fill="#fff" fill-opacity="{}"/>"##, if beat { 1.0 } else { 0.55 });
    }
    // over the time what is said first (the day), under it the rest (the date, another place)
    let (over, under) = match (half, second.and_then(|s| s.split_once(' '))) {
        (Some(p), _) => (Some(p.to_string()), second.map(str::to_string)),
        (None, Some((day, rest))) if !second.unwrap_or("").contains('·') => (Some(day.to_uppercase()), Some(rest.to_string())),
        _ => (None, second.map(str::to_string)),
    };
    if let Some(over) = over {
        body += &line(75.0, 17.0, &hsl(h, 85.0, 82.0), 600, 28.0, &over);
    }
    if let Some(under) = under.filter(|u| !u.trim().is_empty()) {
        body += &line(180.0, 18.0, DIM, 500, 26.0, &under);
    }
    Some(face(look, h, 0.36, &body, rotation))
}

/// A clock with hands; `day`: the number in its little window.
pub fn hands(look: &Look, hour: u32, minute: u32, second: u32, day: u32, h: f32, rotation: i32) -> String {
    let mut body = r##"<defs><linearGradient id="fh" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#b9bfd6"/></linearGradient></defs>"##.to_string();
    for i in 0..60 {
        let a = i as f32 * 6.0;
        body += &if i % 15 == 0 {
            tick(111.0, 91.0, a, WHITE, 1.0, 6.0)
        } else if i % 5 == 0 {
            tick(111.0, 97.0, a, WHITE, 0.78, 3.6)
        } else {
            tick(111.5, 106.0, a, WHITE, 0.26, 1.5)
        };
    }
    let _ = write!(
        body,
        r##"<rect x="103" y="156" width="34" height="24" rx="6" fill="#000" fill-opacity="0.38" stroke="#fff" stroke-opacity="0.16"/>{}"##,
        t(C, 174.0, 16.0, WHITE, 600, &day.to_string())
    );
    let hand = |a: f32, w: f32, l: f32, b: f32| {
        let d = format!("M{} {b}L{} {}Q0 {} {} {}L{} {b}Q0 {} {} {b}Z", -w / 2.0, -w * 0.275, -l, -l - w * 0.7, w * 0.275, -l, w / 2.0, b + w * 0.5, -w / 2.0);
        format!(
            r##"<g transform="translate(120 122.5) rotate({a:.2})"><path d="{d}" fill="#000" fill-opacity="0.45"/></g><g transform="translate(120 120) rotate({a:.2})"><path d="{d}" fill="url(#fh)"/><path d="M0 {:.1}L0 {:.1}" stroke="#000" stroke-opacity="0.16" stroke-width="{:.1}"/></g>"##,
            b * 0.6,
            -l * 0.96,
            w * 0.3
        )
    };
    body += &hand((hour % 12) as f32 * 30.0 + minute as f32 * 0.5, 13.0, 54.0, 13.0);
    body += &hand(minute as f32 * 6.0 + second as f32 * 0.1, 9.5, 86.0, 15.0);
    let a = second as f32 * 6.0;
    let red = hsl(18.0, 95.0, 60.0);
    let _ = write!(
        body,
        r##"<g transform="translate(120 123) rotate({a})"><path d="M0 26L0 -96" stroke="#000" stroke-opacity="0.35" stroke-width="3"/></g><g transform="translate(120 120) rotate({a})"><path d="M0 28L0 -98" stroke="{red}" stroke-width="2.6" stroke-linecap="round"/><circle cx="0" cy="24" r="5.5" fill="{red}"/></g><circle cx="120" cy="120" r="8" fill="{red}"/><circle cx="120" cy="120" r="3" fill="#15131c"/>"##
    );
    face(look, h, 0.22, &body, rotation)
}

/// Time that runs out round the edge; `rounds`: how many are done and how many there are.
pub fn timer(look: &Look, left: f32, main: &str, caption: Option<&str>, rounds: Option<(u8, u8)>, h: f32, rotation: i32) -> String {
    let mut body = track(100.0, 0.0, 359.9, 14.0) + &tube(100.0, 0.0, 359.9 * left.clamp(0.0, 1.0), h, h - 26.0, 14.0);
    if let Some(c) = caption.filter(|c| !c.trim().is_empty()) {
        body += &line(82.0, 16.0, DIM, 600, 42.0, c);
    }
    let (rows, px) = fit(main, 54.0, 28.0, 150.0, false);
    body += &t(C, C + px * 0.35, px, WHITE, 500, &rows[0]);
    if let Some((done, all)) = rounds {
        let all = all.clamp(1, 12);
        let gap = (120.0 / all as f32).min(20.0);
        let tone = hsl(h, 95.0, 68.0);
        for i in 0..all {
            let x = C + (i as f32 - (all - 1) as f32 / 2.0) * gap;
            let _ = if i < done {
                write!(body, r#"<circle cx="{x:.1}" cy="170" r="9" fill="{tone}" fill-opacity="0.18"/><circle cx="{x:.1}" cy="170" r="5.5" fill="{tone}"/>"#)
            } else {
                write!(body, r##"<circle cx="{x:.1}" cy="170" r="5" fill="none" stroke="#fff" stroke-opacity="0.3" stroke-width="1.6"/>"##)
            };
        }
    }
    face(look, h, 0.26, &body, rotation)
}

/// Any other text: big in the middle, a line under it, a share round the edge when there is one.
pub fn words(look: &Look, main: &str, second: Option<&str>, ring: Option<f32>, h: f32, rotation: i32) -> String {
    let fg = color(look.fg.as_ref(), DEFAULT_FG);
    let mut body = ring.map(|v| track(107.0, 0.0, 359.9, 7.0) + &tube(107.0, 0.0, 359.9 * v.clamp(0.0, 1.0), h, h + 34.0, 7.0)).unwrap_or_default();
    let start = match main.chars().count() {
        0..=5 => 66.0,
        6..=7 => 52.0,
        _ => 44.0,
    };
    let (rows, px) = fit(main, start, 22.0, if ring.is_some() { 176.0 } else { 196.0 }, true);
    let second = second.filter(|s| !s.trim().is_empty());
    let block = (rows.len() - 1) as f32 * px * 1.08;
    let y = C + px * 0.35 - block / 2.0 - if second.is_some() { 8.0 } else { 0.0 };
    for (i, row) in rows.iter().enumerate() {
        body += &t(C, y + i as f32 * px * 1.08, px, &fg, 600, row);
    }
    if let Some(second) = second {
        body += &line(y + block + 34.0, 19.0, DIM, 500, 24.0, second);
    }
    face(look, h, 0.30, &body, rotation)
}

/// What a control is: its icon or picture (`mark`: drawn in the square given), its name, a line under it.
pub fn named(look: &Look, mark: impl Fn(f32, f32, f32) -> String, label: &str, h: f32, rotation: i32) -> String {
    let fg = color(look.fg.as_ref(), DEFAULT_FG);
    let body = if label.is_empty() {
        mark(C - 54.0, C - 54.0, 108.0)
    } else {
        let (rows, px) = fit(label, 26.0, 19.0, 2.0 * dial_chord(182.0) - 24.0, true);
        if rows.len() == 1 {
            mark(C - 46.0, 44.0, 92.0) + &t(C, 176.0, px, &fg, 600, &rows[0])
        } else {
            mark(C - 40.0, 34.0, 80.0) + &t(C, 151.0, px, &fg, 600, &rows[0]) + &t(C, 151.0 + px * 1.12, px, &fg, 600, &rows[1])
        }
    };
    face(look, h, 0.30, &body, rotation)
}

/// What plays: its cover, or a record in its colours; the title, the artist, where in the song it is.
#[allow(clippy::too_many_arguments)]
pub fn playing(look: &Look, title: &str, artist: &str, paused: bool, cover: Option<&str>, share: Option<f32>, h: f32, rotation: i32) -> String {
    let mut body = String::new();
    match cover {
        Some(uri) => {
            let _ = write!(
                body,
                r##"<image href="{uri}" width="{DIAL_PX}" height="{DIAL_PX}" preserveAspectRatio="xMidYMid slice"/><defs><linearGradient id="fp" x1="0" y1="0" x2="0" y2="1"><stop offset="0.42" stop-color="#07060b" stop-opacity="0"/><stop offset="0.68" stop-color="#07060b" stop-opacity="0.78"/><stop offset="1" stop-color="#07060b" stop-opacity="0.96"/></linearGradient></defs><rect x="0" y="0" width="{DIAL_PX}" height="{DIAL_PX}" fill="url(#fp)"/>"##
            );
        }
        None => {
            let _ = write!(
                body,
                r##"<defs><linearGradient id="fv" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs><circle cx="120" cy="93" r="67" fill="#000" fill-opacity="0.45"/><circle cx="120" cy="90" r="65" fill="#0b0a10"/>"##,
                hsl(h, 85.0, 66.0),
                hsl(h + 70.0, 85.0, 52.0)
            );
            for i in 0..11 {
                let _ = write!(
                    body,
                    r##"<circle cx="120" cy="90" r="{:.1}" fill="none" stroke="#fff" stroke-opacity="{}" stroke-width="1.1"/>"##,
                    30.0 + i as f32 * 3.2,
                    if i % 2 == 0 { 0.045 } else { 0.09 }
                );
            }
            for a in [-38.0, 142.0] {
                let ((x, y), (u, v)) = (at(64.0, a - 13.0), at(64.0, a + 13.0));
                let _ = write!(body, r##"<path d="M120 90L{x:.1} {:.1}A64 64 0 0 1 {u:.1} {:.1}Z" fill="#fff" fill-opacity="0.085"/>"##, y - 30.0, v - 30.0);
            }
            body += r##"<circle cx="120" cy="90" r="25" fill="url(#fv)"/><path d="M108 80A16 16 0 0 1 126 75" stroke="#fff" stroke-opacity="0.6" stroke-width="3" fill="none" stroke-linecap="round"/><circle cx="120" cy="90" r="3.4" fill="#0b0a10"/>"##;
        }
    }
    if let Some(v) = share {
        body += &(track(111.0, 0.0, 359.9, 6.0) + &tube(111.0, 0.0, 359.9 * v.clamp(0.0, 1.0), h, h + 34.0, 6.0));
    }
    body += &line(176.0, 23.0, WHITE, 600, 16.0, title);
    body += &line(199.0, 16.0, "#c4c1ce", 500, 18.0, artist);
    if paused {
        body += r##"<circle cx="120" cy="90" r="30" fill="#0a0910" fill-opacity="0.72" stroke="#fff" stroke-opacity="0.25"/><rect x="109" y="77" width="8" height="26" rx="3" fill="#fff"/><rect x="123" y="77" width="8" height="26" rx="3" fill="#fff"/>"##;
    }
    face(look, h, 0.20, &body, rotation)
}

/// A question an assistant asks on the deck.
pub fn ask(question: &str, rotation: i32) -> String {
    let h = 265.0;
    let look = Look { bg: Some(super::house::BG.into()), ..Look::default() };
    let (rows, px) = fit(question, 26.0, 17.0, 2.0 * dial_chord(C + 28.0) - 40.0, true);
    let more = (rows.len() - 1) as f32;
    // one line stands lower under a larger mark, more of them need the room
    let size = 84.0 - 9.0 * more.min(2.0);
    let top = 38.0 - 6.0 * more.min(2.0);
    let mut body = solid_mark("message-square", C - size / 2.0, top, size, &super::house::icon_color(h)) + &t(C, top + size * 0.57, size * 0.44, WHITE, 700, "?");
    let y = 38.0 + size + 40.0 - 6.0 * more.min(2.0) - 3.0 * more;
    for (i, row) in rows.iter().enumerate() {
        body += &t(C, y + i as f32 * px * 1.14, px, WHITE, 600, row);
    }
    face(&look, h, 0.30, &body, rotation)
}

/// The dial at an empty desk (`desks.rs`): which one, what to do there, and the key his windows wait on, drawn as a key: a press
/// of the dial does nothing here.
pub fn empty_desk(title: &str, state: &str, todo: &str, whose: &str, back: &str, rotation: i32) -> String {
    let tone = "#8fb8ff";
    let look = Look { bg: Some(mix(tone, "#07080c", 0.84)), ..Look::default() };
    let mut body = track(111.0, 0.0, 359.9, 8.0);
    body += &line(66.0, 28.0, WHITE, 700, 14.0, title);
    body += &line(91.0, 20.0, WHITE, 500, 14.0, state);
    if !todo.is_empty() {
        body += &line(116.0, 18.0, &mix(tone, "#ffffff", 0.5), 500, 12.0, todo);
    }
    let (rows, px) = fit(back, 19.0, 13.0, 112.0, false);
    let w = (super::render::text_width(&rows[0], px) + 28.0).max(84.0);
    body += &line(148.0, 16.0, DIM, 500, 14.0, whose);
    let _ = write!(body, r##"<rect x="{:.1}" y="157" width="{w:.1}" height="38" rx="9" fill="{tone}"/>{}"##, C - w / 2.0, t(C, 176.0 + px * 0.35, px, "#0d0e12", 700, &rows[0]));
    face(&look, 217.0, 0.30, &body, rotation)
}

/// The light of a notice, from its tone: a grey one has none, its ring is white light on a grey ground.
struct Lit {
    h: f32,
    much: f32,
    look: Look,
    icon: String,
}

impl Lit {
    fn of(tone: &str) -> Lit {
        // a grey with a breath of blue is a grey
        let grey = super::leds::parse_hex(tone).is_some_and(|c| c.iter().max().unwrap_or(&0) - c.iter().min().unwrap_or(&0) < 28);
        match super::house::hue_of(tone).filter(|_| !grey) {
            Some(h) => Lit { h, much: 1.0, look: Look::default(), icon: super::house::icon_color(h) },
            None => Lit { h: 217.0, much: 0.12, look: Look { bg: Some(mix(tone, "#07080c", 0.86)), ..Look::default() }, icon: mix(tone, "#ffffff", 0.35) },
        }
    }

    /// How long it stays, or how much there is of it: the lit tube of a plain level, along the edge.
    fn ring(&self, share: f32) -> String {
        // a warm colour leans to red, a cold one to blue: never to yellow or orange
        let h2 = self.h + if (90.0..300.0).contains(&self.h) { 30.0 } else { -12.0 };
        match share.clamp(0.0, 1.0) {
            v if v > 0.998 => hoop(107.0, self.h, h2, self.much, 7.0),
            v if v > 0.002 => track(107.0, 0.0, 359.9, 7.0) + &tube_of(107.0, 0.0, 359.9 * v, self.h, h2, self.much, 7.0),
            _ => String::new(),
        }
    }

    fn face(&self, body: &str, rotation: i32) -> String {
        face(&self.look, self.h, if self.much < 1.0 { 0.06 } else { 0.30 }, body, rotation)
    }
}

/// A moment that has the dial (`moments.rs`): a picture or an icon, a large word, a small one, what a press does, the
/// ring round it; `dots`: how many wait and which one this is. In the style of the plain level: a solid icon, a lit tube.
#[allow(clippy::too_many_arguments)]
pub fn moment(icon: &str, title: &str, sub: &str, verb: Option<&str>, picture: Option<&str>, ring: f32, dots: (usize, usize), tone: &str, rotation: i32) -> String {
    let lit = Lit::of(tone);
    let mut body = String::new();
    if let Some(uri) = picture {
        let _ = write!(
            body,
            r##"<image href="{uri}" width="{DIAL_PX}" height="{DIAL_PX}" preserveAspectRatio="xMidYMid slice"/><defs><linearGradient id="fm" x1="0" y1="0" x2="0" y2="1"><stop offset="0.36" stop-color="#07060b" stop-opacity="0"/><stop offset="0.62" stop-color="#07060b" stop-opacity="0.82"/><stop offset="1" stop-color="#07060b" stop-opacity="0.97"/></linearGradient></defs><rect width="{DIAL_PX}" height="{DIAL_PX}" fill="url(#fm)"/>"##
        );
    } else {
        // with nothing under the title the icon has more room
        let (size, y) = if sub.is_empty() && verb.is_none() { (88.0, 46.0) } else { (74.0, 38.0) };
        body += &solid_mark(icon, C - size / 2.0, y, size, &lit.icon);
    }
    body += &lit.ring(ring);
    // a word more to read moves up for what a press does
    body += &line(if sub.is_empty() { 154.0 } else { 145.0 }, 26.0, WHITE, 600, 21.0, title);
    if !sub.is_empty() {
        body += &line(167.5, 18.0, &mix(tone, "#ffffff", 0.62), 500, 22.0, sub);
    }
    if let Some(verb) = verb {
        let (rows, px) = fit(verb, 16.0, 12.5, 106.0, false);
        let w = super::render::text_width(&rows[0], px) + 24.0;
        let _ = write!(
            body,
            r##"<rect x="{:.1}" y="177" width="{w:.1}" height="25" rx="12.5" fill="{tone}" fill-opacity="0.2" stroke="{tone}" stroke-opacity="0.75" stroke-width="1.4"/>{}"##,
            C - w / 2.0,
            t(C, 189.5 + px * 0.35, px, WHITE, 600, &rows[0])
        );
    }
    if dots.0 > 1 {
        for i in 0..dots.0 {
            let on = i == dots.1;
            let _ = write!(
                body,
                r##"<circle cx="{:.1}" cy="28" r="{}" fill="#fff" fill-opacity="{}"/>"##,
                C + (i as f32 - (dots.0 - 1) as f32 / 2.0) * 14.0,
                if on { 4.6 } else { 3.4 },
                if on { 1.0 } else { 0.42 }
            );
        }
    }
    lit.face(&body, rotation)
}

/// What did not work and why (`opening.rs`): the key's icon with a sign on it, its name, the reason in a line or two.
pub fn trouble(icon: &str, title: &str, why: &str, ring: f32, tone: &str, rotation: i32) -> String {
    let lit = Lit::of(tone);
    let mut body = solid_mark(icon, C - 36.0, 33.0, 72.0, &lit.icon);
    let _ = write!(
        body,
        r##"<circle cx="153" cy="95" r="13.5" fill="{tone}" stroke="{dark}" stroke-width="4"/><path d="M153 88.3v7.6M153 100.8v.2" stroke="{dark}" stroke-width="3.4" stroke-linecap="round"/>"##,
        dark = mix(tone, "#07080c", 0.88)
    );
    body += &lit.ring(ring);
    body += &line(138.0, 26.0, WHITE, 600, 21.0, title);
    let (rows, px) = fit(why, 19.0, 15.0, 2.0 * (dial_chord(186.0) - 22.0), true);
    let first = if rows.len() > 1 { 162.0 } else { 167.0 };
    for (i, row) in rows.iter().enumerate() {
        body += &t(C, first + i as f32 * px * 1.18, px, &mix(tone, "#ffffff", 0.66), 500, row);
    }
    lit.face(&body, rotation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_of_day_is_told_from_other_words() {
        assert_eq!(clock_parts("23:58"), Some(("23", "58", None)));
        assert_eq!(clock_parts("9:05 PM"), Some(("9", "05", Some("PM"))));
        for other in ["Tue 13", "12:3", "1:02:03", "in 18 min", "ab:cd", "9:05 XM", ""] {
            assert_eq!(clock_parts(other), None, "{other}");
        }
    }

    #[test]
    fn every_face_draws_inside_the_round_screen() {
        let r = super::super::render::Renderer::default();
        let look = Look::default();
        let long = "A very long name of something that never ends";
        for svg in [
            level(&look, 1.0, long, Some(("volume-2", "#79d9ec")), None, 190.0, 0),
            level(&look, 0.0, long, None, Some("muted"), 190.0, 0),
            load(&look, Some(1.0), long, Some(long), &[], 200.0, 90),
            load(&look, None, "CPU", None, &[], 200.0, 0),
            heat(&look, Some(104.0), long, false, 0),
            clock(&look, "10:08 AM", Some(long), 59.0, true, 258.0, 180).unwrap(),
            hands(&look, 23, 59, 59, 31, 218.0, 0),
            timer(&look, 1.0, "1:59:59", Some(long), Some((3, 12)), 28.0, 0),
            words(&look, long, Some(long), Some(0.5), 258.0, 0),
            playing(&look, long, long, true, None, Some(1.0), 250.0, 0),
            ask(long, 0),
            moment("mic", long, long, Some(long), None, 1.0, (3, 1), "#79ecc2", 0),
            moment("pause", long, long, Some(long), None, 0.4, (9, 1), "#cfd6de", 90),
            trouble("app-window", long, long, 0.7, "#ec7993", 0),
        ] {
            let pm = r.pixmap(&svg).unwrap();
            // light text or drawing outside the glass would be cut by the round frame
            let cut = (0..240 * 240)
                .filter(|p| {
                    (((p % 240) as f32 + 0.5 - C).hypot((p / 240) as f32 + 0.5 - C)) > 119.5 && {
                        let c = pm.data()[p * 4..p * 4 + 3].iter().max().copied().unwrap_or(0);
                        c > 130
                    }
                })
                .count();
            assert!(cut < 60, "{cut} bright pixels outside: {}", &svg[svg.len().saturating_sub(300)..]);
        }
    }

    #[test]
    fn colours_the_user_picked_stay_and_black_stays_black() {
        let r = super::super::render::Renderer::default();
        let corner = |bg: &str| {
            let pm = r.pixmap(&words(&Look { bg: Some(bg.into()), ..Look::default() }, "Hi", None, None, 258.0, 0)).unwrap();
            let p = pm.pixel(120, 30).unwrap();
            (p.red(), p.green(), p.blue())
        };
        assert_eq!(corner("#000000"), (0, 0, 0));
        let red = corner("#a01020");
        assert!(red.0 > 120 && red.1 < 60, "{red:?}");
    }

    /// Every notice, question and trouble of the dial, to look at: `HUBDECK_OUT=<dir> cargo test -p hubdeck moment_faces -- --ignored`.
    #[test]
    #[ignore = "writes pictures"]
    fn moment_faces() {
        let out = std::path::PathBuf::from(std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT"));
        let r = super::super::render::Renderer::default();
        super::super::render::set_icon_material("enamel");
        let save = |name: &str, svg: String| r.pixmap(&svg).unwrap().save_png(out.join(format!("{name}.png"))).unwrap();
        for (n, icon, title, sub, verb, ring, dots, tone) in [
            ("call", "mic", "Mic is on", "Discord", Some("press to mute"), 1.0, (1, 0), "#79ecc2"),
            ("download", "download", "Download done", "holiday-photos.zip", Some("press to open"), 0.67, (2, 0), "#79b6ec"),
            ("muted", "mic-off", "Wyciszony", "4:30", Some("włącz"), 0.7, (2, 0), "#ff6a5a"),
            ("claude", "bot", "Claude czeka", "a-very-long-project-name", Some("otwórz"), 1.0, (3, 1), "#ff9a3d"),
            ("timer", "bell", "Herbata", "obrót: jeszcze minuta", Some("wyłącz"), 1.0, (1, 0), "#ffd23d"),
            ("file", "check", "Pobrane", "raport kwartalny 2026 ostateczny.pdf", Some("otwórz"), 1.0, (1, 0), "#8ee0d0"),
            ("song", "music", "Piosenka o bardzo długim tytule", "Wykonawca", None, 0.4, (1, 0), "#ff8f3a"),
            ("records", "circle-dot", "Nagrywam", "raz, na klawiaturze", Some("wciśnij: gotowe"), 1.0, (0, 0), "#ff5a4f"),
            ("turns", "refresh-cw", "12 ×", "kręć, żeby powtórzyć", Some("wciśnij: koniec"), 1.0, (0, 0), "#6fe3ff"),
            ("break", "pause", "2:41", "przerwa", Some("wróć"), 0.68, (0, 0), "#cfd6de"),
            ("no-windows", "monitor", "Brak okien", "", Some("zamknij"), 0.0, (0, 0), "#8a93a3"),
            ("held-volume", "volume-2", "42 %", "Spotify", None, 0.42, (0, 0), "#8ecbff"),
            ("lamp", "lightbulb", "80 %", "Biurko", None, 0.8, (0, 0), "#ffd86b"),
            ("opening", "app-window", "Photoshop", "otwiera się", None, 0.0, (0, 0), "#79b6ec"),
        ] {
            save(n, moment(icon, title, sub, verb, None, ring, dots, tone, 0));
        }
        save("turned", moment("mic", "Mic is on", "Discord", Some("press to mute"), None, 0.7, (1, 0), "#79ecc2", 90));
        save("question", ask("Keep this deck?", 0));
        save("question-2", ask("Should I send the mail to Anna now?", 0));
        save("trouble", trouble("app-window", "Photoshop", "The program is not on this computer", 0.67, "#ec7993", 0));
        save("trouble-1", trouble("lightbulb", "Biurko", "Lampa nie odpowiada", 0.3, "#ec7993", 0));
        super::super::render::set_icon_material("line");
        save("line", moment("mic", "Mic is on", "Discord", Some("press to mute"), None, 1.0, (1, 0), "#79ecc2", 0));
    }
}
