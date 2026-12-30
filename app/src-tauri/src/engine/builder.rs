//! Build the deck step by step (owner, 2026-10-13, layout A): one control at a time, a gallery of
//! options for it, each tried on the real deck before it is picked. This module gives the options
//! (real settings with a picture of the dial's screen) and the working draft; the window walks the
//! steps. Options come at once, without the model: built-in actions first (no setup), then the
//! Stream Deck plugins installed here.

use serde::Serialize;
use serde_json::{Value, json};
use tauri::State;

use super::profile::{Binding, Look, Profile};
use super::sheet::Words;
use super::{Engine, actions, gallery, house, images, live, plugins, render};

/// One option for a control.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuilderOption {
    pub id: String,
    pub group: String,
    pub source: String,
    pub plugin: Option<String>,
    /// It needs a setup of its own first (an account, a key).
    pub setup: bool,
    pub binding: Binding,
    /// The dial's screen as the deck draws it (dial options only).
    pub svg: Option<String>,
    /// The double press and hold that go with it, by `double` / `hold` (none: the control's own go).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub extra: std::collections::BTreeMap<String, Binding>,
}

fn look(label: &str, icon: &str, hue: f32) -> Look {
    Look { label: Some(label.into()), icon: Some(icon.into()), bg: Some(house::BG.into()), fg: Some(house::LABEL.into()), icon_color: Some(house::icon_color(hue)), ..Look::default() }
}

fn binding(action: &str, params: Value, look: Look) -> Binding {
    Binding { action: action.into(), params, look, accel: false, look_on: None, swap_turns: false }
}

fn opt(id: &str, source: &str, binding: Binding, svg: Option<String>) -> BuilderOption {
    BuilderOption { id: id.into(), group: String::new(), source: source.into(), plugin: None, setup: false, binding, svg, extra: Default::default() }
}

fn face_opt(previews: &[gallery::Preview], id: &str, source: &str) -> Option<BuilderOption> {
    let p = previews.iter().find(|p| p.face.id == id)?;
    let mut o = opt(id, source, p.face.binding.clone(), Some(p.svg.clone()));
    o.extra = gestures_of(&p.face);
    Some(o)
}

/// A gallery look's double press and hold, by `double` / `hold`.
fn gestures_of(face: &gallery::Face) -> std::collections::BTreeMap<String, Binding> {
    face.extra.iter().map(|(g, b)| (g.trim_start_matches("dial:").to_string(), b.clone())).collect()
}

const MUSIC: &str = "music";
const WORK: &str = "work";
const GLANCE: &str = "glance";
const CONTROL: &str = "control";
const LOOKS: &str = "looks";
const FUN: &str = "fun";

/// The same option under a theme.
fn under(group: &str, mut o: BuilderOption) -> BuilderOption {
    o.group = group.into();
    o
}

/// The platform's command key in shortcuts.
fn cmd() -> &'static str {
    if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" }
}

fn redo() -> String {
    if cfg!(target_os = "macos") { "Cmd+Shift+Z".into() } else { "Ctrl+Y".into() }
}

const BUILT_IN: &str = "builtIn";
const PLUGIN: &str = "plugin";

/// A Stream Deck plugin's action installed here: (its action id, the plugin's name).
fn plugin_action(uuid: &str) -> Option<(String, String)> {
    plugins::actions().into_iter().find(|a| a.id.ends_with(&format!("/{uuid}"))).map(|a| (a.id.to_string(), a.group.to_string()))
}

/// What the deck shows for a sample song (the real cover when something plays now).
fn song_svg(look: &Look, title: &str, line: &str, ring: Option<f32>) -> String {
    match images::uri(images::COVER_REF) {
        Some(cover) => render::cover_dial_svg(&cover, title, line, ring, 0),
        None => render::now_playing_dial_svg(look, Some((title, line, true, None)), Some(0.4), 0),
    }
}

/// Options for the dial (it has a screen: each comes with a picture of it), by theme: what plays,
/// work and focus, things at a glance, one dial for several jobs, looks. The owner asked for more
/// ambition than a list of single actions (2026-10-13).
pub fn dial_options() -> Vec<BuilderOption> {
    let w = Words::now();
    let faces = gallery::previews();
    let face_svg = |id: &str| faces.iter().find(|p| p.face.id == id).map(|p| p.svg.clone());
    // the songs on a double press and a hold, as on the gallery's Now playing
    let song_gestures = faces.iter().find(|p| p.face.id == "nowPlaying").map(|p| gestures_of(&p.face)).unwrap_or_default();
    let mut out = Vec::new();

    // music: a plugin made for this when installed (Spotify's playback dial with the cover), then built-in
    if let Some((id, plugin)) = plugin_action("com.ntanis.essentials-for-spotify.playback-control-dial") {
        let mut b = binding(&id, json!({}), Look { image: Some(images::COVER_REF.into()), ..Look::default() });
        b.swap_turns = true;
        out.push(under(
            MUSIC,
            BuilderOption {
                setup: true,
                plugin: Some(plugin),
                ..opt("spotifySong", PLUGIN, b.clone(), Some(song_svg(&b.look, w.pick("Song title", "Tytuł piosenki", "曲名"), "1:08 / 3:59", Some(0.3))))
            },
        ));
    }
    let np = look("Now playing", "music", house::hue::MEDIA);
    out.push(under(
        MUSIC,
        opt(
            "nowPlayingSeek",
            if cfg!(target_os = "macos") { "builtInMac" } else { BUILT_IN },
            binding(actions::NOW_PLAYING, json!({"turn": "seek"}), np.clone()),
            Some(song_svg(&np, w.pick("Song title", "Tytuł piosenki", "曲名"), w.pick("Artist", "Wykonawca", "アーティスト"), None)),
        ),
    ));
    if let Some(o) = out.last_mut() {
        o.extra = song_gestures.clone();
    }
    out.push(under(
        MUSIC,
        opt(
            "nowPlayingTracks",
            BUILT_IN,
            binding(actions::NOW_PLAYING, json!({"turn": "tracks"}), np.clone()),
            Some(song_svg(&np, w.pick("Song title", "Tytuł piosenki", "曲名"), w.pick("Artist", "Wykonawca", "アーティスト"), None)),
        ),
    ));
    if let Some((id, plugin)) = plugin_action("com.ntanis.essentials-for-spotify.my-playlists-dial") {
        let l = look("Playlists", "music", house::hue::MEDIA);
        out.push(under(
            MUSIC,
            BuilderOption {
                setup: true,
                plugin: Some(plugin),
                ..opt("spotifyPlaylists", PLUGIN, binding(&id, json!({}), l.clone()), Some(render::time_dial_svg(&Look { icon: None, ..l }, "Chill Mix", Some("12 / 48"), None, 0)))
            },
        ));
    }

    // work and focus
    let agents = look("Agents", "bot", house::hue::LIVE);
    out.push(under(
        WORK,
        opt(
            "agents",
            "hooks",
            binding(actions::AGENTS, json!({}), agents.clone()),
            Some(render::time_dial_svg(&Look { icon: None, ..agents }, "2", Some(w.pick("waiting for you", "czekają na Ciebie", "待っています")), None, 0)),
        ),
    ));
    let history = look("History", "undo-2", house::hue::TOOL);
    out.push(under(
        WORK,
        opt(
            "history",
            BUILT_IN,
            binding("core.hotkey", json!({"clockwise": redo(), "counterClockwise": format!("{}+Z", cmd())}), history.clone()),
            Some(render::time_dial_svg(&Look { icon: None, ..history }, "↶  ↷", Some(w.pick("Undo · redo", "Cofnij · ponów", "元に戻す · やり直す")), None, 0)),
        ),
    ));
    out.extend(face_opt(&faces, "pomodoro", BUILT_IN).map(|o| under(WORK, o)));
    let focus = look("Focus", "timer", house::hue::LIVE);
    out.push(under(
        WORK,
        opt(
            "focus",
            BUILT_IN,
            binding(actions::TIMER, json!({"minutes": 25, "seconds": 0, "press": "startPause", "sound": "on"}), focus.clone()),
            Some(render::time_dial_svg(&Look { icon: None, ..focus }, "18:42", Some(w.pick("Focus", "Skupienie", "集中")), Some(0.75), 0)),
        ),
    ));
    let meeting = look("Next", "calendar", house::hue::LIVE);
    out.push(under(
        WORK,
        BuilderOption {
            setup: true,
            ..opt(
                "meeting",
                "calendar",
                binding(live::ACTION, json!({"source": "calendar", "url": ""}), meeting.clone()),
                Some(render::time_dial_svg(&Look { icon: None, ..meeting }, w.pick("in 18 min", "za 18 min", "18分後"), Some(w.pick("Standup", "Spotkanie", "会議")), None, 0)),
            )
        },
    ));
    let zoom = look("Zoom", "zoom-in", house::hue::TOOL);
    out.push(under(
        WORK,
        opt(
            "zoom",
            BUILT_IN,
            binding("core.hotkey", json!({"clockwise": format!("{}+=", cmd()), "counterClockwise": format!("{}+-", cmd())}), zoom.clone()),
            Some(render::dial_svg(&zoom, Some((Some(0.6), w.pick("Zoom", "Zoom", "ズーム"))), 0)),
        ),
    ));

    // at a glance: the gallery's looks, each with its double press and hold
    out.extend(face_opt(&faces, "clock", BUILT_IN).map(|o| under(GLANCE, o)));
    out.extend(face_opt(&faces, "weather", "timeZone").map(|o| under(GLANCE, o)));
    out.extend(face_opt(&faces, "cpu", BUILT_IN).map(|o| under(GLANCE, o)));

    // one dial, many jobs
    let modes = look("Modes", "layers", house::hue::NAV);
    out.push(under(
        CONTROL,
        opt(
            "modes",
            BUILT_IN,
            binding(
                actions::MODES,
                json!({"modes": [
                    {"label": "Volume", "action": "core.volume", "params": {"target": "system", "step": 2}},
                    {"label": "Scroll", "action": "core.scroll", "params": {"axis": "vertical", "amount": 3}},
                    {"label": "Zoom", "action": "core.hotkey", "params": {"clockwise": format!("{}+=", cmd()), "counterClockwise": format!("{}+-", cmd())}},
                ]}),
                modes.clone(),
            ),
            Some(render::time_dial_svg(
                &Look { icon: None, ..modes },
                w.pick("Volume", "Głośność", "音量"),
                Some(w.pick("press: Scroll · Zoom", "naciśnij: Przewijanie · Zoom", "押す: スクロール · ズーム")),
                None,
                0,
            )),
        ),
    ));
    out.extend(face_opt(&faces, "volume", BUILT_IN).map(|o| under(CONTROL, o)));
    out.push(under(CONTROL, opt("profiles", BUILT_IN, binding("core.profile", json!({"which": "next"}), look("Profiles", "layers", house::hue::NAV)), face_svg("profile"))));

    // fun: Mochi, the pet that lives on the dial
    out.extend(face_opt(&faces, "pet", BUILT_IN).map(|o| under(FUN, o)));

    // looks: the animations, still a real dial underneath
    for id in ["aurora", "orbit"] {
        if let Some(f) = faces.iter().find(|p| p.face.id == id) {
            out.push(under(LOOKS, opt(id, BUILT_IN, f.face.binding.clone(), Some(f.svg.clone()))));
        }
    }
    out
}

/// Options for a knob (no screen: what it changes shows on the dial for a moment).
pub fn knob_options() -> Vec<BuilderOption> {
    let mut out = vec![
        under(CONTROL, opt("volume", BUILT_IN, binding("core.volume", json!({"target": "system", "step": 2}), look("System", "volume-2", house::hue::SOUND)), None)),
        under(MUSIC, opt("tracks", BUILT_IN, binding(actions::NOW_PLAYING, json!({"turn": "tracks"}), look("Songs", "music", house::hue::MEDIA)), None)),
        under(MUSIC, opt("seek", BUILT_IN, binding(actions::NOW_PLAYING, json!({"turn": "seek"}), look("Seek", "music", house::hue::MEDIA)), None)),
        under(WORK, opt("history", BUILT_IN, binding("core.hotkey", json!({"clockwise": redo(), "counterClockwise": format!("{}+Z", cmd())}), look("History", "undo-2", house::hue::TOOL)), None)),
        under(
            WORK,
            opt("zoom", BUILT_IN, binding("core.hotkey", json!({"clockwise": format!("{}+=", cmd()), "counterClockwise": format!("{}+-", cmd())}), look("Zoom", "zoom-in", house::hue::TOOL)), None),
        ),
        under(CONTROL, opt("mic", BUILT_IN, binding("core.volume", json!({"target": "mic", "step": 2}), look("Mic", "mic", house::hue::MIC)), None)),
        under(CONTROL, opt("scroll", BUILT_IN, binding("core.scroll", json!({"axis": "vertical", "amount": 3}), look("Scroll", "arrow-up-down", house::hue::TOOL)), None)),
        under(CONTROL, opt("profiles", BUILT_IN, binding("core.profile", json!({"which": "next"}), look("Profiles", "layers", house::hue::NAV)), None)),
    ];
    if let Some((id, plugin)) = plugin_action("com.ntanis.essentials-for-spotify.volume-control-dial") {
        out.insert(1, under(MUSIC, BuilderOption { setup: true, plugin: Some(plugin), ..opt("spotifyVolume", PLUGIN, binding(&id, json!({}), look("Spotify", "volume-2", house::hue::MEDIA)), None) }));
    }
    if let Some((id, plugin)) = plugin_action("com.ntanis.essentials-for-spotify.my-playlists-dial") {
        out.push(under(MUSIC, BuilderOption { setup: true, plugin: Some(plugin), ..opt("spotifyPlaylists", PLUGIN, binding(&id, json!({}), look("Playlists", "music", house::hue::MEDIA)), None) }));
    }
    out
}

/// The options for a kind of control (`dial`, `knobs`).
#[tauri::command]
pub fn builder_options(kind: String) -> Vec<BuilderOption> {
    match kind.as_str() {
        "dial" => dial_options(),
        "knobs" => knob_options(),
        _ => Vec::new(),
    }
}

/// The working draft: a copy of the profile on the deck now (or empty), kept out of the bar and
/// of switching until it is saved.
#[tauri::command]
pub fn builder_draft(engine: State<'_, Engine>, from: Option<String>, name: String) -> Result<Profile, String> {
    let mut profile = engine.lock().for_window(Profile::new(name.trim()));
    if let Some(src) = from.and_then(|id| engine.lock().store.profiles.get(&id).cloned()) {
        profile.controls = src.controls;
        profile.pages = src.pages;
    }
    {
        let mut s = engine.lock();
        s.store.save_profile(profile.clone()).map_err(|e| e.to_string())?;
        s.store.settings.drafts.push(profile.id.clone());
        s.store.save_settings().map_err(|e| e.to_string())?;
    }
    engine.changed();
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_real_settings() {
        let catalog = actions::catalog();
        for o in dial_options().into_iter().chain(knob_options()) {
            assert!(catalog.iter().any(|a| a.id == o.binding.action) || plugins::is_plugin_action(&o.binding.action), "{}: unknown action {}", o.id, o.binding.action);
        }
        assert!(dial_options().iter().all(|o| o.svg.as_deref().is_some_and(|s| s.starts_with("<svg"))), "every dial option has a picture");
    }

    #[test]
    fn the_dial_cards_have_the_new_looks_with_their_gestures() {
        let all = dial_options();
        for id in ["pomodoro", "weather", "pet", "clock", "cpu", "volume", "nowPlayingSeek"] {
            let o = all.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}"));
            assert!(o.extra.contains_key("hold"), "{id}: a hold of its own");
            for (g, b) in &o.extra {
                assert!(actions::catalog().iter().any(|a| a.id == b.action), "{id} {g}: {}", b.action);
            }
        }
        assert!(!all.iter().find(|o| o.id == "weather").unwrap().setup, "the city comes from the time zone");
    }

    #[test]
    fn the_window_has_each_options_words_in_english_polish_and_japanese() {
        let (window, japanese) = (include_str!("../../../src/i18n.ts"), include_str!("../../../src/locales/ja.json"));
        let of_plugins = [("dial", "spotifySong"), ("dial", "spotifyPlaylists"), ("knobs", "spotifyVolume"), ("knobs", "spotifyPlaylists")];
        let mut keys: Vec<String> = ["builtIn", "builtInMac"].map(|s| format!("builder.from.{s}")).into();
        let words = |kind: &str, id: &str| [format!("builder.{kind}.{id}"), format!("builder.{kind}.{id}.does")];
        keys.extend(of_plugins.iter().flat_map(|(kind, id)| words(kind, id)));
        for (kind, options) in [("dial", dial_options()), ("knobs", knob_options())] {
            for o in options {
                keys.extend(words(kind, &o.id));
                keys.push(format!("builder.group.{}", o.group));
                if o.plugin.is_none() {
                    keys.push(format!("builder.from.{}", o.source));
                }
            }
        }
        for key in keys {
            let quoted = format!("\"{key}\":");
            assert_eq!((window.matches(&quoted).count(), japanese.matches(&quoted).count()), (2, 1), "{key} in English and Polish (i18n.ts) and in Japanese (ja.json)");
        }
    }
}
