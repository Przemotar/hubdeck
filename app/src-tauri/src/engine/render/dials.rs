//! The dial's screens (their faces: `faces.rs`).

use super::*;

/// Dial screen during calibration: which parameter the dial changes and its value.
pub fn calibration_dial_svg(name: &str, value: f32, step: usize, steps: usize, rotation: i32) -> String {
    let s = DIAL_PX as f32;
    let c = s / 2.0;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}" viewBox="0 0 {s} {s}"><g transform="rotate({rotation} {c} {c})"><rect width="{s}" height="{s}" fill="#14121a"/>{}{}{}{}</g></svg>"##,
        text(c, 70.0, 20.0, "#a8a4b5", &format!("{step} / {steps}")),
        text(c, 112.0, 24.0, "#f0eef6", name),
        text(c, 172.0, 52.0, "#c4b5fd", &format!("{value:.0}")),
        text(c, 205.0, 16.0, "#a8a4b5", "turn: change · press: next")
    )
}

/// Dial screen: the binding's icon and label, or a value ring with a number while something is
/// being turned (`value` 0.0..=1.0, `caption` under it).
pub fn dial_svg(look: &Look, value: Option<(Option<f32>, &str)>, rotation: i32) -> String {
    use super::super::house::hue;
    let label = look.label.as_deref().unwrap_or("").trim();
    let icon_name = look.icon.as_deref().filter(|n| icon_svg(n).is_some());
    let ic = color(look.icon_color.as_ref(), &color(look.fg.as_ref(), DEFAULT_FG));
    match value {
        Some((None, caption)) => faces::words(look, caption, None, None, faces::hue(look, hue::NAV), rotation),
        Some((Some(v), caption)) => {
            // "Music: muted" / "Music: wyciszone": the crossed speaker instead of a 0 (a 0 reads as a volume, not as "off")
            let muted = caption.rsplit_once(": ").filter(|(_, w)| ["muted", "wyciszone"].contains(&w.to_lowercase().as_str()));
            let icon = icon_name.map(|n| (n, ic.as_str()));
            faces::level(look, v, muted.map_or(caption, |(name, _)| name), icon, muted.map(|(_, word)| word), faces::hue(look, hue::SOUND), rotation)
        }
        None if !picture_as_icon(look) && look.image.as_deref().and_then(super::super::images::uri).is_some() => {
            let (s, bg, fg) = (DIAL_PX as f32, color(look.bg.as_ref(), DEFAULT_BG), color(look.fg.as_ref(), DEFAULT_FG));
            let c = s / 2.0;
            let uri = look.image.as_deref().and_then(super::super::images::filled_uri).unwrap_or_default();
            let body = picture(&uri, s, picture_label(look, label), &fg, 24.0, true);
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}" viewBox="0 0 {s} {s}"><g transform="rotate({rotation} {c} {c})"><rect width="{s}" height="{s}" fill="{bg}"/>{body}</g></svg>"#
            )
        }
        None => {
            let logo = look.image.as_deref().and_then(super::super::images::uri);
            let h = faces::hue(look, hue::NAV);
            if logo.is_none() && icon_name.is_none() {
                return faces::words(look, label, None, None, h, rotation);
            }
            let mark = |x: f32, y: f32, size: f32| match (&logo, icon_name) {
                _ if look.art.is_some() => art(look, x, y, size),
                (Some(uri), _) => logo_image(uri, x, y, size),
                (None, Some(i)) => solid_mark(i, x, y, size, &ic),
                _ => String::new(),
            };
            faces::named(look, mark, label, h, rotation)
        }
    }
}

/// The mark of a look for the dial's steel face, in a box of 168 px: an app's picture or its icon; empty for neither.
pub fn dial_mark(look: &Look) -> String {
    let (at, size) = (12.0, 144.0);
    let logo = look.image.as_deref().filter(|i| super::super::images::is_icon(i)).and_then(super::super::images::uri);
    let icon = look.icon.as_deref().filter(|n| icon_svg(n).is_some());
    match (logo, icon) {
        _ if look.art.is_some() => art(look, at, at, size),
        (Some(uri), _) => logo_image(&uri, at, at, size),
        (None, Some(i)) => solid_mark(i, at, at, size, &color(look.icon_color.as_ref(), &color(look.fg.as_ref(), DEFAULT_FG))),
        _ => String::new(),
    }
}

/// The dial's two faces for a level, as pictures for the window.
pub fn dial_face_samples() -> Vec<(&'static str, String)> {
    use super::super::{house, steel};
    use base64::Engine as _;
    let renderer = Renderer::default();
    let look = Look { icon: Some("volume-2".into()), icon_color: Some(house::icon_color(house::hue::SOUND)), ..Look::default() };
    let mark = dial_mark(&look);
    let still = steel::Level { name: "Spotify", mark: &mark, hue: house::hue::SOUND, ground: None, value: 0.64, wanted: 0.64, muted: None, since_mute: 9.0, since: 9.0, speed: 0.0, rotation: 0 };
    [("steel", steel::level(&renderer, &still)), ("plain", dial_svg(&look, Some((Some(0.64), "Spotify")), 0))]
        .into_iter()
        .filter_map(|(name, svg)| {
            let png = renderer.pixmap(&svg).ok()?.encode_png().ok()?;
            Some((name, format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))))
        })
        .collect()
}

/// An axis of a joystick: from its middle to either side, -100 to 100.
pub fn axis_dial_svg(look: &Look, value: f32, caption: &str, rotation: i32) -> String {
    let icon = look.icon.as_deref().filter(|n| icon_svg(n).is_some());
    let ic = color(look.icon_color.as_ref(), &color(look.fg.as_ref(), DEFAULT_FG));
    faces::axis(look, value, caption, icon.map(|n| (n, ic.as_str())), faces::hue(look, super::super::house::hue::TOOL), rotation)
}

/// A level nobody told yet: its arc empty, a dash for its number.
pub fn unknown_level_svg(look: &Look, rotation: i32) -> String {
    let icon = look.icon.as_deref().filter(|n| icon_svg(n).is_some());
    let ic = color(look.icon_color.as_ref(), &color(look.fg.as_ref(), DEFAULT_FG));
    let name = look.label.as_deref().unwrap_or("").replace('\n', " ");
    faces::no_level(look, &name, icon.map(|n| (n, ic.as_str())), faces::hue(look, super::super::house::hue::SOUND), rotation)
}

/// Something that is not set up yet, on the dial: what it is, calmly, and that the rest is chosen in the window.
pub fn unset_dial_svg(look: &Look, icon: &str, name: &str, says: &str, rotation: i32) -> String {
    let icon = look.icon.as_deref().filter(|n| icon_svg(n).is_some()).unwrap_or(icon);
    let tone = color(look.icon_color.as_ref(), &super::super::house::icon_color(super::super::house::hue::LIVE));
    faces::waiting(look, |x, y, size| solid_mark(icon, x, y, size, &tone), name, says, faces::hue(look, super::super::house::hue::LIVE), rotation)
}

/// The same on a key: its icon as a lamp that is off, its name, a dashed edge.
pub fn unset_key(look: Look, icon: &str, name: &str) -> Look {
    let own = look.icon.as_deref().is_some_and(|n| icon_svg(n).is_some());
    let label = look.label.clone().filter(|l| !l.trim().is_empty()).unwrap_or_else(|| name.to_string());
    let tone = look.icon_color.clone().unwrap_or_else(|| super::super::house::icon_color(super::super::house::hue::LIVE));
    Look { label: Some(label), icon: if own { look.icon.clone() } else { Some(icon.into()) }, icon_color: Some(tone), unset: true, lit: Some(false), ..look }
}

/// The dial for a clock or a timer: the time big in the middle, a second line under it, and for a
/// timer a ring of the time left.
pub fn time_dial_svg(look: &Look, main: &str, second: Option<&str>, ring: Option<f32>, rotation: i32) -> String {
    let counts = main.contains(':') && main.chars().all(|c| c.is_ascii_digit() || c == ':');
    match ring {
        Some(left) if counts => faces::timer(look, left, main, second, None, clock_hue(look, super::super::house::hue::TOOL), rotation),
        _ => faces::words(look, main, second, ring, clock_hue(look, CLOCK_HUE), rotation),
    }
}

/// The clocks' own colour, when the user gave them none (the house look paints them as any live value).
pub(super) const CLOCK_HUE: f32 = 258.0;

pub(super) fn clock_hue(look: &Look, own: f32) -> f32 {
    faces::hue_of_its_own(look, super::super::house::hue::LIVE, own)
}

/// A clock on the dial, with its seconds; `beat`: the half second its colon is lit. Words that are no time of
/// day (the date, the week) stand as words.
pub fn clock_dial_svg(look: &Look, main: &str, second: Option<&str>, seconds: f32, beat: bool, rotation: i32) -> String {
    faces::clock(look, main, second, seconds, beat, clock_hue(look, CLOCK_HUE), rotation).unwrap_or_else(|| time_dial_svg(look, main, second, None, rotation))
}

/// A load's last minutes for pictures of the dial that show no real one.
pub fn sample_load() -> Vec<f32> {
    (0..30).map(|i| i as f32).map(|i| 24.0 + 13.0 * (i * 0.9).sin() + 9.0 * (i * 2.3 + 1.0).sin() + if i > 22.0 { (i - 22.0) * 2.4 } else { 0.0 }).collect()
}

/// A clock with hands on the dial.
pub fn hands_dial_svg(look: &Look, now: chrono::NaiveDateTime, rotation: i32) -> String {
    use chrono::{Datelike, Timelike};
    faces::hands(look, now.hour(), now.minute(), now.second(), now.day(), faces::hue(look, 218.0), rotation)
}

/// The processor, the memory or the graphics card on the dial: a load with its last minutes (`beside`: its
/// temperature), or a temperature on its scale.
pub fn monitor_dial_svg(look: &Look, metric: super::super::monitor::Metric, now: Option<f32>, beside: Option<f32>, history: &[f32], polish: bool, rotation: i32) -> String {
    monitor_dial_ways_svg(look, metric, now, beside, None, history, polish, rotation)
}

/// `ways`: a rate's two ways, on the small line.
#[allow(clippy::too_many_arguments)]
pub fn monitor_dial_ways_svg(look: &Look, metric: super::super::monitor::Metric, now: Option<f32>, beside: Option<f32>, ways: Option<&str>, history: &[f32], polish: bool, rotation: i32) -> String {
    use super::super::monitor::Metric;
    let name = look.label.as_deref().map(str::trim).filter(|l| !l.is_empty()).unwrap_or(metric.name());
    match metric {
        Metric::CpuTemp | Metric::GpuTemp => faces::heat(look, now, metric.name().trim_end_matches(" temp"), polish, rotation),
        Metric::Net | Metric::Disk => {
            // full is the most of the last two minutes, and a quiet line is not blown up to a full one
            let most = history.iter().copied().fold(10.0_f32, f32::max);
            let line: Vec<f32> = history.iter().map(|v| v / most * 100.0).collect();
            faces::rate(look, now.map(|v| v / most), now.and_then(|v| metric.rate(v)), name, ways, &line, faces::hue(look, super::super::house::hue::LIVE), rotation)
        }
        _ => faces::load(look, now.map(|v| v / 100.0), name, beside.map(|d| format!("{}°C", d.round() as i32)).as_deref(), history, faces::hue(look, super::super::house::hue::LIVE), rotation),
    }
}

/// What the weather dial shows: the hours ahead (0 = now), or today, tomorrow, the next days.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeatherView {
    pub hour: usize,
    /// 0 hours, 1 today, 2 tomorrow, 3 three days.
    pub mode: u8,
}

/// The weather as a scene on the dial (owner's pick W1): the sky of the weather code, day or
/// night, moving with `t` (seconds), the temperature and a line under it.
pub fn weather_dial_svg(look: &Look, fc: Option<&super::super::live::Forecast>, now_temp: Option<f64>, view: WeatherView, t: f32, polish: bool, rotation: i32) -> String {
    let s = DIAL_PX as f32;
    let c = s / 2.0;
    let wrap = |body: String| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}" viewBox="0 0 {s} {s}"><g transform="rotate({rotation} {c} {c})">{body}</g></svg>"#);
    let Some(fc) = fc else {
        let label = look.label.clone().unwrap_or_else(|| (if polish { "Pogoda" } else { "Weather" }).into());
        return time_dial_svg(&Look { icon: None, ..look.clone() }, "…", Some(&label), None, rotation);
    };
    let word = |code: i64| if polish { super::super::live::condition_pl(code) } else { super::super::live::condition(code) };
    let deg = |v: f64| format!("{}°", v.round() as i64);
    let day_name = |date: &str, i: usize| -> String {
        match (i, polish) {
            (0, false) => "Today".into(),
            (0, true) => "Dziś".into(),
            (1, false) => "Tomorrow".into(),
            (1, true) => "Jutro".into(),
            _ => chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
                .map(|d| {
                    let n = d.format("%a").to_string();
                    if polish { ["pon", "wt", "śr", "czw", "pt", "sob", "nd"][chrono::Datelike::weekday(&d).num_days_from_monday() as usize].to_string() } else { n }
                })
                .unwrap_or_default(),
        }
    };
    // three days: a quiet list, no scene
    if view.mode == 3 {
        let mut body = format!(r##"<rect width="{s}" height="{s}" fill="#121a2a"/>"##);
        for (i, (date, lo, hi, code)) in fc.days.iter().take(3).enumerate() {
            let y = 78.0 + i as f32 * 44.0;
            body += &text(c, y, 19.0, "#ffffff", &format!("{}  {} / {}", day_name(date, i), deg(*lo), deg(*hi)));
            body += &text(c, y + 17.0, 12.0, "#9fb3d1", word(*code));
        }
        return wrap(body);
    }
    let (code, temp, line) = match view.mode {
        1 | 2 => {
            let i = view.mode as usize - 1;
            match fc.days.get(i) {
                Some((date, lo, hi, code)) => (*code, deg(*hi), format!("{} · {} / {}", day_name(date, i), deg(*lo), deg(*hi))),
                None => (fc.code, now_temp.map(deg).unwrap_or_default(), fc.place.clone()),
            }
        }
        _ => match fc.hours.get(view.hour).filter(|_| view.hour > 0) {
            Some((hour, temp, code)) => (*code, deg(*temp), format!("{hour} · {}", word(*code))),
            None => (fc.code, now_temp.map(deg).unwrap_or_default(), format!("{} · {}", fc.place, word(fc.code))),
        },
    };
    let night = !fc.day && view.mode == 0 && view.hour == 0;
    let kind = match code {
        0 | 1 => "clear",
        2 => "part",
        3 => "cloud",
        45 | 48 => "fog",
        51..=57 | 61..=67 | 80..=82 => "rain",
        71..=77 | 85 | 86 => "snow",
        95..=99 => "storm",
        _ => "cloud",
    };
    let (top, bottom) = match (kind, night) {
        (_, true) => ("#0b1230", "#04060f"),
        ("clear" | "part", false) => ("#2f6fb3", "#123056"),
        ("storm", false) => ("#2a2f45", "#0e1018"),
        ("snow", false) => ("#5a7192", "#26344a"),
        _ => ("#1f3b63", "#0f1726"),
    };
    let mut body = format!(
        r##"<defs><linearGradient id="{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient></defs><rect width="{s}" height="{s}" fill="url(#{id})"/>"##,
        // its own id per sky: the window shows several dials on one page
        id = format!("wsky{}{}", &top[1..], &bottom[1..])
    );
    // stars at night, twinkling
    if night {
        for i in 0..14 {
            let (x, y) = (40.0 + ((i * 53) % 160) as f32, 40.0 + ((i * 37) % 90) as f32);
            let o = 0.35 + 0.65 * ((t * 1.7 + i as f32 * 1.3).sin() * 0.5 + 0.5);
            body += &format!(r##"<circle cx="{x}" cy="{y}" r="1.6" fill="#fff" opacity="{o:.2}"/>"##);
        }
    }
    let sun = |body: &mut String, x: f32, y: f32| {
        if night {
            *body += &format!(r##"<circle cx="{x}" cy="{y}" r="22" fill="#e8ecff"/><circle cx="{:.1}" cy="{:.1}" r="20" fill="{top}"/>"##, x + 10.0, y - 6.0);
        } else {
            let a = t * 20.0;
            *body += &format!(r##"<g transform="rotate({a:.1} {x} {y})" stroke="#ffd166" stroke-width="4" stroke-linecap="round">"##);
            for k in 0..8 {
                let r = (k as f32 * 45.0).to_radians();
                *body += &format!(r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"#, x + 30.0 * r.cos(), y + 30.0 * r.sin(), x + 40.0 * r.cos(), y + 40.0 * r.sin());
            }
            *body += &format!(r##"</g><circle cx="{x}" cy="{y}" r="22" fill="#ffc35a"/>"##);
        }
    };
    let cloud = |body: &mut String, dx: f32, y: f32, tone: &str| {
        *body += &format!(
            r#"<g fill="{tone}" transform="translate({dx:.1} 0)"><ellipse cx="112" cy="{y}" rx="44" ry="24"/><ellipse cx="140" cy="{:.1}" rx="30" ry="22"/><ellipse cx="90" cy="{:.1}" rx="26" ry="16"/></g>"#,
            y - 8.0,
            y + 8.0
        );
    };
    let drift = (t * 0.6).sin() * 8.0;
    match kind {
        "clear" => sun(&mut body, c, 84.0),
        "part" => {
            sun(&mut body, 96.0, 74.0);
            cloud(&mut body, 14.0 + drift, 96.0, "#dfe6f1");
        }
        "fog" => {
            for i in 0..4 {
                let y = 64.0 + i as f32 * 20.0;
                let dx = ((t * 0.5 + i as f32).sin() * 14.0) as i32;
                body += &format!(r##"<rect x="{}" y="{y}" width="150" height="8" rx="4" fill="#cfd8e6" opacity="0.5"/>"##, 45 + dx);
            }
        }
        _ => {
            let tone = if kind == "storm" { "#8a93a8" } else { "#cfd8e6" };
            cloud(&mut body, drift, 76.0, tone);
            if kind == "rain" || kind == "storm" {
                for i in 0..10 {
                    let x = 78.0 + ((i * 29) % 84) as f32;
                    let y = 100.0 + ((t * 110.0 + (i * 23) as f32) % 30.0);
                    body += &format!(r##"<line x1="{x}" y1="{y:.1}" x2="{:.1}" y2="{:.1}" stroke="#7fb3ff" stroke-width="3" stroke-linecap="round"/>"##, x - 4.0, y + 11.0);
                }
            }
            if kind == "snow" {
                for i in 0..12 {
                    let x = 74.0 + ((i * 31) % 92) as f32 + (t * 1.3 + i as f32).sin() * 5.0;
                    let y = 102.0 + ((t * 28.0 + (i * 19) as f32) % 36.0);
                    body += &format!(r##"<circle cx="{x:.1}" cy="{y:.1}" r="3" fill="#ffffff"/>"##);
                }
            }
            if kind == "storm" && (t * 1.3).fract() < 0.12 {
                body += &format!(
                    r##"<rect width="{s}" height="{s}" fill="#ffffff" opacity="0.25"/><path d="M126 98 L112 126 L124 126 L114 152" fill="none" stroke="#ffe066" stroke-width="5" stroke-linejoin="round"/>"##
                );
            }
        }
    }
    body += &text(c, 190.0, 40.0, "#ffffff", &temp);
    let (rows, px) = fit(&line, 14.0, 11.0, 2.0 * dial_chord(212.0) - 30.0, false);
    body += &text(c, 212.0, px, "#c7d3e6", &rows[0]);
    wrap(body)
}

/// A pomodoro on the dial (owner's pick P1): the time left in a ring, red while focusing and green
/// on a break, the phase under it and the rounds as dots.
pub fn pomodoro_dial_svg(look: &Look, pomo: &super::super::timer::Pomodoro, now: std::time::Instant, phase: &str, rotation: i32) -> String {
    // red while there is work to do, green on a break
    faces::timer(look, pomo.timer.fraction(now), &pomo.timer.label(now), Some(phase), Some((pomo.done, pomo.rounds)), if pomo.on_break { 135.0 } else { 4.0 }, rotation)
}

/// The dial for "Now playing": the cover fills the screen, dimmed at the bottom under the title and
/// artist; a pause sign while paused. Without a track, the look's own face.
/// What plays now on the dial: its cover, title and artist; `progress` (0..=1) as a ring along the
/// edge when the player tells where in the song it is (owner: turning moves in the song, so show where).
pub fn now_playing_dial_svg(look: &Look, track: Option<(&str, &str, bool, Option<&str>)>, progress: Option<f32>, rotation: i32) -> String {
    let Some((title, artist, playing, cover)) = track else { return dial_svg(look, None, rotation) };
    faces::playing(look, title, artist, !playing, cover, progress, faces::hue_of_its_own(look, super::super::house::hue::MEDIA, super::super::house::hue::NAV), rotation)
}

/// A question an assistant asks on the deck: a "?" mark on top, the question in up to three lines.
pub fn question_dial_svg(question: &str, rotation: i32) -> String {
    faces::ask(question, rotation)
}

/// A picture over the whole dial (a song's cover from a plugin) with a title and a line on a dark
/// fade, and a value as a ring around the edge.
pub fn cover_dial_svg(cover: &str, title: &str, line: &str, ring: Option<f32>, rotation: i32) -> String {
    faces::playing(&Look::default(), title, line, false, Some(cover), ring, super::super::house::hue::NAV, rotation)
}

/// A game's picture for the whole key panel (480x272 content), turned like the key faces.
pub fn panel_body_svg(body: &str, rotation: i32) -> String {
    format!(r#"{}<g transform="rotate({rotation} {} {})">{body}</g></svg>"#, panel_open(), PANEL_W as f32 / 2.0, PANEL_H as f32 / 2.0)
}

/// A plugin's picture of Stream Deck's touch strip (200 x 100) on the round screen, as large as its corners allow.
pub fn strip_dial_svg(picture: &str, rotation: i32) -> String {
    let s = DIAL_PX as f32;
    let w = s * 2.0 / 5f32.sqrt() - 2.0;
    dial_body_svg(
        &format!(
            r##"<rect width="{s}" height="{s}" fill="#000"/><image href="{picture}" x="{}" y="{}" width="{w}" height="{}" preserveAspectRatio="xMidYMid meet"/>"##,
            (s - w) / 2.0,
            (s - w / 2.0) / 2.0,
            w / 2.0
        ),
        rotation,
    )
}

/// A game's dial drawing (240x240 content), turned upright like every other dial image.
pub fn dial_body_svg(body: &str, rotation: i32) -> String {
    let s = DIAL_PX as f32;
    let c = s / 2.0;
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}" viewBox="0 0 {s} {s}"><g transform="rotate({rotation} {c} {c})">{body}</g></svg>"#)
}
