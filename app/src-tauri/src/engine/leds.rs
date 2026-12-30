//! What the knob, fader and base edge LEDs show for a profile: a color per LED and its effect
//! (static, breathing, strobe, blink, cycling, random, wave, water, rainbow; verified on the knobs,
//! PROTOCOL.md), plus the module's effect speed. Pure: the engine sends the result.

use std::collections::HashMap;

use mh_protocol::report::{LedMode, Rgb};

use super::profile::{LightSettings, Look, Profile};

/// A level LED never goes fully dark, so the control can still be found.
const MIN_LEVEL: f32 = 0.06;

/// Effect names as profiles store them (`look.ledEffect`, `edgeEffect`) and the UI offers them.
pub const EFFECTS: [(&str, &str); 10] = [
    ("static", "Static"),
    ("breathing", "Breathing"),
    ("strobe", "Strobe"),
    ("blink", "Fast blink"),
    ("cycling", "Color cycle"),
    ("random", "Random colors"),
    ("wave", "Wave"),
    ("water", "Shimmer"),
    ("rainbow", "Rainbow"),
    // drawn by HubDeck: a flash at each beat of what plays, over a glow (`beat.rs`)
    ("music", "To the music"),
];

pub fn parse_hex(hex: &str) -> Option<Rgb> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

pub fn scale(rgb: Rgb, level: f32) -> Rgb {
    let k = level.clamp(MIN_LEVEL, 1.0);
    rgb.map(|c| (c as f32 * k).round() as u8)
}

/// An effect name -> the module's LED mode; anything unknown is static.
pub fn effect_mode(name: Option<&str>) -> LedMode {
    match name.unwrap_or("static") {
        "breathing" => LedMode::Breathing,
        "strobe" => LedMode::Strobe,
        "blink" => LedMode::Spring,
        "cycling" => LedMode::Cycling,
        "random" => LedMode::Random,
        "wave" => LedMode::Wave,
        "water" => LedMode::Water,
        "rainbow" => LedMode::Rainbow,
        "off" => LedMode::Off,
        _ => LedMode::Static,
    }
}

/// One LED: its color and effect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Led {
    pub rgb: Rgb,
    pub mode: LedMode,
    /// It follows the music: HubDeck sets its brightness at each moment (`beat::glow`).
    pub pulse: bool,
}

impl Led {
    pub fn solid(rgb: Rgb) -> Self {
        Self { rgb, mode: LedMode::Static, pulse: false }
    }

    pub fn new(rgb: Rgb, mode: LedMode) -> Self {
        Self { rgb, mode, pulse: false }
    }

    /// A color that flashes with the music.
    pub fn music(rgb: Rgb) -> Self {
        Self { rgb, mode: LedMode::Static, pulse: true }
    }
}

/// The LEDs of one module and the speed of its effects (one speed per module, 0..=100).
#[derive(Debug, Clone, PartialEq)]
pub struct Lights {
    pub leds: Vec<Led>,
    pub speed: Option<u8>,
}

impl Lights {
    pub fn solid(colors: Vec<Rgb>) -> Self {
        Self { leds: colors.into_iter().map(Led::solid).collect(), speed: None }
    }
}

/// A lighting effect set by the "Lighting effect" action, until the profile changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Override {
    pub mode: LedMode,
    pub rgb: Rgb,
    pub speed: u8,
}

impl Override {
    pub fn lights(&self, count: usize) -> Lights {
        Lights { leds: vec![Led::new(self.rgb, self.mode); count], speed: Some(self.speed) }
    }
}

/// How long HubDeck's rainbow takes to go round once. The window uses the same number.
pub const RAINBOW_MS: u64 = 10_000;

/// HubDeck's rainbow color at `unix_ms` (milliseconds since 1970): the hue goes round once every
/// `RAINBOW_MS`, full saturation. The window works it out the same way from the same clock.
pub fn rainbow_rgb(unix_ms: u64) -> Rgb {
    let h = (unix_ms % RAINBOW_MS) as f32 / RAINBOW_MS as f32 * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [r, g, b].map(|v: f32| (v * 255.0).round() as u8)
}

/// HubDeck's rainbow moves on at most this often, however often the lights are set: while the
/// edge follows the music they are set every 20 ms, and the knobs and faders got a new rainbow
/// color each time (up to 50 a second; the faders drop off the bus at that, 2026-10-19).
pub const RAINBOW_TICK_MS: u64 = 100;

/// The module's own rainbow (None) and rainbow effects drawn by HubDeck instead: each such LED gets
/// the rainbow color of the moment (in `RAINBOW_TICK_MS` steps) as a static color, dimmed by
/// `brightness`. Returns the lights and which LEDs were replaced.
pub fn hub_rainbow(lights: Option<Lights>, count: usize, unix_ms: u64, brightness: u8) -> (Lights, Vec<bool>) {
    let rgb = rainbow_rgb(unix_ms - unix_ms % RAINBOW_TICK_MS).map(|c| (c as u32 * brightness.min(100) as u32 / 100) as u8);
    match lights {
        None => (Lights::solid(vec![rgb; count]), vec![true; count]),
        Some(mut l) => {
            let replaced: Vec<bool> = l.leds.iter().map(|led| led.mode == LedMode::Rainbow).collect();
            for (led, r) in l.leds.iter_mut().zip(&replaced) {
                if *r {
                    // a grey color carries its level (white = full); other colors (an effect's own) do not
                    let [r, g, b] = led.rgb;
                    let level = if r == g && g == b && r > 0 { r as f32 / 255.0 } else { 1.0 };
                    *led = Led::solid(scale(rgb, level));
                }
            }
            (l, replaced)
        }
    }
}

/// One LED as the window draws it: `#rrggbb` and the effect name (`EFFECTS`, or `off`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LedView {
    pub color: String,
    pub effect: &'static str,
}

/// The effect name of a LED mode (the reverse of [`effect_mode`]).
pub fn effect_name(mode: LedMode) -> &'static str {
    match mode {
        LedMode::Off => "off",
        LedMode::Static => "static",
        LedMode::Breathing => "breathing",
        LedMode::Strobe => "strobe",
        LedMode::Spring => "blink",
        LedMode::Cycling => "cycling",
        LedMode::Random => "random",
        LedMode::Wave => "wave",
        LedMode::Water => "water",
        LedMode::Rainbow => "rainbow",
    }
}

/// What the window shows for a module's lights: one entry per LED.
pub fn view(lights: &Lights) -> Vec<LedView> {
    lights.leds.iter().map(|l| LedView { color: format!("#{:02x}{:02x}{:02x}", l.rgb[0], l.rgb[1], l.rgb[2]), effect: if l.pulse { "music" } else { effect_name(l.mode) } }).collect()
}

/// One LED per control of a `kind` module (`knobs` 3, `faders` 5), its controls numbered from `first`
/// (a second module of the kind goes on from the first's: `knobs.3`). None = no control has a color
/// or an effect, so the module keeps its own rainbow. Controls without either stay dark.
/// "Brightness follows the value" works with the static effect only.
pub fn module_leds(profile: Option<&Profile>, kind: &str, first: usize, count: usize, levels: &HashMap<String, f32>) -> Option<Lights> {
    let looks: Vec<Option<&Look>> = (0..count).map(|i| profile.and_then(|p| p.controls.get(&format!("{kind}.{}", first + i))).map(|b| &b.look)).collect();
    let lit = |l: &Look| l.led.as_deref().and_then(parse_hex).is_some() || l.led_effect.as_deref().is_some_and(|e| e != "static");
    if !looks.iter().any(|l| l.is_some_and(lit)) {
        return None;
    }
    let mut speed = None;
    let leds = looks
        .iter()
        .enumerate()
        .map(|(i, look)| {
            let Some(look) = look.filter(|l| lit(l)) else { return Led::solid([0, 0, 0]) };
            let mode = effect_mode(look.led_effect.as_deref());
            if let Some(s) = look.led_speed {
                speed = Some(s.min(100)); // the module has one speed: the last control that sets one
            }
            let rgb = look.led.as_deref().and_then(parse_hex).unwrap_or([255, 255, 255]);
            let rgb = if look.led_level && mode == LedMode::Static { scale(rgb, levels.get(&format!("{kind}.{}", first + i)).copied().unwrap_or(1.0)) } else { rgb };
            match look.led_effect.as_deref() {
                Some("music") => Led::music(look.led.as_deref().and_then(parse_hex).or(profile.map(profile_color)).unwrap_or([255, 255, 255])),
                _ => Led::new(rgb, mode),
            }
        })
        .collect();
    Some(Lights { leds, speed })
}

/// The base edge of a profile; None = the base's rainbow.
/// The preset's colours for the lights while its switch is on: the edge's, then the knobs' and
/// faders' (the edge's when it has one only).
pub fn preset_colors(profile: Option<&Profile>) -> Option<(Rgb, Rgb)> {
    let cs: Vec<Rgb> = profile?.effects.as_ref()?.lights.as_ref()?.iter().filter_map(|c| parse_hex(c)).collect();
    let first = *cs.first()?;
    Some((first, cs.get(1).copied().unwrap_or(first)))
}

/// The preset's colours for `part` (`edge` or `controls`) when its switch is on for that part.
fn preset_for(profile: Option<&Profile>, part: &str) -> Option<(Rgb, Rgb)> {
    let to = profile?.effects.as_ref()?.lights_to.as_ref();
    if to.is_some_and(|t| !t.iter().any(|p| p == part)) {
        return None;
    }
    preset_colors(profile)
}

/// Whether the lights of a module wear the preset's colours now ("Lights in the preset's colours").
pub fn wears_preset(profile: &Profile, kind: &str) -> bool {
    preset_for(Some(profile), if kind == "base" { "edge" } else { "controls" }).is_some()
}

/// How long the lights answer a press.
pub const ANSWER: std::time::Duration = std::time::Duration::from_millis(900);

/// The lights `since` a press: toward white at once, then back to their own colour in six steps (each
/// step is a report; knobs and faders take few).
pub fn answer(lights: &mut Lights, since: std::time::Duration) {
    let left = 1.0 - since.as_secs_f32() / ANSWER.as_secs_f32();
    let white = (left.clamp(0.0, 1.0).powi(2) * 6.0).ceil() / 6.0 * 0.7;
    for led in lights.leds.iter_mut().filter(|l| l.mode == LedMode::Static && l.rgb != [0, 0, 0]) {
        led.rgb = led.rgb.map(|c| (f32::from(c) + (255.0 - f32::from(c)) * white).round() as u8);
    }
}

pub fn edge(profile: Option<&Profile>) -> Option<Lights> {
    let p = profile?;
    let rgb = p.edge.as_deref().and_then(parse_hex);
    let effect = p.edge_effect.as_deref().filter(|e| *e != "static");
    if rgb.is_none() && effect.is_none() {
        return None;
    }
    // the music's flashes take the profile's color when the edge has none of its own
    let led = if effect == Some("music") { Led::music(rgb.unwrap_or_else(|| profile_color(p))) } else { Led::new(rgb.unwrap_or([255, 255, 255]), effect_mode(effect)) };
    Some(Lights { leds: vec![led], speed: p.edge_speed.map(|s| s.min(100)) })
}

/// The edge asks for the user this long, then it is the preset's again: with a dozen Claude Code sessions one always waits, and the
/// preset's colour was never to be seen (owner's pick, 2026-12-22). The dial and the keys go on saying it.
pub const ASKS_FOR: std::time::Duration = std::time::Duration::from_secs(10);

/// Who waits for the user, and since when the last of them does.
#[derive(Debug, Default)]
pub struct Asking {
    who: std::collections::BTreeSet<String>,
    since: Option<std::time::Instant>,
}

impl Asking {
    /// Whether the edge still asks: `who` waits now; one that was not there before begins it anew.
    pub fn asks(&mut self, who: std::collections::BTreeSet<String>, now: std::time::Instant) -> bool {
        if who.iter().any(|w| !self.who.contains(w)) {
            self.since = Some(now);
        }
        self.who = who;
        !self.who.is_empty() && self.since.is_some_and(|s| now.duration_since(s) < ASKS_FOR)
    }

    /// The time is over and the lights have not been told: once.
    pub fn over(&mut self, now: std::time::Instant) -> bool {
        self.since.take_if(|s| now.duration_since(*s) >= ASKS_FOR).is_some()
    }
}

/// What is going on now that the lights react to.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Live {
    pub mic_muted: bool,
    /// OBS or Streamlabs records or streams.
    pub on_air: bool,
    /// A Claude Code session needs the user.
    pub agent_waiting: bool,
    pub timer_done: bool,
    /// A call is on (`call.rs`).
    pub in_call: bool,
}

/// Colors for the "profile color" style when a profile has none: picked from its name.
const PROFILE_COLORS: [&str; 8] = ["#8b7cf6", "#3b82f6", "#10b981", "#f59e0b", "#ef4444", "#ec4899", "#06b6d4", "#84cc16"];

/// A profile's color: its own, or one picked from its name (stable across starts).
pub fn profile_color(p: &Profile) -> Rgb {
    p.color.as_deref().and_then(parse_hex).unwrap_or_else(|| {
        let h = p.name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
        parse_hex(PROFILE_COLORS[h as usize % PROFILE_COLORS.len()]).unwrap_or([255, 255, 255])
    })
}

/// A control bound to the microphone (mute, or its level).
fn is_mic(b: &super::profile::Binding) -> bool {
    b.action == "core.mic" || (b.action == "core.volume" && super::actions::param_str(&b.params, "target") == "mic")
}

/// The style's color for every LED; None = the modules' own rainbow.
fn style_rgb(profile: Option<&Profile>, cfg: &LightSettings) -> Option<Rgb> {
    match cfg.style.as_str() {
        "off" => Some([0, 0, 0]),
        // the preset's colour for the knobs and faders (the edge takes its own in `edge`)
        _ if preset_for(profile, "controls").is_some() => preset_for(profile, "controls").map(|(_, rest)| rest),
        "color" => Some(parse_hex(&cfg.color).unwrap_or([255, 255, 255])),
        "profile" | "music" => Some(profile.map(profile_color).unwrap_or([255, 255, 255])),
        _ => None,
    }
}

fn dim(lights: &mut Lights, brightness: u8) {
    if brightness < 100 {
        // a rainbow LED's color is its level (hub_rainbow dims it by the brightness itself)
        for l in lights.leds.iter_mut().filter(|l| l.mode != LedMode::Rainbow) {
            l.rgb = l.rgb.map(|c| (c as u32 * brightness as u32 / 100) as u8);
        }
    }
}

/// Whether this knob or fader has a colour or an effect of its own.
pub fn has_own(profile: Option<&Profile>, control: &str) -> bool {
    profile.and_then(|p| p.controls.get(control)).is_some_and(|b| b.look.led.as_deref().and_then(parse_hex).is_some() || b.look.led_effect.as_deref().is_some_and(|e| e != "static"))
}

/// The LEDs of a knobs or faders module: the style, levels and the muted-mic reaction, with the
/// colors and effects set on single controls winning; its controls numbered from `first`. None = the
/// module's own rainbow.
pub fn lights(profile: Option<&Profile>, kind: &str, first: usize, count: usize, levels: &HashMap<String, f32>, cfg: &LightSettings, live: &Live) -> Option<Lights> {
    let advanced = module_leds(profile, kind, first, count, levels);
    let style = style_rgb(profile, cfg);
    let binding = |i: usize| profile.and_then(|p| p.controls.get(&format!("{kind}.{}", first + i)));
    // a control's own colour wins over the preset's (the more particular setting; owner's "2 a",
    // 2026-10-30): the window lists such controls in Deck look with "back to the preset"
    let own = |i: usize| has_own(profile, &format!("{kind}.{}", first + i));
    let mic_red = |i: usize| cfg.react.mic.on && live.mic_muted && binding(i).is_some_and(is_mic);
    let mut any = false;
    let mut out = Lights { leds: Vec::with_capacity(count), speed: advanced.as_ref().and_then(|a| a.speed) };
    for i in 0..count {
        let led = if mic_red(i) {
            Led::solid(parse_hex(&cfg.react.mic.color).unwrap_or([255, 0, 0]))
        } else if own(i) {
            advanced.as_ref().map(|a| a.leds[i]).unwrap_or(Led::solid([0, 0, 0]))
        } else if let Some(rgb) = style {
            let level = levels.get(&format!("{kind}.{}", first + i)).copied().filter(|_| cfg.react.levels && binding(i).is_some());
            // the style to the music is the edge's; knobs and faders join it by their own switch
            Led::solid(level.map(|l| scale(rgb, l)).unwrap_or(rgb))
        } else {
            // the rainbow: a control with a level keeps it in the LED's color (white = full), so
            // HubDeck's rainbow gets darker as the volume goes down (owner's tour test, session 9)
            let level = levels.get(&format!("{kind}.{}", first + i)).copied().filter(|_| cfg.react.levels && binding(i).is_some_and(|b| b.look.led_level));
            let v = level.map_or(255, |l| (l.clamp(MIN_LEVEL, 1.0) * 255.0).round() as u8);
            any |= level.is_some();
            out.leds.push(Led::new([v, v, v], LedMode::Rainbow));
            continue;
        };
        any = true;
        out.leds.push(led);
    }
    if !any {
        return None; // all rainbow: the module's own
    }
    dim(&mut out, cfg.brightness);
    Some(out)
}

/// The base edge: reactions first (a session needs you, on air, a timer ran out, the mic is muted
/// and no knob shows it), then the profile's own edge color or effect, then the style.
pub fn edge_lights(profile: Option<&Profile>, cfg: &LightSettings, live: &Live) -> Option<Lights> {
    let react = |r: &super::profile::Reaction, mode: LedMode, speed: u8| Lights { leds: vec![Led::new(parse_hex(&r.color).unwrap_or([255, 255, 255]), mode)], speed: Some(speed) };
    let mic_shown_on_a_knob = profile.is_some_and(|p| p.controls.iter().any(|(id, b)| (id.starts_with("knobs.") || id.starts_with("faders.")) && is_mic(b)));
    let mut out = if cfg.react.agents.on && live.agent_waiting {
        react(&cfg.react.agents, LedMode::Breathing, 85)
    } else if cfg.react.live.on && live.on_air {
        react(&cfg.react.live, LedMode::Breathing, 40)
    } else if cfg.react.timer.on && live.timer_done {
        react(&cfg.react.timer, LedMode::Strobe, 70)
    } else if cfg.react.call.on && live.in_call {
        // in a call the edge says whether you can be heard
        if live.mic_muted { react(&cfg.react.mic, LedMode::Static, 50) } else { react(&cfg.react.call, LedMode::Static, 50) }
    } else if cfg.react.mic.on && live.mic_muted && !mic_shown_on_a_knob {
        react(&cfg.react.mic, LedMode::Static, 50)
    } else if let Some((rgb, _)) = preset_for(profile, "edge").filter(|_| cfg.style != "off") {
        // the preset's colour wins over the profile's own edge colour; the edge's effect stays
        let p = profile.expect("a preset's colours come from a profile");
        let effect = p.edge_effect.as_deref().filter(|e| *e != "static");
        let led = if effect == Some("music") || (effect.is_none() && cfg.style == "music") { Led::music(rgb) } else { Led::new(rgb, effect_mode(effect)) };
        Lights { leds: vec![led], speed: p.edge_speed.map(|s| s.min(100)) }
    } else if let Some(own) = edge(profile) {
        own
    } else if cfg.style == "music" {
        Lights { leds: vec![Led::music(style_rgb(profile, cfg)?)], speed: None }
    } else {
        Lights::solid(vec![style_rgb(profile, cfg)?])
    };
    dim(&mut out, cfg.brightness);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::profile::Binding;

    #[test]
    fn the_edge_asks_for_a_while_and_again_for_the_next_one() {
        let (t, sec) = (std::time::Instant::now(), std::time::Duration::from_secs);
        let who = |names: &[&str]| names.iter().map(|n| (*n).to_string()).collect::<std::collections::BTreeSet<_>>();
        let mut a = Asking::default();
        assert!(!a.asks(who(&[]), t));
        assert!(a.asks(who(&["one"]), t) && a.asks(who(&["one"]), t + sec(9)));
        assert!(!a.over(t + sec(9)));
        assert!(!a.asks(who(&["one"]), t + sec(11)), "the preset's colour is back");
        assert!(a.over(t + sec(11)) && !a.over(t + sec(12)), "told once");
        assert!(a.asks(who(&["one", "two"]), t + sec(20)), "another one waits");
        assert!(!a.asks(who(&["two"]), t + sec(31)) && !a.asks(who(&[]), t + sec(32)));
        assert!(a.asks(who(&["two"]), t + sec(40)), "it was answered and waits again");
    }

    fn with_look(p: &mut Profile, control: &str, look: Look) {
        p.controls.insert(control.into(), Binding { action: "core.volume".into(), params: serde_json::json!({}), look, accel: false, look_on: None, swap_turns: false });
    }

    fn with_led(p: &mut Profile, control: &str, led: &str, level: bool) {
        with_look(p, control, Look { led: Some(led.into()), led_level: level, ..Look::default() });
    }

    fn colors(l: &Lights) -> Vec<Rgb> {
        l.leds.iter().map(|l| l.rgb).collect()
    }

    #[test]
    fn a_press_flashes_the_lights_in_a_few_steps_and_they_settle() {
        let at = |ms: u64| {
            let mut l = Lights::solid(vec![[200, 120, 20], [0, 0, 0]]);
            answer(&mut l, std::time::Duration::from_millis(ms));
            l.leds[0].rgb
        };
        assert!(at(0)[2] > 150 && at(300)[2] < at(0)[2], "white first, then less");
        assert_eq!(at(900), [200, 120, 20], "its own colour again");
        let steps: std::collections::BTreeSet<u8> = (0..900).step_by(10).map(|ms| at(ms)[2]).collect();
        assert!(steps.len() <= 7, "{} reports at most", steps.len());
        let mut dark = Lights::solid(vec![[0, 0, 0]]);
        answer(&mut dark, std::time::Duration::ZERO);
        assert_eq!(dark.leds[0].rgb, [0, 0, 0], "a light that is off stays off");
    }

    #[test]
    fn the_window_gets_hex_colors_and_effect_names() {
        // every effect but the music's is the modules' own
        for (name, _) in EFFECTS.iter().filter(|(n, _)| *n != "music") {
            assert_eq!(effect_name(effect_mode(Some(name))), *name);
        }
        assert_eq!(view(&Lights { leds: vec![Led::music([1, 2, 3])], speed: None })[0].effect, "music");
        let v = view(&Lights { leds: vec![Led::new([255, 8, 0], LedMode::Breathing), Led::solid([0, 0, 0])], speed: None });
        assert_eq!(v, vec![LedView { color: "#ff0800".into(), effect: "breathing" }, LedView { color: "#000000".into(), effect: "static" }]);
    }

    #[test]
    fn a_presets_colours_light_the_edge_and_the_knobs_its_effect_stays() {
        let mut p = Profile::new("x");
        p.edge_effect = Some("breathing".into());
        p.effects = Some(crate::engine::profile::Effects { lights: Some(vec!["#ff3aa8".into(), "#2ad6ff".into()]), ..Default::default() });
        let cfg = LightSettings { style: "rainbow".into(), brightness: 100, ..LightSettings::default() };
        let edge = edge_lights(Some(&p), &cfg, &Live::default()).unwrap();
        assert_eq!(edge.leds[0].rgb, [0xff, 0x3a, 0xa8]);
        assert_eq!(edge.leds[0].mode, effect_mode(Some("breathing")));
        let knobs = lights(Some(&p), "knobs", 0, 3, &HashMap::new(), &cfg, &Live::default()).unwrap();
        assert!(knobs.leds.iter().all(|l| l.rgb == [0x2a, 0xd6, 0xff]));
        // a knob with its own colour keeps it (the particular wins)
        with_led(&mut p, "knobs.1", "#1db954", false);
        let knobs = lights(Some(&p), "knobs", 0, 3, &HashMap::new(), &cfg, &Live::default()).unwrap();
        assert_eq!((knobs.leds[0].rgb, knobs.leds[1].rgb), ([0x2a, 0xd6, 0xff], [0x1d, 0xb9, 0x54]));
        // only the edge: the knobs go back to the style (here the rainbow), the edge keeps the preset
        p.effects.as_mut().unwrap().lights_to = Some(vec!["edge".into()]);
        let knobs = lights(Some(&p), "knobs", 0, 3, &HashMap::new(), &cfg, &Live::default()).unwrap();
        assert_eq!(knobs.leds[0].mode, LedMode::Rainbow);
        assert_eq!(edge_lights(Some(&p), &cfg, &Live::default()).unwrap().leds[0].rgb, [0xff, 0x3a, 0xa8]);
        p.effects.as_mut().unwrap().lights_to = None;
        // lights off: the preset lights nothing (a knob's own colour stays its own, as before presets)
        let off = LightSettings { style: "off".into(), ..cfg.clone() };
        let k = lights(Some(&p), "knobs", 0, 3, &HashMap::new(), &off, &Live::default()).unwrap();
        assert_eq!((k.leds[0].rgb, k.leds[2].rgb), ([0, 0, 0], [0, 0, 0]));
        assert_eq!(k.leds[1].rgb, [0x1d, 0xb9, 0x54]);
    }

    #[test]
    fn hubdecks_rainbow_turns_with_the_clock() {
        assert_eq!(rainbow_rgb(0), [255, 0, 0]);
        assert_eq!(rainbow_rgb(RAINBOW_MS / 3), [0, 255, 0]);
        assert_eq!(rainbow_rgb(RAINBOW_MS), [255, 0, 0], "once round");
        // the module's own rainbow: every LED the same color
        let (l, replaced) = hub_rainbow(None, 3, 0, 100);
        assert_eq!(l.leds, vec![Led::solid([255, 0, 0]); 3]);
        assert!(replaced.iter().all(|r| *r));
        // only rainbow LEDs are replaced; brightness dims them
        let mixed = Lights { leds: vec![Led::new([1, 2, 3], LedMode::Rainbow), Led::solid([9, 9, 9])], speed: None };
        let (l, replaced) = hub_rainbow(Some(mixed), 2, 0, 50);
        assert_eq!(l.leds[0], Led::solid([127, 0, 0]));
        assert_eq!(l.leds[1], Led::solid([9, 9, 9]));
        assert_eq!(replaced, vec![true, false]);
        // a volume at half: the rainbow at half too (its level rides in a grey color)
        let half = Lights { leds: vec![Led::new([128, 128, 128], LedMode::Rainbow)], speed: None };
        let (l, _) = hub_rainbow(Some(half), 1, 0, 100);
        assert_eq!(l.leds[0], Led::solid([128, 0, 0]));
        // set every 20 ms (music), the color still changes only every RAINBOW_TICK_MS
        let at = |ms| hub_rainbow(None, 1, ms, 100).0;
        assert_eq!(at(1_000), at(1_000 + RAINBOW_TICK_MS - 1));
        assert_ne!(at(1_000), at(1_000 + RAINBOW_TICK_MS));
    }

    #[test]
    fn no_colors_keep_the_rainbow() {
        let p = Profile::new("x");
        assert_eq!(module_leds(Some(&p), "faders", 0, 5, &HashMap::new()), None);
        assert_eq!(module_leds(None, "knobs", 0, 3, &HashMap::new()), None);
        assert_eq!(edge(Some(&p)), None);
    }

    #[test]
    fn colors_levels_and_dark_controls() {
        let mut p = Profile::new("x");
        with_led(&mut p, "faders.0", "#ff8000", false);
        with_led(&mut p, "faders.2", "#ffffff", true);
        let levels = HashMap::from([("faders.2".to_string(), 0.5)]);
        let leds = module_leds(Some(&p), "faders", 0, 5, &levels).unwrap();
        assert_eq!(colors(&leds), vec![[255, 128, 0], [0, 0, 0], [128, 128, 128], [0, 0, 0], [0, 0, 0]]);
        assert!(leds.leds.iter().all(|l| l.mode == LedMode::Static));
        // at zero the LED stays faintly on
        let low = module_leds(Some(&p), "faders", 0, 5, &HashMap::from([("faders.2".to_string(), 0.0)])).unwrap();
        assert_eq!(low.leds[2].rgb, [15, 15, 15]);
    }

    #[test]
    fn effects_speed_and_level_only_when_static() {
        let mut p = Profile::new("x");
        with_look(&mut p, "knobs.0", Look { led: Some("#ff0000".into()), led_effect: Some("breathing".into()), led_level: true, led_speed: Some(30), ..Look::default() });
        with_look(&mut p, "knobs.1", Look { led_effect: Some("rainbow".into()), led_speed: Some(250), ..Look::default() });
        let l = module_leds(Some(&p), "knobs", 0, 3, &HashMap::from([("knobs.0".to_string(), 0.1)])).unwrap();
        assert_eq!(l.leds[0], Led::new([255, 0, 0], LedMode::Breathing), "no level scaling while breathing");
        assert_eq!(l.leds[1].mode, LedMode::Rainbow, "an effect without a color lights up too");
        assert_eq!(l.leds[2], Led::solid([0, 0, 0]));
        assert_eq!(l.speed, Some(100), "the last speed, at most 100");
        let mut q = Profile::new("y");
        q.edge_effect = Some("strobe".into());
        q.edge = Some("#00ff00".into());
        q.edge_speed = Some(70);
        assert_eq!(edge(Some(&q)), Some(Lights { leds: vec![Led::new([0, 255, 0], LedMode::Strobe)], speed: Some(70) }));
        assert_eq!(effect_mode(Some("blink")), LedMode::Spring);
        assert_eq!(effect_mode(Some("nonsense")), LedMode::Static);
    }

    #[test]
    fn style_reactions_and_advanced_colors() {
        let cfg = LightSettings::default();
        let live = Live::default();
        let mut p = Profile::new("Desk");
        // the default style is the modules' own rainbow: nothing to send
        assert_eq!(lights(Some(&p), "knobs", 0, 3, &HashMap::new(), &cfg, &live), None);
        assert_eq!(edge_lights(Some(&p), &cfg, &live), None);
        // one color for the whole deck, levels as brightness
        let blue = LightSettings { style: "color".into(), color: "#0000ff".into(), ..LightSettings::default() };
        with_led(&mut p, "knobs.2", "#ff8000", false); // an advanced color wins
        p.controls
            .insert("knobs.0".into(), Binding { action: "core.volume".into(), params: serde_json::json!({"target": "mic"}), look: Look::default(), accel: false, look_on: None, swap_turns: false });
        let levels = HashMap::from([("knobs.0".to_string(), 0.5)]);
        let l = lights(Some(&p), "knobs", 0, 3, &levels, &blue, &live).unwrap();
        assert_eq!(colors(&l), vec![[0, 0, 128], [0, 0, 255], [255, 128, 0]]);
        // the muted mic turns its knob red; the edge stays as it is
        let muted = Live { mic_muted: true, ..Live::default() };
        assert_eq!(lights(Some(&p), "knobs", 0, 3, &levels, &blue, &muted).unwrap().leds[0].rgb, [255, 32, 32]);
        assert_eq!(edge_lights(Some(&p), &blue, &muted).unwrap().leds[0].rgb, [0, 0, 255]);
        // on air beats the style, a waiting agent beats on air
        let busy = Live { on_air: true, agent_waiting: true, ..Live::default() };
        assert_eq!(edge_lights(Some(&p), &blue, &busy).unwrap().leds[0].rgb, [255, 138, 0]);
        let air = Live { on_air: true, ..Live::default() };
        assert_eq!(edge_lights(Some(&p), &blue, &air).unwrap().leds[0].mode, LedMode::Breathing);
        // switched off, a reaction does nothing
        let mut quiet = blue.clone();
        quiet.react.live.on = false;
        assert_eq!(edge_lights(Some(&p), &quiet, &air).unwrap().leds[0], Led::solid([0, 0, 255]));
        // brightness dims every LED; profile colors come from the name unless set
        let half = LightSettings { brightness: 50, ..blue.clone() };
        assert_eq!(edge_lights(Some(&p), &half, &live).unwrap().leds[0].rgb, [0, 0, 127]);
        let by_profile = LightSettings { style: "profile".into(), ..LightSettings::default() };
        assert_eq!(edge_lights(Some(&p), &by_profile, &live).unwrap().leds[0].rgb, profile_color(&p));
        p.color = Some("#123456".into());
        assert_eq!(profile_color(&p), [0x12, 0x34, 0x56]);
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#0a141e"), Some([10, 20, 30]));
        assert_eq!(parse_hex("0a141e"), None);
        assert_eq!(parse_hex("#fff"), None);
    }
}
