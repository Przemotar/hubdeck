//! The engine: active profile, actions, and what the keys and dial show. One thread owns the
//! executor and the renderer; the device thread feeds it input, commands feed it changes.

pub mod actions;
pub mod agents;
pub mod api;
mod appicon;
pub mod apps;
pub mod arrange;
pub mod assistant;
pub mod audiodev;
pub mod auto;
pub mod backup;
mod battery;
pub mod beat;
mod brightness;
pub mod builder;
pub mod call;
pub mod calls;
mod calm;
mod camera;
pub mod canvas;
pub mod catch;
pub mod changes;
pub mod check;
pub mod cli;
pub mod clips;
pub mod commands;
mod counter;
mod crank;
mod cutout;
pub mod cutpick;
pub mod deck_mcp;
pub mod demo;
pub mod desks;
pub mod diagnostics;
mod dialscene;
pub mod doctor;
pub mod elevated;
pub(crate) mod exec;
pub mod faces;
mod finetimer;
mod fixed;
mod foreground;
pub mod gallery;
pub mod game_icons;
pub mod games;
mod gestures;
pub mod gpu;
pub mod gpu_guard;
pub mod gpureader;
mod grip;
pub mod grip_deck;
pub mod guard;
pub mod ha_watch;
pub mod homeassistant;
pub(crate) mod hotkey;
pub mod house;
pub mod hubs;
pub mod hush;
pub mod iconpacks;
mod icons;
mod idle;
pub mod images;
pub mod insights;
pub mod installed;
mod jpeg;
mod keep;
mod lampfind;
mod lamps;
pub mod languages;
mod later;
mod leds;
pub mod letter;
mod lhm;
#[cfg(target_os = "linux")]
mod linuxhw;
pub mod live;
pub mod localize;
#[cfg(target_os = "macos")]
pub mod machw;
pub mod mcp;
mod media;
pub mod mhz;
pub mod midi;
mod mochi;
pub mod moments;
mod moments_deck;
pub mod monitor;
#[cfg(windows)]
mod monitor_input;
#[cfg(windows)]
mod monitor_volume;
pub mod motion;
pub mod names;
mod next;
pub mod nudge;
pub mod obs;
mod opening;
mod pace;
mod peek;
mod pet;
mod place;
pub mod plugins;
pub(crate) mod presets;
pub mod presses;
pub mod profile;
pub mod recorder;
pub mod render;
mod rest;
pub mod rules;
mod run;
mod savedclip;
mod saver;
mod scenes;
pub mod sdapps;
pub mod sdcatalog;
pub mod sdlocal;
pub mod sdplugins;
pub mod sdprofiles;
pub mod secrets;
mod seek;
pub mod shaders;
pub mod share;
mod sheet;
pub mod shortcuts;
pub mod showcase;
pub mod slowlog;
pub mod solid;
mod songs;
pub mod sound;
pub mod spotify;
mod stacked;
pub mod starter;
pub mod states;
mod steel;
pub mod streamlabs;
pub mod suggest;
pub mod taste;
mod test_presets;
mod timer;
pub mod tips;
pub mod tour;
mod traffic;
mod turning;
pub mod twitch;
#[cfg(target_os = "linux")]
mod uinput;
pub mod usage;
pub mod vjoy;
pub mod volume;
pub mod when;
mod wins;

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What keys' rules read for one drawing: the last sample, the track (title, artist, playing),
/// whether the mic is muted, the app in front.
type RulesNow = (Option<monitor::Sample>, Option<(String, String, bool)>, bool, String);

/// The clock of keys' built-in motion (`Look::motion`).
static MOTION_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

use crossbeam_channel::{Receiver, Sender, unbounded};
use mh_protocol::report;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::deck::Deck;
use crate::placements::Placements;
pub use exec::InputEvent;
use exec::{Executor, Feedback};
use gestures::{Bound, Gestures, Held, accel_factor, fader_filter};
use hubs::OnHub;
use mh_protocol::report::{LedMode, LedTarget, Rgb};
use profile::{Binding, Look, Profile, Store, control_id};
use render::Renderer;

pub const STATE_EVENT: &str = "engine://state";
pub const CALIBRATION_EVENT: &str = "engine://calibration";
pub const ERROR_EVENT: &str = "engine://error";
/// What the knob, fader and base LEDs show now, by module id (`leds::LedView`).
pub const LEDS_EVENT: &str = "engine://leds";
/// How long a pressed key shows its frame: long enough to see, short enough not to be in the way.
const PRESS_FLASH: Duration = Duration::from_millis(180);
/// So much of it the icon is down; then it springs back.
const PRESS_DOWN: Duration = Duration::from_millis(90);
/// How often HubDeck's rainbow moves on (10 steps a second: smooth on the LEDs, light on USB).
const RAINBOW_STEP: Duration = Duration::from_millis(leds::RAINBOW_TICK_MS);

/// How often lights that follow the music are set; one still going out waits for the next step
/// (the LED reports take a few ms each).
const MUSIC_STEP: Duration = Duration::from_millis(20);
/// How long the dial shows a value after it changed.
const FEEDBACK_FOR: Duration = Duration::from_millis(1500);
/// How often stateful keys check their state (mute can change outside the deck).
const STATE_POLL: Duration = Duration::from_millis(1000);
/// How often HubDeck looks whether some profile has the clipboard's action: only then it listens to it.
const CLIPS_WANTED_EVERY: Duration = Duration::from_secs(2);
/// How long the edge glows when what a key shows has stopped.
const CUT_GLOW: Duration = Duration::from_millis(1600);
/// Programs started since are known before the key for the open windows is pressed.
const WINDOWS_WARM_EVERY: Duration = Duration::from_secs(60);
/// Minimum time between two dial images.
/// The dial takes ~32 pictures a second (`examples/framerate.rs`); a frame draws in ~4 ms (release).
const DIAL_FRAME: Duration = Duration::from_millis(36);
/// The light of a page change on the knobs and the edge: their firmware takes no more (the faders dropped off the
/// bus at 50 a second, 2026-10-19).
const MOTION_LIGHTS_EVERY: Duration = Duration::from_millis(40);
/// A moving key panel is drawn at most this often (20 a second; the GIFs run at 14-25).
const KEYS_MOVING_EVERY: Duration = Duration::from_millis(50);
/// The living deck's pictures at most this often: 24 a second, what the key screen shows at most
/// (counted on film, 2026-10-26; owner).
const CANVAS_EVERY: Duration = Duration::from_micros(41_667);
/// Mochi's resting frames kept as JPEG: one loop and a little (420 frames, 11-14 KB each).
const PET_FRAMES_KEPT: usize = 480;

/// The mark of Mochi's frame in the dial's SVG: Mochi is drawn without one (`mochi.rs`), its SVG only says which frame it
/// is and holds what is laid over it.
const MOCHI: &str = "<!--mochi ";

fn mochi_svg(frame: u64, rotation: i32) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240" viewBox="0 0 240 240">{MOCHI}{frame} {rotation}--></svg>"#)
}

/// Merge consecutive turns of the same control (`+1 +1 +1` -> `+3`), keeping order otherwise.
fn coalesce_turns(batch: &mut Vec<Msg>) {
    let mut out: Vec<Msg> = Vec::with_capacity(batch.len());
    for msg in batch.drain(..) {
        if let (Msg::Input { control, event: InputEvent::Turn(d) }, Some(Msg::Input { control: last_c, event: InputEvent::Turn(last_d) })) = (&msg, out.last_mut())
            && control == last_c
        {
            *last_d = last_d.saturating_add(*d);
            continue;
        }
        out.push(msg);
    }
    *batch = out;
}

const SLOT_TABLE_JSON: &str = include_str!("../../../src/slots.generated.json");

pub enum Msg {
    Input {
        control: String,
        event: InputEvent,
    },
    /// Modules, orientation or placements changed: redraw everything.
    DeckChanged,
    /// The user clicked the deck in the window, or End: the screensaver ends as at a touch of the
    /// deck (owner's pick 1a, 2026-10-18).
    WindowTouched,
    /// A profile or the active one changed: redraw everything.
    ProfilesChanged,
    /// The living deck reacts as if key `0..15` were pressed (an app's event, a walk, a film).
    CanvasPress(usize, bool),
    /// The window shows this one of several hubs ([`Worker::hub_shown`]).
    HubShown(String),
    /// A key's call over the network came back (it runs beside the deck): the key's place, and
    /// what to show on the deck or why it failed.
    CallDone(String, Result<Option<String>, String>),
    /// A worker turned what a control asked for (`later.rs`); `place`: `<profile>|<control>`.
    Turned {
        place: String,
        binding: Box<Binding>,
        result: later::Turned,
    },
    /// Little is left in a mouse, earphones or a pad: its name and percent, said once (`battery.rs`).
    LowBattery(String, u8),
    /// The app in front (exe file name) and its window title.
    Foreground {
        exe: String,
        title: String,
    },
    /// A fader's position when it was attached (0..=100): feeds level LEDs, runs no action.
    Level {
        control: String,
        value: u8,
    },
    /// What is playing changed (None = nothing).
    NowPlaying(Option<media::Track>),
    /// The programs that play, once a second (`catch.rs`).
    Sounds(Vec<catch::Sound>),
    ForgetNext,
    /// A walk's song: from the first one on, the test copy no longer hears the owner's player.
    TestSong(media::Track),
    /// Where in the song: (seconds played, seconds long, playing), every second from the player.
    Progress(Option<(f32, f32, bool)>),
    /// A new system load sample (once a second).
    Metrics(monitor::Sample),
    /// An integration (OBS...) reports an on/off state, e.g. `obs:record`.
    IntegrationState {
        key: String,
        on: bool,
    },
    /// An integration reports a value, e.g. the live OBS scene under `obs:scene`.
    IntegrationValue {
        key: String,
        value: String,
    },
    /// The window of what a key opens is there, or it is not waited for any longer (`opening.rs`).
    Opened {
        place: String,
        target: String,
        came: bool,
    },
    /// An integration failed doing what a control asked for.
    IntegrationError {
        source: String,
        message: String,
    },
    /// Spotify's name for a song that plays or played, and whether it is liked: the like key held goes back to it.
    SongKnown {
        title: String,
        uri: String,
        liked: Option<bool>,
    },
    /// How bright a Home Assistant light is (0..=1), asked when its key is held.
    LightLevel {
        entity: String,
        level: f32,
    },
    /// An integration finished something worth showing on the dial ("Liked <song>").
    IntegrationFeedback(String),
    /// A monitor shows another source.
    #[cfg(windows)]
    InputChosen(exec::Picked),
    /// A download in the user's folder began, grew or is whole (`moments_deck.rs`).
    File(moments_deck::File),
    /// A screenshot was copied (its picture as an SVG takes it), or something else after it.
    Shot(Option<String>),
    /// A question or a status for the deck changed: draw the keys and the dial again.
    DeckUi,
    /// Light the base edge in this color for a while (MCP `notify`).
    Notify {
        rgb: Rgb,
        seconds: u64,
    },
    /// A plugin (or a local API client) sent a message.
    FromPlugin {
        plugin: String,
        message: serde_json::Value,
    },
    /// A plugin's last connection ended (not a local API client's: a script may set a light and leave).
    PluginGone(String),
    /// A local API client asked for the engine state.
    ApiStateRequest(String),
    /// The window's Stop on a timer that ran out (profile, control).
    StopTimer {
        profile: String,
        control: String,
    },
    /// The session was locked or unlocked (Windows: Win+L, the lock screen after resume).
    #[cfg_attr(not(windows), allow(dead_code))]
    Locked(bool),
}

/// The looks plugins give the active profile's controls now (see `publish_looks`).
/// The dial's last picture as the hardware got it, for the window's drawing of the deck (owner,
/// 2026-10-15).
/// Each dial's last picture, the newest at the end.
static DIAL_SHOWN: std::sync::LazyLock<std::sync::Mutex<Vec<serde_json::Value>>> = std::sync::LazyLock::new(Default::default);
/// At most this often to the window: as the keys (owner, 2026-12-21: a preset looked slow above all on
/// the dial; at 125 ms the window showed 8 of the dial's 16 pictures a second).
const DIAL_MIRROR_EVERY: Duration = Duration::from_millis(40);
/// The key panel's pictures to the window as often as the living deck draws them (owner,
/// 2026-10-26: it drew what happens on the deck slowly; at 125 ms the window showed 7.2
/// of the deck's 22.5 a second).
const KEYS_MIRROR_EVERY: Duration = Duration::from_millis(40);

/// The window plays GIF keys itself (src/components/DeckView.tsx, the same switch there): smooth,
/// WebView2 440-600 MB instead of ~320 with the deck's pictures (window stage, 2026-10-16); off
/// until the owner picks.
const WINDOW_PLAYS_GIFS: bool = false;

/// How often the key panel goes to the window while only animations move on it.
const KEYS_MIRROR_SLOW: Duration = Duration::from_secs(1);

/// The screensaver on the keys now (`{effect, color}`), for the window to draw it itself.
static SAVER_SHOWN: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);

#[tauri::command]
pub fn saver_shown() -> Option<serde_json::Value> {
    SAVER_SHOWN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The deck was clicked in the window, or End: the screensaver ends, as at a touch of the deck.
#[tauri::command]
pub fn saver_end(engine: tauri::State<'_, Engine>) {
    let _ = engine.sender().send(Msg::WindowTouched);
}

/// Try a look on the deck without saving it (the Deck look view: a preset clicked, an element under
/// the mouse): the active profile's effects are drawn as `effects` for 30 s, renewed by each call,
/// with the keys bare (no icons or labels) when `bare`; None goes back to the profile's own.
#[tauri::command]
pub fn effects_try(engine: tauri::State<'_, Engine>, effects: Option<profile::Effects>, bare: Option<bool>) -> Result<(), String> {
    let trying = effects.is_some();
    {
        let mut s = engine.lock();
        s.effects_trial = match effects {
            Some(fx) => Some((s.here().active.clone().ok_or("no active profile")?, fx, Instant::now() + Duration::from_secs(30), bare.unwrap_or(false))),
            None => None,
        };
        // a look tried is not a screensaver's preview (owner, 2026-10-30: Deck look showed the
        // screensaver instead of the preset he clicked)
        if s.effects_trial.is_some() {
            s.saver_preview = None;
        }
    }
    if trying {
        let _ = engine.sender().send(Msg::WindowTouched);
    }
    let _ = engine.sender().send(Msg::ProfilesChanged);
    Ok(())
}

/// A press on a key of the Deck look view's preview: the living deck answers as at a press of that
/// key (its reaction plays), nothing else happens.
#[tauri::command]
pub fn effects_press(engine: tauri::State<'_, Engine>, key: usize) -> Result<(), String> {
    if key >= 15 {
        return Err("key is 0 to 14".into());
    }
    let _ = engine.sender().send(Msg::CanvasPress(key, false));
    Ok(())
}

/// The user's own looks, saved from the Deck look view ("Moje"): a list kept in `looks.json`.
#[tauri::command]
pub fn looks_list(engine: tauri::State<'_, Engine>) -> serde_json::Value {
    std::fs::read(engine.data_dir().join("looks.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| serde_json::json!([]))
}

#[tauri::command]
pub fn looks_save(engine: tauri::State<'_, Engine>, looks: serde_json::Value) -> Result<(), String> {
    if !looks.is_array() {
        return Err("looks: a list".into());
    }
    let bytes = serde_json::to_vec_pretty(&looks).map_err(|e| e.to_string())?;
    profile::write_atomic(&engine.data_dir().join("looks.json"), &bytes).map_err(|e| e.to_string())
}

/// Show a screensaver on the deck now for 20 s (its panel's "Preview on the deck"): the first
/// touch ends it, as any screensaver.
#[tauri::command]
pub fn saver_try(engine: tauri::State<'_, Engine>, effect: String, layers: Option<Vec<profile::Layer>>) -> Result<(), String> {
    if !saver::known(&effect) {
        return Err(format!("no screensaver {effect}"));
    }
    {
        let mut s = engine.lock();
        s.saver_preview_layers = layers.filter(|_| saver::preset(&effect).is_some());
        s.saver_preview_on = None;
        s.saver_preview = Some((effect, Instant::now() + Duration::from_secs(20)));
    }
    let _ = engine.sender().send(Msg::ProfilesChanged);
    Ok(())
}

/// The key panel's last picture, the same way (keys with live values showed only their icon).
static KEYS_SHOWN: std::sync::LazyLock<std::sync::Mutex<Option<serde_json::Value>>> = std::sync::LazyLock::new(Default::default);

/// The last key panel picture the engine made for the window (`jpeg` in base64, its profile,
/// page and the key squares): walks and films read what the deck is shown (`GET /api/deck/keys`).
/// The dial's last picture as the window gets it.
pub fn dial_shown() -> Option<serde_json::Value> {
    dials_shown().pop()
}

/// Every dial's, for a walk with two.
pub fn dials_shown() -> Vec<serde_json::Value> {
    DIAL_SHOWN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn keys_shown() -> Option<serde_json::Value> {
    KEYS_SHOWN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The window's pages that take the pictures: (`"keys"` or `"dial"`, its channel). Through
/// channels, not events: Tauri's events "are not designed for high throughput" (its docs), and as
/// events the pictures grew WebView2's page by ~19 MB a minute while the deck moved (release gate,
/// 2026-10-16); with the window on a page without the deck it stayed flat.
type MirrorChannel = tauri::ipc::Channel<serde_json::Value>;
static MIRRORS: std::sync::LazyLock<std::sync::Mutex<Vec<(String, MirrorChannel)>>> = std::sync::LazyLock::new(Default::default);
/// At most this many channels a kind: a page that reloads never says goodbye.
const MIRRORS_EACH: usize = 4;

/// A page takes the key panel's (`which` "keys": `{profile, page, module, jpeg, rects}`) or the
/// dial's (`{profile, module, jpeg}`, JPEG in base64) pictures through `channel`; answers the
/// last one, of the dials each one's comes through the channel.
#[tauri::command]
pub fn mirror_listen(which: String, channel: MirrorChannel) -> Option<serde_json::Value> {
    let mut all = MIRRORS.lock().unwrap_or_else(|e| e.into_inner());
    while all.iter().filter(|(w, _)| *w == which).count() >= MIRRORS_EACH {
        let oldest = all.iter().position(|(w, _)| *w == which).expect("counted");
        all.remove(oldest);
    }
    let dials = which == "dial";
    if dials {
        dials_shown().into_iter().for_each(|f| drop(channel.send(f)));
    }
    all.push((which, channel));
    if dials { None } else { keys_shown() }
}

/// The page no longer shows the deck.
#[tauri::command]
pub fn mirror_unlisten(id: u32) {
    MIRRORS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(_, c)| c.id() != id);
}

fn send_mirror(which: &str, frame: &serde_json::Value) {
    MIRRORS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(w, c)| w != which || c.send(frame.clone()).is_ok());
}

static LIVE_LOOKS: std::sync::LazyLock<std::sync::Mutex<(String, HashMap<String, Look>)>> = std::sync::LazyLock::new(Default::default);

/// `{profile, looks}`: the profile they are for, and the looks by control id.
#[tauri::command]
pub fn live_looks() -> serde_json::Value {
    let (profile, looks) = LIVE_LOOKS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    serde_json::json!({"profile": profile, "looks": looks})
}

/// What a plugin or the local API put on a control: title, picture, state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PluginLook {
    pub title: Option<String>,
    pub image: Option<String>,
    /// State index. Stream Deck `setState` uses the action's `States` (0, 1, 2, ...). Hubdeck's own
    /// on/off is 0 or 1, and 1 is the "on" look.
    pub state: Option<u8>,
    /// What a Stream Deck plugin shows for an encoder (`setFeedback`): value 0..1, big text, title.
    pub feedback: Option<(Option<f32>, String, String)>,
    /// A photo its layout shows (a song's cover), drawn behind the dial's text.
    pub cover: Option<String>,
    /// Its own picture of the whole touch strip, shown as it is.
    pub strip: Option<String>,
}

/// A profile on the deck for a try, on which hub, and what was showing there before.
#[derive(Debug, Clone)]
pub struct Trying {
    pub profile: String,
    pub hub: usize,
    pub back: OnHub,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
    pub apps: Vec<String>,
    /// Shown as a tab in the top bar (`Profile::shows_in_bar`); never for a draft.
    pub in_bar: bool,
    /// A draft of the deck assistant.
    pub draft: bool,
    /// Made at once for an installed app ("Ready for your apps").
    pub ready: bool,
    /// Switches in when its app comes to the front (off for a ready profile until switched on).
    pub switch_in: bool,
    /// The colours of its first page's 15 keys, None where a key is empty: the profile's small picture in the window's list.
    pub keys: Vec<Option<String>>,
    /// The hub it is for, one after the first ([`EngineState::hubs`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hub: Option<String>,
}

/// One of several hubs, as the window is told of it: what [`EngineState`] says of the first one, for each.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubState {
    pub id: String,
    /// The user's name for it; None = its place in the list.
    pub name: Option<String>,
    pub active: Option<String>,
    pub fallback: Option<String>,
    pub home: Option<String>,
    pub auto_app: Option<String>,
    pub page: Option<String>,
    /// It wears the first hub's profile.
    pub same: bool,
    /// The parts of its look that are its own (`hubs::PARTS`); the others are as on the first hub.
    pub own: Vec<&'static str>,
    /// Pictures a second its scene is held to while the scenes together are too much for this computer; 0: it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slowed: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineState {
    pub profiles: Vec<ProfileSummary>,
    pub active: Option<String>,
    /// The home profile at start (setting `fallback`).
    pub fallback: Option<String>,
    /// The profile the user picked by hand; app profiles give back to it.
    pub home: Option<String>,
    /// The app whose own profile took over (`Photoshop.exe`), None while the home profile shows.
    pub auto_app: Option<String>,
    /// "Pin this profile": automatic switching is off until unpinned.
    pub pinned: bool,
    pub auto_switch: bool,
    /// Executable in front, e.g. `obs64.exe`.
    pub foreground: String,
    /// Key page shown on the deck; None = the main page.
    pub page: Option<String>,
    /// The first-run welcome was dismissed.
    pub onboarded: bool,
    /// The deck is in game mode.
    pub playing: bool,
    /// Profiles that made themselves and the user has not looked at yet.
    pub auto_made: Vec<String>,
    /// Names of the apps that connected themselves and the user has not looked at yet.
    pub apps_joined: Vec<String>,
    /// A call is on (the deck stays on its profile).
    pub in_call: bool,
    /// During a call the deck shows the call app's profile.
    pub call_switch: bool,
    /// Profiles make themselves for apps with a preset and for games.
    pub auto_profiles: bool,
    /// Plugins and API clients may send `run` (Settings > Plugins); also how a client tells a
    /// HubDeck with `run` switched off from one without it (`GET /api/state`, `getState`).
    pub api_run: bool,
    /// The draft shown on the deck for a try (`Engine::try_profile`).
    pub trying: Option<String>,
    /// The change on trial: Keep, Another way or Undo.
    pub change: Option<changes::Shown>,
    /// A draft that was on the deck for a try when HubDeck stopped (the window offers it back).
    pub interrupted_try: Option<String>,
    /// Comparing drafts on the deck: (which one, of how many).
    pub comparing: Option<(usize, usize)>,
    /// Timers that ran out (the window names them and can stop them).
    pub ringing: Vec<Ringing>,
    /// Every hub, the first one first; left out while there is one. What stands above is the first one's.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hubs: Vec<HubState>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineError {
    /// As its profile names it.
    pub control: String,
    pub message: String,
    /// In plain words, as the dial says it.
    pub why: String,
    /// What the control is called on the deck; empty for a service or a control without a name.
    pub name: String,
    /// The hub it is on, of several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hub: Option<String>,
}

/// The key panel calibration in progress: a draft geometry and the parameter the dial changes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calibration {
    pub geometry: render::PanelGeometry,
    pub selected: usize,
}

/// Side-by-side check of how keys are drawn: A = 15 separate 72x72 images at JPEG 85 (the first
/// version), B = one full-panel image at JPEG 98 scaled to the calibrated windows (current),
/// C = like B at JPEG 100.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
pub enum CompareVariant {
    A,
    B,
    C,
}

pub(crate) struct Shared {
    /// [`Shared::profile_now`]'s copy.
    profile_kept: Option<Arc<Profile>>,
    pub store: Store,
    /// What each hub shows, the first one first; one with one hub. Read by [`Shared::of`], [`Shared::at`] and their like.
    on: Vec<OnHub>,
    /// Whose control each number of the deck is.
    seats: Arc<hubs::Seats>,
    /// The hub the window shows: Look, the drafts, the tour and the assistant are about it.
    window: usize,
    /// See [`HubState::slowed`], by hub.
    pub slowed: Vec<Option<u8>>,
    pub foreground: String,
    pub calibration: Option<Calibration>,
    pub compare: Option<CompareVariant>,
    /// Game mode is on (the worker owns the arcade itself).
    pub playing: bool,
    /// Set by the window: start or stop game mode at the next tick.
    pub games_request: Option<bool>,
    /// What the LEDs of each module show now, for the window's drawing (None = its rainbow).
    pub leds: HashMap<String, Option<Vec<leds::LedView>>>,
    /// What really went out to each module's LEDs last (#rrggbb at the moment's brightness, None =
    /// its own rainbow) and how many times since the start: `GET /api/leds`, so a check can see a
    /// light to the music change without looking at the deck.
    pub leds_out: HashMap<String, (Option<Vec<String>>, u64)>,
    /// A question an assistant asks on the deck (MCP `ask_physical`): options on the keys.
    pub prompt: Option<Prompt>,
    /// A status an assistant shows on the dial (MCP `show_status`, `notify`).
    pub status: Option<DeckStatus>,
    /// Last value per control (0..=1), copied from the worker for `GET /api/controls`.
    pub levels: HashMap<String, f32>,
    /// A call is on and the deck shows its profile: apps in front switch nothing until it ends.
    pub call_hold: bool,
    /// A draft shown on the deck for a try: what to go back to afterwards.
    pub trying: Option<Trying>,
    /// The change on trial (`changes.rs`), while its copy is what is tried.
    pub change: Option<changes::Trial>,
    /// Drafts compared on the deck (the dial flips between them) and which one shows.
    pub draft_compare: Option<(Vec<String>, usize)>,
    /// A screensaver shown on request for a moment (the tour's finale): its effect and until when.
    pub saver_preview: Option<(String, Instant)>,
    /// The hub whose key asked for it; None: the one the window shows.
    pub saver_preview_on: Option<usize>,
    /// A preset's layers for that preview (`saver::preset`).
    pub saver_preview_layers: Option<Vec<profile::Layer>>,
    /// A look tried on the deck from the Deck look view, not saved (a preset clicked, an element
    /// under the mouse): its profile, its effects and until when (the view renews it while open,
    /// so a closed window cannot leave it on), and whether the keys go bare meanwhile (the owner,
    /// 2026-10-28: icons off on the preview and on the deck while the view is open).
    pub effects_trial: Option<(String, profile::Effects, Instant, bool)>,
    /// The tour is on (`tour.rs`): actions that would go live, record or leave a call only say so.
    pub tour_dry_run: bool,
    /// A control the tour points at on the hardware (`keys.5`, `knobs.2`, `dial`): it blinks from the
    /// first instant until the second, or until it is touched.
    pub highlight: Option<(String, Instant, Instant)>,
    /// Timers that ran out and wait for a press (or the window's Stop).
    pub ringing: Vec<Ringing>,
}

/// A timer that ran out, wherever it is (another page or profile), for the window.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ringing {
    pub profile: String,
    pub profile_name: String,
    /// `keys.3`, `page-2/keys.3` or `dial`.
    pub control: String,
    /// The key's own caption, if it has one.
    pub label: Option<String>,
    /// The key page it is on; None = the main page (or the dial).
    pub page: Option<String>,
}

/// A question on the deck: the options on the first keys, the question on the dial.
#[derive(Debug, Clone)]
pub struct Prompt {
    pub id: u64,
    pub question: String,
    pub options: Vec<String>,
    /// None while waiting; Some(Some(i)) = option i pressed, Some(None) = dismissed (dial) or timed out.
    pub answer: Option<Option<usize>>,
    pub until: Instant,
}

impl Prompt {
    pub fn waiting(&self) -> bool {
        self.answer.is_none() && Instant::now() < self.until
    }
}

/// Text on the dial put there by an assistant; `until` None = until cleared.
#[derive(Debug, Clone)]
pub struct DeckStatus {
    pub main: String,
    pub detail: Option<String>,
    pub until: Option<Instant>,
}

fn worn_layers(layers: Vec<profile::Layer>) -> profile::Effects {
    profile::Effects { layers, ..profile::Effects::default() }
}

impl Shared {
    /// As HubDeck starts: every hub with its home profile.
    fn new(store: Store) -> Self {
        let on = (0..store.settings.hubs.len().max(1)).map(|h| OnHub::start(&store, h)).collect();
        Self {
            profile_kept: None,
            store,
            on,
            seats: Default::default(),
            window: 0,
            slowed: Vec::new(),
            foreground: String::new(),
            calibration: None,
            compare: None,
            playing: false,
            games_request: None,
            leds: HashMap::new(),
            leds_out: HashMap::new(),
            prompt: None,
            status: None,
            levels: HashMap::new(),
            call_hold: false,
            trying: None,
            change: None,
            draft_compare: None,
            saver_preview: None,
            saver_preview_on: None,
            saver_preview_layers: None,
            effects_trial: None,
            tour_dry_run: false,
            highlight: None,
            ringing: Vec::new(),
        }
    }

    /// Another profile was picked during a try: the try is over, and not "interrupted by a restart" either
    /// (the note in the settings is for that; left there, the window offered to put the draft back at once).
    /// The caller saves the settings.
    fn end_try(&mut self, hub: usize) -> bool {
        self.store.settings.trying = None;
        let tried = self.trying.take();
        let was = tried.is_some();
        // picked on another hub: the one it was tried on shows its own again
        if let Some(t) = tried.filter(|t| t.hub != hub) {
            *self.of_mut(t.hub) = t.back;
        }
        if was && self.draft_compare.take().is_some() {
            self.status = None;
        }
        was
    }

    pub fn hubs(&self) -> usize {
        self.on.len()
    }

    /// The hub whose profile hub `hub` wears: its own, or the first one's.
    fn wearer(&self, hub: usize) -> usize {
        let same = self.store.settings.hubs.get(hub).is_some_and(|r| r.same);
        if same || hub >= self.on.len() { 0 } else { hub }
    }

    /// Hub `hub`'s own id, whatever it wears.
    pub fn id_of_hub(&self, hub: usize) -> Option<String> {
        self.on.get(hub).map(|h| h.id.clone())
    }

    pub fn of(&self, hub: usize) -> &OnHub {
        &self.on[self.wearer(hub)]
    }

    pub fn of_mut(&mut self, hub: usize) -> &mut OnHub {
        self.store.laid.take();
        let hub = self.wearer(hub);
        &mut self.on[hub]
    }

    /// The hub the window shows: its number, and what it shows.
    pub fn window(&self) -> usize {
        self.wearer(self.window)
    }

    pub fn here(&self) -> &OnHub {
        self.of(self.window)
    }

    pub fn show_hub(&mut self, hub: usize) {
        self.window = hub.min(self.on.len() - 1);
    }

    /// The hub a command of the window is for: the one it names, else the one it shows.
    pub fn hub_named(&self, id: Option<&str>) -> usize {
        id.and_then(|id| self.on.iter().position(|h| h.id == id)).unwrap_or(self.window)
    }

    /// The id a new profile gets in [`Profile::hub`] to be for hub `hub`; None for the first one.
    pub fn hub_id(&self, hub: usize) -> Option<String> {
        Some(self.wearer(hub)).filter(|h| *h > 0).map(|h| self.on[h].id.clone())
    }

    /// A profile just made in the window: it is for the hub the window shows.
    pub fn for_window(&self, p: Profile) -> Profile {
        Profile { hub: self.hub_id(self.window), ..p }
    }

    /// Profile `id` is the one its hub starts with. The caller saves the settings.
    pub fn set_home(&mut self, id: &str) {
        let hub = self.store.profiles.get(id).map_or(0, |p| self.store.hub_of(p));
        let settings = &mut self.store.settings;
        match settings.hubs.get_mut(hub).filter(|_| hub > 0) {
            Some(r) => r.own.home = Some(id.into()),
            None => settings.fallback = Some(id.into()),
        }
    }

    /// Changes what hub `hub` has of its own and saves it; None for the first one, whose own the settings are.
    pub fn change_style<T>(&mut self, hub: usize, change: impl FnOnce(&mut hubs::HubStyle) -> T) -> Option<Result<T, String>> {
        let done = change(self.store.settings.own_style(hub)?);
        Some(self.store.save_settings().map(|()| done).map_err(|e| e.to_string()))
    }

    /// The window's name of a control (as the profile has it) under the deck's number.
    pub fn deck_id(&self, control: &str) -> Option<String> {
        self.seats.to_deck(self.window, control)
    }

    /// The hub profile `id` goes on; an error while that one shows the first hub's profile instead of its own.
    pub fn hub_worn(&self, id: &str) -> Result<usize, String> {
        let hub = self.store.profiles.get(id).map_or(0, |p| self.store.hub_of(p)).min(self.on.len() - 1);
        if self.wearer(hub) == hub { Ok(hub) } else { Err(format!("{} shows the first hub's profile", hubs::name_of(&self.store.settings, hub))) }
    }

    /// The profile on hub `hub`, its controls under the deck's numbers: to read. Its file is `store.profiles`' own, by [`Shared::of`].
    pub fn on_hub(&self, hub: usize) -> Option<&Profile> {
        let file = |h: usize| self.of(h).active.as_ref().and_then(|id| self.store.profiles.get(id));
        if self.on.len() == 1 {
            return file(0);
        }
        self.laid().get(hub)?.as_deref()
    }

    fn laid(&self) -> &Vec<Option<Arc<Profile>>> {
        let file = |h: usize| self.of(h).active.as_ref().and_then(|id| self.store.profiles.get(id));
        self.store.laid.get_or_init(|| (0..self.on.len()).map(|h| file(h).map(|p| Arc::new(self.seats.lay(h, p)))).collect())
    }

    /// Every hub's profile, as [`Shared::on_hub`] gives it.
    pub fn worn(&self) -> impl Iterator<Item = &Profile> {
        (0..self.on.len()).filter_map(|h| self.on_hub(h))
    }

    /// The profile of the hub control `id` of the deck is on.
    pub fn at(&self, id: &str) -> Option<&Profile> {
        self.on_hub(self.seats.at(id))
    }

    /// What control `id` of the deck does.
    pub fn binding(&self, id: &str) -> Option<&Binding> {
        self.at(id)?.controls.get(id)
    }

    /// The id a control's binding has now: with the page its hub shows.
    pub fn id_of(&self, control: &str) -> String {
        control_id(self.of(self.seats.at(control)).page.as_deref(), control)
    }

    /// The profile and the name in it of control `id` of the deck: what is kept or looked up by a profile's control goes by these.
    pub fn place(&self, id: &str) -> (String, String) {
        let (hub, own) = self.seats.owner(id);
        (self.of(hub).active.clone().unwrap_or_default(), own)
    }

    /// The profiles the hubs show, the first one's first.
    pub fn shown_profiles(&self) -> Vec<&str> {
        let mut all: Vec<&str> = (0..self.on.len()).filter_map(|h| self.of(h).active.as_deref()).collect();
        all.dedup();
        all
    }

    /// The user picked profile `id` for hub `hub`: app profiles give back to it. The caller saves the settings.
    fn pick(&mut self, hub: usize, id: &str) {
        let hub = self.wearer(hub);
        let on = self.of_mut(hub);
        on.home = Some(id.to_string());
        on.auto_app = None;
        *self.picked_mut(hub) = Some(id.to_string());
    }

    /// Where the settings keep the profile picked last on hub `hub`.
    fn picked_mut(&mut self, hub: usize) -> &mut Option<String> {
        let settings = &mut self.store.settings;
        match settings.hubs.get_mut(hub).filter(|_| hub > 0) {
            Some(r) => &mut r.own.active,
            None => &mut settings.active,
        }
    }

    /// The list of hubs as the device service has it now goes into the settings; the ones without a profile of their own. None: all is
    /// known.
    fn hubs_met(&mut self, hubs: Vec<hubs::HubRecord>) -> Option<Vec<usize>> {
        let known = hubs::with_own(hubs, &self.store.settings.hubs);
        let has = |id: &str| self.store.profiles.values().any(|p| p.hub.as_deref() == Some(id));
        let new: Vec<usize> = (1..known.len()).filter(|h| !has(&known[*h].id)).collect();
        if new.is_empty() && known == self.store.settings.hubs {
            return None;
        }
        self.store.settings.hubs = known;
        Some(new)
    }

    /// Their first profiles for the hubs `new`, and what every hub shows from now on. The caller saves the settings.
    fn welcome(&mut self, new: &[usize], modules: &[crate::deck::ModuleInfo]) {
        let seats = hubs::Seats::of(modules, &self.store.settings.hubs);
        for hub in new {
            let name = hubs::name_of(&self.store.settings, *hub);
            let made = hubs::first_profiles(&self.store, &seats, *hub, &name);
            let copy_of = |id: Option<&String>| made.iter().find(|(from, _)| from.is_some() && from.as_ref() == id).map(|(_, p)| p.id.clone());
            let home = copy_of(self.store.fallback_id().as_ref()).or_else(|| made.first().map(|(_, p)| p.id.clone()));
            let active = copy_of(self.of(0).active.as_ref()).or_else(|| home.clone());
            let own = &mut self.store.settings.hubs[*hub].own;
            (own.home, own.active) = (home, active);
            log::info!("hub {}: {} profile(s) of its own", hub + 1, made.len());
            for (_, p) in made {
                if let Err(e) = self.store.save_profile(p) {
                    log::warn!("a hub's first profile: {e}");
                }
            }
        }
        self.seats = Arc::new(seats);
        self.know_hubs();
    }

    /// A hub was let go of and these are `left`; `first`: it was the first one, and how the one that is that now is turned.
    fn hub_gone(&mut self, left: Vec<hubs::HubRecord>, first: Option<Option<i32>>) {
        self.store.settings.hubs = hubs::with_own(left, &self.store.settings.hubs);
        if let Some(turn) = first {
            self.store.settings.first_is(turn);
            self.on.remove(0);
        }
        self.know_hubs();
    }

    /// The hubs the settings know by now, in their order; one that was there goes on with what it shows.
    fn know_hubs(&mut self) {
        self.store.laid.take();
        let window = self.on[self.window.min(self.on.len() - 1)].id.clone();
        let mut on: Vec<OnHub> = (0..self.store.settings.hubs.len().max(1))
            .map(|h| {
                let fresh = OnHub::start(&self.store, h);
                match self.on.iter().find(|o| o.id == fresh.id || h == 0 && o.id.is_empty()) {
                    Some(was) => OnHub { id: fresh.id, ..was.clone() },
                    None => OnHub { active: self.store.settings.hubs[h].own.active.clone().filter(|id| self.store.profiles.contains_key(id)).or(fresh.active), ..fresh },
                }
            })
            .collect();
        // a profile that is not there any more, or is another hub's by now
        for (h, o) in on.iter_mut().enumerate() {
            let own = |id: &String| self.store.profiles.get(id).is_some_and(|p| self.store.hub_of(p) == h);
            if !o.active.as_ref().is_some_and(own) {
                (o.active, o.page, o.auto_app) = (self.store.home_of(h), None, None);
            }
            if !o.home.as_ref().is_some_and(own) {
                o.home.clone_from(&o.active);
            }
        }
        self.window = on.iter().position(|o| o.id == window).unwrap_or(0);
        self.on = on;
    }

    /// A hub's profile to read without the lock: the same copy while nothing in it changes. A deck in motion copied it whole at
    /// every turn of the engine, some hundred times a second (2026-12-23); to compare it takes no memory.
    fn profile_now(&mut self, hub: usize) -> Option<Arc<Profile>> {
        if self.on.len() > 1 {
            return self.laid().get(hub)?.clone();
        }
        let now = self.on_hub(0)?;
        if let Some(kept) = self.profile_kept.as_ref().filter(|kept| ***kept == *now) {
            return Some(kept.clone());
        }
        let fresh = Arc::new(now.clone());
        self.profile_kept = Some(fresh.clone());
        Some(fresh)
    }

    /// The user's own deck in front of them: what a trial changes, else the active one, else home (a draft is not theirs yet).
    pub fn active_own(&self) -> Option<String> {
        let own = |id: &String| !self.store.settings.drafts.contains(id) && self.store.profiles.contains_key(id);
        self.change
            .as_ref()
            .and_then(|c| c.shown().target)
            .filter(own)
            .or_else(|| self.here().active.clone().filter(own))
            .or_else(|| self.here().home.clone().filter(own))
            .or_else(|| self.store.home_of(self.window()).filter(own))
    }

    /// The layers of screensaver `effect`: a scene's, or a preset's (the profile's own look, or the
    /// layers that came with the preset: a preview's, the profile's own saver's, the shared one's),
    /// without answering presses.
    pub fn saver_effects(&self, hub: usize, effect: &str) -> Option<profile::Effects> {
        if let Some(fx) = saver::scene(effect) {
            return Some(fx);
        }
        let preset = saver::preset(effect)?;
        if preset.is_empty() {
            return self.on_hub(hub).and_then(|p| p.effects.as_ref()).filter(|e| e.active()).map(saver::still);
        }
        let previewing = self.saver_preview.as_ref().is_some_and(|(e, until)| e == effect && *until > Instant::now());
        let own = self.on_hub(hub).and_then(|p| p.saver.as_ref()).filter(|o| o.effect == effect).and_then(|o| o.layers.clone());
        let layers = if previewing { self.saver_preview_layers.clone() } else { own.or_else(|| self.store.settings.saver_on(hub).layers) }?;
        Some(saver::still(&profile::Effects { layers, ..profile::Effects::default() })).filter(|e| e.active())
    }

    /// Every scene the profiles and the screensavers wear, with the one each brings for the dial (`canvas::warm_up`).
    fn worn_scenes(&self) -> Vec<String> {
        let own = self.store.profiles.values().flat_map(|p| p.effects.iter().cloned().chain(p.saver.iter().filter_map(|s| s.layers.clone()).map(worn_layers)));
        let mut kinds: Vec<String> = own
            .chain((0..self.on.len()).filter_map(|h| self.store.settings.saver_on(h).layers).map(worn_layers))
            .flat_map(|fx| fx.stack().into_iter().chain(dialscene::layer_of(&fx)).map(|l| l.kind).collect::<Vec<_>>())
            .collect();
        kinds.sort();
        kinds.dedup();
        kinds
    }

    /// The effects the deck shows for `p`: a look being tried on it, else its own.
    pub fn shown_effects<'a>(&'a self, p: &'a Profile) -> Option<&'a profile::Effects> {
        match &self.effects_trial {
            Some((id, fx, until, _)) if *id == p.id && *until > Instant::now() => Some(fx),
            _ => p.effects.as_ref(),
        }
    }

    pub fn state(&self) -> EngineState {
        EngineState {
            profiles: self
                .store
                .profiles
                .values()
                .map(|p| {
                    let draft = self.store.settings.drafts.contains(&p.id);
                    ProfileSummary {
                        id: p.id.clone(),
                        name: p.name.clone(),
                        apps: p.apps.clone(),
                        in_bar: p.shows_in_bar() && !draft,
                        draft,
                        ready: self.store.settings.ready.contains(&p.id),
                        switch_in: p.switch_in != Some(false),
                        keys: (0..15).map(|i| p.controls.get(&format!("keys.{i}")).map(|b| b.look.icon_color.clone().or_else(|| b.look.bg.clone()).unwrap_or_else(|| "#8b7cf6".into()))).collect(),
                        hub: p.hub.clone().filter(|_| self.store.hub_of(p) > 0),
                    }
                })
                .collect(),
            trying: self.trying.as_ref().map(|t| t.profile.clone()),
            change: self.change.as_ref().filter(|c| self.trying.as_ref().is_some_and(|t| c.is(&t.profile))).map(changes::Trial::shown),
            interrupted_try: self.store.settings.trying.clone().filter(|id| self.trying.is_none() && self.store.settings.drafts.contains(id) && self.store.profiles.contains_key(id)),
            comparing: self.draft_compare.as_ref().map(|(ids, i)| (i + 1, ids.len())),
            active: self.of(0).active.clone(),
            fallback: self.store.fallback_id(),
            home: self.of(0).home.clone(),
            auto_app: self.of(0).auto_app.clone(),
            pinned: self.store.settings.pinned,
            auto_switch: self.store.settings.auto_switch,
            foreground: self.foreground.clone(),
            page: self.of(0).page.clone(),
            onboarded: self.store.settings.onboarded,
            playing: self.playing,
            auto_made: self.store.settings.auto_made.clone(),
            apps_joined: self.store.settings.apps.iter().filter(|a| self.store.settings.apps_joined.contains(&a.id)).map(|a| a.name.clone()).collect(),
            in_call: self.call_hold,
            call_switch: self.store.settings.call_switch,
            auto_profiles: self.store.settings.auto_profiles,
            api_run: self.store.settings.api_run,
            ringing: self.ringing.clone(),
            hubs: (0..self.on.len())
                .filter(|_| self.on.len() > 1)
                .map(|h| {
                    let on = self.of(h).clone();
                    HubState {
                        id: self.on[h].id.clone(),
                        name: self.store.settings.hubs.get(h).and_then(|r| r.name.clone()),
                        active: on.active,
                        fallback: self.store.home_of(self.wearer(h)),
                        home: on.home,
                        auto_app: on.auto_app,
                        page: on.page,
                        same: self.wearer(h) != h,
                        own: self.store.settings.hubs.get(h).map(|r| r.own.style.own()).unwrap_or_default(),
                        slowed: self.slowed.get(h).copied().flatten(),
                    }
                })
                .collect(),
        }
    }
}

#[derive(Clone)]
pub struct Engine {
    data_dir: std::path::PathBuf,
    tx: Sender<Msg>,
    shared: Arc<Mutex<Shared>>,
    app: AppHandle,
}

impl Engine {
    /// Every desk's windows back on the screen, before HubDeck quits (`desks.rs`).
    pub fn desks_back(&self) {
        desks::give_back(&self.data_dir);
    }

    pub fn start(app: AppHandle, deck: Deck, data_dir: &Path) -> Self {
        images::init(data_dir);
        gpu_guard::start(data_dir);
        #[cfg(target_os = "macos")]
        log::info!(
            "accessibility (keys and typing): {}",
            if cfg!(debug_assertions) {
                "dev build, follows the program that started it"
            } else if commands::accessibility_ok() {
                "allowed"
            } else {
                "not allowed yet"
            }
        );
        // Stream Deck plugins written as a web page run in a hidden window of their own
        let html_app = app.clone();
        sdplugins::set_html_launcher(Box::new(move |plugin, url| {
            let label: String = format!("sdplugin-{plugin}").chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
            let (app, url) = (html_app.clone(), url.to_string());
            // windows are made on the main thread
            let _ = html_app.run_on_main_thread(move || {
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.destroy();
                }
                let Ok(parsed) = url.parse() else { return };
                if let Err(e) = tauri::WebviewWindowBuilder::new(&app, &label, tauri::WebviewUrl::External(parsed)).visible(false).title("HubDeck plugin").build() {
                    log::warn!("HTML plugin window: {e}");
                }
            });
        }));
        apps::init(data_dir);
        usage::init(data_dir);
        taste::init(data_dir);
        presses::init(data_dir);
        nudge::init(data_dir);
        tips::init(data_dir);
        insights::init(data_dir);
        letter::init(data_dir);
        installed::init(data_dir);
        backup::daily(data_dir);
        let mut store = Store::load(data_dir);
        changes::sweep(&mut store);
        render::set_app_icons(&store.settings.app_icons);
        render::set_icon_material(&store.settings.icon_material);
        render::warm_icons(store.looks());
        render::set_deck_font(store.settings.deck_font.as_deref());
        when::set(store.settings.date_order.as_deref().unwrap_or_default(), store.settings.clock_hours.as_deref().unwrap_or_default());
        guard::set_power(store.settings.assistant_power);
        demo::set_language(&store.settings.language);
        if store.profiles.is_empty() {
            let desk = presets::everyday_desk();
            store.settings.fallback = Some(desk.id.clone());
            if let Err(e) = store.save_profile(desk).and_then(|_| store.save_settings()) {
                log::error!("could not save the default profile: {e}");
            }
        }
        // HubDeck starts with the home profile at start; the user's pick replaces it until next time
        let shared = Arc::new(Mutex::new(Shared::new(store)));
        let (tx, rx) = unbounded();
        let engine = Self { data_dir: data_dir.to_path_buf(), tx: tx.clone(), shared: shared.clone(), app: app.clone() };
        if engine.lock().store.settings.onboarded {
            insights::set_up();
        }

        let worker = Worker {
            app,
            deck,
            shared,
            executor: Executor::default(),
            renderer: Renderer::default(),
            sent: HashMap::new(),
            feedback: None,
            slot_table: parse_slot_table(),
            dial_dirty: true,
            scenes: vec![scenes::Scene::new()],
            seats: Default::default(),
            rule: Default::default(),
            touched: 0,
            drawn_for: 0,
            gestures: Gestures::default(),
            stacked: stacked::Stacked::default(),
            held: Held::default(),
            scheduled: VecDeque::new(),
            levels: HashMap::new(),
            leds_sent: HashMap::new(),
            lighting: HashMap::new(),
            modes: HashMap::new(),
            gallery: 0,
            notify_until: None,
            rainbow_running: false,
            music_running: false,
            music_sent: HashMap::new(),
            leds_shown: HashMap::new(),
            in_call: None,
            call_checked: Instant::now(),
            rainbow_last: Instant::now(),
            last_turn: HashMap::new(),
            frames: HashMap::new(),
            clock_shown: String::new(),
            clock_beat: false,
            feedback_look: None,
            turning: Default::default(),
            timers: HashMap::new(),
            clocks: HashMap::new(),
            pomodoros: HashMap::new(),
            weather_view: HashMap::new(),
            pet: pet::Pet::load(data_dir),
            mochi: mochi::Stage::default(),
            mochi_frames: 0,
            away: pet::Break::default(),
            pet_frame: Instant::now(),
            pet_next: None,
            kinds_seen: Vec::new(),
            sheet: None,
            sheet_hub: 0,
            sheet_answer: None,
            sheet_later: None,
            beside: None,
            placed: None,
            pasted: None,
            desks: desks::Desks::start(data_dir),
            rest: Default::default(),
            now_music: false,
            walk_songs: false,
            catch: catch::Catch::default(),
            catch_checked: Instant::now(),
            crank: None,
            songs: songs::Songs::default(),
            held_key: None,
            next: next::Next::new(Some(data_dir.join("next.json"))),
            hush: hush::Hush::start(data_dir),
            cuts: None,
            cuts_sideways: [false; api::DECK_MODULES],
            cut_stopped: None,
            cuts_told: None,
            clips_checked: Instant::now() - CLIPS_WANTED_EVERY,
            windows_warmed: None,
            moments: Default::default(),
            begun: Instant::now(),
            asking: leds::Asking::default(),
            game_front: false,
            pet_jpegs: HashMap::new(),
            dial_mirror_at: Instant::now(),
            keys_mirror_at: Instant::now(),
            dial_mirror_due: false,
            dials_mirrored: Vec::new(),
            keys_mirror_due: false,
            keys_mirror_pixmap: None,
            keys_mirror_slow: false,
            saver_published: None,
            monitor_pick: HashMap::new(),
            live_sig: String::new(),
            live_next: Instant::now(),
            live_dirty: false,
            states: HashMap::new(),
            last_state_check: Instant::now(),
            now_playing: None,
            progress: None,
            progress_drawn: None,
            seek_to: None,
            seek_sent: None,
            samples: VecDeque::new(),
            integration: HashMap::new(),
            values: HashMap::new(),
            plugin_looks: HashMap::new(),
            fleet: agents::Fleet::default(),
            fleet_pulse: Instant::now(),
            saver_next: 0,
            perf: Perf::new(),
            fleet_sweep: Instant::now(),
            fleet_alive: Instant::now(),
            plugin_leds: HashMap::new(),
            plugin_panel: None,
            before_call: Vec::new(),
            toggles: load_toggles(data_dir),
            arcade: None,
            profiles_stamp: None,
            profiles_retry: 0,
            last_folder_check: Instant::now(),
            data_dir: data_dir.to_path_buf(),
            blanked: false,
            locked: false,
            last_deck_input: Instant::now(),
            backlight_sent: HashMap::new(),
            last_blank_check: Instant::now(),
            highlight_shown: None,
            press_flash: None,
            press_springs: false,
            pace: HashMap::new(),
            sent_panels: HashMap::new(),
            tiles: HashMap::new(),
            failed_keys: HashMap::new(),
            openings: Default::default(),
            keep: Default::default(),
        };
        std::thread::Builder::new().name("engine".into()).spawn(move || (finetimer::ahead(), worker.run(rx)).1).expect("spawn engine thread");
        let media_tx = tx.clone();
        // a test copy is told the app in front (`/api/test/foreground`), the real one would mix in
        if crate::automation::get().is_none() {
            catch::watch(tx.clone());
            std::thread::Builder::new().name("foreground".into()).spawn(move || foreground::watch(tx)).expect("spawn foreground thread");
        }
        let monitor_tx = media_tx.clone();
        {
            let s = engine.shared.lock().unwrap_or_else(|e| e.into_inner());
            obs::start(media_tx.clone(), s.store.settings.obs_url.clone().unwrap_or_else(|| obs::DEFAULT_URL.into()));
            homeassistant::start(media_tx.clone(), s.store.settings.ha_url.clone().unwrap_or_default());
            twitch::start(media_tx.clone(), s.store.settings.twitch_client_id.clone().unwrap_or_default());
            live::init(media_tx.clone());
            camera::init(media_tx.clone());
            lamps::init(media_tx.clone());
            // the user's own apps: HubDeck listens to their state (docs/APP-CONTRACT.md)
            states::init(media_tx.clone());
            states::connect_all(s.store.settings.apps.clone());
            sound::init(media_tx.clone());
            // the monitors' names for the brightness action's list, before the window asks
            brightness::refresh_names();
            {
                let shared = engine.shared.clone();
                if crate::automation::get().is_none() {
                    let shots = media_tx.clone();
                    clips::on_shot(Box::new(move |png| drop(shots.send(Msg::Shot(png.and_then(moments_deck::dial_picture))))));
                    moments_deck::watch_downloads(media_tx.clone(), move || shared.lock().unwrap_or_else(|e| e.into_inner()).store.settings.motion.moments.wants(moments::Kind::Download));
                }
            }
            streamlabs::start(media_tx.clone(), s.store.settings.streamlabs_url.clone().unwrap_or_else(|| streamlabs::DEFAULT_URL.into()));
            #[cfg(windows)]
            monitor_input::init(media_tx.clone());
            sdprofiles::known(s.store.profiles.values());
            plugins::start(data_dir, media_tx.clone());
            // the start profile's plugin controls and OBS: until now only a profile switch told them
            // (#5: with Auto-switch off, Discord keys did nothing after a restart)
            let _ = media_tx.send(Msg::ProfilesChanged);
            spotify::start(media_tx.clone(), s.store.settings.spotify_client_id.clone().unwrap_or_default());
            let shared_for_api = engine.shared.clone();
            plugins::set_state_source(Box::new(move || serde_json::to_value(shared_for_api.lock().unwrap_or_else(|e| e.into_inner()).state()).unwrap_or_default()));
        }
        std::thread::Builder::new().name("media".into()).spawn(move || media::watch(media_tx)).expect("spawn media thread");
        std::thread::Builder::new().name("monitor".into()).spawn(move || monitor::watch(monitor_tx)).expect("spawn monitor thread");
        engine
    }

    pub fn sender(&self) -> Sender<Msg> {
        self.tx.clone()
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Tell the engine thread to redraw and the window about the new state.
    /// A question or a status for the deck changed.
    /// Stop a timer that ran out (the window's Stop).
    pub fn stop_timer(&self, profile: String, control: String) {
        let _ = self.tx.send(Msg::StopTimer { profile, control });
    }

    pub fn deck_ui(&self) {
        let _ = self.tx.send(Msg::DeckUi);
    }

    /// Light the base edge for a while.
    pub fn notify_light(&self, rgb: Rgb, seconds: u64) {
        let _ = self.tx.send(Msg::Notify { rgb, seconds });
    }

    /// Test copy: this app is in front now, as if the user switched to it (seen at `path`).
    pub fn test_foreground(&self, exe: String, path: &str, title: String) {
        if !path.is_empty() {
            apps::seen(&exe, path, &title);
        }
        let _ = self.tx.send(Msg::Foreground { exe, title });
    }

    pub fn test_song(&self, title: &str, artist: &str, cover: Option<(String, Vec<u8>)>, uri: &str, liked: Option<bool>, music: bool) {
        let _ = self.tx.send(Msg::TestSong(media::with_readable_cover(media::Track { title: title.into(), artist: artist.into(), playing: true, cover, position: None, music }, true)));
        if !uri.is_empty() {
            let _ = self.tx.send(Msg::SongKnown { title: title.into(), uri: uri.into(), liked });
        }
    }

    /// Test copy: these programs play now, as the system would say it once a second.
    pub fn test_sounds(&self, sounds: Vec<catch::Sound>) {
        let _ = self.tx.send(Msg::Sounds(sounds));
    }

    /// Look at the app in front again (a profile for it may have just been made).
    pub fn refresh_foreground(&self) {
        let exe = self.lock().foreground.clone();
        if !exe.is_empty() {
            let _ = self.tx.send(Msg::Foreground { exe, title: String::new() });
        }
    }

    pub fn changed(&self) {
        let _ = self.tx.send(Msg::ProfilesChanged);
        let state = self.lock().state();
        publish_state(&self.app, state);
    }

    pub fn deck(&self) -> Deck {
        self.app.state::<Deck>().inner().clone()
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Read profiles and settings again from disk (after a restore).
    pub fn reload(&self) {
        {
            let mut s = self.lock();
            let mut store = Store::load(&self.data_dir);
            // which hubs there are is this computer's to say, not the backup's; each one's own things are the backup's
            let now = std::mem::take(&mut s.store.settings.hubs);
            store.settings.hubs = hubs::with_own(now, &store.settings.hubs);
            s.store = store;
            s.know_hubs();
            for h in 0..s.hubs() {
                s.of_mut(h).page = None;
            }
        }
        // (profiles from before there was a second hub have none for it)
        let hubs = self.lock().store.settings.hubs.clone();
        self.hubs_known(hubs);
        self.changed();
    }

    /// The device service found or let go of a hub, or its base sits elsewhere: the list as it has it now. A hub seen for the first
    /// time gets its first profiles, after a backup.
    pub fn hubs_known(&self, hubs: Vec<hubs::HubRecord>) {
        let deck = self.deck().snapshot();
        let Some(new) = self.lock().hubs_met(hubs) else { return };
        if !new.is_empty()
            && let Err(e) = backup::create(&self.data_dir, "before a second hub's profiles")
        {
            log::warn!("no backup before a hub's first profiles: {e}");
        }
        {
            let mut s = self.lock();
            s.welcome(&new, &deck.modules);
            if let Err(e) = s.store.save_settings() {
                log::warn!("hubs not saved: {e}");
            }
        }
        self.changed();
    }

    /// Lets go of a hub that is not attached (the window's "Forget this hub"): its settings go, its profiles stay.
    pub fn forget_hub(&self, id: &str) -> Result<(), String> {
        let deck = self.deck();
        let first = deck.is_first_hub(id);
        // a try on it would go back to what is not there any more
        self.try_profile(None)?;
        let turn = self.lock().store.settings.hubs.get(1).and_then(|r| r.turn);
        let left = deck.forget_hub(id)?;
        {
            let mut s = self.lock();
            s.hub_gone(left, first.then_some(turn));
            s.store.save_settings().map_err(|e| e.to_string())?;
        }
        let _ = self.tx.send(Msg::DeckChanged);
        self.changed();
        Ok(())
    }

    /// Show a key page of the profile on hub `hub` (None = the main page).
    pub fn set_page(&self, hub: usize, page: Option<String>) -> Result<(), String> {
        {
            let mut s = self.lock();
            if let Some(p) = &page
                && !s.on_hub(hub).is_some_and(|prof| prof.pages.iter().any(|x| &x.id == p))
            {
                return Err(format!("no page {p}"));
            }
            s.of_mut(hub).page = page;
        }
        self.changed();
        Ok(())
    }

    /// Make a profile active now (and after a restart). Auto-switch may change it again when
    /// another app comes to the front.
    pub fn activate(&self, id: &str) -> Result<(), String> {
        {
            let mut s = self.lock();
            if !s.store.profiles.contains_key(id) {
                return Err(format!("no profile {id}"));
            }
            let hub = s.hub_worn(id)?;
            let on = s.of_mut(hub);
            if on.active.as_deref() != Some(id) {
                on.page = None;
            }
            // a profile picked by hand during a try ends the try: the bar went on saying "Trying"
            // and a ready-made profile tried was never thrown away (2026-10-20)
            s.end_try(hub);
            // picked by hand: app profiles give back to it; HubDeck still starts on the home profile,
            // set only by "Set as home" (owner, 2026-10-22: a click made the profile home)
            s.of_mut(hub).active = Some(id.to_string());
            s.pick(hub, id);
            s.store.save_settings().map_err(|e| e.to_string())?;
        }
        self.changed();
        Ok(())
    }

    /// Show `id` on the deck for a try (a draft, while choosing), without making it home or
    /// saving it as the active one; apps do not switch meanwhile. None: back to what was there.
    pub fn try_profile(&self, id: Option<&str>) -> Result<(), String> {
        {
            let mut s = self.lock();
            match id {
                Some(id) => {
                    if !s.store.profiles.contains_key(id) {
                        return Err(format!("no profile {id}"));
                    }
                    let hub = s.hub_worn(id)?;
                    let back = match s.trying.take() {
                        Some(t) if t.hub == hub => t.back,
                        other => {
                            // one tried on another hub: that hub goes back
                            if let Some(t) = other {
                                *s.of_mut(t.hub) = t.back;
                            }
                            OnHub { page: None, ..s.of(hub).clone() }
                        }
                    };
                    s.trying = Some(Trying { profile: id.to_string(), hub, back });
                    if s.store.settings.trying.as_deref() != Some(id) {
                        s.store.settings.trying = Some(id.to_string());
                        if let Err(e) = s.store.save_settings() {
                            log::warn!("settings: {e}");
                        }
                    }
                    let on = s.of_mut(hub);
                    on.active = Some(id.to_string());
                    on.auto_app = None;
                    on.page = None;
                }
                None => {
                    // the end of a try ends a comparison too, and its note on the dial
                    if s.draft_compare.take().is_some() {
                        s.status = None;
                    }
                    if s.store.settings.trying.take().is_some()
                        && let Err(e) = s.store.save_settings()
                    {
                        log::warn!("settings: {e}");
                    }
                    let Some(t) = s.trying.take() else {
                        drop(s);
                        self.changed();
                        return Ok(());
                    };
                    let active = t.back.active.clone().filter(|a| s.store.profiles.contains_key(a)).or_else(|| s.store.home_of(t.hub));
                    *s.of_mut(t.hub) = OnHub { active, ..t.back };
                }
            }
        }
        self.changed();
        Ok(())
    }

    /// Compare `ids` on the deck: the first shows, turning the dial flips to the next or the one
    /// before, the dial says which ("2/3 · name"). Empty: stop and go back.
    pub fn compare(&self, ids: Vec<String>, at: usize) -> Result<(), String> {
        if ids.is_empty() {
            return self.try_profile(None);
        }
        // from the one the window shows (owner's pick C: the window and the deck show the same)
        let at = at.min(ids.len() - 1);
        self.lock().draft_compare = Some((ids, at));
        self.show_compared()
    }

    /// Show the compared draft that is current, with its place and name on the dial.
    fn show_compared(&self) -> Result<(), String> {
        let Some((ids, i)) = self.lock().draft_compare.clone() else { return Ok(()) };
        let id = ids[i].clone();
        self.try_profile(Some(&id))?;
        let mut s = self.lock();
        let name = s.store.profiles.get(&id).map(|p| p.name.clone()).unwrap_or_default();
        s.draft_compare = Some((ids.clone(), i));
        s.status = Some(DeckStatus { main: format!("{}/{}", i + 1, ids.len()), detail: Some(name), until: Some(Instant::now() + Duration::from_secs(4)) });
        drop(s);
        self.deck_ui();
        Ok(())
    }

    /// The user picked a draft ("Use this": it becomes a normal profile) or threw it away.
    /// The user's own apps and what they report now (the API, the assistant).
    pub fn app_states(&self) -> serde_json::Value {
        let apps = self.lock().store.settings.apps.clone();
        serde_json::json!({"apps": apps, "states": states::snapshot()})
    }

    /// Connect an app by the address of its manifest or status (docs/APP-CONTRACT.md).
    pub fn connect_app(&self, url: &str) -> Result<states::AppSource, String> {
        let taken: Vec<String> = self.lock().store.settings.apps.iter().map(|a| a.id.clone()).collect();
        let app = states::discover(url, &taken)?;
        let apps = {
            let mut s = self.lock();
            // added by hand: its announcements are welcome again
            s.store.settings.apps_refused.retain(|r| *r != app.status);
            s.store.settings.apps.retain(|a| a.status != app.status);
            s.store.settings.apps.push(app.clone());
            s.store.save_settings().map_err(|e| e.to_string())?;
            s.store.settings.apps.clone()
        };
        states::connect_all(apps);
        self.changed();
        Ok(app)
    }

    /// An app announced itself (`POST /api/apps/announce`, owner 2026-10-13): connect it without a click and say so in the window; an app already
    /// connected is refreshed, one the user disconnected is refused.
    pub fn announce_app(&self, url: &str) -> Result<serde_json::Value, String> {
        let known: Vec<states::AppSource> = self.lock().store.settings.apps.clone();
        let taken: Vec<String> = known.iter().map(|a| a.id.clone()).collect();
        let mut app = states::discover(url, &taken)?;
        if self.lock().store.settings.apps_refused.contains(&app.status) {
            return Err("the user disconnected this app; they can add it again under Services, plugins > Your apps".into());
        }
        let old = known.iter().find(|a| a.status == app.status);
        if let Some(old) = old {
            app.id = old.id.clone();
            if *old == app {
                return Ok(serde_json::json!({"ok": true, "id": app.id, "new": false}));
            }
        }
        let new = old.is_none();
        let apps = {
            let mut s = self.lock();
            s.store.settings.apps.retain(|a| a.status != app.status);
            s.store.settings.apps.push(app.clone());
            if new {
                s.store.settings.apps_joined.push(app.id.clone());
            }
            s.store.save_settings().map_err(|e| e.to_string())?;
            s.store.settings.apps.clone()
        };
        log::info!("app {} announced itself ({}), {}", app.name, app.status, if new { "connected" } else { "updated" });
        states::connect_all(apps);
        self.changed();
        Ok(serde_json::json!({"ok": true, "id": app.id, "new": new}))
    }

    pub fn remove_app(&self, id: &str) -> Result<(), String> {
        let apps = {
            let mut s = self.lock();
            let status = s.store.settings.apps.iter().find(|a| a.id == id).map(|a| a.status.clone());
            let Some(status) = status else {
                return Err(format!("no app {id}"));
            };
            s.store.settings.apps.retain(|a| a.id != id);
            s.store.settings.apps_joined.retain(|a| a != id);
            if !s.store.settings.apps_refused.contains(&status) {
                s.store.settings.apps_refused.push(status);
            }
            s.store.save_settings().map_err(|e| e.to_string())?;
            s.store.settings.apps.clone()
        };
        states::connect_all(apps);
        self.changed();
        Ok(())
    }

    pub fn settle_draft(&self, id: &str, keep: bool) -> Result<(), String> {
        let trying_it = self.lock().trying.as_ref().is_some_and(|t| t.profile == id);
        if trying_it {
            self.try_profile(None)?;
        }
        {
            let mut s = self.lock();
            s.store.settings.drafts.retain(|d| d != id);
            s.store.save_settings().map_err(|e| e.to_string())?;
            if !keep {
                s.store.delete_profile(id).map_err(|e| e.to_string())?;
            }
        }
        self.changed();
        if keep {
            self.refresh_foreground();
        }
        Ok(())
    }

    /// "Use this" on a draft (owner's pick 1a, 2026-10-14: a kept draft was only tried, so the
    /// deck went back to the old profile at the next press). A new version of one of the user's
    /// own profiles goes into that profile after a backup (its id, name and apps stay); any
    /// other draft becomes a profile of its own. Either way it is on the deck now, as home.
    /// Returns the kept profile's id and, when it replaced one, that profile's name.
    pub fn use_draft(&self, id: &str) -> Result<(String, Option<String>), String> {
        let target = {
            let s = self.lock();
            let draft = s.store.profiles.get(id).ok_or_else(|| format!("no profile {id}"))?;
            if !s.store.settings.drafts.iter().any(|d| d == id) {
                return Err(format!("{id} is not a draft"));
            }
            version_target(&s.store, draft)
        };
        // the try ends first: what showed before it must not come back
        self.try_profile(None)?;
        let Some(target) = target else {
            self.settle_draft(id, true)?;
            self.activate(id)?;
            return Ok((id.to_string(), None));
        };
        backup::create(&self.data_dir, "before Use this replaced a profile").map_err(|e| e.to_string())?;
        let name = put_version(&mut self.lock().store, id, &target)?;
        self.activate(&target)?;
        Ok((target, Some(name)))
    }

    /// "Switch in with the app" of a ready profile: on links it to its app, off keeps it unlinked.
    pub fn set_switch_in(&self, id: &str, on: bool) -> Result<(), String> {
        {
            let mut s = self.lock();
            let mut p = s.store.profiles.get(id).cloned().ok_or_else(|| format!("no profile {id}"))?;
            p.switch_in = if on { None } else { Some(false) };
            s.store.save_profile(p).map_err(|e| e.to_string())?;
        }
        self.changed();
        if on {
            self.refresh_foreground();
        }
        Ok(())
    }

    /// "Pin this profile": stop all automatic switching (true) or allow it again.
    pub fn set_pinned(&self, pinned: bool) -> Result<(), String> {
        {
            let mut s = self.lock();
            s.store.settings.pinned = pinned;
            if pinned {
                // what shows now stays; the start profile does not change ("Set as home" sets it;
                // owner, 2026-10-22)
                for hub in 0..s.hubs() {
                    if let Some(id) = s.of(hub).active.clone() {
                        s.pick(hub, &id);
                    }
                }
            }
            s.store.save_settings().map_err(|e| e.to_string())?;
        }
        self.changed();
        Ok(())
    }
}

/// The window and the tray menu follow the engine state.
fn publish_state(app: &AppHandle, state: EngineState) {
    let _ = app.emit(STATE_EVENT, state);
    crate::tray::refresh(app);
}

/// The profile of hub `hub` that lists `exe` (a rule with a window title beats one for the app alone).
fn profile_for_app(store: &Store, hub: usize, exe: &str, title: &str) -> Option<String> {
    // a draft never takes over: it is only a proposal until the user picks it; nor does a ready
    // profile the user has not switched on
    store
        .profiles
        .values()
        .filter(|p| !store.settings.drafts.contains(&p.id) && p.switch_in != Some(false) && store.hub_of(p) == hub && !store.is_stray(p))
        // (one made for this very hub before one that came to it when the hub before was let go of)
        .filter_map(|p| p.app_match(exe, title).map(|rank| ((rank, p.hub.is_some()), p)))
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, p)| p.id.clone())
}

/// The user's own profile a draft is a new version of: the one it names (`version_of`), else for
/// the assistant's drafts one with the same name ("My deck · dial and knobs", with or without
/// " · sketch"), when exactly one matches.
fn version_target(store: &Store, draft: &Profile) -> Option<String> {
    let own = |id: &str| id != draft.id && store.profiles.contains_key(id) && !store.settings.drafts.iter().any(|d| d == id);
    if let Some(v) = draft.version_of.as_deref().filter(|v| own(v)) {
        return Some(v.to_string());
    }
    if !draft.assistant {
        return None;
    }
    let base = draft.name.trim().trim_end_matches("· sketch").trim().to_lowercase();
    let mut same = store.profiles.values().filter(|p| own(&p.id) && p.name.trim().to_lowercase() == base);
    match (same.next(), same.next()) {
        (Some(p), None) => Some(p.id.clone()),
        _ => None,
    }
}

/// The draft `id` goes into the user's profile `target`: its controls, pages and lights; the
/// profile keeps its id, name and apps; the draft is gone. Returns the profile's name.
fn put_version(store: &mut Store, id: &str, target: &str) -> Result<String, String> {
    let draft = store.profiles.get(id).cloned().ok_or_else(|| format!("no profile {id}"))?;
    let mut p = store.profiles.get(target).cloned().ok_or_else(|| format!("no profile {target}"))?;
    p.controls = draft.controls;
    p.pages = draft.pages;
    p.edge = draft.edge;
    p.edge_effect = draft.edge_effect;
    p.edge_speed = draft.edge_speed;
    p.panel = draft.panel;
    p.color = draft.color.or(p.color);
    p.assistant |= draft.assistant;
    let name = p.name.clone();
    store.save_profile(p).map_err(|e| e.to_string())?;
    store.settings.drafts.retain(|d| d != id);
    store.save_settings().map_err(|e| e.to_string())?;
    store.delete_profile(id).map_err(|e| e.to_string())?;
    Ok(name)
}

/// What to show when `exe` comes to the front: its own profile (taking over, `Some(exe)`), or
/// the home profile again when an app's profile was showing and this app has none (`None`).
/// Apps without a profile never switch anything; nothing switches while pinned or auto-switch is
/// off. None = stay.
fn switch_target(store: &Store, hub: usize, on: &OnHub, exe: &str, title: &str) -> Option<(String, Option<String>)> {
    if !store.settings.auto_switch || store.settings.pinned {
        return None;
    }
    match profile_for_app(store, hub, exe, title) {
        Some(id) => Some((id, Some(exe.to_string()))),
        None => on.home.clone().filter(|h| Some(h) != on.active.as_ref() && store.profiles.contains_key(h)).map(|h| (h, None)),
    }
}

/// The start of a picture's turn on the pace's own beat, not from the moment the engine woke: a few ms late
/// each time added up (the dial's scene 19 a second for 20). After a longer stop the beat starts again.
fn on_beat(last: Instant, every: Duration, now: Instant) -> Instant {
    let beat = last + every;
    if now < beat + every { beat } else { now }
}

/// The pictures the user gave these controls.
fn pictures_of(profile: &Profile, controls: &[String]) -> Vec<String> {
    controls.iter().filter_map(|c| profile.controls.get(c)?.look.image.clone()).collect()
}

/// The frame of an animation that shows at `now`, from the one showing (`frame`, until `ends`):
/// frames follow the GIF's own clock, so the ones that were due while drawing and sending took
/// longer are skipped and the animation keeps the pace the window shows. After a long stall
/// (sleep, a busy PC) it goes on from `now`.
fn next_frame(delays: &[Duration], (mut frame, mut ends): (usize, Instant), now: Instant) -> (usize, Instant) {
    for _ in 0..delays.len() {
        if now < ends {
            return (frame, ends);
        }
        frame = (frame + 1) % delays.len();
        ends += delays[frame];
    }
    if now < ends { (frame, ends) } else { (frame, now + delays[frame]) }
}

/// The key panel and the dial get their pictures from threads of their own (2026-10-14: drawn
/// and sent one after the other on the engine thread, both stayed at 10.6 a second on the
/// busiest deck, the engine 77 % busy). A picture is whole, so only the newest waiting one is sent;
/// a module handed back takes nothing (`Module::send_all` after `release` does nothing).
#[derive(Clone, Copy)]
enum Screen {
    Keys,
    Dial,
}

type Picture = (String, Arc<mh_device::Module>, Vec<report::Report>);

struct PictureSender {
    slot: Arc<(Mutex<Option<Picture>>, std::sync::Condvar)>,
    /// A picture waits or is going out now.
    busy: Arc<std::sync::atomic::AtomicBool>,
}

impl PictureSender {
    fn send(&self, id: String, module: Arc<mh_device::Module>, reports: Vec<report::Report>) {
        let (lock, wake) = &*self.slot;
        self.busy.store(true, std::sync::atomic::Ordering::SeqCst);
        *lock.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, module, reports));
        wake.notify_one();
    }

    /// A picture waits to go out (the one going out now does not count): the next may be drawn
    /// while one goes out, never while another waits (a waiting one replaced would never be seen,
    /// and the keys sent one by one are cut against the picture before).
    fn waiting(&self) -> bool {
        self.slot.0.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }
}

/// Pictures sent and the time they took, per screen: (count, microseconds), read by `Perf`.
static PICTURES_SENT: [(std::sync::atomic::AtomicU64, std::sync::atomic::AtomicU64); 2] =
    [(std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)), (std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0))];
/// Bytes of the pictures sent, per screen as above: the log names a picture's size, which decides
/// its send time once the deck's ~2 MB a second is reached (2026-10-30, Tokyo Rain on the Mac).
static PICTURES_BYTES: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];

/// Key panel pictures sent since start (the Living deck panel's live rate, `deck_rate`).
static KEYS_SENT_TOTAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Key panel pictures sent by keys module (group) since the last `Perf` note: with two keys modules
/// the log says each one's rate, so a user with two can tell whether the base keeps up.
static KEYS_SENT_BY_MODULE: [std::sync::atomic::AtomicU64; api::DECK_MODULES] = [const { std::sync::atomic::AtomicU64::new(0) }; api::DECK_MODULES];

/// Where the key panel's frames spend their time since the window last asked ([`frame_cost`]):
/// the frame cost debugger in the Living deck panel (owner, 2026-10-27: the ms each effect or
/// layer adds and what the heavy work is made of; his "ok" to the sketch the same night).
#[derive(Default)]
struct FrameCost {
    frames: u32,
    /// Each layer's time by kind, in the engine's drawing order (the halo last).
    layers: Vec<(String, Duration)>,
    /// Painting the panel: the keys' tiles and the layers' drawing.
    paint: Duration,
    /// After painting: finding the keys that changed, their JPEGs, the window's copy.
    encode: Duration,
    /// Pictures sent to the deck and the time they took on the USB thread.
    sent: u32,
    send: Duration,
}

static FRAME_COST: Mutex<Option<FrameCost>> = Mutex::new(None);

fn frame_cost_note(layers: Vec<(String, Duration)>, paint: Duration, encode: Duration) {
    let mut c = FRAME_COST.lock().unwrap_or_else(|e| e.into_inner());
    let c = c.get_or_insert_with(FrameCost::default);
    c.frames += 1;
    c.paint += paint;
    c.encode += encode;
    for (kind, d) in layers {
        match c.layers.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, t)) => *t += d,
            None => c.layers.push((kind, d)),
        }
    }
}

fn frame_cost_sent(d: Duration) {
    let mut c = FRAME_COST.lock().unwrap_or_else(|e| e.into_inner());
    let c = c.get_or_insert_with(FrameCost::default);
    c.sent += 1;
    c.send += d;
}

/// The key panel's frame cost since the last call, in ms a frame: each layer (its step and
/// drawing, the GPU's upload and read-back), the layers together, the keys' own painting (the
/// panel's painting less the layers), the JPEGs, and the USB send of one picture (on its own
/// thread, so it costs the frame rate rather than the engine's time). Zeros when nothing was drawn.
pub fn frame_cost() -> serde_json::Value {
    let c = FRAME_COST.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
    let per = |d: Duration| if c.frames == 0 { 0.0 } else { d.as_secs_f64() * 1000.0 / c.frames as f64 };
    let layers: Vec<serde_json::Value> = c.layers.iter().map(|(k, d)| serde_json::json!({ "kind": k, "ms": per(*d) })).collect();
    let layers_ms: f64 = c.layers.iter().map(|(_, d)| per(*d)).sum();
    let keys_ms = (per(c.paint) - layers_ms).max(0.0);
    serde_json::json!({
        "frames": c.frames,
        "layers": layers,
        "layersMs": layers_ms,
        "keysMs": keys_ms,
        "encodeMs": per(c.encode),
        "sendMs": if c.sent == 0 { 0.0 } else { c.send.as_secs_f64() * 1000.0 / c.sent as f64 },
    })
}

/// The key screen's pictures a second and HubDeck's CPU (% of one core) since the last call
/// (owner, 2026-10-26). The first call gives zeros; the window asks once a second.
pub fn deck_rate() -> (f32, Option<f32>) {
    static LAST: Mutex<Option<(Instant, u64, Option<u64>)>> = Mutex::new(None);
    let now = Instant::now();
    let sent = KEYS_SENT_TOTAL.load(std::sync::atomic::Ordering::Relaxed);
    let cpu = process_cpu_100ns();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let rate = match *last {
        Some((at, n, c)) if now > at => {
            let secs = now.duration_since(at).as_secs_f64();
            let fps = (sent.saturating_sub(n)) as f64 / secs;
            let cpu = match (c, cpu) {
                (Some(a), Some(b)) => Some(((b.saturating_sub(a)) as f64 / 1e7 / secs * 100.0) as f32),
                _ => None,
            };
            (fps as f32, cpu)
        }
        _ => (0.0, None),
    };
    *last = Some((now, sent, cpu));
    rate
}

/// This process's CPU time so far, in 100 ns (Windows); None elsewhere.
#[cfg(windows)]
fn process_cpu_100ns() -> Option<u64> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let (mut a, mut b, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: the current process's pseudo handle and four valid out-pointers.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut kernel, &mut user) }.ok()?;
    let ticks = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    Some(ticks(kernel) + ticks(user))
}

#[cfg(not(windows))]
fn process_cpu_100ns() -> Option<u64> {
    None
}

fn picture_failed() -> &'static Mutex<HashSet<String>> {
    static FAILED: std::sync::OnceLock<Mutex<HashSet<String>>> = std::sync::OnceLock::new();
    FAILED.get_or_init(Default::default)
}

/// A send that failed, in the log once in five seconds a module: one pulled off the deck fails twenty times a second
/// until its reader notices, and a crash report was nothing but those lines (2026-12-20).
fn send_failed(what: &str, id: &str, module: &mh_device::Module, error: &mh_device::Error) {
    let part = if what == "leds" { "leds" } else { "picture" };
    insights::note_fault(&format!("{}.{part}.{}", module.kind().name(), error.code()));
    static SAID: Mutex<BTreeMap<String, (Option<Instant>, u32)>> = Mutex::new(BTreeMap::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    let (at, more) = said.entry(format!("{what} {id}")).or_default();
    if at.is_some_and(|at| at.elapsed() < Duration::from_secs(5)) {
        *more += 1;
        return;
    }
    let before = if *more > 0 { format!(" ({more} more like it before)") } else { String::new() };
    log::warn!("{what} {id}: {error}{before}");
    (*at, *more) = (Some(Instant::now()), 0);
}

/// Modules whose last picture failed (drawn and sent again).
fn picture_failures() -> Vec<String> {
    picture_failed().lock().unwrap_or_else(|e| e.into_inner()).drain().collect()
}

/// Clockwise degrees to turn a module's image so it reads upright on the desk: undo the module's own
/// rotation in its slot (the user's arrangement, else the table's) and the turn of the hub it sits on
/// (the same rule the settings window uses).
pub(crate) fn content_rotation(m: &crate::deck::ModuleInfo, user: &BTreeMap<String, crate::placements::Placement>, table: &HashMap<String, i32>) -> i32 {
    let rotation = m.slot.as_deref().map(|s| format!("{}@{s}", m.kind)).and_then(|key| user.get(&key).map(|p| p.rotation as i32).or_else(|| table.get(&key).copied())).unwrap_or(0);
    (-(rotation + m.turn)).rem_euclid(360)
}

/// A test copy draws its virtual keys and dial for the window's mirror and sends them nowhere, so
/// the window can be measured with the deck's pictures coming in (owner's pick 2a, 2026-10-16:
/// the window as a stage of the release gate, on the test copy).
fn mirror_only() -> bool {
    crate::automation::get().is_some()
}

/// What ran on a test copy since a walk last asked (`GET /api/test/ran`).
static RAN: Mutex<Vec<serde_json::Value>> = Mutex::new(Vec::new());

/// Senders made so far, by screen and group (a second keys module or dial is group 1).
static SENDERS: [[std::sync::OnceLock<PictureSender>; api::DECK_MODULES]; 2] = [const { [const { std::sync::OnceLock::new() }; api::DECK_MODULES] }; 2];

/// Pictures for one module go through a sender of its own: two keys modules shared one slot, so the
/// picture of one replaced the other's waiting one and a module lost frames (found 2026-11-02, from
/// the code, while giving a second keys module keys of its own).
fn picture_sender(screen: Screen, group: usize) -> &'static PictureSender {
    let i = screen as usize;
    let group = group.min(api::DECK_MODULES - 1);
    SENDERS[i][group].get_or_init(|| {
        let slot: Arc<(Mutex<Option<Picture>>, std::sync::Condvar)> = Arc::new((Mutex::new(None), std::sync::Condvar::new()));
        let mine = slot.clone();
        let busy = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let busy_flag = busy.clone();
        let name = match (i, group) {
            (0, 0) => "keys pictures".to_string(),
            (0, g) => format!("keys {} pictures", g + 1),
            (_, 0) => "dial pictures".to_string(),
            (_, g) => format!("dial {} pictures", g + 1),
        };
        let thread_name = name.clone();
        let spawned = std::thread::Builder::new().name(name.clone()).spawn(move || {
            finetimer::ahead();
            let (lock, wake) = &*mine;
            loop {
                let next = {
                    let mut waiting = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while waiting.is_none() {
                        waiting = wake.wait(waiting).unwrap_or_else(|e| e.into_inner());
                    }
                    waiting.take()
                };
                let Some((id, module, reports)) = next else { continue };
                let started = Instant::now();
                // Settings > Diagnostics tests this module now: its test pictures stay
                let result = if crate::module_check::held(&id) { Err(None) } else { module.send_all(&reports).map_err(Some) };
                match result {
                    Ok(()) => {
                        let (n, us) = &PICTURES_SENT[i];
                        n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let bytes: usize = reports.iter().map(|r| if let report::Report::Output(b) = r { b.len() } else { 0 }).sum();
                        PICTURES_BYTES[i].fetch_add(bytes as u64, std::sync::atomic::Ordering::Relaxed);
                        if i == 0 {
                            KEYS_SENT_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            KEYS_SENT_BY_MODULE[group].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            frame_cost_sent(started.elapsed());
                        }
                        us.fetch_add(started.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                    }
                    Err(None) => {}
                    Err(Some(e)) => {
                        send_failed(&name, &id, &module, &e);
                        crate::module_check::note(&id, "picture failed", &e);
                        picture_failed().lock().unwrap_or_else(|e| e.into_inner()).insert(id);
                    }
                }
                // free again unless a newer picture came while this one went out
                let waiting = lock.lock().unwrap_or_else(|e| e.into_inner());
                if waiting.is_none() {
                    busy_flag.store(false, std::sync::atomic::Ordering::SeqCst);
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("{thread_name} thread: {e}");
        }
        PictureSender { slot, busy }
    })
}

/// A picture waits to go out to a module of `screen` whose group is one `of` those asked about (see [`PictureSender::waiting`]).
fn pictures_waiting(screen: Screen, of: impl Fn(usize) -> bool) -> bool {
    SENDERS[screen as usize].iter().enumerate().filter(|(group, _)| of(*group)).filter_map(|(_, s)| s.get()).any(PictureSender::waiting)
}

/// What the deck really got while things moved: pictures of the key panel and the dial, LED
/// batches and how busy the engine thread was, written to the log every 10 s (owner, 2026-10-14:
/// a stress test of what slows it down). Quiet while nothing moves.
struct Perf {
    since: Instant,
    panel: u32,
    panel_time: Duration,
    /// Of `panel_time`: painting the panel (the keys' tiles and the living deck's layers); the
    /// rest is finding what changed and making the JPEGs (session 33, for the CPU budget).
    paint_time: Duration,
    dial: u32,
    dial_time: Duration,
    leds: u32,
    busy: Duration,
    watch: slowlog::Watch,
    /// The JPEG quality of the last whole key panel (`pace.rs`).
    quality: u8,
}

impl Perf {
    fn new() -> Self {
        Self {
            since: Instant::now(),
            panel: 0,
            panel_time: Duration::ZERO,
            paint_time: Duration::ZERO,
            dial: 0,
            dial_time: Duration::ZERO,
            leds: 0,
            busy: Duration::ZERO,
            watch: slowlog::Watch::default(),
            quality: render::KEY_QUALITY,
        }
    }

    /// Every ten seconds: the log's line, and what to keep when a screen was slow ([`slowlog`]). `cpu`: the PC's, %.
    fn note(&mut self, cpu: Option<f32>) -> Option<serde_json::Value> {
        let secs = self.since.elapsed().as_secs_f32();
        if secs < 10.0 {
            return None;
        }
        calls::flush();
        let sent = |i: usize| {
            let (n, us) = &PICTURES_SENT[i];
            (n.swap(0, std::sync::atomic::Ordering::Relaxed), us.swap(0, std::sync::atomic::Ordering::Relaxed))
        };
        let (keys_sent, keys_us) = sent(0);
        let keys_kb = PICTURES_BYTES[0].swap(0, std::sync::atomic::Ordering::Relaxed) as f32 / 1024.0 / keys_sent.max(1) as f32;
        PICTURES_BYTES[1].store(0, std::sync::atomic::Ordering::Relaxed);
        let (dial_sent, dial_us) = sent(1);
        let by_module: Vec<u64> = KEYS_SENT_BY_MODULE.iter().map(|n| n.swap(0, std::sync::atomic::Ordering::Relaxed)).collect();
        let by_module = if by_module.iter().skip(1).any(|n| *n > 0) {
            // as many as one hub has places for, and more only when they send
            let shown = by_module.iter().rposition(|n| *n > 0).map_or(0, |i| i + 1).max(api::SAME_KIND_MODULES);
            format!(" (by keys module: {})", by_module.iter().take(shown).map(|n| format!("{:.1}/s", *n as f32 / secs)).collect::<Vec<_>>().join(", "))
        } else {
            String::new()
        };
        let ms = |d: Duration, n: u32| if n == 0 { 0.0 } else { d.as_secs_f32() * 1000.0 / n as f32 };
        let send_ms = |us: u64, n: u64| if n == 0 { 0.0 } else { us as f32 / 1000.0 / n as f32 };
        let rates = [
            slowlog::Rate { drawn: self.panel as f32 / secs, draw_ms: ms(self.panel_time, self.panel), send_ms: send_ms(keys_us, keys_sent) },
            slowlog::Rate { drawn: self.dial as f32 / secs, draw_ms: ms(self.dial_time, self.dial), send_ms: send_ms(dial_us, dial_sent) },
        ];
        let slow = self.watch.end(rates, cpu);
        if self.panel + self.dial >= 30 {
            log::info!(
                "deck: keys {:.1}/s sent of {:.1} drawn ({:.1} ms to draw, of it {:.1} painting; {:.1} to send, {:.0} KB each at {}){by_module}, dial {:.1}/s of {:.1} ({:.1} ms, {:.1}), LEDs {:.1}/s, engine busy {:.0} %",
                keys_sent as f32 / secs,
                self.panel as f32 / secs,
                ms(self.panel_time, self.panel),
                ms(self.paint_time, self.panel),
                send_ms(keys_us, keys_sent),
                keys_kb,
                self.quality,
                dial_sent as f32 / secs,
                self.dial as f32 / secs,
                ms(self.dial_time, self.dial),
                send_ms(dial_us, dial_sent),
                self.leds as f32 / secs,
                self.busy.as_secs_f32() * 100.0 / secs
            );
        }
        *self = Self { watch: std::mem::take(&mut self.watch), ..Self::new() };
        slow
    }
}

/// The knobs', faders' and base's LED reports go out on a thread of their own (2026-10-14: HubDeck's
/// rainbow, sent every 100 ms on the engine thread, held the key panel back: 9 pictures a second
/// on the Fun page instead of 15). In order, nothing dropped: each batch is the change from the one
/// before. Those modules are not the keys or the dial, so their reports go alongside the pictures.
struct LedSender {
    tx: crossbeam_channel::Sender<(String, Arc<mh_device::Module>, Vec<report::Report>)>,
    failed: Arc<Mutex<HashSet<String>>>,
    /// Batches given and not sent yet, by module: lights to the music wait instead of queueing,
    /// so the deck never shows a beat from the past (owner, 2026-10-19); by module, or the knobs always found the edge's batch waiting and never changed
    /// (owner).
    pending: Arc<Mutex<HashMap<String, usize>>>,
}

impl LedSender {
    fn send(&self, batch: (String, Arc<mh_device::Module>, Vec<report::Report>)) {
        let id = batch.0.clone();
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()).entry(id.clone()).or_default() += 1;
        if self.tx.send(batch).is_err() {
            done_with(&self.pending, &id);
        }
    }

    /// A batch of this module is still going out.
    fn busy(&self, id: &str) -> bool {
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).get(id).is_some_and(|n| *n > 0)
    }
}

fn done_with(pending: &Mutex<HashMap<String, usize>>, id: &str) {
    if let Some(n) = pending.lock().unwrap_or_else(|e| e.into_inner()).get_mut(id) {
        *n = n.saturating_sub(1);
    }
}

fn led_sender() -> &'static LedSender {
    static SENDER: std::sync::OnceLock<LedSender> = std::sync::OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = crossbeam_channel::unbounded::<(String, Arc<mh_device::Module>, Vec<report::Report>)>();
        let failed = Arc::new(Mutex::new(HashSet::new()));
        let failures = failed.clone();
        let pending: Arc<Mutex<HashMap<String, usize>>> = Arc::new(Mutex::new(HashMap::new()));
        let left = pending.clone();
        let spawned = std::thread::Builder::new().name("leds".into()).spawn(move || {
            finetimer::ahead();
            // how fast the LEDs really go out, every 10 s while they change (the engine counts
            // what it gives, not what the deck took)
            let (mut since, mut sent, mut busy) = (Instant::now(), 0u32, Duration::ZERO);
            for (id, module, reports) in rx {
                let started = Instant::now();
                // Settings > Diagnostics tests this module now: its test colours stay (the engine
                // sends everything again when the test ends)
                if crate::module_check::held(&id) {
                    done_with(&left, &id);
                    continue;
                }
                if let Err(e) = module.send_all(&reports) {
                    send_failed("leds", &id, &module, &e);
                    crate::module_check::note(&id, "lights failed", &e);
                    failures.lock().unwrap_or_else(|e| e.into_inner()).insert(id.clone());
                }
                busy += started.elapsed();
                sent += 1;
                done_with(&left, &id);
                if since.elapsed() >= Duration::from_secs(10) {
                    log::info!("leds: {:.1}/s sent, {:.1} ms each", sent as f32 / since.elapsed().as_secs_f32(), busy.as_secs_f32() * 1000.0 / sent.max(1) as f32);
                    (since, sent, busy) = (Instant::now(), 0, Duration::ZERO);
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("LED thread: {e}");
        }
        LedSender { tx, failed, pending }
    })
}

/// Modules whose LED reports failed since the last look.
fn led_failures() -> Vec<String> {
    led_sender().failed.lock().unwrap_or_else(|e| e.into_inner()).drain().collect()
}

/// When each step of a multi-action runs: every delay counts from the step before it.
fn schedule_steps(start: Instant, params: &serde_json::Value) -> Vec<(Instant, Binding, String)> {
    schedule_steps_list(start, actions::steps(params))
}

/// The steps of a toggle's first press as bindings (their state tells which side is on).
/// The two icons of an audio key with a second device ("Switch with"): its own icon for the first
/// device (headphones when it has none) and a speaker for the second, as the Audio Switcher
/// plugin draws them (owner, 2026-11-02).
fn audio_pair(binding: &Binding) -> Option<(String, String)> {
    let p = &binding.params;
    let both = binding.action == "core.audioDevice" && !actions::param_str(p, "device").trim().is_empty() && !actions::param_str(p, "with").trim().is_empty();
    both.then(|| {
        let input = actions::param_str(p, "kind") == "input";
        let first = binding.look.icon.clone().filter(|i| render::icon_svg(i).is_some()).unwrap_or_else(|| if input { "mic" } else { "headphones" }.into());
        let second = match (input, first.as_str()) {
            (true, _) => "mic",
            (false, "volume-2") => "headphones",
            _ => "volume-2",
        };
        (first, second.to_string())
    })
}

fn toggle_first(binding: &Binding) -> Vec<Binding> {
    actions::steps_at(&binding.params, "first").into_iter().map(|s| Binding { action: s.action, params: s.params, look: Look::default(), accel: false, look_on: None, swap_turns: false }).collect()
}

/// A toggle's side is kept per profile: the same key on two profiles is two toggles.
fn toggle_key(profile: Option<&str>, control: &str) -> String {
    format!("{}/{control}", profile.unwrap_or(""))
}

/// On when every first step with a readable state is on; nothing readable: the remembered side.
fn toggle_side(read: &[bool], remembered: Option<bool>) -> bool {
    if read.is_empty() { remembered.unwrap_or(false) } else { read.iter().all(|on| *on) }
}

const TOGGLES_FILE: &str = "toggles.json";

fn load_toggles(data_dir: &Path) -> HashMap<String, bool> {
    std::fs::read(data_dir.join(TOGGLES_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Written on a press of a toggle (a few bytes, not on a timer).
fn save_toggles(data_dir: &Path, toggles: &HashMap<String, bool>) {
    if let Ok(json) = serde_json::to_vec_pretty(toggles)
        && let Err(e) = profile::write_atomic(&data_dir.join(TOGGLES_FILE), &json)
    {
        log::warn!("{TOGGLES_FILE}: {e}");
    }
}

fn schedule_steps_list(start: Instant, steps: Vec<actions::Step>) -> Vec<(Instant, Binding, String)> {
    let mut due = start;
    steps
        .into_iter()
        .map(|step| {
            due += Duration::from_millis(step.delay);
            (due, Binding { action: step.action, params: step.params, look: Look::default(), accel: false, look_on: None, swap_turns: false }, step.when)
        })
        .collect()
}

/// Reports that turn the LEDs of a module from `old` (what was sent last; None = its own rainbow)
/// into `new`: changed colors first, then effects (one for the whole module when they are all the
/// same), then the module's effect speed.
fn leds_reports(kind: mh_protocol::ModuleKind, new: &leds::Lights, old: Option<&leds::Lights>) -> Vec<mh_protocol::report::Report> {
    let mut out = Vec::new();
    let base = kind == mh_protocol::ModuleKind::Base;
    let target = |i: usize| if base { LedTarget::All } else { LedTarget::Index(i as u8) };
    let changed = |i: usize, led: &leds::Led| old.and_then(|o| o.leds.get(i)).map(|l| l.rgb) != Some(led.rgb);
    // every LED of the module in one color (lights to the music, a style): one report for all of
    // them, not one each (2026-10-19: 5 faders and 3 knobs to the music took 19.5 % of a core)
    let one_color = new.leds.first().filter(|first| new.leds.len() > 1 && new.leds.iter().all(|l| l.rgb == first.rgb));
    if let (false, Some(first)) = (base, one_color) {
        if new.leds.iter().enumerate().any(|(i, l)| changed(i, l)) {
            out.extend(report::led_color(kind, LedTarget::All, first.rgb, false));
        }
    } else {
        for (i, led) in new.leds.iter().enumerate() {
            if changed(i, led) {
                out.extend(report::led_color(kind, target(i), led.rgb, false));
            }
        }
    }
    let modes_changed = old.is_none_or(|o| o.leds.iter().map(|l| l.mode).ne(new.leds.iter().map(|l| l.mode)));
    if modes_changed && let Some(first) = new.leds.first() {
        if base || new.leds.iter().all(|l| l.mode == first.mode) {
            out.extend(report::led_mode(kind, LedTarget::All, first.mode, false));
        } else {
            for (i, led) in new.leds.iter().enumerate() {
                out.extend(report::led_mode(kind, target(i), led.mode, false));
            }
        }
    }
    if let Some(speed) = new.speed
        && old.is_none_or(|o| o.speed != Some(speed))
    {
        out.extend(report::led_speed(kind, speed));
    }
    out
}

/// What a clock or timer control shows.
#[derive(Debug, Default)]
struct LiveFace {
    main: String,
    /// The date under a clock, the label under a timer.
    second: Option<String>,
    /// A timer's time left, 0..=1.
    ring: Option<f32>,
    /// A timer that ran out.
    done: bool,
}

/// How often clocks and timers on keys and the dial are looked at.
const LIVE_EVERY: Duration = Duration::from_millis(250);

/// Local time as the panel clock shows it.
/// The color the tour points with on the hardware.
const HIGHLIGHT: &str = "#ffffff";

/// Is `input` (a control as the deck reports it, maybe on a page) the highlighted `control`?
fn highlight_matches(control: &str, input: &str) -> bool {
    input == control || input.rsplit('/').next() == Some(control)
}

fn clock_now() -> String {
    when::clock(chrono::Local::now().naive_local())
}

/// `kind@slot` -> rotation, from the generated table.
fn parse_slot_table() -> HashMap<String, i32> {
    let value: serde_json::Value = serde_json::from_str(SLOT_TABLE_JSON).unwrap_or_default();
    value.as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.get("rotation")?.as_i64()? as i32))).collect()).unwrap_or_default()
}

struct Worker {
    app: AppHandle,
    deck: Deck,
    shared: Arc<Mutex<Shared>>,
    executor: Executor,
    renderer: Renderer,
    /// Last SVG sent per screen, so unchanged keys are not re-sent.
    sent: HashMap<String, String>,
    feedback: Option<(Feedback, Instant)>,
    slot_table: HashMap<String, i32>,
    /// Every dial is to be drawn.
    dial_dirty: bool,
    /// What moves on each hub, by its number; one with one hub.
    scenes: Vec<scenes::Scene>,
    seats: Arc<hubs::Seats>,
    rule: scenes::Rule,
    /// The hub used last: what a control says of itself is said there.
    touched: usize,
    /// The hub that is drawn now ([`Worker::draw_with`]).
    drawn_for: usize,
    gestures: Gestures,
    /// Keys that show their hold or double press now (`stacked.rs`).
    stacked: stacked::Stacked,
    /// Controls held down whose binding hears the release, by the module's own name (`keys.3`): the control's
    /// id on its page and the binding.
    held: Held<(String, Binding)>,
    /// Steps of running multi-actions, in the order they are due, with their condition.
    scheduled: VecDeque<(Instant, Binding, String)>,
    /// Last value per control (0..=1): fader positions, volumes set by knobs. Drives level LEDs.
    levels: HashMap<String, f32>,
    /// What each module's LEDs were last set to (None = rainbow), so only changes are sent.
    leds_sent: HashMap<String, Option<leds::Lights>>,
    /// Effects set by the "Lighting effect" action per hub and module kind (`knobs`, `faders`, `base`),
    /// until the hub's profile changes.
    lighting: HashMap<(usize, &'static str), leds::Override>,
    /// Current mode index of each control bound to the modes action.
    modes: HashMap<String, usize>,
    /// The look the dial gallery shows (`gallery::at`).
    gallery: i64,
    /// The base edge lights up for a `notify` until then.
    notify_until: Option<Instant>,
    /// The app of the call that is on (it records the microphone), and when that was last looked at.
    in_call: Option<String>,
    call_checked: Instant,
    /// HubDeck draws a rainbow now: the LEDs get the next color every `RAINBOW_STEP`.
    rainbow_running: bool,
    rainbow_last: Instant,
    /// A light follows the music now (`beat.rs`): the LEDs are set every [`MUSIC_STEP`].
    music_running: bool,
    /// When each module last got a music brightness.
    music_sent: HashMap<String, Instant>,
    /// The LEDs of each module as set before the music's brightness (to tell a new color from a
    /// new brightness).
    leds_shown: HashMap<String, Option<leds::Lights>>,
    /// When each control was last turned, for acceleration.
    last_turn: HashMap<String, Instant>,
    /// Animated pictures on screen: name -> (frame shown, when the next one is due).
    frames: HashMap<String, (usize, Instant)>,
    /// The time the panel clock shows, so it redraws once a minute.
    clock_shown: String,
    /// The half second a clock on the dial was drawn for: its colon beats.
    clock_beat: bool,
    /// The look of the control whose value the dial shows ([`Feedback`]): its icon and its colour.
    feedback_look: Option<Look>,
    /// What moves on the dial's steel face.
    turning: turning::Turning,
    /// Countdown timers per profile and control (`keys.3`, `dial`; gestures of a key share its
    /// timer): the same key on another profile is another timer.
    timers: HashMap<(String, String), timer::Timer>,
    /// A clock's view, hours and stopwatch on a control (its gestures), by control.
    clocks: HashMap<String, timer::ClockState>,
    /// A pomodoro's phase and rounds, by control.
    pomodoros: HashMap<String, timer::Pomodoro>,
    /// What a weather scene shows (the hours ahead, the days), by control.
    weather_view: HashMap<String, render::WeatherView>,
    /// Mochi, the dial pet (one per computer, remembered in pet.json).
    pet: pet::Pet,
    /// How it is drawn, from what it showed last.
    mochi: mochi::Stage,
    /// The frames it was asked for: one that is not of its loop is a new picture each time.
    mochi_frames: u64,
    /// Sees the user come back after a break.
    away: pet::Break,
    /// When Mochi was last drawn while resting.
    pet_frame: Instant,
    /// When Mochi's next resting frame is due (the engine wakes for it); None without Mochi.
    pet_next: Option<Instant>,
    /// The open windows or the copied things over all the keys of the hub that asked for them (`sheet.rs`), and what became of
    /// the window picked last.
    sheet: Option<sheet::Sheet>,
    sheet_hub: usize,
    sheet_answer: Option<sheet::Answer>,
    /// The desk while a question or the screensaver has the keys.
    sheet_later: Option<sheet::Sheet>,
    /// The other half of the screen, offered on the dial, and what became of the window put somewhere last (`arrange.rs`).
    beside: Option<arrange::Beside>,
    placed: Option<sheet::Answer>,
    /// What became of the last thing pasted from the clipboard's sheet.
    pasted: Option<sheet::Answer>,
    /// The desks on the keys (`desks.rs`).
    desks: desks::Desks,
    /// How much is set of what the dial turns (`rest.rs`).
    rest: rest::Rest,
    /// What plays now comes from a music program.
    now_music: bool,
    /// A test copy plays a walk's songs (`Msg::TestSong`).
    walk_songs: bool,
    /// The programs the knobs caught, and when it was last seen whether any may.
    catch: catch::Catch,
    catch_checked: Instant,
    /// Something done once, repeated by the dial.
    crank: Option<crank::Crank>,
    /// The songs that played, the key held down that has the dial, and the break of "Someone's here".
    songs: songs::Songs,
    held_key: Option<grip_deck::Held>,
    hush: hush::Hush,
    /// The key that is mostly pressed next.
    next: next::Next,
    /// The parts of windows on the keys to be seen now (`cutout.rs`), how each keys module lies, and when one of them
    /// stopped and the edge says so.
    cuts: Option<cutout::Cuts>,
    cuts_sideways: [bool; api::DECK_MODULES],
    cut_stopped: Option<Instant>,
    /// The cut-outs that tell when they stop, on every page and profile.
    cuts_told: Option<cutout::Cuts>,
    clips_checked: Instant,
    /// When the icons of the open windows were read ahead.
    windows_warmed: Option<Instant>,
    /// What has the dial for now (`moments.rs`).
    moments: moments_deck::Desk,
    begun: Instant,
    /// Who waits for the user: the edge says it for a while.
    asking: leds::Asking,
    /// A game is in front.
    game_front: bool,
    /// Mochi's resting frames as sent, by [`mochi::Plan::rest`] and the dial's turn: its rest is a loop
    /// (`mochi::LOOP`), so after one round the dial only sends (at most `PET_FRAMES_KEPT`).
    pet_jpegs: HashMap<(u64, i32), Vec<u8>>,
    /// When the dial's picture last went to the window ([`DIAL_MIRROR_EVERY`]).
    dial_mirror_at: Instant,
    /// When the key panel's picture last went to the window.
    keys_mirror_at: Instant,
    /// A newer dial picture waits for the window ([`Worker::send_mirrors`]).
    dial_mirror_due: bool,
    /// The dials (their modules) with a picture the window has not got yet.
    dials_mirrored: Vec<String>,
    /// A newer key panel picture waits for the window.
    keys_mirror_due: bool,
    /// That picture before its JPEG: made only when it goes (the deck draws more than the window
    /// takes), with its profile, page, module and the keys' windows in it.
    #[allow(clippy::type_complexity)]
    keys_mirror_pixmap: Option<(resvg::tiny_skia::Pixmap, Option<String>, Option<String>, String, Vec<[f32; 4]>)>,
    /// Only animations move on the keys (GIFs, the screensaver), which the window plays itself:
    /// the key panel goes to it once a second, for what else changes (clocks, values).
    keys_mirror_slow: bool,
    /// The screensaver the window was last told about (effect, color).
    saver_published: Option<(String, String, bool)>,
    /// The metric a system monitor was turned to, by control.
    monitor_pick: HashMap<String, monitor::Metric>,
    /// The texts of the clocks and timers on screen, so they redraw only when one changes.
    live_sig: String,
    /// When to look at the clocks and timers again; `live_dirty` = now (a timer was pressed).
    live_next: Instant,
    live_dirty: bool,
    /// On/off state of stateful keys (`mic`, `volume:system`, `volume:app:spotify.exe`).
    states: HashMap<String, bool>,
    last_state_check: Instant,
    /// Title, artist, playing; the cover lives in `images` under `cover`.
    now_playing: Option<(String, String, bool)>,
    /// Where in the song and when that was read; the share drawn on the dial last (per mille).
    progress: Option<(f32, f32, bool, Instant)>,
    progress_drawn: Option<u16>,
    /// Scrubbing with the dial: where the song should go and when the dial last turned; the player
    /// is told once the turning pauses, and its own readings wait until then.
    seek_to: Option<(f32, Instant)>,
    seek_sent: Option<Instant>,
    /// The last two minutes of system load, oldest first.
    samples: VecDeque<monitor::Sample>,
    /// The kinds attached at the last change, for [`slowlog`].
    kinds_seen: Vec<&'static str>,
    /// On/off states reported by integrations (`obs:record`, `obs:mute:Mic/Aux`...).
    integration: HashMap<String, bool>,
    /// Values reported by integrations (`obs:scene` = the live scene).
    values: HashMap<String, String>,
    /// Titles, pictures and states set by plugins and the local API, per control id.
    plugin_looks: HashMap<String, PluginLook>,
    /// Claude Code sessions reported by the hooks.
    fleet: agents::Fleet,
    /// When the fleet keys last blinked, and when stale sessions were last dropped.
    fleet_pulse: Instant,
    /// The next effect a "Screensaver: Next" key shows.
    saver_next: usize,
    /// What the deck really gets while things move, noted in the log every 10 s.
    perf: Perf,
    fleet_sweep: Instant,
    /// When the sessions' own programs were last looked for.
    fleet_alive: Instant,
    /// LED colors set by plugins and the local API: `knobs.1`, `faders.0`, `base`.
    plugin_leds: HashMap<String, (Rgb, String)>,
    /// A picture for the whole key panel set by a plugin or the API (data URI).
    plugin_panel: Option<(String, String)>,
    /// The hubs a call took, each with the profile it had and the call's.
    before_call: Vec<(usize, String, String)>,
    /// Toggles that ran their first steps last (the next press runs the second), by
    /// `profile/control`; kept in `toggles.json` so a toggle shows the same side after a restart.
    toggles: HashMap<String, bool>,
    /// Game mode: the deck belongs to the arcade.
    arcade: Option<games::Arcade>,
    /// Fingerprint of the profiles folder, to notice changes from another PC.
    profiles_stamp: Option<u64>,
    /// How many times in a row a profile's file could not be read.
    profiles_retry: u8,
    last_folder_check: Instant,
    data_dir: std::path::PathBuf,
    /// Screens and LEDs are off (idle or locked).
    blanked: bool,
    /// The session is locked (from the system, not from the app in front).
    locked: bool,
    last_deck_input: Instant,
    /// The backlight last sent to each keys and dial module, by module id (a module that left is
    /// forgotten, so it gets it again when it comes back).
    backlight_sent: HashMap<String, u8>,
    last_blank_check: Instant,
    /// The tour's highlight as last drawn: the control and whether it is lit now.
    highlight_shown: Option<(String, bool)>,
    /// A key just pressed (index, since when): its frame shows the press arrived.
    press_flash: Option<(usize, Instant)>,
    /// Its icon is on the way back up.
    press_springs: bool,
    /// The quality of each keys module's moving scene, by the module.
    pace: HashMap<String, pace::Pace>,
    /// The key panel's pixels as the deck has them now, per module: what changed goes out alone.
    sent_panels: HashMap<String, Vec<u8>>,
    /// The keys' drawings, by keys module.
    tiles: HashMap<String, render::Tiles>,
    /// Keys whose last press failed, by `profile|control id` without the gesture, and why.
    failed_keys: HashMap<String, String>,
    /// The programs that open now, and why something did not work.
    openings: opening::Openings,
    /// An empty key held down.
    keep: keep::Keep,
}

impl Worker {
    /// What was going on while the deck was slow: the PC, the scene, the screensaver, the window.
    fn around(&self, line: &mut serde_json::Value) {
        if let Some(s) = self.samples.back() {
            line["pc"] = serde_json::json!({"cpu": s.cpu.round(), "gpu": s.gpu.map(f32::round), "ram": s.ram.round()});
        }
        let s = self.lock();
        line["scene"] = serde_json::json!(s.on_hub(0).and_then(|p| s.shown_effects(p)).map(|fx| fx.stack().into_iter().map(|l| l.kind).collect::<Vec<_>>()));
        line["saver"] = serde_json::json!(self.saving());
        if self.several() {
            line["hubs"] = serde_json::json!(self.scenes.iter().map(|s| scenes::STEPS[s.step]).collect::<Vec<_>>());
        }
        line["window"] = serde_json::json!(!crate::tray::main_hidden());
    }

    /// How far apart hub `hub`'s dial pictures go: a game's pace, a scene's behind its face, or the usual one.
    fn dial_frame(&self, hub: usize) -> Duration {
        if self.arcade.is_some() {
            Duration::from_millis(33)
        } else if self.scenes[hub].dial_scene.is_some() || self.turning.moves() && (!self.several() || hub == self.touched) {
            self.scenes[hub].dial_every()
        } else {
            DIAL_FRAME
        }
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn run(mut self, rx: Receiver<Msg>) {
        volume::init_thread();
        installed::scan_ahead();
        canvas::warm_up(self.lock().worn_scenes());
        self.seat_hubs();
        let mut fine = finetimer::FineTimer::default();
        let mut busy_from: Option<Instant> = None;
        loop {
            if let Some(b) = busy_from.take() {
                let worked = b.elapsed();
                self.perf.busy += worked;
                self.rule.busy += worked;
            }
            let secs = self.perf.since.elapsed().as_secs_f32();
            if secs >= 10.0 {
                self.note_rates(secs);
            }
            if let Some(mut line) = self.perf.note(self.samples.back().map(|s| s.cpu)) {
                self.around(&mut line);
                slowlog::write(line);
            }
            let failed = picture_failures();
            if !failed.is_empty() {
                for id in &failed {
                    self.sent.remove(id);
                    self.sent_panels.remove(id);
                }
                self.redraw_keys();
                self.dial_dirty = true;
            }
            let tick = if self.arcade.is_some() { Duration::from_millis(25) } else { Duration::from_millis(40) };
            // wake for the next frame of an animation on screen, not up to a whole tick later
            let now = Instant::now();
            let wait = self.frames.values().map(|(_, ends)| ends.saturating_duration_since(now)).min().map_or(tick, |d| d.clamp(Duration::from_millis(10), tick));
            // a key frame that waits (the last one still going out, or too soon): wake when it may
            // go, not at the next tick; on the 40 ms grid a 36 ms send and the 50 ms gap meant a
            // frame every 80 ms, 12.5-14.5 a second (owner's pick, 2026-10-16: GIFs want 15)
            // lights to the music: the next step on time, not at the next tick
            let wait = if self.music_running { wait.min(MUSIC_STEP) } else { wait };
            // a frame that waits, or the living deck moving: wake when the next may go (on the
            // 40 ms tick a 41.7 ms pace ran at 17.5 a second, 2026-10-26)
            // (each hub at its own beat)
            let (mut wait, mut pacing) = (wait, false);
            for (h, scene) in self.scenes.iter().enumerate() {
                if scene.keys_waiting || scene.motion_was.0 || scene.canvas.as_ref().is_some_and(|c| c.busy()) && !scene.stands() {
                    pacing = true;
                    let gap = (scene.keys_moved + self.keys_every(h)).saturating_duration_since(now);
                    let poll = if self.keys_wait(h) { Duration::from_millis(4) } else { gap };
                    wait = wait.min(gap.max(poll)).max(Duration::from_millis(2));
                }
            }
            // Mochi's next frame on time, not at the next tick
            let mut wait = self.pet_next.map_or(wait, |at| wait.min(at.saturating_duration_since(now).max(Duration::from_millis(2))));
            for (h, scene) in self.scenes.iter().enumerate() {
                wait = scene.dial_scene_next.map_or(wait, |at| wait.min(at.saturating_duration_since(now).max(Duration::from_millis(2))));
                // a dial picture held back by DIAL_FRAME goes when it may, not at the next wake
                if self.dial_dirty || scene.dial_due {
                    wait = wait.min(self.dial_frame(h).saturating_sub(scene.last_dial.elapsed()).max(Duration::from_millis(2)));
                }
            }
            let any_dial_scene = self.scenes.iter().any(|s| s.dial_scene_next.is_some());
            fine.want(pacing || self.turning.moves() || any_dial_scene || self.pet_next.is_some() || !self.frames.is_empty() || self.music_running || self.arcade.is_some());
            let playing = self.arcade.is_some();
            // under a sheet nothing moves unless a window does: standing still is no fault there
            let scenes = !self.blanked && !playing && self.sheet.is_none() && !self.hush.on();
            let (keys_move, dial_moves) = (self.scenes.iter().any(|s| s.canvas.as_ref().is_some_and(|c| c.busy())), self.scenes.iter().any(|s| s.dial_scene.is_some()));
            self.perf.watch.moving(keys_move && scenes, dial_moves && scenes);
            let asked = Instant::now();
            let first = rx.recv_timeout(wait);
            if first.is_err() {
                self.perf.watch.waited(wait, asked.elapsed());
            }
            busy_from = Some(Instant::now());
            let first = match first {
                Ok(m) => Some(m),
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => None,
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return,
            };
            // take everything that queued up while the last batch ran (a dial image takes about
            // a quarter of a second over USB) and merge turns of the same control into one step,
            // so a fast spin never builds a backlog that replays old values
            let mut batch: Vec<Msg> = first.into_iter().chain(rx.try_iter()).collect();
            coalesce_turns(&mut batch);
            for msg in batch {
                match msg {
                    Msg::Input { control, event } => self.on_input(&control, event),
                    Msg::DeckChanged => {
                        if let Some(a) = self.arcade.as_mut() {
                            a.set_modules(self.deck.snapshot().modules.iter().map(|m| m.kind.to_string()).collect());
                        }
                        self.sent.clear();
                        self.sent_panels.clear(); // modules may have been re-attached with blank screens
                        self.leds_sent.clear();
                        // only modules that came back get their backlight again: each set is a feature
                        // report the keys and dial sometimes never answer on macOS (2026-10-14: a turn of
                        // the base resent it and the keys timed out)
                        let deck = self.deck.snapshot();
                        let modules = &deck.modules;
                        let present: HashSet<String> = modules.iter().map(|m| m.id.clone()).collect();
                        let kinds: Vec<&'static str> = modules.iter().map(|m| m.kind).collect();
                        for (kind, what) in self.kinds_seen.iter().filter(|k| !kinds.contains(k)).map(|k| (k, "off")).chain(kinds.iter().filter(|k| !self.kinds_seen.contains(k)).map(|k| (k, "on"))) {
                            slowlog::write(serde_json::json!({"module": kind, "usb": what, "game": self.arcade.is_some()}));
                        }
                        self.kinds_seen = kinds;
                        self.backlight_sent.retain(|id, _| present.contains(id));
                        // a module that came off under a finger never says that the key came up: "talk
                        // while held" left the microphone on (his keys drop off USB for 2 s now and then)
                        let firsts: Vec<(&str, u16)> = modules.iter().map(|m| (m.kind, m.first)).collect();
                        self.stacked.let_go(|c| !gestures::attached(&firsts, c));
                        for (id, binding) in self.held.lost(|c| !gestures::attached(&firsts, c)) {
                            log::info!("{id}: its module came off while it was held, so it comes up now");
                            self.fire_binding(&id, &binding, InputEvent::Press(false));
                        }
                        self.grip_lost(|c| gestures::attached(&firsts, c));
                        self.desk_lost(|c| gestures::attached(&firsts, c));
                        self.keep_lost(|c| gestures::attached(&firsts, c));
                        // (what came off under a finger was let go of as the control it was)
                        let hubs = self.scenes.len();
                        self.seat_hubs();
                        if let Some(open) = &mut self.sheet {
                            open.let_go();
                        }
                        self.redraw_keys();
                        self.update_leds();
                        self.dial_dirty = true;
                        if self.several() || hubs > 1 {
                            // the plugins' controls and the values to fetch are of other numbers now
                            self.want_integrations();
                        }
                    }
                    Msg::CallDone(place, result) => {
                        let was_failed = self.failed_keys.contains_key(&place);
                        match result {
                            Ok(caption) => {
                                self.failed_keys.remove(&place);
                                if let Some(caption) = caption {
                                    self.feedback = Some((Feedback { value: None, caption }, Instant::now()));
                                }
                            }
                            Err(message) => {
                                log::warn!("{place}: {message}");
                                // the window says it too, as for an action run here
                                let control = place.split_once('|').map_or("", |(_, c)| c);
                                self.tell_error(self.of_place(&place).0, control, &message);
                                self.trouble(&place, &message);
                                if place.rsplit(['/', '|']).next().is_some_and(|c| c.starts_with("keys.")) {
                                    self.failed_keys.insert(place.clone(), message);
                                }
                            }
                        }
                        if was_failed != self.failed_keys.contains_key(&place) {
                            self.redraw_keys();
                        }
                    }
                    Msg::HubShown(hub) => {
                        // its picture goes to the window at once, also when it stands still
                        for m in self.deck.snapshot().modules.iter().filter(|m| m.kind == "keys" && m.hub.as_deref() == Some(&hub)) {
                            self.sent.remove(&m.id);
                        }
                        let at = self.lock().window;
                        if at < self.scenes.len() {
                            self.use_hub(at);
                        }
                        self.redraw_keys();
                    }
                    Msg::Turned { place, binding, result } => self.turned_later(&place, &binding, result),
                    Msg::LowBattery(name, left) => self.low_battery(name, left),
                    Msg::CanvasPress(key, like) => {
                        let hub = self.lock().window.min(self.scenes.len() - 1);
                        let scene = &mut self.scenes[hub];
                        if let Some(d) = &mut scene.dial_scene {
                            d.press(key);
                        }
                        if let Some(c) = &mut scene.canvas {
                            c.press(key);
                            if like {
                                c.like(key);
                            }
                            if c.lights_answer() {
                                scene.answered = Some(Instant::now());
                            }
                            self.redraw_keys();
                        }
                    }
                    Msg::WindowTouched => {
                        self.last_deck_input = Instant::now();
                        if self.saving() {
                            log::info!("screensaver off (the window)");
                            self.end_saver();
                        }
                    }
                    Msg::ProfilesChanged => {
                        self.want_integrations();
                        self.redraw_keys();
                        self.update_leds();
                        self.dial_dirty = true;
                    }
                    Msg::Foreground { exe, title } => {
                        let before = self.lock().foreground.clone();
                        self.on_foreground(exe, title);
                        let now = self.lock().foreground.clone();
                        if now != before && !now.is_empty() && profile::app_stem(&now) != "hubdeck" {
                            self.next_after(&next::Event::Front(now));
                        }
                    }
                    Msg::DeckUi => {
                        self.redraw_keys();
                        self.dial_dirty = true;
                    }
                    Msg::StopTimer { profile, control } => self.stop_timer(profile, control),
                    Msg::Notify { rgb, seconds } => {
                        self.notify_until = Some(Instant::now() + Duration::from_secs(seconds.clamp(1, 120)));
                        self.set_lighting(None, exec::Lighting { target: "base".into(), effect: Some(leds::Override { mode: LedMode::Breathing, rgb, speed: 85 }) });
                    }
                    Msg::Locked(locked) => {
                        if locked {
                            usage::switched(""); // the time in front stops while locked
                        }
                        if locked != self.locked {
                            self.locked = locked;
                            log::info!("session {}", if locked { "locked" } else { "unlocked" });
                            if !locked {
                                self.greet();
                            }
                            self.check_blank();
                        }
                    }
                    Msg::ForgetNext => self.next.forget(),
                    Msg::Sounds(sounds) => self.on_sounds(&sounds, Instant::now()),
                    Msg::NowPlaying(_) if self.walk_songs => {}
                    Msg::NowPlaying(track) => self.on_now_playing(track),
                    Msg::TestSong(track) => {
                        if !std::mem::replace(&mut self.walk_songs, true) {
                            self.songs = songs::Songs::default();
                        }
                        self.on_now_playing(Some(track));
                    }
                    Msg::File(file) => self.see_file(file, Instant::now()),
                    Msg::Shot(picture) => self.see_shot(picture, Instant::now()),
                    Msg::Progress(p) => self.on_progress(p),
                    Msg::Metrics(sample) => self.on_metrics(sample),
                    Msg::IntegrationState { key, on } => {
                        if self.integration.insert(key, on) != Some(on) {
                            self.redraw_keys();
                            self.update_leds();
                            self.dial_dirty = true;
                        }
                    }
                    Msg::IntegrationValue { key, value } => {
                        if key.starts_with("ha:") {
                            // a look's rule reads it at the next look (four times a second); a sensor that
                            // changes every second does not draw all the keys again
                            self.values.insert(key, value);
                        } else if self.values.get(&key) != Some(&value) {
                            let app_state = key.starts_with(states::PREFIX);
                            self.values.insert(key, value);
                            self.redraw_keys();
                            self.dial_dirty = true;
                            // an app's item waiting for the user pulses the edge
                            if app_state {
                                self.update_leds();
                            }
                        }
                    }
                    Msg::FromPlugin { plugin, message } => self.on_plugin(&plugin, message),
                    Msg::PluginGone(plugin) => self.on_plugin_gone(&plugin),
                    Msg::ApiStateRequest(who) => {
                        let state = self.lock().state();
                        plugins::send_to(&who, serde_json::json!({"event": "state", "state": state}));
                    }
                    Msg::SongKnown { title, uri, liked } => {
                        self.songs.named(&title, &uri, liked);
                        if let Some(liked) = liked {
                            self.songs.liked(&uri, liked);
                        }
                        self.dial_dirty |= self.held_key.is_some();
                    }
                    Msg::LightLevel { entity, level } => {
                        self.light_level(&entity, level);
                        self.grip_light(&entity, level);
                    }
                    Msg::IntegrationFeedback(caption) => {
                        self.feedback = Some((Feedback { value: None, caption }, Instant::now()));
                        self.dial_dirty = true;
                    }
                    #[cfg(windows)]
                    Msg::InputChosen(picked) => {
                        self.feedback = Some((Feedback { value: None, caption: picked.names[picked.at].clone() }, Instant::now()));
                        self.dial_dirty = true;
                        let items = Self::input_items(picked.names.clone());
                        self.chose(picked, items);
                    }
                    Msg::Opened { place, target, came } => self.opening_ends(&place, &target, came),
                    Msg::IntegrationError { source, message } => {
                        log::warn!("{source}: {message}");
                        self.service_trouble(&source, &message);
                        self.tell_error(None, &source, &message);
                    }
                    Msg::Level { control, value } => {
                        self.levels.insert(control, value as f32 / 100.0);
                        self.update_leds();
                    }
                }
            }
            let now = Instant::now();
            let games_request = self.lock().games_request.take();
            if let Some(start) = games_request {
                self.set_playing(start);
            }
            if let Some(arcade) = self.arcade.as_mut() {
                arcade.tick(now);
                if arcade.wants_to_leave() {
                    self.set_playing(false);
                } else {
                    self.redraw_keys();
                    self.update_leds();
                    self.dial_dirty = true;
                }
            }
            for (control, gesture) in self.gestures.tick(now) {
                self.fire_gesture(&control, gesture, gesture == gestures::Gesture::Hold);
            }
            while self.scheduled.front().is_some_and(|(due, _, _)| *due <= now) {
                let (_, step, when) = self.scheduled.pop_front().expect("checked");
                if self.condition_holds(&when) {
                    self.run_step(&step);
                }
            }
            self.expire_deck_ui(now);
            if now.duration_since(self.call_checked) >= call::EVERY {
                self.call_checked = now;
                let before = self.in_call.is_some();
                self.check_call();
                if !before && self.in_call.is_some() {
                    self.next_after(&next::Event::Call);
                }
            }
            if (self.rainbow_running && now.duration_since(self.rainbow_last) >= RAINBOW_STEP) || (self.music_running && now.duration_since(self.rainbow_last) >= MUSIC_STEP) {
                self.rainbow_last = now;
                self.update_leds();
            }
            self.send_seek(now);
            if self.arcade.is_none() {
                self.see_moments(now);
            }
            self.pace_grip(now);
            self.pace_catch(now);
            self.pace_next(now);
            self.pace_keep(now);
            self.pace_openings(now);
            self.pace_crank(now);
            self.pace_hush();
            self.pace_sheet(now);
            self.pace_beside(now);
            self.pace_desks(now);
            self.pace_rest();
            self.pace_cuts(now);
            self.pace_scenes(now);
            self.animate(now);
            self.send_mirrors();
            if now.duration_since(self.last_folder_check) >= Duration::from_secs(4) {
                self.last_folder_check = now;
                self.check_profiles_folder();
            }
            if now.duration_since(self.last_blank_check) >= Duration::from_millis(500) {
                self.last_blank_check = now;
                self.check_blank();
            }
            if now.duration_since(self.last_state_check) >= STATE_POLL {
                self.last_state_check = now;
                if self.asking.over(now) {
                    self.update_leds();
                }
                if self.refresh_states() {
                    self.redraw_keys();
                    self.update_leds();
                    self.dial_dirty = true;
                }
            }
            if self.feedback.as_ref().is_some_and(|(_, at)| at.elapsed() > FEEDBACK_FOR) {
                self.feedback = None;
                self.dial_dirty = true;
            }
            // only the newest dial state is drawn, at most every DIAL_FRAME
            // games animate the dial at up to 30 fps
            if std::mem::take(&mut self.dial_dirty) {
                // a scene that moves on another hub's dial takes the change into its next picture
                let (several, touched) = (self.several(), self.touched);
                self.scenes.iter_mut().enumerate().for_each(|(h, s)| s.dial_due |= !several || h == touched || s.dial_scene_next.is_none());
            }
            for hub in 0..self.scenes.len() {
                let frame = self.dial_frame(hub);
                if !self.scenes[hub].dial_due || self.scenes[hub].last_dial.elapsed() < frame {
                    continue;
                }
                self.scenes[hub].dial_due = false;
                self.scenes[hub].last_dial = on_beat(self.scenes[hub].last_dial, frame, Instant::now());
                // what the hand turns is on one hub's dial
                let turned = !self.several() || self.seats.at(&self.dial_by(self.touched)) == hub;
                if turned {
                    self.turning.before_drawing();
                }
                self.redraw_dial(hub);
                if turned {
                    self.turning.drawn();
                    // the wheel is still on its way
                    self.scenes[hub].dial_due |= self.turning.moves();
                }
            }
        }
    }

    fn on_input(&mut self, control: &str, event: InputEvent) {
        self.last_deck_input = Instant::now();
        // the rollers did nothing on the owner's Mac (2026-10-14): every turn shows in the log for now
        if control.starts_with("rollers") {
            let s = self.lock();
            log::info!("input {control} {event:?} (profile {:?}, bound: {})", s.of(s.seats.at(control)).active, s.binding(control).is_some());
        }
        let hub = self.seats.at(control);
        self.use_hub(hub);
        // a key held to be looked at shows its own again
        if matches!(event, InputEvent::Press(false)) && self.stacked.let_go(|c| c == control) {
            self.redraw_keys();
        }
        // the end of a press goes to what was pressed, whatever the deck shows by now
        if matches!(event, InputEvent::Press(false))
            && let Some((id, binding)) = self.held.up(control)
        {
            let mut told = serde_json::json!({"event": "input", "control": id, "kind": "up", "value": null});
            if self.several() {
                told["hub"] = serde_json::json!(self.lock().id_of_hub(hub));
            }
            plugins::send_to("api", told);
            self.fire_binding(&id, &binding, event);
            return;
        }
        if self.blanked {
            // the first touch only wakes the deck; it does not run an action
            self.blanked = false;
            log::info!("screens on (a touch on the deck)");
            self.apply_screens();
            self.dress_again();
            return;
        }
        if self.saving() {
            // the release of the key that asked for a preview is not a touch that ends it
            if matches!(event, InputEvent::Press(false)) {
                return;
            }
            // the first touch only ends the screensaver (a preview too)
            log::info!("screensaver off (a touch on the deck)");
            let read = control == self.main_dial() && self.moment_over_saver();
            let covered = self.scenes[hub].saver_on;
            self.end_saver();
            // but a moment read on the dial over the screensaver is answered by that touch
            if read {
                self.moment_input(event);
            }
            // a hub without one shows its keys: what is pressed there is meant
            if covered {
                return;
            }
        }
        if self.lock().calibration.is_some() {
            self.on_calibration_input(control, event);
            return;
        }
        if self.arcade.is_some() {
            self.on_game_input(control, event);
            return;
        }
        // someone is here: the deck sleeps but for the key that said so, and the dial
        if self.hush.on() {
            self.hush_input(control, event);
            return;
        }
        // the control the tour points at was found: it stops blinking
        {
            let mut s = self.lock();
            if s.highlight.as_ref().is_some_and(|(c, _, _)| highlight_matches(c, control)) {
                s.highlight = None;
            }
        }
        // a new song's cover makes way for a press at once, and the press does its own job
        if matches!(event, InputEvent::Press(true)) && self.scenes[hub].motion.hide_song() {
            self.redraw_keys();
        }
        // a key shows at once that its press arrived (owner's pick 1a, 2026-10-16)
        if let (Some(index), InputEvent::Press(true)) = (control.strip_prefix("keys.").and_then(|i| i.parse::<usize>().ok()), event) {
            self.press_flash = Some((index, Instant::now()));
            self.press_springs = false;
            // the scene is on the main keys module of its hub only: a second module's key does not reach it
            let main_first = self.main_first(hub);
            let scene = &mut self.scenes[hub];
            scene.motion.press(index, Instant::now());
            if let (Some(c), Some(key)) = (&mut scene.canvas, index.checked_sub(main_first).filter(|k| *k < 15)) {
                c.press(key);
                if let Some(d) = &mut scene.dial_scene {
                    d.press(key);
                }
                if c.lights_answer() {
                    scene.answered = Some(Instant::now());
                }
            }
            self.redraw_keys();
        }
        // what is touched while a draft is tried (for the assistant), and, if the user allowed
        // it, how often each control is used
        if matches!(event, InputEvent::Press(true) | InputEvent::Turn(_)) {
            letter::used();
            let (profile, own, trying, counting) = {
                let s = self.lock();
                let (active, own) = s.place(control);
                // (a draft tried on another hub is not what was touched)
                let trying = s.trying.as_ref().filter(|t| t.hub == s.wearer(hub)).map(|t| t.profile.clone());
                (trying.clone().unwrap_or(active), own, trying, s.store.settings.count_presses)
            };
            presses::record(&profile, &own, trying.as_deref(), counting);
        }
        // comparing drafts: the dial flips between them (its own job waits until one is picked)
        let comparing = self.lock().draft_compare.as_ref().map(|(ids, i)| (ids.len(), *i));
        if let Some((n, i)) = comparing
            && control == self.dial_by(self.lock().trying.as_ref().map_or(0, |t| t.hub))
        {
            if let InputEvent::Turn(d) = event {
                let next = (i as i64 + d.signum() as i64).rem_euclid(n as i64) as usize;
                if let Some(c) = self.lock().draft_compare.as_mut() {
                    c.1 = next;
                }
                let engine = self.app.state::<Engine>();
                if let Err(e) = engine.show_compared() {
                    log::warn!("compare: {e}");
                }
            }
            return;
        }
        // a question on the deck: a key with an option answers it, a dial press dismisses it
        let asking = self.lock().prompt.as_ref().filter(|p| p.waiting()).map(|p| p.options.len());
        if let Some(n) = asking
            && (control.starts_with("keys.") || control == self.main_dial())
        {
            if let InputEvent::Press(true) = event {
                // (a key before the ones that ask is no option)
                let choice = control.strip_prefix("keys.").and_then(|i| i.parse::<usize>().ok()).map(|i| i.checked_sub(self.asked_first()).unwrap_or(usize::MAX));
                let answer = match choice {
                    Some(i) if i < n => Some(Some(i)),
                    Some(_) => None, // a key without an option
                    None => Some(None),
                };
                if let Some(answer) = answer {
                    if let Some(p) = self.lock().prompt.as_mut() {
                        p.answer = Some(answer);
                    }
                    self.redraw_keys();
                    self.dial_dirty = true;
                }
            }
            return;
        }
        if self.sheet_input(control, event) {
            return;
        }
        if control.starts_with("dial") {
            self.desk_note_seen();
        }
        if self.by_hand(control) && self.beside_input(event) {
            return;
        }
        let id = self.lock().id_of(control);
        // scripts on the local API hear every control
        let (kind, value) = match event {
            InputEvent::Press(down) => (if down { "down" } else { "up" }, serde_json::Value::Null),
            InputEvent::Turn(d) => ("turn", serde_json::json!(d)),
            InputEvent::Slide(v) => ("slide", serde_json::json!(v)),
        };
        let mut told = serde_json::json!({"event": "input", "control": id, "kind": kind, "value": value});
        if self.several() {
            told["hub"] = serde_json::json!(self.lock().id_of_hub(hub));
        }
        plugins::send_to("api", told);
        if matches!(event, InputEvent::Press(true)) && control.starts_with("keys.") {
            self.next_pressed(&id);
        }
        // a desk's key goes there when it comes up; held, it shows the desk (`desks.rs`)
        if self.desk_input(control, &id, event) {
            return;
        }
        // an empty key held down keeps the place he is at (`keep.rs`)
        if self.keep_input(control, &id, event) {
            return;
        }
        // a key held down lends the dial its one thing; it acts when it comes up (`grip.rs`)
        if self.grip_input(control, &id, event) {
            return;
        }
        if matches!(event, InputEvent::Press(true)) {
            self.like_on_deck(&id);
        }
        if (control == "dial" || self.several() && self.by_hand(control)) && self.crank_dial(event) {
            return;
        }
        // what matters now has the dial: the touch is for it (`moments.rs`)
        if control == self.main_dial() && self.moment_input(event) {
            return;
        }
        match event {
            InputEvent::Press(down) => {
                let (binding, mut bound) = {
                    let s = self.lock();
                    let p = s.at(&id);
                    let has = |gesture: &str| p.is_some_and(|p| p.controls.contains_key(&format!("{id}:{gesture}")));
                    (p.and_then(|p| p.controls.get(&id)).cloned(), Bound { hold: has("hold"), double: has("double") })
                };
                // push-to-talk / push-to-mute act at once on both edges; hold and double press do not apply
                if binding.as_ref().is_some_and(|b| actions::while_held(&b.action, &b.params)) {
                    bound = Bound::default();
                }
                // a counter's hold sets it back, when it has nothing else to do
                bound.hold |= binding.as_ref().is_some_and(|b| counter::on_hold(b).is_some());
                if let Some(gesture) = self.gestures.press(&id, down, Instant::now(), bound) {
                    self.fire_gesture(&id, gesture, down);
                }
            }
            InputEvent::Turn(d) => {
                let accel = self.lock().binding(&id).is_some_and(|b| b.accel);
                let now = Instant::now();
                let factor = match self.last_turn.insert(id.clone(), now) {
                    Some(last) if accel => accel_factor(now.duration_since(last)),
                    _ => 1,
                };
                self.fire(&id, InputEvent::Turn(d.saturating_mul(factor)));
            }
            InputEvent::Slide(raw) => {
                let last = self.levels.get(&id).map(|l| (l * 100.0).round() as u8);
                let Some(v) = fader_filter(last, raw) else { return };
                self.levels.insert(id.clone(), v as f32 / 100.0);
                self.fire(&id, InputEvent::Slide(v));
                self.update_leds();
            }
        }
    }

    /// A Like (Spotify's): the living deck's heart. `id`: the control, with its page.
    fn like_on_deck(&mut self, id: &str) {
        let Some(index) = id.rsplit('/').next().and_then(|c| c.strip_prefix("keys.")).and_then(|i| i.parse::<usize>().ok()) else { return };
        let like = self.lock().binding(id).is_some_and(|b| b.action.ends_with(".like"));
        let hub = self.seats.at(id);
        // (on a further hub the key's place on its own keys)
        let index = if self.several() { index.saturating_sub(self.main_first(hub)) } else { index };
        if like && let Some(c) = &mut self.scenes[hub].canvas {
            c.like(index);
            self.redraw_keys();
        }
    }

    /// Lay the open windows or the copied things over the keys (`sheet.rs`).
    fn open_sheet(&mut self, id: &str, binding: &Binding) {
        let control = id.rsplit('/').next().unwrap_or(id).split(':').next().unwrap_or(id).to_string();
        // over the keys of the hub that asked; one without keys has it on the first one's
        let hub = self.seats.at(id);
        self.sheet_hub = if self.several() && self.keys_of(hub).next().is_none() { self.seats.key_on(self.asked_first()).unwrap_or(0) } else { hub };
        let key = control.strip_prefix("keys.").and_then(|i| i.parse::<usize>().ok()).and_then(|i| i.checked_sub(self.main_first(self.sheet_hub)));
        let language = self.lock().store.settings.language.clone();
        self.sheet_later = None;
        // the screen's places are on all the keys: its own key closes it only where no dial can
        let key = key.filter(|_| binding.action != arrange::ACTION || !self.deck.snapshot().modules.iter().any(|m| m.kind == "dial"));
        self.sheet = Some(if binding.action == sheet::DESK {
            sheet::Sheet::desk(sheet::agents_of(&self.fleet), &control, key, &language)
        } else {
            sheet::Sheet::open(&binding.action, &binding.params, &control, key, &language)
        });
        self.redraw();
    }

    /// Something has all the keys now: what a key held down began ends.
    fn keys_taken(&self) -> bool {
        self.sheet.is_some() || self.blanked || self.saving() || self.locked || self.arcade.is_some() || self.hush.on() || {
            let s = self.lock();
            s.calibration.is_some() || s.prompt.as_ref().is_some_and(|p| p.waiting())
        }
    }

    fn close_sheet(&mut self) {
        if self.sheet.take().is_some() {
            self.redraw();
        }
    }

    /// While a sheet lies over the keys they are its own, and so is the dial. True: the press was the sheet's.
    fn sheet_input(&mut self, control: &str, event: InputEvent) -> bool {
        let first = self.main_first(self.sheet_hub);
        // with several hubs the dial that shows it turns it; another hub's keys and dial go on with their own
        let dial = control.starts_with("dial") && (!self.several() || control == self.dial_by(self.sheet_hub));
        let Some(open) = &mut self.sheet else { return false };
        let key = control.strip_prefix("keys.").and_then(|i| i.parse::<usize>().ok()).and_then(|i| i.checked_sub(first)).filter(|k| *k < 15);
        let turns = dial || control == open.by;
        match (key, event) {
            (Some(key), InputEvent::Press(down)) => match if down { open.press(key) } else { open.release(key) } {
                // a look at a window ended
                sheet::Pick::Nothing if !down => {
                    self.redraw();
                    self.update_leds();
                }
                sheet::Pick::Nothing => {}
                sheet::Pick::Held => self.redraw(),
                sheet::Pick::Place(target) => {
                    self.close_sheet();
                    self.arrange_put(*target);
                }
                sheet::Pick::Close => self.close_sheet(),
                sheet::Pick::Window(win) => {
                    self.close_sheet();
                    if !exec::test_copy_holds(sheet::WINDOWS) {
                        self.sheet_answer = Some(sheet::bring(win));
                    }
                }
                // the desk stays: he comes back to it from the session's window
                sheet::Pick::Agent(id) => {
                    if let Err(e) = self.do_moment(moments::Do::Window(id), Instant::now()) {
                        log::warn!("the session's window: {e}");
                    }
                }
                sheet::Pick::Clip(clip) => {
                    self.close_sheet();
                    if !exec::test_copy_holds(sheet::CLIPBOARD) {
                        self.pasted = Some(sheet::paste(clip));
                    }
                }
            },
            (Some(_), _) => {}
            (None, InputEvent::Press(true)) if turns => self.close_sheet(),
            // a desk that stays, with one page: the dial goes on with its own turn
            (None, InputEvent::Turn(_)) if turns && open.stays() && open.one_page() => return false,
            (None, InputEvent::Turn(d)) if turns => {
                if open.turn(i32::from(d)) {
                    self.redraw();
                }
            }
            (None, InputEvent::Press(false)) if turns => {}
            _ => return false,
        }
        true
    }

    /// The edge while a window is looked at: in its app's colour.
    fn look_edge(&self, brightness: u8) -> Option<leds::Lights> {
        let (_, _, colour) = self.sheet.as_ref()?.looked_at()?;
        let k = f32::from(brightness.min(100)) / 100.0;
        Some(leds::Lights::solid(vec![leds::parse_hex(&colour)?.map(|c| (f32::from(c) * k) as u8)]))
    }

    /// The sheet's own pace: new pictures of moving windows, closing when it is forgotten or something else needs the keys.
    fn pace_sheet(&mut self, now: Instant) {
        if now.duration_since(self.clips_checked) >= CLIPS_WANTED_EVERY {
            self.clips_checked = now;
            // a test copy runs beside the user: what is copied is not its business
            let own = crate::automation::get().is_none() || crate::automation::real_deck();
            let wanted = own && sheet::wanted(sheet::CLIPBOARD, self.lock().store.profiles.values());
            clips::listen(wanted);
            let shots = own && self.lock().store.settings.motion.moments.wants(moments::Kind::Shot);
            clips::watch_shots(shots);
            if self.windows_warmed.is_none_or(|at| now.duration_since(at) >= WINDOWS_WARM_EVERY) {
                self.windows_warmed = Some(now);
                let wants = |a: &str| sheet::wanted(a, self.lock().store.profiles.values());
                if wants(sheet::WINDOWS) || wants(arrange::ACTION) {
                    sheet::warm();
                }
            }
        }
        if self.pasted.as_ref().and_then(sheet::Answer::take) == Some(false) {
            self.pasted = None;
            let says = sheet::Words::of(&self.lock().store.settings.language).pick("The clipboard is busy, try again", "Schowek zajęty, spróbuj jeszcze raz", "クリップボードが使用中です");
            self.feedback = Some((Feedback { value: None, caption: says.into() }, Instant::now()));
            self.dial_dirty = true;
        }
        if let Some(came) = self.sheet_answer.as_ref().and_then(sheet::Answer::take) {
            let gone = self.sheet_answer.take().is_some_and(|a| a.gone());
            if !came {
                let words = sheet::Words::of(&self.lock().store.settings.language);
                let says = if gone { words.pick("That window is closed", "To okno jest już zamknięte", "そのウィンドウは閉じています") } else { words.refused() };
                self.feedback = Some((Feedback { value: None, caption: says.into() }, Instant::now()));
                self.dial_dirty = true;
            }
        }
        if self.sheet_later.is_some() && !(self.saving() || self.blanked || self.locked || self.arcade.is_some()) {
            let busy = {
                let s = self.lock();
                s.calibration.is_some() || s.prompt.as_ref().is_some_and(|p| p.waiting())
            };
            if !busy && self.sheet.is_none() {
                self.sheet = self.sheet_later.take();
                self.redraw();
            }
        }
        if let Some(open) = self.sheet.as_mut().filter(|s| s.stays()) {
            open.agents(sheet::agents_of(&self.fleet));
        }
        let Some(open) = &mut self.sheet else { return };
        let (gone, new, looks) = (open.forgotten(now), open.changed(now), open.look(now, crate::automation::get().is_some() && !crate::automation::real_deck()));
        let open_stays = open.stays();
        let taken = {
            let s = self.lock();
            s.calibration.is_some() || s.prompt.as_ref().is_some_and(|p| p.waiting())
        };
        if gone || taken || self.saving() || self.blanked || self.locked || self.arcade.is_some() {
            // the desk makes way for a question or the screensaver and comes back after
            self.sheet_later = self.sheet.take_if(|s| s.stays());
            self.close_sheet();
            if self.sheet_later.is_some() {
                self.redraw();
            }
        } else if looks {
            self.redraw();
            self.update_leds();
        } else if new {
            self.dial_dirty |= open_stays;
            self.redraw_keys();
        }
    }

    /// The cut-outs that tell when they stop are watched wherever the deck is meanwhile: an export of an hour ends on another
    /// page, under a sheet or with the screensaver on.
    fn watch_cuts(&mut self, now: Instant) {
        let places: Vec<cutout::Place> = {
            let s = self.lock();
            let of = |p: &Profile| {
                let told = p.controls.iter().filter(|(_, b)| b.action == cutout::ACTION && cutout::tells(&b.params));
                told.filter_map(|(id, b)| Some(cutout::Place { control: format!("{}|{id}", p.id), spec: cutout::Spec::of(&b.params)?, sideways: false, tells: true })).collect::<Vec<_>>()
            };
            s.store.profiles.values().flat_map(of).take(wins::SHOTS).collect()
        };
        if places.is_empty() {
            self.cuts_told = None;
            return;
        }
        let cuts = match &mut self.cuts_told {
            Some(c) => {
                c.places(places);
                c
            }
            none => none.insert(cutout::Cuts::start(places)),
        };
        if cuts.tick(now).1 {
            self.cut_stopped = Some(now);
        }
    }

    /// The parts of windows on the keys of this page: read while they are to be seen, and no longer.
    fn pace_cuts(&mut self, now: Instant) {
        self.watch_cuts(now);
        if let Some(at) = self.cut_stopped {
            let gone = now.duration_since(at);
            if gone >= CUT_GLOW {
                self.cut_stopped = None;
            }
            self.update_leds();
        }
        // (with several hubs a sheet covers one of them)
        let hidden = self.sheet.is_some() && !self.several() || self.saving() || self.blanked || self.locked || self.arcade.is_some();
        let places: Vec<cutout::Place> = {
            let s = self.lock();
            let busy = hidden || s.calibration.is_some() || s.prompt.as_ref().is_some_and(|p| p.waiting());
            let on_page = |id: &String, b: &Binding| {
                let (on, control) = id.split_once('/').map_or((None, id.as_str()), |(page, c)| (Some(page), c));
                let key = control.strip_prefix("keys.")?.parse::<usize>().ok()?;
                let spec = cutout::Spec::of(&b.params).filter(|_| on == s.of(s.seats.at(control)).page.as_deref())?;
                Some(cutout::Place { control: id.clone(), spec, sideways: self.cuts_sideways[(key / 15).min(api::DECK_MODULES - 1)], tells: false })
            };
            let all = s.worn().filter(|_| !busy).flat_map(|p| p.controls.iter());
            all.filter(|(_, b)| b.action == cutout::ACTION).filter_map(|(id, b)| on_page(id, b)).take(wins::SHOTS).collect()
        };
        if places.is_empty() {
            self.cuts = None;
            return;
        }
        let cuts = match &mut self.cuts {
            Some(c) => {
                c.places(places);
                c
            }
            none => none.insert(cutout::Cuts::start(places)),
        };
        let (new, _) = cuts.tick(now);
        if new {
            self.redraw_keys();
        }
    }

    /// Run what a gesture on `id` stands for. Held notes, plugin actions and "while held" hear its end too:
    /// when the control comes up, or at once for a tap that is known only after that.
    fn fire_gesture(&mut self, id: &str, gesture: gestures::Gesture, down: bool) {
        // one that has something to show puts it on its key, and that is all it does
        let profile = self.lock().at(id).filter(|_| gesture != gestures::Gesture::Tap).cloned();
        if profile.is_some_and(|p| self.stacked.fired(&p, id, gesture)) {
            self.redraw_keys();
            // the tour listens for the gesture; a command's value waits for a press to allow it
            let asks = |b: &Binding| b.action == live::ACTION && live::waits_for_yes(&b.params);
            let s = self.lock();
            if !s.tour_dry_run && !s.binding(&format!("{id}{}", gesture.suffix())).is_some_and(asks) {
                return;
            }
        }
        let full = format!("{id}{}", gesture.suffix());
        if gesture == gestures::Gesture::Hold {
            let own = self.lock().at(id).filter(|p| !p.controls.contains_key(&full)).and_then(|p| p.controls.get(id)).and_then(counter::on_hold);
            if let Some(back) = own {
                self.run_binding(id, &back, InputEvent::Press(true));
                return;
            }
        }
        let hears = self.lock().binding(&full).filter(|b| actions::while_held(&b.action, &b.params) || b.action == "midi.note" || plugins::is_plugin_action(&b.action)).cloned();
        self.fire(&full, InputEvent::Press(true));
        if let Some(binding) = hears {
            if down {
                self.held.down(id.rsplit('/').next().unwrap_or(id), (full, binding));
            } else {
                self.fire_binding(&full, &binding, InputEvent::Press(false));
            }
        }
    }

    /// Run the binding stored under `id` (a control id, maybe with a gesture suffix).
    fn fire(&mut self, id: &str, event: InputEvent) {
        // the tour ticks gestures off as they happen: a hold or a double press anywhere ("One control,
        // many jobs"), and the dial's turn and press too ("Your dial, many faces")
        if self.lock().tour_dry_run {
            let name = self.seats.owner(id).1;
            let name = name.rsplit('/').next().unwrap_or(&name);
            let tick = if name.ends_with(":hold") || name.ends_with(":double") {
                Some(name.to_string())
            } else if name == "dial" {
                match event {
                    InputEvent::Press(true) => Some("dial:press".to_string()),
                    InputEvent::Turn(_) => Some("dial:turn".to_string()),
                    _ => None,
                }
            } else {
                None
            };
            if let Some(tick) = tick {
                let _ = self.app.emit("tour://gesture", tick);
            }
        }
        // a knob that caught a program does that program's volume (`catch.rs`)
        let caught = self.caught(id);
        if caught.is_some() {
            self.catch.touched(id, Instant::now());
        }
        let Some(binding) = caught.or_else(|| self.lock().binding(id).cloned()) else { return };
        self.fire_binding(id, &binding, event);
    }

    /// A step of a multi-action or a switch. What works on the deck itself (the open windows, a desk) has no control of its own
    /// here: such a step came to nothing (found 2026-12-22).
    fn run_step(&mut self, step: &Binding) {
        let on_deck = sheet::is(&step.action) || [hush::ACTION, crank::ACTION, desks::ACTION].contains(&step.action.as_str());
        if on_deck {
            self.fire_binding("multi-action", step, InputEvent::Press(true));
        } else {
            self.run_binding("multi-action", step, InputEvent::Press(true));
            // a lamp is switched when its key comes up, and a step has no such moment
            if step.action == lamps::ACTION {
                self.run_binding("multi-action", step, InputEvent::Press(false));
            }
        }
    }

    /// Run a binding for the control `id`: the one it has now, or at the end of a press the one it had then.
    /// A `run` message's binding on no control has a place of its own as `id` (see `run.rs`).
    fn fire_binding(&mut self, id: &str, binding: &Binding, event: InputEvent) {
        if crate::automation::get().is_some() {
            let (profile, own) = self.lock().place(id);
            RAN.lock().unwrap_or_else(|e| e.into_inner()).push(serde_json::json!({"profile": profile, "control": own, "event": format!("{event:?}")}));
        }
        if binding.action == actions::GAMES {
            if matches!(event, InputEvent::Press(true)) {
                self.set_playing(true);
            }
            return;
        }
        if binding.action == crank::ACTION {
            if matches!(event, InputEvent::Press(true)) {
                self.crank_fire(id, binding);
            }
            return;
        }
        if binding.action == hush::ACTION {
            if matches!(event, InputEvent::Press(true)) {
                let control = id.rsplit('/').next().unwrap_or(id).split(':').next().unwrap_or(id).to_string();
                self.hush_begin(&control, binding);
            }
            return;
        }
        if binding.action == desks::ACTION {
            if matches!(event, InputEvent::Press(true)) {
                self.desk_fire(id, binding);
            }
            return;
        }
        if sheet::is(&binding.action) {
            if matches!(event, InputEvent::Press(true)) {
                self.open_sheet(id, binding);
            }
            return;
        }
        if binding.action == cutout::ACTION {
            if matches!(event, InputEvent::Press(true)) {
                let spec = cutout::Spec::of(&binding.params);
                match spec.as_ref().and_then(|s| self.cuts.as_ref()?.window(s)) {
                    Some(_) if exec::test_copy_holds(cutout::ACTION) => {}
                    Some(win) => self.sheet_answer = Some(sheet::bring(win)),
                    None => {
                        if spec.is_none() {
                            let (profile, own) = self.lock().place(id);
                            cutpick::from_deck(&self.app, profile, own);
                        }
                        let polish = self.lock().store.settings.language.starts_with("pl");
                        let says = match (spec.is_some(), polish) {
                            (true, false) => "No such window now",
                            (true, true) => "Nie ma teraz tego okna",
                            (false, false) => "Draw a box on the screen",
                            (false, true) => "Obrysuj kawałek ekranu",
                        };
                        self.feedback = Some((Feedback { value: None, caption: says.into() }, Instant::now()));
                        self.dial_dirty = true;
                    }
                }
            }
            return;
        }
        if binding.action == actions::TOGGLE {
            if matches!(event, InputEvent::Press(true)) {
                let key = self.toggle_place(id);
                let on = self.toggle_on(&key, binding);
                let list = actions::steps_at(&binding.params, if on { "second" } else { "first" });
                self.scheduled.extend(schedule_steps_list(Instant::now(), list));
                self.scheduled.make_contiguous().sort_by_key(|(due, _, _)| *due);
                self.toggles.insert(key, !on);
                save_toggles(&self.data_dir, &self.toggles);
                self.redraw_keys();
                self.dial_dirty = true;
            }
            return;
        }
        if binding.action == actions::MULTI {
            // queued, not slept: the engine keeps drawing and reacting while the steps wait
            self.scheduled.extend(schedule_steps(Instant::now(), &binding.params));
            self.scheduled.make_contiguous().sort_by_key(|(due, _, _)| *due);
            return;
        }
        if plugins::is_plugin_action(&binding.action) {
            plugins::input(&binding.action, id, &binding.params, event, binding.swap_turns);
            // a Stream Deck two-state action flips on key-up, as Stream Deck does
            if event == InputEvent::Press(false)
                && self.lock().binding(id).is_some_and(|b| b.action == binding.action)
                && let Some(state) = sdplugins::toggle_after_key_up(&binding.action, id)
            {
                self.plugin_looks.entry(id.to_string()).or_default().state = Some(state);
                self.redraw_keys();
            }
            return;
        }
        if binding.action == gallery::ACTION {
            match event {
                InputEvent::Turn(d) => self.gallery += i64::from(d.signum()),
                InputEvent::Press(true) => self.gallery += 1,
                _ => return,
            }
            self.dial_dirty = true;
            return;
        }
        if binding.action == actions::MODES {
            let modes = actions::modes(&binding.params);
            if modes.is_empty() {
                return;
            }
            let current = self.modes.get(id).copied().unwrap_or(0) % modes.len();
            match event {
                InputEvent::Press(true) => {
                    let next = (current + 1) % modes.len();
                    self.modes.insert(id.to_string(), next);
                    self.feedback = Some((Feedback { value: None, caption: modes[next].label.clone() }, Instant::now()));
                    self.dial_dirty = true;
                    let items = self.mode_items(&modes);
                    self.chose(exec::Picked { names: Vec::new(), at: next, step: 1 }, items);
                }
                InputEvent::Turn(_) | InputEvent::Slide(_) => {
                    let m = &modes[current];
                    let step = Binding { action: m.action.clone(), params: m.params.clone(), look: Look::default(), accel: false, look_on: None, swap_turns: false };
                    self.run_binding(id, &step, event);
                }
                InputEvent::Press(false) => {}
            }
            return;
        }
        self.run_binding(id, binding, event);
    }

    fn run_binding(&mut self, id: &str, binding: &Binding, event: InputEvent) {
        // the tour: going live, recording or ending something only says so on the dial
        let dry = {
            let s = self.lock();
            s.tour_dry_run.then(|| tour::dry_run_says(&binding.action, s.store.settings.language.starts_with("pl"))).flatten()
        };
        if let Some(says) = dry {
            self.feedback = Some((Feedback { value: None, caption: says.to_string() }, Instant::now()));
            self.dial_dirty = true;
            return;
        }
        if binding.action == actions::AGENT || binding.action == actions::AGENTS {
            self.agent_input(binding, event);
            return;
        }
        let (foreground, mut mapped): (String, Vec<String>) = {
            let s = self.lock();
            // apps another control sets: "every other app" leaves them alone
            let mapped = s
                .worn()
                .flat_map(|p| p.controls.values())
                .filter(|b| b.action == "core.volume" && actions::param_str(&b.params, "target") == "app")
                .map(|b| actions::param_str(&b.params, "app").to_string())
                .collect();
            (s.foreground.clone(), mapped)
        };
        // scrubbing a song with the dial: the ring moves at every detent, the player is told once
        // the turning pauses (owner: it jumped every few seconds instead of moving smoothly)
        if binding.action == actions::NOW_PLAYING
            && actions::param_str(&binding.params, "turn") == "seek"
            && let InputEvent::Turn(d) = event
            && let Some(share) = self.progress_share()
            && let Some((_, of, playing, _)) = self.progress
        {
            // two seconds a detent; a fast spin (several detents at once) goes three times as far
            let step = if d.unsigned_abs() >= 3 { 6.0 } else { 2.0 };
            let at = (share * of + f32::from(d) * step).clamp(0.0, (of - 1.0).max(0.0));
            self.progress = Some((at, of, playing, Instant::now()));
            self.seek_to = Some((at, Instant::now()));
            self.dial_dirty = true;
            return;
        }
        self.executor.foreground = foreground;
        mapped.extend(self.catch.controls().map(|(_, c)| c.path.rsplit(['\\', '/']).next().unwrap_or("").to_string()));
        self.executor.mapped = mapped;
        let hub = self.seats.at(id);
        let (active, own) = self.lock().place(id);
        self.executor.place = format!("{active}|{own}");
        // a key's red corner: set when its press fails, gone when one works (the gesture's suffix
        // is not part of the key's place)
        let key_place = format!("{active}|{}", own.split(':').next().unwrap_or(&own));
        // a call over the network (an HTTP key, an app's state key) runs beside the deck: a server
        // that did not answer held every picture until it gave up, up to 5 s (owner, 2026-10-28:
        // the bin key froze the deck for a moment; Windows tries a refused
        // local port for about 2 s)
        let state_call = binding.action == states::ACTION && !actions::param_str(&binding.params, "url").trim().is_empty();
        let opens = exec::opens(&binding.action);
        let slow = exec::slow(&binding.action);
        if matches!(event, InputEvent::Press(true)) {
            self.opening_pressed(&key_place, binding);
        }
        if matches!(event, InputEvent::Press(true)) && (binding.action == actions::HTTP || state_call || opens || slow.is_some()) && (!exec::held_back(binding) || opens && opening::rehearsed()) {
            if opens && !self.opening_begins(&key_place, binding) {
                return;
            }
            if binding.action == savedclip::ACTION {
                let says = sheet::Words::now().pick("Saving the clip", "Zapisuję klip", "クリップを保存中");
                self.feedback = Some((Feedback { value: None, caption: says.into() }, Instant::now()));
                self.dial_dirty = true;
            }
            let (action, params, tx, place) = (binding.action.clone(), binding.params.clone(), self.app.state::<Engine>().sender(), key_place);
            std::thread::spawn(move || {
                if opens {
                    let target = actions::param_str(&params, if action == "core.game" { "game" } else { "target" }).to_string();
                    let came = opening::run(&action, &params, |result| {
                        insights::note_action(&action, false, result.is_err());
                        let _ = tx.send(Msg::CallDone(place.clone(), result.map(|()| None)));
                    });
                    let _ = tx.send(Msg::Opened { place, target, came });
                    return;
                }
                let result = if let Some(run) = slow {
                    run(&params)
                } else if state_call {
                    states::press(&params)
                } else {
                    let p = &params;
                    exec::http_request(actions::param_str(p, "method"), actions::param_str(p, "url"), actions::param_str(p, "body"), actions::param_str(p, "headers")).map(|(code, text)| {
                        let short: String = text.trim().chars().take(40).collect();
                        Some(if short.is_empty() { format!("{code}") } else { format!("{code} {short}") })
                    })
                };
                insights::note_action(&action, false, result.is_err());
                let _ = tx.send(Msg::CallDone(place, result));
            });
            return;
        }
        let mut result = self.executor.run(binding, event);
        if binding.action == counter::ACTION && result.as_ref().is_ok_and(|out| out.face) {
            let files = counter::files(binding, &self.executor.place, self.lock().store.profiles.values());
            if let Err(e) = counter::write(binding, &self.executor.place, &files) {
                result = Err(e);
            }
        }
        if !matches!(event, InputEvent::Press(false)) {
            insights::note_action(&binding.action, !matches!(event, InputEvent::Press(_)), result.is_err());
        }
        let was_failed = self.failed_keys.contains_key(&key_place);
        match &result {
            Ok(_) => {
                self.failed_keys.remove(&key_place);
            }
            Err(message) if key_place.rsplit(['/', '|']).next().is_some_and(|c| c.starts_with("keys.")) => {
                self.failed_keys.insert(key_place.clone(), message.clone());
                self.trouble(&key_place, message);
            }
            Err(_) => {}
        }
        if was_failed != self.failed_keys.contains_key(&key_place) {
            self.redraw_keys();
        }
        match result {
            Ok(out) => {
                if let Some(page) = out.page {
                    let page = if page == exec::NEXT_PAGE || page == exec::PREVIOUS_PAGE { self.page_beside(hub, page == exec::NEXT_PAGE) } else { (!page.is_empty()).then_some(page) };
                    self.show_page(hub, page);
                    // a turn passes page after page: the dial says where the hand is, as with profiles
                    if let InputEvent::Turn(d) = event {
                        self.page_turned(hub, i32::from(if binding.action == "core.previousPage" { -d.signum() } else { d.signum() }));
                    }
                }
                if let Some(profile) = out.switch_profile {
                    self.choose(&profile);
                }
                if let Some(step) = out.profile_step {
                    let target = {
                        let s = self.lock();
                        let on = s.wearer(hub);
                        // not through drafts still being chosen, nor the ready ones that are not switched on
                        let off = |p: &Profile| s.store.settings.drafts.contains(&p.id) || (p.switch_in == Some(false) && s.store.settings.ready.contains(&p.id));
                        let shown = s.of(on).active.as_deref();
                        let mut list: Vec<(String, String)> =
                            s.store.profiles.values().filter(|p| s.store.hub_of(p) == on).filter(|p| !off(p) || shown == Some(p.id.as_str())).map(|p| (p.name.to_lowercase(), p.id.clone())).collect();
                        list.sort();
                        let ordered: Vec<String> = list.into_iter().map(|(_, id)| id).collect();
                        exec::step_profile(&ordered, shown, step).map(|id| (id, ordered))
                    };
                    if let Some((id, ordered)) = target {
                        self.choose(&id);
                        let name = self.lock().store.profiles.get(&id).map(|p| p.name.clone()).unwrap_or_default();
                        self.feedback = Some((Feedback { value: None, caption: name }, Instant::now()));
                        self.dial_dirty = true;
                        let items = self.profile_items(&ordered);
                        self.chose(exec::Picked { at: ordered.iter().position(|o| *o == id).unwrap_or(0), names: Vec::new(), step: step.signum() }, items);
                    }
                }
                if let Some(cmd) = out.lighting {
                    self.set_lighting(Some(hub), cmd);
                }
                if let Some(cmd) = out.timer {
                    let control = own.split(':').next().unwrap_or(&own).to_string();
                    let total = timer::total_of(&binding.params);
                    let now = Instant::now();
                    let t = self.timers.entry((active.clone(), control)).or_insert_with(|| timer::Timer::new(total));
                    if !t.running() && t.total != total && !matches!(cmd, timer::TimerCmd::Adjust(_)) && t.remaining(now) == t.total {
                        // its length was changed in the editor since
                        *t = timer::Timer::new(total);
                    }
                    t.apply(cmd, now);
                    self.live_sig.clear();
                    self.live_dirty = true;
                    self.update_leds();
                }
                if out.face {
                    self.live_sig.clear();
                    self.live_dirty = true;
                }
                if let Some(cmd) = out.clock {
                    let control = id.split(':').next().unwrap_or(id).to_string();
                    // the base control's own setting (a gesture's binding may carry other params)
                    let own = self.lock().binding(&control).cloned().unwrap_or_else(|| binding.clone());
                    let (view, h12) = (actions::param_str(&own.params, "show").to_string(), actions::param_str(&own.params, "hours") == "12");
                    self.clocks.entry(control).or_default().apply(cmd, Instant::now(), &view, h12);
                    self.live_sig.clear();
                    self.live_dirty = true;
                }
                if let Some(cmd) = out.pomodoro {
                    let control = id.split(':').next().unwrap_or(id).to_string();
                    let own = self.lock().binding(&control).cloned().unwrap_or_else(|| binding.clone());
                    self.pomodoros.entry(control).or_insert_with(|| timer::pomodoro_of(&own.params)).apply(cmd, Instant::now());
                    self.live_sig.clear();
                    self.live_dirty = true;
                }
                if let Some(cmd) = out.pet {
                    self.pet.apply(cmd, Instant::now());
                    self.dial_dirty = true;
                }
                if out.pet_dial {
                    self.toggle_pet_dial(id.split(':').next().unwrap_or(id));
                }
                if let Some(effect) = out.saver {
                    let effect = if saver::known(&effect) {
                        effect
                    } else {
                        let today = saver::today();
                        let all: Vec<&str> = saver::SCENES.iter().map(|(id, _)| *id).filter(|id| !saver::out_of_season(id, today)).collect();
                        let next = all[self.saver_next % all.len()];
                        self.saver_next += 1;
                        next.to_string()
                    };
                    let mut s = self.lock();
                    s.saver_preview = Some((effect, Instant::now() + Duration::from_secs(12)));
                    s.saver_preview_on = Some(hub);
                }
                if let Some(cmd) = out.weather {
                    let control = id.split(':').next().unwrap_or(id).to_string();
                    let v = self.weather_view.entry(control).or_default();
                    match cmd {
                        exec::WeatherCmd::Hours(d) => {
                            v.mode = 0;
                            v.hour = (v.hour as i32 + d).clamp(0, 23) as usize;
                        }
                        exec::WeatherCmd::View => {
                            v.mode = (v.mode + 1) % 4;
                            v.hour = 0;
                        }
                        exec::WeatherCmd::Forecast => {
                            let fc = live::value_key(&binding.params).and_then(|k| self.values.get(&k)).and_then(|r| serde_json::from_str::<live::Reading>(r).ok()).and_then(|r| r.forecast);
                            let url = fc.map_or_else(|| "https://www.meteoblue.com/".to_string(), |f| format!("https://www.meteoblue.com/en/weather/week/{:.3}N{:.3}E", f.lat, f.lon));
                            if let Err(e) = crate::system::shell_open(&url) {
                                log::warn!("weather forecast: {e}");
                            }
                        }
                    }
                    self.dial_dirty = true;
                }
                if let Some(step) = out.monitor_step {
                    let control = id.split(':').next().unwrap_or(id).to_string();
                    let own = self.lock().binding(&control).cloned().unwrap_or_else(|| binding.clone());
                    let now = self.monitor_value(&control, &own).map(|(m, _)| m).unwrap_or(monitor::Metric::Cpu);
                    let at = monitor::Metric::CYCLE.iter().position(|m| *m == now).unwrap_or(0) as i32;
                    let next = monitor::Metric::CYCLE[(at + step).rem_euclid(monitor::Metric::CYCLE.len() as i32) as usize];
                    self.monitor_pick.insert(control, next);
                    self.feedback = Some((Feedback { value: None, caption: next.name().to_string() }, Instant::now()));
                    self.redraw_keys();
                    self.dial_dirty = true;
                }
                if let Some(change) = out.deck_brightness {
                    let level = {
                        let mut s = self.lock();
                        let level = change.apply(s.store.settings.screen_brightness);
                        s.store.settings.screen_brightness = level;
                        if let Err(e) = s.store.save_settings() {
                            log::warn!("saving the brightness: {e}");
                        }
                        level
                    };
                    self.apply_screens();
                    self.feedback = Some((Feedback { value: Some(level as f32 / 100.0), caption: "Brightness".into() }, Instant::now()));
                    self.dial_dirty = true;
                }
                // a mute changed: show it on the key now, not at the next poll
                if Self::state_key(binding).is_some() && matches!(event, InputEvent::Press(_)) && self.refresh_states() {
                    self.redraw_keys();
                }
                if let Some(fb) = out.feedback {
                    if let Some(v) = fb.value {
                        // a knob that set a volume shows it on its level LED
                        let control = id.split(':').next().unwrap_or(id);
                        self.levels.insert(control.to_string(), v);
                        self.update_leds();
                    }
                    if let Some(v) = fb.value {
                        self.level_turned(binding, v, out.comes_back);
                    }
                    self.turning.felt(event);
                    self.turning.comes_back(out.comes_back);
                    self.feedback = Some((fb, Instant::now()));
                    self.feedback_look = Some(binding.look.clone());
                    self.dial_dirty = true;
                    if let Some(picked) = out.picked {
                        let items = self.device_items(binding, &picked.names);
                        self.chose(picked, items);
                    }
                }
            }
            Err(message) => {
                log::warn!("{id}: {message}");
                self.tell_error(Some(hub), &own, &message);
            }
        }
    }

    /// The window says why something did not work: `control` as its profile names it.
    fn tell_error(&self, hub: Option<usize>, control: &str, message: &str) {
        let (hub, name, words) = {
            let s = self.lock();
            let name = hub.or(Some(0)).and_then(|h| s.on_hub(h)).and_then(|p| p.controls.get(control)).map(opening::name_of).unwrap_or_default();
            (hub.filter(|_| s.hubs() > 1).and_then(|h| s.id_of_hub(h)), name, sheet::Words::of(&s.store.settings.language))
        };
        let _ = self.app.emit(ERROR_EVENT, EngineError { control: control.into(), message: message.into(), why: opening::why_in_window(message, words), name, hub });
    }

    /// The hub that shows the profile of a kept place (`<profile>|<control>`), and what its control is called on the deck.
    fn of_place(&self, place: &str) -> (Option<usize>, String) {
        let (profile, control) = place.split_once('|').unwrap_or(("", place));
        let s = self.lock();
        let hub = (0..s.hubs()).find(|h| s.of(*h).active.as_deref() == Some(profile));
        (hub, hub.and_then(|h| s.seats.to_deck(h, control)).unwrap_or_else(|| control.to_string()))
    }

    /// [`toggle_key`] of a control of the deck.
    fn toggle_place(&self, id: &str) -> String {
        let (profile, own) = self.lock().place(id);
        toggle_key(Some(&profile), &own)
    }

    /// The page after (or before) the one shown, the main page counting as the first; it wraps,
    /// so one key steps through all of them.
    fn page_beside(&self, hub: usize, next: bool) -> Option<String> {
        let s = self.lock();
        let mut all: Vec<Option<String>> = vec![None];
        all.extend(s.on_hub(hub).map(|p| p.pages.iter().map(|x| Some(x.id.clone())).collect::<Vec<_>>()).unwrap_or_default());
        let at = all.iter().position(|x| *x == s.of(hub).page).unwrap_or(0);
        let n = all.len();
        all[if next { (at + 1) % n } else { (at + n - 1) % n }].clone()
    }

    fn show_page(&mut self, hub: usize, page: Option<String>) {
        {
            let mut s = self.lock();
            let exists = page.as_ref().is_none_or(|p| s.on_hub(hub).is_some_and(|prof| prof.pages.iter().any(|x| &x.id == p)));
            if !exists || s.of(hub).page == page {
                return;
            }
            s.of_mut(hub).page = page;
        }
        self.gestures.clear();
        self.next_page_came();
        self.watch_live();
        self.redraw_keys();
        self.report_visible();
        let state = self.lock().state();
        publish_state(&self.app, state);
    }

    /// While calibrating, the dial (or knob 1) adjusts the geometry: turn changes the selected
    /// parameter by one pixel per detent, press selects the next parameter. Other input is ignored.
    fn on_calibration_input(&mut self, control: &str, event: InputEvent) {
        let changed = {
            let mut s = self.lock();
            let Some(cal) = s.calibration.as_mut() else { return };
            match (control, event) {
                ("dial" | "knobs.0", InputEvent::Turn(d)) => {
                    cal.geometry.adjust(cal.selected, d as f32);
                    true
                }
                ("dial" | "knobs.0", InputEvent::Press(true)) => {
                    cal.selected = (cal.selected + 1) % render::GEOMETRY_PARAMS.len();
                    true
                }
                _ => false,
            }
        };
        if changed {
            let payload = self.lock().calibration.clone();
            let _ = self.app.emit(CALIBRATION_EVENT, payload);
            self.redraw_keys();
            self.dial_dirty = true;
        }
    }

    fn on_foreground(&mut self, exe: String, title: String) {
        // the lock screen switches no profile; the screens follow `Msg::Locked`, because on the lock
        // screen other windows come to the front for a moment and made the screens flicker
        if self.locked || idle::is_lock_screen(&exe) {
            usage::switched("");
            return;
        }
        usage::switched(&exe);
        if self.lock().calibration.is_some() {
            return; // stay put while calibrating
        }
        // each hub that has a profile for it goes there; one that has none stays, or goes back to its own
        let (targets, same_app) = {
            let mut s = self.lock();
            let same_app = s.foreground == exe;
            s.foreground = exe.clone();
            // during a call the deck stays on the call's profile
            // during a call or while a draft is tried the deck stays where it is
            let stays = s.call_hold || s.trying.is_some();
            let own = (0..s.hubs()).filter(|h| !stays && s.wearer(*h) == *h);
            let targets: Vec<_> = own.filter_map(|h| Some((h, switch_target(&s.store, h, s.of(h), &exe, &title)?))).collect();
            (targets, same_app)
        };
        if !same_app {
            self.game_front = starter::is_game(&exe, "");
        }
        if !same_app && targets.iter().all(|(_, (_, app))| app.is_none()) && (targets.is_empty() || self.several()) {
            auto::on_foreground(&self.app, &exe, &title);
        }
        // only the title changed and it changes nothing: stay quiet (some apps retitle every second)
        let goes: Vec<(usize, String)> = {
            let mut s = self.lock();
            if same_app && !targets.is_empty() && targets.iter().all(|(h, (id, _))| s.of(*h).active.as_ref() == Some(id)) {
                return;
            }
            targets
                .into_iter()
                .filter_map(|(h, (id, app))| {
                    s.of_mut(h).auto_app = app;
                    (s.of(h).active.as_ref() != Some(&id)).then_some((h, id))
                })
                .collect()
        };
        if goes.is_empty() {
            let state = self.lock().state();
            publish_state(&self.app, state);
        }
        for (hub, id) in goes {
            let t = Instant::now();
            self.activate(hub, &id);
            let name = self.lock().store.profiles.get(&id).map(|p| p.name.clone()).unwrap_or_default();
            log::info!("foreground {exe} -> profile \"{name}\" drawn in {:?}", t.elapsed());
        }
    }

    /// The user picked a profile (on the deck, by a plugin): app profiles give back to it, then it
    /// shows. The start profile stays as it is ("Set as home" sets it; owner, 2026-10-22).
    fn choose(&mut self, id: &str) {
        let hub = {
            let mut s = self.lock();
            if !s.store.profiles.contains_key(id) {
                return;
            }
            let hub = match s.hub_worn(id) {
                Ok(hub) => hub,
                Err(e) => return log::info!("not picked: {e}"),
            };
            // as picking one in the window: a draft being tried is tried no more (the bar went on saying
            // "Trying" and no app switched the deck until Back; 2026-12-17)
            let ended = s.trying.as_ref().is_some_and(|t| t.profile != id) && s.end_try(hub);
            let new = s.picked_mut(hub).as_deref() != Some(id);
            s.pick(hub, id);
            if (ended || new)
                && let Err(e) = s.store.save_settings()
            {
                log::warn!("cannot save the picked profile: {e}");
            }
            hub
        };
        let name = self.lock().store.profiles.get(id).map(|p| p.name.clone()).unwrap_or_default();
        log::info!("picked on the deck: profile \"{name}\"");
        self.activate(hub, id);
    }

    fn activate(&mut self, hub: usize, id: &str) {
        let changed = {
            let mut s = self.lock();
            if !s.store.profiles.contains_key(id) {
                return;
            }
            let on = s.of_mut(hub);
            let changed = on.active.as_deref() != Some(id);
            if changed {
                on.page = None;
            }
            on.active = Some(id.to_string());
            changed
        };
        // effects from the "Lighting effect" action last until the profile changes
        if changed {
            self.lighting.retain(|(on, _), _| *on != hub);
        }
        self.gestures.clear();
        self.redraw();
        self.update_leds();
        self.want_integrations();
        let state = self.lock().state();
        publish_state(&self.app, state);
    }

    fn redraw(&mut self) {
        self.redraw_keys();
        self.dial_dirty = true;
    }

    /// Every hub's keys. With several, a scene that moves on another hub than the one used last takes the change into its next
    /// picture: a press would wait for all of them to be drawn before its action runs.
    fn redraw_keys(&mut self) {
        self.publish_looks();
        self.publish_saver();
        for hub in 0..self.scenes.len() {
            let next = self.several() && hub != self.touched && !self.blanked && self.arcade.is_none() && self.scenes[hub].canvas.is_some() && self.canvas_due(hub, Instant::now());
            if next {
                self.scenes[hub].keys_waiting = true;
            } else {
                self.draw_keys(hub);
            }
        }
    }

    /// Hub `hub`'s keys, drawn now: what changed goes out.
    fn draw_keys(&mut self, hub: usize) {
        let (started, drawn) = (Instant::now(), self.perf.panel);
        let snapshot = self.deck.snapshot();
        let user = self.app.state::<Placements>().all();
        let (profile, page) = self.worn(hub);
        self.draw_with(hub);
        let (geometry, calibrating, compare) = {
            let s = self.lock();
            match &s.calibration {
                Some(c) => (c.geometry, s.compare.is_none(), s.compare),
                None => (s.store.settings.panel, false, s.compare),
            }
        };
        // what keys' rules and label values read, once for this drawing (the lock is free here)
        let ruled = self.rules_now();
        // the keys module with the lowest numbers is its hub's main one: the living deck's preset and the
        // screensaver show there, and the window mirrors it live; a second keys module shows its own
        // keys without the scene, and goes dark while the screensaver runs (owner, 2026-11-02)
        let main_first = self.main_first(hub);
        // with several hubs the window mirrors the one it shows; one it shows without keys: the first one's
        let mirrored = if self.several() { self.lock().window } else { 0 };
        let mirrored = if self.several() && self.keys_of(mirrored).next().is_none() { self.seats.key_on(self.asked_first()).unwrap_or(0) } else { mirrored };
        // a question and a game are on the first keys module there is
        let asked_first = self.asked_first();
        let seats = self.seats.clone();
        for m in snapshot.modules.iter().filter(|m| m.kind == "keys" && seats.hub_of(&m.id) == hub) {
            // a test copy's virtual keys have no module: their picture is drawn for the window only
            let module = self.deck.module(&m.id);
            if module.is_none() && !mirror_only() {
                continue;
            }
            // a second keys module shows keys.15 .. keys.29 (owner, 2026-11-02); its pictures go
            // through a sender of its own
            let first = usize::from(m.first);
            let keys_group = first / 15;
            // its keys in the profile, for what is kept by a profile's control
            let own_first = if self.several() { usize::from(m.own()) } else { first };
            let main_keys = first == main_first;
            let mirror = main_keys && hub == mirrored;
            let rotation = content_rotation(m, &user, &self.slot_table);
            self.cuts_sideways[keys_group.min(api::DECK_MODULES - 1)] = rotation % 180 != 0;
            let mut looks: Vec<Look> = (0..15)
                .map(|i| {
                    let mut look = profile
                        .as_ref()
                        .and_then(|p| Some(self.face_id(p, page.as_deref(), first + i)).and_then(|id| Some((p.controls.get(&id)?, id))))
                        .map(|(b, id)| {
                            let state = self
                                .plugin_looks
                                .get(&id)
                                .and_then(|p| p.state)
                                .map(|n| n == 1)
                                .or_else(|| (b.action == actions::TOGGLE).then(|| self.toggle_on(&self.toggle_place(&id), b)))
                                .or_else(|| self.state_of(b));
                            // a Stream Deck action's state picks its picture, it is not HubDeck's red "on";
                            // nor is a key of two audio devices': both its icons say which one is in use
                            let pair = audio_pair(b);
                            let shown_state = if sdplugins::is_sd_action(&b.action) || pair.is_some() { None } else { state };
                            let look = self.plugin_look(&id, self.now_playing_look(b, b.look_for(shown_state)));
                            let look = self.joystick_look(b, self.sd_look(&id, b, look));
                            let look = match pair {
                                Some((first, second)) => Look { pair: Some((first, second, state == Some(true))), ..look },
                                None => look,
                            };
                            if b.action == cutout::ACTION
                                && let Some(spec) = cutout::Spec::of(&b.params)
                            {
                                return match &self.cuts {
                                    Some(c) => c.look_of(&id, look),
                                    None => cutout::resting(&spec, look),
                                };
                            }
                            if b.action == crank::ACTION
                                && let Some(on) = self.crank_on(&id)
                            {
                                return crank::key_look(on, &look);
                            }
                            if b.action == actions::AGENT {
                                let slot = (actions::param_f64(&b.params, "slot", 1.0).max(1.0) as usize) - 1;
                                return self.fleet.key_look(slot, &look, Instant::now(), self.fleet_sweep);
                            }
                            if b.action == live::ACTION {
                                return live::key_look(&b.params, look, live::value_key(&b.params).and_then(|k| self.values.get(&k)).map(String::as_str));
                            }
                            if b.action == savedclip::ACTION {
                                return savedclip::key_look(&b.params, look);
                            }
                            if b.action == states::ACTION {
                                let blink = (Instant::now().duration_since(self.fleet_sweep).as_millis() / agents::PULSE.as_millis()) % 2 == 1;
                                return states::key_look(&b.params, look, &self.values, blink);
                            }
                            match (self.monitor_value(&id, b), self.live_face(&id, b, Instant::now())) {
                                // a monitor key: the metric and its value instead of the label
                                (Some((metric, value)), _) => {
                                    // the value big, the metric's name under it, like a clock face (the dial draws it the same way)
                                    Look { label: Some(format!("{}\n{}", value.map(|v| metric.format(v)).unwrap_or_else(|| "–".into()), metric.name())), icon: None, face: true, ..look }
                                }
                                // a clock or timer: its text, big; a timer that ran out turns red
                                (None, Some(face)) => {
                                    // and blinks, twice a second, until a press (owner, 2026-10-16: it
                                    // should say more strongly that it ran out)
                                    let base = if face.done && Self::blink_on() { b.look_for(Some(true)) } else { look };
                                    let label = match face.second {
                                        Some(s) => format!("{}\n{s}", face.main),
                                        None => face.main,
                                    };
                                    let share = face.ring.or((b.action == actions::TIMER || b.action == actions::POMODORO).then_some(1.0));
                                    Look { label: Some(label), icon: None, image: None, face: true, share, ..base }
                                }
                                (None, None) => look,
                            }
                        })
                        .unwrap_or(Look { bg: Some("#000000".into()), ..Look::default() });
                    // looks by conditions and the values in the label
                    if !look.rules.is_empty() || look.label.as_deref().is_some_and(|l| l.contains('{')) {
                        let (sample, track, mic_muted, foreground) = &ruled;
                        let now = rules::Now {
                            sample: sample.as_ref(),
                            track: track.as_ref().map(|(t, a, p)| (t.as_str(), a.as_str(), *p)),
                            mic_muted: *mic_muted,
                            foreground,
                            clock: chrono::Local::now().naive_local(),
                            values: &self.values,
                        };
                        look = rules::apply(look, &now).0;
                    }
                    self.current_frame(&mut look);
                    if look.t > 0.0 {
                        look.t += render::motion_delay(look.motion.as_deref(), i);
                    }
                    look
                })
                .collect();
            // a question: its options on the first keys, the other keys dark (on the first keys module)
            if let Some(prompt) = self.lock().prompt.clone().filter(|p| first == asked_first && p.waiting()) {
                looks = (0..15)
                    .map(|i| match prompt.options.get(i) {
                        Some(option) => Look { label: Some(option.clone()), bg: Some("#2b2540".into()), fg: Some("#ffffff".into()), ..Look::default() },
                        None => Look { bg: Some("#000000".into()), ..Look::default() },
                    })
                    .collect();
            }
            // the Deck look view hides the icons for a look at the scene alone
            let bare = profile.as_ref().is_some_and(|p| self.lock().effects_trial.as_ref().is_some_and(|(id, _, until, bare)| *bare && *id == p.id && *until > Instant::now()));
            if bare {
                for look in looks.iter_mut() {
                    *look = Look::default();
                }
            }
            // a press just arrived, and the keys whose last press failed
            if let Some((i, at)) = self.press_flash
                && let Some(look) = i.checked_sub(first).and_then(|i| looks.get_mut(i))
            {
                (look.pressed, look.sprung) = if at.elapsed() < PRESS_DOWN { (true, false) } else { (false, true) };
            }
            for (i, look) in looks.iter_mut().enumerate() {
                let place = format!("{}|{}", profile.as_ref().map_or("", |p| p.id.as_str()), control_id(page.as_deref(), &format!("keys.{}", own_first + i)));
                look.failed = self.failed_keys.contains_key(&place);
            }
            // the tour points at a key: it turns white (the label and icon stay readable)
            if let Some(look) = self.lit_highlight().and_then(|c| c.strip_prefix("keys.")?.parse::<usize>().ok()?.checked_sub(first)).and_then(|i| looks.get_mut(i)) {
                *look = Look { bg: Some(HIGHLIGHT.into()), fg: Some("#111018".into()), icon_color: None, style: None, image: None, ..look.clone() };
            }
            // a game plays on the first keys module; a second one keeps its keys
            let game_screen = self.arcade.as_ref().filter(|_| first == asked_first).map(|a| a.screen(Instant::now()));
            // the screensaver: the living deck's layers of its scene on black keys
            let saver_on = self.scenes[hub].saver_on;
            let saver_effect = if saver_on && game_screen.is_none() { Some(self.saver_pick(hub).0) } else { None };
            let saver_scene = saver_effect.as_deref().and_then(|e| self.lock().saver_effects(hub, e));
            // or the user's own picture across the keys; a second keys module goes dark beside it
            let saver_picture = saver_effect.as_deref().and_then(saver::picture).map(|image| profile::PanelContent::Picture { image: image.to_string() });
            let saver_dark = saver_scene.is_some() || saver_picture.is_some();
            let game_panel = game_screen.as_ref().and_then(|g| g.panel.clone());
            let looks = match game_screen {
                Some(g) => g.keys,
                None if saver_dark => vec![Look { bg: Some("#000000".into()), ..Look::default() }; 15],
                None => looks,
            };
            // the parts of windows: their pictures are laid over their keys, unless something else has the keys
            let asked = self.lock().prompt.as_ref().is_some_and(|p| first == asked_first && p.waiting());
            // a sheet lies over the keys of the hub that asked for it
            let sheet_here = main_keys && self.sheet.is_some() && self.sheet_hub == hub;
            let cut_keys: Vec<(usize, String, Option<String>, bool)> = profile
                .as_ref()
                .filter(|_| self.cuts.is_some() && !asked && !bare && !saver_dark && !self.blanked && self.arcade.is_none() && !self.hush.on() && !sheet_here)
                .map_or_else(Vec::new, |p| {
                    (0..15)
                        .filter_map(|i| {
                            let id = self.face_id(p, page.as_deref(), first + i);
                            let b = p.controls.get(&id).filter(|b| b.action == cutout::ACTION)?;
                            Some((i, id, b.look.label.clone(), looks[i].pressed))
                        })
                        .collect()
                });
            // the desks' keys: drawn over theirs, too
            let desk_keys = profile
                .as_ref()
                .filter(|_| !asked && !bare && !saver_dark && !self.blanked && self.arcade.is_none() && !self.hush.on() && !sheet_here)
                .map_or_else(Vec::new, |p| desks::Desks::keys(p, page.as_deref(), first, own_first, &looks, &self.lock().store.settings.language));
            // screens off: black keys (the backlight is never set to 0, see apply_screens)
            // a sheet over the main keys: nothing is drawn behind it
            // someone is here: the key that said so alone on a dark deck, nothing behind it either
            let alone = self.hush.on() && !self.blanked;
            let sheet = sheet_here || alone;
            let looks = if alone {
                let mut dark = vec![Look { bg: Some("#000000".into()), ..Look::default() }; 15];
                if let Some(own) = self.hush.key().and_then(|k| k.checked_sub(first)).and_then(|i| dark.get_mut(i)) {
                    *own = self.hush_look();
                }
                dark
            } else if self.blanked || sheet {
                vec![Look { bg: Some("#000000".into()), ..Look::default() }; 15]
            } else {
                looks
            };
            let game_panel = game_panel.filter(|_| !self.blanked);
            // a plugin's panel picture wins over the profile's
            let plugin_panel = self.plugin_panel.clone().filter(|_| self.arcade.is_none()).map(|(image, _)| profile::PanelContent::Picture { image });
            let panel_content =
                if saver_dark { saver_picture.filter(|_| main_keys) } else { plugin_panel.or_else(|| profile.as_ref().filter(|_| self.arcade.is_none()).and_then(|p| p.panel.clone())) };
            let panel_content = panel_content.filter(|_| !self.blanked && !sheet).map(|c| match c {
                profile::PanelContent::Picture { image } => {
                    let mut look = Look { image: Some(image), ..Look::default() };
                    self.current_frame(&mut look);
                    profile::PanelContent::Picture { image: look.image.unwrap_or_default() }
                }
                other => other,
            });
            if let (Some(CompareVariant::A), Some(module)) = (compare, &module) {
                // the first version: one 72x72 image per key
                for (i, look) in looks.iter().enumerate() {
                    let svg = render::key_svg(look, rotation);
                    if let Err(e) = self.renderer.jpeg_with(&svg, Some(85)).and_then(|jpeg| module.send_all(&report::key_image(i as u8, &jpeg, module.output_len)).map_err(|e| e.to_string())) {
                        log::warn!("draw key {i}: {e}");
                    }
                }
                self.sent.remove(&m.id);
                continue;
            }
            // a program that opens, a place being kept: a light at the key's edge
            let edges = if sheet || self.blanked || saver_on || asked || bare || self.arcade.is_some() {
                Vec::new()
            } else {
                self.key_edges(profile.as_ref().map_or("", |p| p.id.as_str()), page.as_deref(), first, own_first)
            };
            // a held key has the dial: the others stand back
            // (those of its own hub)
            let of_hub = |key: &usize| !self.several() || seats.key_on(*key) == Some(hub);
            let held = self.lent_key().filter(of_hub).filter(|_| !sheet && !self.blanked && !saver_dark && self.arcade.is_none());
            let lit = self.next_key(page.as_deref(), first).filter(|_| held.is_none() && !sheet && !self.blanked && !saver_on && self.arcade.is_none() && !self.hush.on());
            // so do they from a window looked at
            let held = held.or_else(|| self.sheet.as_ref().filter(|_| sheet_here)?.looked_at().map(|(key, ..)| first + key)).or_else(|| self.desk_looked().filter(of_hub).filter(|_| !sheet));
            // moving pictures keep the full quality too (owner, 2026-10-26; at 80 the encoder halved the colour and Firefox's icon showed it);
            // a living scene too heavy for 24 pictures a second goes a few steps lower, in full colour (`pace.rs`; owner, 2026-12-23)
            let gifs = looks.iter().any(|l| l.image.as_deref().is_some_and(|i| i.contains('#')));
            let motion = looks.iter().any(|l| l.t > 0.0);
            // the window plays GIFs itself; the screensaver and built-in motion it takes from here
            // (the screensaver drawn in the window grew WebView2 by 45 MB a minute, 2026-10-16)
            // (of several hubs, the one it shows)
            if m.hub.is_none() || mirror {
                self.keys_mirror_slow = WINDOW_PLAYS_GIFS && gifs && !motion && !saver_on;
            }
            let quality = (compare == Some(CompareVariant::C)).then_some(100);
            // one full-panel image: ~11 ms over USB and all keys change at once
            let mut tiles: Option<Vec<Arc<render::Tile>>> = None;
            let svg = match (&panel_content, calibrating) {
                (_, true) => render::calibration_svg(&geometry),
                _ if game_panel.is_some() => render::panel_body_svg(game_panel.as_deref().unwrap_or(""), rotation),
                (Some(content), false) => {
                    self.clock_shown = clock_now();
                    let history: Vec<f32> = match content {
                        profile::PanelContent::Graph { metric } => self.samples.iter().filter_map(|s| s.get(*metric)).collect(),
                        _ => Vec::new(),
                    };
                    render::panel_content_svg(content, rotation, &self.clock_shown, &history)
                }
                // the keys as tiles: a key that did not change is not drawn again
                (None, false) => {
                    // with the living deck's effects every key is drawn in its layers, so the
                    // canvas goes between its background and its content
                    let trial = profile.as_ref().and_then(|p| self.lock().shown_effects(p).cloned());
                    let fx = saver_scene.as_ref().or(trial.as_ref()).filter(|e| e.active() && !self.blanked && !sheet && game_panel.is_none());
                    // a second keys module: plain keys, the main module's scene left as it is
                    let scene = main_keys && fx.is_some();
                    // the presses are counted by the profile's own numbers
                    let counted_first = if self.several() { own_first } else { 0 };
                    if let Some(fx) = fx.filter(|_| main_keys) {
                        let moving = &mut self.scenes[hub];
                        match &mut moving.canvas {
                            // the same layers: their options may have moved (a slider), live
                            Some(c) if c.is_for(fx) => c.update(fx),
                            _ => {
                                moving.canvas = canvas::Canvas::new(fx);
                                moving.canvas_made = true;
                                // each scene starts at the full quality, whatever the one before needed
                                self.pace.retain(|id, _| seats.hub_of(id) != hub);
                                moving.no_canvas = moving.canvas.is_none().then(Instant::now);
                            }
                        }
                        // another page of the same profile: the page-turn layer gets the old picture
                        let here = (profile.as_ref().map(|p| p.id.clone()).unwrap_or_default(), page.clone());
                        if moving.canvas_page.as_ref().is_some_and(|(p, pg)| *p == here.0 && *pg != here.1)
                            && let Some(c) = &mut moving.canvas
                        {
                            c.page_turned();
                        }
                        // how rarely each key of this page is pressed (the owner's counts): eyes and
                        // the spider like the keys he never touches
                        if moving.canvas_page.as_ref() != Some(&here) || moving.canvas.as_ref().is_some_and(|c| c.fresh()) {
                            let counts = presses::counts(&here.0);
                            let mut rare = [1.0f32; 15];
                            for (i, r) in rare.iter_mut().enumerate() {
                                let id = control_id(page.as_deref(), &format!("keys.{}", counted_first + i));
                                let n = counts.iter().find(|(c, _)| *c == id).map_or(0, |(_, n)| n.count);
                                *r = 1.0 / (1.0 + n as f32 / 8.0);
                            }
                            if let Some(c) = &mut moving.canvas {
                                c.set_rare(rare);
                            }
                        }
                        moving.canvas_page = Some(here);
                    } else if main_keys && !sheet {
                        self.scenes[hub].canvas = None;
                    }
                    let mut looks = looks;
                    if scene && self.scenes[hub].canvas.is_some() {
                        for l in &mut looks {
                            l.t = l.t.max(0.0001);
                        }
                    }
                    let t = self.tiles.entry(m.id.clone()).or_default().of(&looks, rotation, &geometry);
                    let mut sig = String::with_capacity(400);
                    for t in &t {
                        use std::fmt::Write as _;
                        let _ = write!(sig, "{:x},{},{} ", t.svg.mark, t.x, t.y);
                    }
                    if let Some(cuts) = self.cuts.as_ref().filter(|_| !cut_keys.is_empty()) {
                        sig += &format!("<!--cuts {}-->", cuts.frame);
                    }
                    if !desk_keys.is_empty() {
                        sig += &self.desks.sign(&desk_keys);
                    }
                    if let Some(key) = held {
                        sig += &format!("<!--held {key}-->");
                    }
                    if let Some((key, k)) = lit {
                        sig += &format!("<!--next {key} {k}-->");
                    }
                    for (key, light, _) in &edges {
                        sig += &format!("<!--edge {key} {light:.3?}-->");
                    }
                    if main_keys {
                        let now = Instant::now();
                        // a sheet is a page of its own: it comes and goes as pages do
                        let place = self.sheet.as_ref().filter(|_| sheet_here).map(sheet::Sheet::page).or_else(|| page.clone());
                        let here = (profile.as_ref().map(|p| p.id.clone()).unwrap_or_default(), place);
                        // a scene with its own page turn (the living deck's "flip") does it itself
                        let own = !sheet && trial.as_ref().is_some_and(|fx| fx.stack().iter().any(|l| l.kind == "flip"));
                        let still = own || self.blanked || saver_on || self.arcade.is_some();
                        let set = self.lock().store.settings.motion_on(hub);
                        let moving = &mut self.scenes[hub];
                        moving.motion.settings = set;
                        moving.motion.arrive(here, self.sent_panels.get(&m.id).or(moving.panel_moving.as_ref()), still, now);
                        if let Some(open) = self.sheet.as_mut().filter(|_| sheet_here) {
                            sig += &open.sign();
                        }
                        if moving.motion.moving(now) {
                            moving.motion_was.0 = true;
                            moving.motion_frame += 1;
                            sig += &format!("<!--motion {}-->", moving.motion_frame);
                        }
                    }
                    let moving = &mut self.scenes[hub];
                    let (stands, made) = (moving.stands(), std::mem::take(&mut moving.canvas_made));
                    if scene && let Some(c) = &mut moving.canvas {
                        let places: Vec<canvas::KeyPlace> = (0..15)
                            .map(|i| {
                                let (x, y, w, h) = geometry.key_rect(i);
                                canvas::KeyPlace { x, y, w, h }
                            })
                            .collect();
                        // while it waits for the others the same picture of it lies behind what changed
                        if !stands || made {
                            c.step(&places, canvas::down_for(rotation));
                            moving.canvas_frame += 1;
                        }
                        sig += &format!("<!--canvas {}-->", moving.canvas_frame);
                    }
                    tiles = Some(t);
                    sig
                }
            };
            let svg = if quality.is_some() { format!("{svg}<!--q100-->") } else { svg };
            if self.sent.get(&m.id) == Some(&svg) {
                continue;
            }
            let drawing = Instant::now();
            // the keys' tiles: only the keys that changed go out, each cut from the same panel
            // picture at the square the deck shows a key image in, at the full quality (2026-10-26:
            // the whole panel at 98 took 55-58 ms to send and 22.7 % of a core)
            if let Some(t) = &tiles {
                // a break: Back alone on a dark deck, the scene waits
                let painted = self.renderer.panel_pixmap_with(t, if main_keys && !alone { self.scenes[hub].canvas.as_mut() } else { None });
                let paint = drawing.elapsed();
                self.perf.paint_time += paint;
                let layer_costs = if main_keys { self.scenes[hub].canvas.as_mut().map(|c| c.costs()).unwrap_or_default() } else { Default::default() };
                if main_keys && self.scenes[hub].motion.wants_cover() {
                    let picture = profile::PanelContent::Picture { image: images::COVER_REF.into() };
                    let drawn = images::uri(images::COVER_REF).and_then(|_| self.renderer.pixmap(&render::panel_content_svg(&picture, rotation, "", &[])).ok());
                    self.scenes[hub].motion.cover(drawn.map(resvg::tiny_skia::Pixmap::take));
                }
                let mut moved = motion::Shown::Keys;
                let painted = painted.map(|mut pixmap| {
                    if let Some(open) = self.sheet.as_mut().filter(|_| sheet_here) {
                        open.paint(&self.renderer, &mut pixmap, &geometry, rotation);
                    }
                    if let Some(cuts) = self.cuts.as_mut().filter(|_| !cut_keys.is_empty()) {
                        cuts.paint(&self.renderer, &mut pixmap, &geometry, rotation, &cut_keys);
                    }
                    if !desk_keys.is_empty() {
                        self.desks.paint(&self.renderer, &mut pixmap, &geometry, rotation, &desk_keys);
                    }
                    if let Some(key) = held {
                        let rects = (0..15).map(|i| (first + i, geometry.key_rect(i)));
                        grip_deck::stand_back(pixmap.data_mut(), render::PANEL_W as usize, rects, key);
                    }
                    if let Some((key, k)) = lit {
                        next::paint(pixmap.data_mut(), render::PANEL_W as usize, geometry.key_rect(key), f32::from(k) / 12.0);
                    }
                    for (key, light, tone) in &edges {
                        opening::paint(pixmap.data_mut(), render::PANEL_W as usize, geometry.key_rect(*key), *light, *tone, rotation);
                    }
                    if main_keys {
                        moved = self.scenes[hub].motion.draw(pixmap.data_mut(), &geometry, rotation % 180 == 0, Instant::now());
                    }
                    pixmap
                });
                match painted {
                    // the cover stands: sent once, the keys go on behind it
                    Ok(pixmap) if moved == motion::Shown::Cover && self.sent_panels.get(&m.id).is_some_and(|old| old.as_slice() == pixmap.data()) => {
                        self.sent.insert(m.id.clone(), svg);
                    }
                    Ok(pixmap) => {
                        // a picture on the way goes whole and lighter; it is not one to compare the next with, so what
                        // stands after it goes whole again, at the full quality
                        if moved != motion::Shown::Keys {
                            self.sent_panels.remove(&m.id);
                        }
                        if main_keys {
                            self.scenes[hub].panel_moving = (moved == motion::Shown::Moving).then(|| pixmap.data().to_vec());
                        }
                        let quality = if moved == motion::Shown::Moving { Some(motion::QUALITY) } else { quality };
                        // no scene here: the next one starts at the full quality
                        let moves = main_keys && self.scenes[hub].canvas.is_some();
                        if !moves {
                            self.pace.remove(&m.id);
                        }
                        let scene = moves.then(|| self.pace.entry(m.id.clone()).or_default().quality());
                        let keys = self.sent_panels.get(&m.id).and_then(|old| render::changed_keys(old, pixmap.data(), &geometry));
                        let window = crate::tray::main_open(&self.app);
                        let result = match (keys, &module) {
                            (Some(keys), Some(module)) if quality.is_none() => {
                                let mut reports = Vec::new();
                                for i in &keys {
                                    match render::key_slot_jpeg(&pixmap, *i) {
                                        Ok(jpeg) => reports.extend(report::key_image(*i as u8, &jpeg, module.output_len)),
                                        Err(e) => log::warn!("draw key {i}: {e}"),
                                    }
                                }
                                if !reports.is_empty() {
                                    picture_sender(Screen::Keys, keys_group).send(m.id.clone(), module.clone(), reports);
                                }
                                if let Some(old) = self.sent_panels.get_mut(&m.id) {
                                    render::copy_key_slots(old, pixmap.data(), &keys);
                                }
                                // the window's mirror needs the whole picture, only while it is open;
                                // its JPEG is made when it goes to the window
                                if window && mirror {
                                    self.mirror_keys_pixmap(profile.as_ref().map(|p| p.id.as_str()), page.as_deref(), &m.id, &pixmap, &geometry);
                                }
                                Ok(None)
                            }
                            _ => render::encode_panel(&pixmap, &geometry, quality.or(scene).unwrap_or(render::KEY_QUALITY)).map(|jpeg| {
                                self.perf.quality = quality.or(scene).unwrap_or(render::KEY_QUALITY);
                                if quality.is_none() && scene.is_some() {
                                    self.pace.entry(m.id.clone()).or_default().weighed(jpeg.len(), Instant::now());
                                }
                                if let Some(module) = &module {
                                    picture_sender(Screen::Keys, keys_group).send(m.id.clone(), module.clone(), report::panel_image(&jpeg, module.output_len));
                                }
                                Some(jpeg)
                            }),
                        };
                        // what the deck has now, to compare the next picture with; the one before it is drawn on next
                        let done = match &result {
                            Ok(Some(_)) if moved != motion::Shown::Moving => self.sent_panels.insert(m.id.clone(), pixmap.take()),
                            _ => Some(pixmap.take()),
                        };
                        if let Some(done) = done {
                            self.renderer.give_back(done);
                        }
                        self.perf.panel += 1;
                        self.perf.watch.drawn(false, Instant::now());
                        self.perf.panel_time += drawing.elapsed();
                        frame_cost_note(layer_costs, paint, drawing.elapsed().saturating_sub(paint));
                        match result {
                            Ok(jpeg) => {
                                self.sent.insert(m.id.clone(), svg);
                                if let Some(jpeg) = jpeg.filter(|_| mirror) {
                                    self.mirror_keys(profile.as_ref().map(|p| p.id.as_str()), page.as_deref(), &m.id, &jpeg, &geometry);
                                }
                            }
                            Err(e) => log::warn!("draw keys: {e}"),
                        }
                    }
                    Err(e) => log::warn!("draw keys: {e}"),
                }
                continue;
            }
            self.sent_panels.remove(&m.id);
            let jpeg = self.renderer.jpeg_with(&svg, quality);
            self.perf.panel += 1;
            self.perf.watch.drawn(false, Instant::now());
            self.perf.panel_time += drawing.elapsed();
            match jpeg {
                // sent on the keys' own thread, so the dial and the next frame do not wait for USB
                Ok(jpeg) => {
                    if let Some(module) = &module {
                        picture_sender(Screen::Keys, keys_group).send(m.id.clone(), module.clone(), report::panel_image(&jpeg, module.output_len));
                    }
                    self.sent.insert(m.id.clone(), svg);
                    // the window mirrors one keys module (the lowest numbers); another shows its keys' looks there
                    if mirror {
                        self.mirror_keys(profile.as_ref().map(|p| p.id.as_str()), page.as_deref(), &m.id, &jpeg, &geometry);
                    }
                }
                Err(e) => log::warn!("draw keys: {e}"),
            }
        }
        if self.perf.panel > drawn {
            self.scenes[hub].drew(false, started.elapsed());
        }
    }

    /// What is drawn from here on is for hub `hub`: its icons and letters, and its dial's face.
    fn draw_with(&mut self, hub: usize) {
        let own = if hub > 0 { Some(self.lock().store.settings.text_on(hub)) } else { None };
        render::own_text(own.as_ref());
        self.drawn_for = hub;
    }

    fn on_now_playing(&mut self, track: Option<media::Track>) {
        match track {
            Some(t) => {
                log::info!(
                    "now playing: {} - {} ({}, cover {})",
                    t.artist,
                    t.title,
                    if t.playing { "playing" } else { "paused" },
                    t.cover.as_ref().map_or("none".to_string(), |(m, b)| format!("{m} {} B", b.len()))
                );
                let same = self.now_playing.as_ref().is_some_and(|(title, artist, _)| *title == t.title && *artist == t.artist);
                if !same {
                    spotify::track_changed();
                }
                // a play/pause change of the same track comes without the cover: keep the one we have
                if !same || t.cover.is_some() {
                    images::set_cover(t.cover.as_ref().map(|(m, b)| (m.as_str(), b.as_slice())));
                }
                self.now_playing = Some((t.title, t.artist, t.playing));
                self.now_music = t.music;
            }
            None => {
                images::set_cover(None);
                self.now_playing = None;
            }
        }
        self.remember_song();
        self.song_moment();
        if self.shows(actions::NOW_PLAYING) != (false, false) {
            self.redraw_keys();
            self.dial_dirty = true;
        }
    }

    /// Whether a key to be seen, and the dials that say one thing each, show what this action has to show.
    fn shows(&self, action: &str) -> (bool, bool) {
        let s = self.lock();
        let has = |p: &Profile, id: &str| p.controls.get(id).is_some_and(|b| b.action == action);
        let keys = (0..self.scenes.len()).any(|h| s.on_hub(h).is_some_and(|p| self.keys_of(h).any(|i| has(p, &self.face_id(p, s.of(h).page.as_deref(), i)))));
        let dial = if self.several() {
            s.worn().any(|p| p.controls.iter().any(|(id, b)| b.action == action && id.starts_with("dial") && !id.contains(':')))
        } else {
            s.on_hub(0).is_some_and(|p| has(p, "dial"))
        };
        (keys, dial)
    }

    /// What is going on that keeps a song's cover off hub `hub`'s keys.
    fn cover_kept_off(&self, hub: usize) -> motion::Around {
        let s = self.lock();
        motion::Around {
            call: self.in_call.is_some(),
            game: self.arcade.is_some() || self.game_front,
            saver: self.scenes[hub].saver_on,
            dark: self.blanked || self.hush.on(),
            busy: s.calibration.is_some() || s.prompt.as_ref().is_some_and(|p| p.waiting()) || s.highlight.is_some() || s.effects_trial.is_some() || self.sheet.is_some() && self.sheet_hub == hub,
        }
    }

    /// A new song: its cover over the keys for a moment, its colours on the knobs and the edge while it plays.
    fn song_moment(&mut self) {
        let now = Instant::now();
        let track = self.now_playing.as_ref().map(|(title, artist, _)| format!("{artist}\n{title}"));
        let playing = self.now_playing.as_ref().is_some_and(|(_, _, playing)| *playing);
        // the first song the player names after a start was on already
        let just_started = now.duration_since(self.begun) < Duration::from_secs(10);
        self.see_song(just_started, now);
        let mut sings = false;
        for hub in 0..self.scenes.len() {
            let set = self.lock().store.settings.motion_on(hub);
            // a film in a browser is no song, unless he wants it (Wesley, Discord; owner, 2026-12-28)
            let counts = self.now_music || set.song_any;
            let motion = &mut self.scenes[hub].motion;
            motion.settings = set;
            let fresh = motion.plays(track.as_deref(), playing, counts && images::cover_small().is_some(), just_started, now);
            if fresh && !self.cover_kept_off(hub).quiet() {
                let first = if self.several() { self.main_first(hub) } else { 0 };
                let player = {
                    let s = self.lock();
                    let page = s.of(hub).page.as_deref();
                    s.on_hub(hub).and_then(|p| (0..15).find(|i| p.controls.get(&self.face_id(p, page, first + *i)).is_some_and(|b| b.action == actions::NOW_PLAYING)))
                };
                self.scenes[hub].motion.sing(player, now);
                sings = true;
            }
        }
        if sings {
            self.tip("song");
            self.redraw_keys();
        }
        self.update_leds();
    }

    /// The song moved on: the dial's ring is drawn again when it moved by a percent or more.
    fn on_progress(&mut self, p: Option<(f32, f32, bool)>) {
        // while scrubbing (and a moment after), the player's own reading is older than the dial
        if self.seek_to.is_some() || self.seek_sent.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
            return;
        }
        self.progress = p.map(|(at, of, playing)| (at, of, playing, Instant::now()));
        if self.progress_share().map(|v| (v * 1000.0) as u16).is_some_and(|v| self.progress_drawn.is_none_or(|d| v.abs_diff(d) >= 10)) || (self.progress.is_none() && self.progress_drawn.is_some()) {
            self.dial_dirty |= self.shows(actions::NOW_PLAYING).1;
        }
    }

    /// Tell the player where to go once the dial has stood still for a moment.
    fn send_seek(&mut self, now: Instant) {
        if let Some((at, turned)) = self.seek_to
            && now.duration_since(turned) >= Duration::from_millis(180)
        {
            self.seek_to = None;
            self.seek_sent = Some(now);
            std::thread::spawn(move || {
                if let Err(e) = media::seek_to(f64::from(at)) {
                    log::warn!("seek: {e}");
                }
            });
        }
    }

    /// How much of the song has played now (0..=1), from the last reading.
    fn progress_share(&self) -> Option<f32> {
        let (at, of, playing, read) = self.progress?;
        let at = if playing { at + read.elapsed().as_secs_f32() } else { at };
        Some((at / of).clamp(0.0, 1.0))
    }

    fn on_metrics(&mut self, sample: monitor::Sample) {
        self.samples.push_back(sample);
        while self.samples.len() > monitor::HISTORY {
            self.samples.pop_front();
        }
        let graph = self.lock().worn().any(|p| matches!(p.panel, Some(profile::PanelContent::Graph { .. })));
        let (keys, dial) = self.shows(actions::MONITOR);
        if keys || graph {
            self.redraw_keys();
        }
        if dial {
            self.dial_dirty = true;
        }
    }

    /// The metric a "System monitor" binding shows, with its latest value.
    fn monitor_value(&self, control: &str, binding: &Binding) -> Option<(monitor::Metric, Option<f32>)> {
        (binding.action == actions::MONITOR).then(|| {
            let metric = self.monitor_pick.get(control).copied().unwrap_or_else(|| monitor::Metric::from_param(actions::param_str(&binding.params, "metric")));
            // read only while something shows it
            match metric {
                monitor::Metric::Net => traffic::want_net(),
                monitor::Metric::Disk => traffic::want_disk(),
                _ => {}
            }
            (metric, self.samples.back().and_then(|s| s.get(metric)))
        })
    }

    /// The id whose binding a key shows now: its own, or its hold's or double press's (`stacked.rs`).
    fn face_id(&self, p: &Profile, page: Option<&str>, key: usize) -> String {
        self.stacked.shown(p, &control_id(page, &format!("keys.{key}")))
    }

    /// What a clock or timer shows now; None for other actions.
    fn live_face(&self, control: &str, binding: &Binding, now: Instant) -> Option<LiveFace> {
        let p = &binding.params;
        match binding.action.as_str() {
            actions::CLOCK => {
                // a hold's clock is a clock of its own: what the key's own was turned to, or its stopwatch, is not on it
                let state = self.clocks.get(control).filter(|_| !control.contains(':'));
                // a stopwatch that runs or was stopped shows instead of the time
                if let Some(d) = state.and_then(|c| c.stopwatch(now)) {
                    let polish = self.lock().store.settings.language.starts_with("pl");
                    let caption = match (state.is_some_and(timer::ClockState::running), polish) {
                        (true, false) => "Stopwatch",
                        (true, true) => "Stoper",
                        (false, false) => "Stopwatch · stopped",
                        (false, true) => "Stoper · zatrzymany",
                    };
                    return Some(LiveFace { main: timer::stopwatch_text(d), second: Some(caption.to_string()), ring: None, done: false });
                }
                let show = state.and_then(|c| c.view).map_or(actions::param_str(p, "show"), |v| timer::CLOCK_VIEWS[v]);
                let hours = match state.and_then(|c| c.h12) {
                    Some(true) => "12",
                    Some(false) => "24",
                    None => actions::param_str(p, "hours"),
                };
                let (main, second) = timer::world_clock(chrono::Utc::now(), chrono::Local::now().naive_local(), show, hours, actions::param_str(p, "zone"), actions::param_str(p, "zone2"));
                Some(LiveFace { main, second, ring: None, done: false })
            }
            actions::POMODORO => {
                let fresh = timer::pomodoro_of(p);
                let pomo = self.pomodoros.get(control.split(':').next().unwrap_or(control)).unwrap_or(&fresh);
                let polish = self.lock().store.settings.language.starts_with("pl");
                Some(LiveFace { main: pomo.timer.label(now), second: Some(pomo.phase(polish).to_string()), ring: Some(pomo.timer.fraction(now)), done: false })
            }
            actions::TIMER => {
                let fresh = timer::Timer::new(timer::total_of(p));
                let place = self.lock().place(control);
                let t = self.timers.get(&place).unwrap_or(&fresh);
                let caption = binding.look.label.clone().filter(|l| !l.trim().is_empty());
                // not started yet: no ring, so a press shows at once (owner, 2026-10-14: "25:00" stayed the
                // same for the first second and the press felt a second late)
                let fresh_now = !t.running() && t.remaining(now) == t.total;
                Some(LiveFace { main: t.label(now), second: caption, ring: (!fresh_now).then(|| t.fraction(now)), done: t.finished(now) && t.running() })
            }
            counter::ACTION => {
                let (active, own) = self.lock().place(control);
                let (main, second) = counter::face(binding, &format!("{active}|{own}"));
                Some(LiveFace { main, second, ring: None, done: false })
            }
            _ => None,
        }
    }

    /// The half second a ringing timer shows its alarm look.
    fn blink_on() -> bool {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(true, |d| (d.as_millis() / 500) % 2 == 0)
    }

    /// A key bound to "Now playing" shows the cover and the title.
    fn now_playing_look(&self, binding: &Binding, look: Look) -> Look {
        match (&self.now_playing, binding.action == actions::NOW_PLAYING) {
            (Some((title, _, _)), true) => Look { image: images::uri(images::COVER_REF).map(|_| images::COVER_REF.to_string()), label: Some(title.clone()), icon: Some("music".into()), ..look },
            _ => look,
        }
    }

    /// A plugin's program ended: the picture it held over all the keys and the lights it set go with it (one
    /// that crashed left the deck behind its last picture until a restart of HubDeck; 2026-12-17).
    fn on_plugin_gone(&mut self, plugin: &str) {
        if self.plugin_panel.as_ref().is_some_and(|(_, by)| by == plugin) {
            self.plugin_panel = None;
            self.redraw_keys();
        }
        let lights = self.plugin_leds.len();
        self.plugin_leds.retain(|_, (_, by)| by != plugin);
        if self.plugin_leds.len() != lights {
            self.update_leds();
        }
    }

    fn on_plugin(&mut self, plugin: &str, m: serde_json::Value) {
        let context = m["context"].as_str().or(m["control"].as_str()).unwrap_or("").to_string();
        let mut look = self.plugin_looks.get(&context).cloned().unwrap_or_default();
        match m["event"].as_str().unwrap_or("") {
            "setTitle" => look.title = m["title"].as_str().map(str::to_string),
            "flash" => {
                // Stream Deck's showOk / showAlert: a short sign on the key would need its own timer
                log::debug!("plugin {plugin}: {} on {context}", if m["ok"] == true { "ok" } else { "alert" });
                return;
            }
            "openUrl" => {
                if let Some(url) = m["url"].as_str().filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                    && !crate::automation::blocks_opening(url)
                {
                    let _ = tauri_plugin_opener::open_url(url, None::<&str>);
                }
                return;
            }
            "sdSettings" => {
                // a Stream Deck plugin or its settings page saved the control's settings
                let settings = m["settings"].clone();
                let saved = {
                    let mut s = self.lock();
                    let (active, own) = s.place(&context);
                    match s.store.profiles.get(&active).cloned() {
                        Some(mut p) => match p.controls.get_mut(&own) {
                            // whose control it is now: the answer may come after the deck went to another profile
                            Some(b) if b.params != settings && b.action.split_once('/').is_some_and(|(p, _)| p == plugin) => {
                                b.params = settings;
                                s.store.save_profile(p).is_ok()
                            }
                            _ => false,
                        },
                        None => false,
                    }
                };
                if saved {
                    let state = self.lock().state();
                    publish_state(&self.app, state);
                }
                return;
            }
            "sdFeedback" => {
                // a layout's items by their keys: the big text, the title, a bar (docs/STREAMDECK-PLUGINS.md)
                let (value, title, bar) = sdplugins::feedback_parts(&m["feedback"]);
                if let Some(cover) = sdplugins::feedback_cover(&m["feedback"]) {
                    look.cover = Some(cover);
                } else if m["feedback"].get("icon").is_some() {
                    // the layout's picture went back to a glyph: no cover any more
                    look.cover = None;
                }
                if let Some(strip) = m["strip"].as_str().filter(|s| images::safe_data_uri(s)) {
                    look.strip = Some(strip.to_string());
                }
                let old = look.feedback.clone().unwrap_or_default();
                look.feedback = Some((bar.or(old.0), value.unwrap_or(old.1), title.unwrap_or(old.2)));
                // knobs have no screen: what they set shows on the dial, but only while they are turned
                // or pressed (a song's clock ticking on a knob must not take the dial)
                let dial = if self.several() { context.starts_with("dial") } else { context == "dial" || context.ends_with("/dial") };
                if !dial && sdplugins::touched_lately(&context) {
                    let (v, main, t) = look.feedback.clone().unwrap_or_default();
                    // the user's own label for the knob names it on the dial ("Spotify 45%")
                    let own = self.lock().binding(&context).and_then(|b| b.look.label.clone()).filter(|l| !l.trim().is_empty());
                    let t = own.unwrap_or(t);
                    let caption = [t, main].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
                    self.feedback = Some((Feedback { value: v, caption }, Instant::now()));
                }
                self.dial_dirty = true;
            }
            "setImage" => look.image = m["image"].as_str().filter(|i| images::safe_data_uri(i)).map(str::to_string),
            "setState" => {
                // a number is a state index; true/false is Hubdeck's own on/off, stored as 1 and 0
                look.state = m["state"].as_u64().map(|n| u8::try_from(n).unwrap_or(u8::MAX)).or_else(|| m["state"].as_bool().map(u8::from));
            }
            "showFeedback" => {
                let caption = m["caption"].as_str().unwrap_or("").to_string();
                self.feedback = Some((Feedback { value: m["value"].as_f64().map(|v| v as f32), caption }, Instant::now()));
                self.dial_dirty = true;
                return;
            }
            // the plugin turns the pages of the layout it brought
            "sdSwitch" => {
                let asked = {
                    let s = self.lock();
                    (0..s.hubs()).find_map(|h| Some((h, sdprofiles::page_asked(s.on_hub(h)?, plugin, &m["payload"])?)))
                };
                if let Some((hub, page)) = asked {
                    self.show_page(hub, page);
                }
                return;
            }
            "switchProfile" => {
                if let Some(id) = m["profile"].as_str() {
                    let id = self.lock().store.profiles.values().find(|p| p.id == id || p.name == id).map(|p| p.id.clone());
                    match id {
                        Some(id) => self.choose(&id),
                        None => plugins::send_to(plugin, serde_json::json!({"event": "error", "message": "no such profile"})),
                    }
                }
                return;
            }
            "log" => {
                log::info!("plugin {plugin}: {}", m["message"].as_str().unwrap_or(""));
                return;
            }
            "setLed" => {
                let color = m["color"].as_str().and_then(leds::parse_hex);
                match color {
                    Some(c) => self.plugin_leds.insert(context.clone(), (c, plugin.to_string())),
                    None => self.plugin_leds.remove(&context),
                };
                self.update_leds();
                return;
            }
            "setPanelImage" => {
                self.plugin_panel = m["image"].as_str().filter(|i| images::safe_data_uri(i)).map(|i| (i.to_string(), plugin.to_string()));
                self.redraw_keys();
                return;
            }
            "agent" => {
                if self.fleet.report(&m, Instant::now()) {
                    self.redraw_keys();
                    self.update_leds();
                    self.dial_dirty = true;
                }
                return;
            }
            "playGames" => {
                self.set_playing(m["on"].as_bool().unwrap_or(true));
                return;
            }
            "run" => {
                // a stored binding or an action, run by a plugin or a script (`run.rs`): no hand
                // touched the deck, so it wakes no screen, ends no screensaver and counts no press
                let checked = {
                    let s = self.lock();
                    run::check(&s.store, &s.shown_profiles(), &m).and_then(|r| run::on_deck(r, &s.seats))
                };
                match checked {
                    Ok(r) => {
                        for event in r.events {
                            self.fire_binding(&r.id, &r.binding, event);
                        }
                    }
                    Err((_, message)) => plugins::send_to(plugin, serde_json::json!({"event": "error", "message": message})),
                }
                return;
            }
            other => {
                plugins::send_to(plugin, serde_json::json!({"event": "error", "message": format!("unknown event {other:?}")}));
                return;
            }
        }
        if context.is_empty() {
            return;
        }
        if self.plugin_looks.get(&context) != Some(&look) {
            self.plugin_looks.insert(context, look);
            self.redraw_keys();
            self.dial_dirty = true;
        }
    }

    /// A control's look with what a plugin or the local API set on it.
    fn plugin_look(&self, id: &str, look: Look) -> Look {
        match self.plugin_looks.get(id) {
            Some(p) => Look { label: p.title.clone().or(look.label), image: p.image.clone().or(look.image), ..look },
            None => look,
        }
    }

    /// What plugins show on the active profile's controls, for the window's drawing of the deck
    /// (it draws saved looks; these change while HubDeck runs). Sent when it changes.
    fn publish_looks(&mut self) {
        // of the hub the window shows, by its profile's own names
        let hub = if self.several() { self.lock().window } else { 0 };
        let profile = self.lock().profile_now(hub);
        let several = self.several();
        let seats = self.seats.clone();
        let own = |id: &String| if several { seats.owner(id).1 } else { id.clone() };
        let mut now: HashMap<String, Look> = HashMap::new();
        let id = profile.as_ref().map(|p| p.id.clone()).unwrap_or_default();
        if let Some(p) = profile {
            for (id, b) in p.controls.iter().filter(|(_, b)| plugins::is_plugin_action(&b.action)) {
                let look = self.sd_look(id, b, self.plugin_look(id, b.look_for(None)));
                now.insert(own(id), look);
            }
            // keys whose look follows conditions or shows values (`rules.rs`): as the deck shows them
            let ruled = p.controls.iter().filter(|(_, b)| !b.look.rules.is_empty() || b.look.label.as_deref().is_some_and(|l| l.contains('{'))).collect::<Vec<_>>();
            if !ruled.is_empty() {
                let (sample, track, mic_muted, foreground) = self.rules_now();
                let at = rules::Now {
                    sample: sample.as_ref(),
                    track: track.as_ref().map(|(t, a, p)| (t.as_str(), a.as_str(), *p)),
                    mic_muted,
                    foreground: &foreground,
                    clock: chrono::Local::now().naive_local(),
                    values: &self.values,
                };
                for (id, b) in ruled {
                    now.insert(own(id), rules::apply(b.look_for(None), &at).0);
                }
            }
        }
        let mut sent = LIVE_LOOKS.lock().unwrap_or_else(|e| e.into_inner());
        if sent.0 != id || sent.1 != now {
            *sent = (id.clone(), now.clone());
            let _ = self.app.emit("engine://looks", serde_json::json!({"profile": id, "looks": now}));
        }
    }

    /// A Stream Deck action's look: what its plugin set, else its manifest's picture and title for
    /// the current state (the whole key, as on a Stream Deck).
    fn sd_look(&self, id: &str, binding: &Binding, look: Look) -> Look {
        let index = self.plugin_looks.get(id).and_then(|p| p.state).or_else(|| sdplugins::kept_state(&binding.action, id));
        let Some((image, title)) = sdplugins::state_look(&binding.action, index) else { return look };
        let set = self.plugin_looks.get(id);
        let image = set.and_then(|p| p.image.clone()).or(look.image.clone()).or(image);
        // a plugin that draws its own title (ShowTitle false) has the label in its picture already
        let label = if sdplugins::shows_title(&binding.action) { set.and_then(|p| p.title.clone()).or(look.label.clone()).or(title) } else { None };
        let fit = if image.is_some() && look.fit.is_none() { Some("fill".to_string()) } else { look.fit.clone() };
        Look { image, label, fit, icon: None, ..look }
    }

    /// Tell plugins which of their controls are on screen now.
    fn report_visible(&mut self) {
        let mut now = HashMap::new();
        let mut titles = HashMap::new();
        for hub in 0..self.scenes.len() {
            let (Some(p), page) = self.worn(hub) else { continue };
            for (id, b) in &p.controls {
                let base = id.split(':').next().unwrap_or(id);
                let on_page = match base.split_once('/') {
                    Some((pg, _)) => page.as_deref() == Some(pg),
                    None => !(base.starts_with("keys.") && page.is_some()),
                };
                if let (true, Some((plugin, action))) = (on_page, b.action.split_once('/')) {
                    now.insert(id.clone(), (plugin.to_string(), action.to_string(), b.params.clone()));
                    if sdplugins::is_sd_action(&b.action) {
                        titles.insert(id.clone(), (plugin.to_string(), action.to_string(), b.params.clone(), sdplugins::title_of(&b.action, b.look.label.as_deref())));
                    }
                }
            }
        }
        // what a plugin set on a control that now shows something else is gone with it
        for gone in plugins::set_visible(now) {
            self.plugin_looks.remove(&gone);
        }
        plugins::set_titles(titles);
    }

    /// Start or end game mode. Ending gives the deck back to the profile.
    fn set_playing(&mut self, on: bool) {
        if on == self.arcade.is_some() || (on && !games::GAMES_ENABLED) {
            return;
        }
        self.arcade = on.then(|| {
            let mut a = games::Arcade::new(&self.data_dir);
            a.set_modules(self.deck.snapshot().modules.iter().map(|m| m.kind.to_string()).collect());
            a
        });
        self.lock().playing = on;
        self.gestures.clear();
        self.sent.clear();
        self.leds_sent.clear();
        self.redraw_keys();
        self.update_leds();
        self.dial_dirty = true;
        let state = self.lock().state();
        publish_state(&self.app, state);
        log::info!("game mode {}", if on { "on" } else { "off" });
    }

    fn on_game_input(&mut self, control: &str, event: InputEvent) {
        let now = Instant::now();
        let Some(arcade) = self.arcade.as_mut() else { return };
        let index = |c: &str| c.rsplit('.').next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
        match (control.split('.').next().unwrap_or(""), event) {
            ("dial", InputEvent::Press(down)) => arcade.dial_press(down, now),
            ("dial", InputEvent::Turn(d)) => arcade.input(games::Input::Dial(d), now),
            ("keys", InputEvent::Press(down)) => arcade.input(games::Input::Key { index: index(control), down }, now),
            ("knobs", InputEvent::Turn(d)) => arcade.input(games::Input::Knob(index(control), d), now),
            ("knobs", InputEvent::Press(true)) => arcade.input(games::Input::DialClick, now),
            ("rollers", InputEvent::Turn(d)) => arcade.input(games::Input::Roller(index(control), d), now),
            ("faders", InputEvent::Slide(v)) => arcade.input(games::Input::Fader(index(control), v), now),
            _ => {}
        }
        self.redraw_keys();
        self.dial_dirty = true;
    }

    /// Keep the OBS connection open while the active profile has OBS controls.
    fn want_integrations(&mut self) {
        self.report_visible();
        // what any hub shows
        let worn: Vec<Arc<Profile>> = (0..self.scenes.len()).filter_map(|h| self.lock().profile_now(h)).collect();
        let any = |is: &dyn Fn(&Binding) -> bool| worn.iter().any(|p| p.controls.values().any(is));
        obs::want(any(&|b| b.action.starts_with("obs.") || savedclip::wants_obs(b) || live::wants_obs(b)));
        streamlabs::want(any(&|b| b.action.starts_with("streamlabs.")));
        spotify::follow(self.lock().store.profiles.values().any(|p| p.controls.values().any(|b| b.action == "spotify.like")));
        spotify::watch(any(&|b| b.action == "spotify.like"));
        // CPU temperature and non-NVIDIA GPUs come from LibreHardwareMonitor (Linux: the kernel's
        // sensors, which also tell an AMD card's memory): read them only when shown
        let linux = cfg!(target_os = "linux");
        let sensor_metric = |m: &str| matches!(m, "cpuTemp" | "gpu" | "gpuTemp") || (linux && m == "vram");
        monitor::want_sensors(worn.iter().any(|p| {
            p.controls.values().any(|b| b.action == actions::MONITOR && sensor_metric(actions::param_str(&b.params, "metric")))
                || match p.panel {
                    Some(profile::PanelContent::Graph { metric }) => {
                        matches!(metric, monitor::Metric::CpuTemp | monitor::Metric::Gpu | monitor::Metric::GpuTemp) || (linux && metric == monitor::Metric::Vram)
                    }
                    _ => false,
                }
        }));
        // Home Assistant entities whose state a key shows, or a look's rule waits for
        let shown = |b: &Binding| (b.action == "ha.toggle").then(|| actions::param_str(&b.params, "entity").trim().to_string());
        let mut entities: Vec<String> = worn.iter().flat_map(|p| p.controls.values()).flat_map(|b| shown(b).into_iter().chain(rules::entities(&b.look))).filter(|e| e.contains('.')).collect();
        entities.sort();
        entities.dedup();
        homeassistant::watch(entities);
        self.watch_live();
    }

    /// Fetch the live values on screen: the shown page's keys and the dial (a worker starts the
    /// first time one is shown). A page opened from the deck needs it too, or its values stay "…"
    /// (8bitcanvascode, Discussions #3, 2026-10-19).
    fn watch_live(&self) {
        let ha_url = self.lock().store.settings.ha_url.clone().unwrap_or_default();
        let shown: Vec<_> = (0..self.scenes.len())
            .filter_map(|h| {
                let (profile, page) = self.worn(h);
                // its own keys and dial; with one hub the first of each, as they always were
                let (first, dial) = if self.several() { (self.main_first(h), self.dial_by(h)) } else { (0, "dial".into()) };
                Some((profile?, page, first, dial))
            })
            .collect();
        live::show(&shown, &ha_url);
    }

    /// A step's condition, checked when the step is due (unknown conditions hold).
    fn condition_holds(&self, when: &str) -> bool {
        let obs = |k: &str| self.integration.get(k).copied().unwrap_or(false);
        match when {
            "" => true,
            "micMuted" => volume::is_muted(&volume::Target::Mic).unwrap_or(false),
            "micOn" => !volume::is_muted(&volume::Target::Mic).unwrap_or(false),
            "soundMuted" => volume::is_muted(&volume::Target::System).unwrap_or(false),
            "soundOn" => !volume::is_muted(&volume::Target::System).unwrap_or(false),
            "obsRecording" => obs("obs:record"),
            "obsNotRecording" => !obs("obs:record"),
            "obsStreaming" => obs("obs:stream"),
            "obsNotStreaming" => !obs("obs:stream"),
            other => {
                log::warn!("unknown step condition {other:?}");
                true
            }
        }
    }

    /// The state source of a binding, if its action has one.
    fn state_key(binding: &Binding) -> Option<String> {
        match binding.action.as_str() {
            "core.mic" => Some("mic".into()),
            "core.audioDevice" => {
                let p = &binding.params;
                let device = actions::param_str(p, "device").trim().to_lowercase();
                (!device.is_empty()).then(|| format!("audio:{}:{}", actions::param_str(p, "kind"), device))
            }
            "core.volume" => match binding.params.get("target").and_then(|t| t.as_str()) {
                Some("app") => binding.params.get("app").and_then(|a| a.as_str()).filter(|a| !a.trim().is_empty()).map(|a| format!("volume:app:{}", a.trim())),
                Some("mic") => Some("mic".into()),
                _ => Some("volume:system".into()),
            },
            _ => None,
        }
    }

    /// Ask the system for the state of every stateful key on screen; true when one changed.
    fn refresh_states(&mut self) -> bool {
        // a toggle's first steps too: their state tells which side the toggle is on
        let mut wanted: Vec<String> = {
            let dials = self.dial_ids();
            let s = self.lock();
            if s.on_hub(0).is_none() && !self.several() {
                return false;
            }
            (0..self.keys_on_deck())
                .map(|i| s.id_of(&format!("keys.{i}")))
                .chain(dials)
                .filter_map(|id| s.binding(&id).cloned())
                .flat_map(|b| {
                    let first = if b.action == actions::TOGGLE { toggle_first(&b) } else { Vec::new() };
                    std::iter::once(b).chain(first)
                })
                .filter_map(|b| Self::state_key(&b))
                .collect()
        };
        wanted.sort();
        wanted.dedup();
        let mut changed = false;
        // which audio devices are the defaults now (one call per kind)
        let mut defaults: HashMap<bool, Vec<audiodev::Device>> = HashMap::new();
        for key in &wanted {
            if let Some(rest) = key.strip_prefix("audio:") {
                let (kind, name) = rest.split_once(':').unwrap_or(("output", rest));
                let input = kind == "input";
                let list = defaults.entry(input).or_insert_with(|| audiodev::now(input));
                let on = audiodev::find(list, name).is_some_and(|d| d.default);
                if self.states.insert(key.clone(), on) != Some(on) {
                    changed = true;
                }
            }
        }
        for key in wanted.iter().filter(|k| !k.starts_with("audio:")) {
            let target = match key.as_str() {
                "mic" => volume::Target::Mic,
                "volume:system" => volume::Target::System,
                k => volume::Target::App(k.trim_start_matches("volume:app:").to_string()),
            };
            // an app that plays nothing has no audio session: treat it as not muted
            let on = volume::is_muted(&target).unwrap_or(false);
            if self.states.insert(key.clone(), on) != Some(on) {
                changed = true;
            }
        }
        self.states.retain(|k, _| wanted.contains(k));
        changed
    }

    /// Whether a toggle ran its first steps last (the next press runs the second). Read from the
    /// system when its first steps have a state HubDeck can read (an audio device, mute, a light,
    /// OBS recording), so it follows a change made elsewhere or a restart of the PC; else the side
    /// it remembers.
    fn toggle_on(&self, key: &str, binding: &Binding) -> bool {
        let read: Vec<bool> = toggle_first(binding).iter().filter_map(|b| self.state_of(b)).collect();
        toggle_side(&read, self.toggles.get(key).copied())
    }

    fn state_of(&self, binding: &Binding) -> Option<bool> {
        let p = &binding.params;
        let text = |k: &str| actions::param_str(p, k).trim().to_string();
        match binding.action.as_str() {
            // a day mode is on while its profile shows
            actions::DAY_MODE => (!text("profile").is_empty()).then(|| self.lock().shown_profiles().contains(&text("profile").as_str())),
            "obs.record" => Some(self.integration.get("obs:record").copied().unwrap_or(false)),
            "obs.stream" => Some(self.integration.get("obs:stream").copied().unwrap_or(false)),
            "obs.mute" => Some(self.integration.get(&format!("obs:mute:{}", text("input"))).copied().unwrap_or(false)),
            "obs.scene" => Some(self.values.get("obs:scene").is_some_and(|live| *live == text("scene"))),
            "obs.source" => self.integration.get(&format!("obs:source:{}/{}", text("scene"), text("source"))).copied(),
            "twitch.chatMode" => self.integration.get(&format!("twitch:mode:{}", text("mode"))).copied(),
            "twitch.shield" => self.integration.get("twitch:shield").copied(),
            "streamlabs.record" => Some(self.integration.get("sl:record").copied().unwrap_or(false)),
            "streamlabs.stream" => Some(self.integration.get("sl:stream").copied().unwrap_or(false)),
            "streamlabs.replayBuffer" => Some(self.integration.get("sl:replayBuffer").copied().unwrap_or(false)),
            "streamlabs.studioMode" => Some(self.integration.get("sl:studio").copied().unwrap_or(false)),
            "streamlabs.mute" => Some(self.integration.get(&format!("sl:mute:{}", text("input"))).copied().unwrap_or(false)),
            "streamlabs.scene" => Some(self.values.get("sl:scene").is_some_and(|live| *live == text("scene"))),
            "streamlabs.source" => self.integration.get(&format!("sl:source:{}/{}", text("scene"), text("source"))).copied(),
            "obs.recordPause" => Some(self.integration.get("obs:recordPaused").copied().unwrap_or(false)),
            "obs.virtualCam" => Some(self.integration.get("obs:virtualCam").copied().unwrap_or(false)),
            "obs.replayBuffer" => Some(self.integration.get("obs:replayBuffer").copied().unwrap_or(false)),
            "obs.studioMode" => Some(self.integration.get("obs:studio").copied().unwrap_or(false)),
            "obs.sceneCollection" => Some(self.values.get("obs:collection").is_some_and(|v| *v == text("collection"))),
            "obs.profile" => Some(self.values.get("obs:profile").is_some_and(|v| *v == text("profile"))),
            "obs.filter" => self.integration.get(&format!("obs:filter:{}/{}", text("source"), text("filter"))).copied(),
            "ha.toggle" => Some(self.integration.get(&format!("ha:{}", text("entity"))).copied().unwrap_or(false)),
            "spotify.like" => Some(self.integration.get("spotify:liked").copied().unwrap_or(false)),
            "core.audioDevice" if !text("device").is_empty() => Some(self.states.get(&format!("audio:{}:{}", text("kind"), text("device").to_lowercase())).copied().unwrap_or(false)),
            a if plugins::is_plugin_action(a) => None,
            _ => Self::state_key(binding).map(|k| self.states.get(&k).copied().unwrap_or(false)),
        }
    }

    /// Another PC (or a sync tool) changed the profiles folder: read the profiles again.
    fn check_profiles_folder(&mut self) {
        let dir = self.lock().store.dir().to_path_buf();
        // a folder that cannot be listed now (a network drive away) changes nothing
        let Some(stamp) = profile::folder_stamp(&dir) else { return };
        if self.profiles_stamp.replace(stamp).is_none_or(|before| before == stamp) {
            return;
        }
        {
            let mut s = self.lock();
            let unread = !s.store.reload_profiles();
            drop(s);
            // a file held by the sync tool at this moment: looked at again at the next checks, for a minute
            self.profiles_retry = if unread { self.profiles_retry.saturating_add(1) } else { 0 };
            if unread && self.profiles_retry < 15 {
                self.profiles_stamp = Some(0);
            }
            let mut s = self.lock();
            for hub in 0..s.hubs() {
                if s.of(hub).active.as_ref().is_none_or(|id| !s.store.profiles.contains_key(id)) {
                    let home = s.store.home_of(s.wearer(hub));
                    let on = s.of_mut(hub);
                    (on.active, on.page) = (home, None);
                }
            }
        }
        log::info!("profiles folder changed: profiles read again");
        self.want_integrations();
        self.redraw_keys();
        self.update_leds();
        self.dial_dirty = true;
        let state = self.lock().state();
        publish_state(&self.app, state);
    }

    /// Turn screens and LEDs off or on as the lock screen and idle time ask.
    fn check_blank(&mut self) {
        let settings = self.lock().store.settings.clone();
        let deck_idle = self.last_deck_input.elapsed();
        let system_idle = idle::system_idle();
        let idle = system_idle.map_or(deck_idle, |sys| sys.min(deck_idle));
        // the deck alone cannot tell a break from work at the keyboard
        if system_idle.is_some() && self.away.over(idle, self.locked) {
            self.greet();
            self.next_after(&next::Event::Back(chrono::Timelike::hour(&chrono::Local::now())));
        }
        let blank = self.arcade.is_none() && idle::should_blank(self.locked, settings.blank_when_locked, idle, settings.blank_after_minutes);
        let nobody_looks = !blank && idle >= Duration::from_secs(600);
        gpu::renew(nobody_looks);
        // the next frame makes it again, its clock at nought
        for scene in &mut self.scenes {
            if scene.canvas.as_ref().is_some_and(|c| c.worn(nobody_looks)) {
                log::info!("living deck: the scene starts anew after hours of running (its clock grows coarse)");
                scene.canvas = None;
            }
            if scene.dial_scene.as_ref().is_some_and(|d| d.worn(nobody_looks)) {
                scene.dial_scene = None;
            }
        }
        // the screensaver: after its idle minutes, unless the screens are off or a game runs; each hub's after its own
        for hub in 0..self.scenes.len() {
            // a preview is on the hub the window shows
            let preview = self.previews(hub);
            let (effect, minutes) = self.saver_pick(hub);
            let saver = !blank
                && self.arcade.is_none()
                && !self.hush.on()
                && (preview || (!effect.is_empty() && self.lock().trying.is_none() && deck_idle >= Duration::from_secs(u64::from(minutes.max(1)) * 60)));
            // another screensaver while one runs (a preview, his profile's own): the dial and the lights
            // take its colour, the keys its scene
            if saver && self.scenes[hub].saver_on && effect != self.scenes[hub].saver_running {
                log::info!("screensaver now ({effect})");
                self.scenes[hub].saver_running = effect.clone();
                self.dress_again();
            }
            if saver != self.scenes[hub].saver_on {
                self.scenes[hub].saver_on = saver;
                self.scenes[hub].saver_running = if saver { effect.clone() } else { String::new() };
                if saver {
                    log::info!("screensaver on ({effect})");
                } else {
                    log::info!("screensaver off");
                }
                // the dial and the lights take its look, and give it back
                self.dress_again();
            }
        }
        if blank != self.blanked {
            self.blanked = blank;
            log::info!("screens {}", if blank { "off" } else { "on" });
            self.dress_again();
        }
        self.apply_screens();
    }

    /// The user is back: Mochi greets them (owner's pick, 2026-12-21).
    fn greet(&mut self) {
        if self.pet.greet(Instant::now(), chrono::Timelike::hour(&chrono::Local::now())) {
            self.dial_dirty = true;
        }
    }

    /// The screensaver ends now, at a touch.
    fn end_saver(&mut self) {
        self.lock().saver_preview = None;
        for scene in &mut self.scenes {
            scene.saver_on = false;
            scene.saver_running = String::new();
        }
        self.dress_again();
    }

    /// The keys, the dial and the lights drawn as the profile has them: after dark screens or a screensaver.
    /// At a touch only the keys were: the lights stayed dark, or in the screensaver's colour, until something
    /// else drew them (2026-12-17).
    fn dress_again(&mut self) {
        self.redraw_keys();
        self.dial_dirty = true;
        self.leds_sent.clear();
        self.update_leds();
    }

    /// Send the backlight the settings ask for to each keys and dial module that does not have it
    /// yet (a new module, a changed setting).
    fn apply_screens(&mut self) {
        // screens off draw black images: brightness 0 wedged the dial, then the keys, at screen locks
        // on the owner's Mac (2026-10-14; they took no command after it until reseated)
        let level = self.lock().store.settings.screen_brightness.clamp(1, 100);
        let mut sent_any = false;
        for m in self.deck.snapshot().modules.iter().filter(|m| m.kind == "keys" || m.kind == "dial") {
            if self.backlight_sent.get(&m.id) == Some(&level) {
                continue;
            }
            let Some(module) = self.deck.module(&m.id) else { continue };
            if let Some(r) = mh_protocol::report::backlight(module.kind(), level)
                && let Err(e) = module.send(&r)
            {
                // tried once: a module that does not answer must not hold up every tick for its
                // timeout (5 s each); it gets the level again when it comes back
                log::warn!("backlight {}: {e}", m.id);
            }
            self.backlight_sent.insert(m.id.clone(), level);
            sent_any = true;
        }
        if sent_any && !self.blanked {
            self.leds_sent.clear();
            self.update_leds();
        }
    }

    /// A press on a session key says on the dial which session it is and what it waits for; the
    /// sessions dial turns through them. It no longer pulls the terminal forward: that took a fake
    /// Alt press past Windows' focus lock (owner, 2026-10-16: no workarounds).
    fn agent_input(&mut self, binding: &Binding, event: InputEvent) {
        let session = match (binding.action.as_str(), event) {
            (actions::AGENTS, InputEvent::Turn(d)) => {
                self.fleet.scroll(d as i32);
                self.dial_dirty = true;
                return;
            }
            (actions::AGENTS, InputEvent::Press(true)) => self.fleet.selected_session().map(|s| (s.project.clone(), s.state, s.tool.clone())),
            (_, InputEvent::Press(true)) => {
                let slot = (actions::param_f64(&binding.params, "slot", 1.0).max(1.0) as usize) - 1;
                self.fleet.by_slot(slot).map(|s| (s.project.clone(), s.state, s.tool.clone()))
            }
            _ => return,
        };
        let caption = match session {
            Some((project, state, Some(tool))) if state == agents::State::Permission => format!("{project}: {} ({tool})", state.word()),
            Some((project, state, _)) => format!("{project}: {}", state.word()),
            None => "No session here".to_string(),
        };
        self.feedback = Some((Feedback { value: None, caption }, Instant::now()));
        self.dial_dirty = true;
    }

    /// The preset's scene for the dial made, kept or let go, and its next picture asked for.
    fn pace_dial_scene(&mut self, hub: usize, now: Instant) {
        // the screensaver's clock stands on the screensaver's scene, when that has one for the dial; a dial that stays
        // as it is keeps its own, a dark one has none
        let saver = self.scenes[hub].saver_on.then(|| (self.saver_dial(hub).0, self.saver_pick(hub).0));
        let layer = {
            let s = self.lock();
            let own = s.on_hub(hub).and_then(|p| s.shown_effects(p));
            match &saver {
                Some((dial, _)) if dial == "off" => None,
                Some((dial, effect)) if dial == "clock" => {
                    // the switch in Look counts for the screensaver, too
                    let kept_off = own.is_some_and(|fx| fx.dial == Some(false));
                    s.saver_effects(hub, effect).filter(|_| !kept_off).as_ref().and_then(dialscene::layer_of)
                }
                _ => own.and_then(dialscene::layer_of),
            }
        };
        let dials = self.deck.snapshot().modules.iter().any(|m| m.kind == "dial" && self.hub_of(m) == hub);
        let layer = layer.filter(|_| dials && !self.blanked && self.arcade.is_none());
        let scene = &mut self.scenes[hub];
        match layer {
            Some(layer) => {
                if scene.dial_scene.as_ref().is_none_or(|d| !d.is_for(&layer)) {
                    scene.dial_scene = dialscene::DialScene::new(layer);
                }
                let every = scene.dial_every();
                if scene.dial_scene.is_some() && !scene.stands() && scene.dial_scene_next.is_none_or(|at| now >= at) {
                    scene.dial_due = true;
                    scene.dial_scene_next = Some(scene.dial_scene_next.map_or(now, |at| on_beat(at - every, every, now)) + every);
                }
            }
            None if scene.dial_scene.is_some() => {
                scene.dial_scene = None;
                scene.dial_due = true;
            }
            None => {}
        }
        if scene.dial_scene.is_none() || scene.stands() {
            scene.dial_scene_next = None;
        }
        // the lights' answer to a press: a few steps, then as they were
        if let Some(at) = scene.answered {
            if now.duration_since(at) > leds::ANSWER {
                scene.answered = None;
            }
            self.update_leds();
        }
    }

    /// Whether the living deck has a picture to draw now: while its canvas moves, or to make the canvas. One that
    /// could not be made (no graphics card here, every layer left out) is tried again now and then, not at every
    /// wake: on such a PC a preset took 2-4 % of a core instead of 0.3 for keys that stood still (2026-12-17).
    fn canvas_due(&self, hub: usize, now: Instant) -> bool {
        const AGAIN: Duration = Duration::from_secs(10);
        if self.sheet.is_some() && self.sheet_hub == hub || self.hush.on() {
            return false; // it covers the scene
        }
        let scene = &self.scenes[hub];
        match &scene.canvas {
            Some(c) => c.busy() && !scene.stands(),
            None => scene.no_canvas.is_none_or(|at| now.saturating_duration_since(at) >= AGAIN),
        }
    }

    /// Advance animated GIFs whose next frame is due, and the panel clock once a minute.
    /// What the keys show, for the weekly usage report (only after a yes): the profile's preset or the
    /// screensaver, by name. Nothing while the screens are dark, a game runs or no keys are attached.
    fn note_shown(&self) {
        if !insights::counting() {
            return;
        }
        let dark = self.blanked || self.arcade.is_some() || self.keys_on_deck() == 0;
        // (of several hubs the first one's: the report counts hours, not hubs)
        let saver_on = self.scenes[0].saver_on;
        let saver = saver_on.then(|| self.saver_pick(0).0);
        let s = self.lock();
        let profile = s.on_hub(0);
        let look = profile.and_then(|p| p.effects.as_ref()).filter(|e| e.active()).map(|e| e.theme.clone().unwrap_or_default());
        insights::note_shown(if dark { None } else { profile.map(|p| (p.id.as_str(), look.as_deref(), saver.as_deref())) });
        // how long each action stands on the page that shows and on the dial
        if insights::stood_due() {
            let of = |id: &str| s.binding(id).map(|b| b.action.as_str());
            let seen = !self.blanked && self.arcade.is_none() && !saver_on;
            let keys: Vec<&str> = (0..self.keys_on_deck()).filter(|_| seen).filter_map(|i| of(&s.id_of(&format!("keys.{i}")))).collect();
            let dials = self.dial_ids();
            let dial: Vec<&str> = dials.iter().filter(|_| seen).filter_map(|id| of(id)).collect();
            insights::note_stood(&keys, &dial);
        }
    }

    fn animate(&mut self, now: Instant) {
        for hub in 0..self.scenes.len() {
            self.pace_dial_scene(hub, now);
        }
        self.note_shown();
        self.update_highlight(now);
        // a look tried and not renewed (the window closed mid-try): the deck and the lights go back
        let trial_over = {
            let mut s = self.lock();
            let over = s.effects_trial.as_ref().is_some_and(|(_, _, until, _)| now >= *until);
            if over {
                s.effects_trial = None;
            }
            over
        };
        if trial_over {
            self.redraw_keys();
            self.update_leds();
        }
        // sessions waiting for a permission blink; silent ones are dropped after hours
        // sessions and app items waiting for the user pulse on their keys
        if (self.fleet.pulsing() || states::any_waiting(&self.values)) && now.duration_since(self.fleet_pulse) >= agents::PULSE {
            self.fleet_pulse = now;
            self.redraw_keys();
        }
        let closed = now.duration_since(self.fleet_alive) >= Duration::from_secs(20) && {
            self.fleet_alive = now;
            self.fleet.forget_closed()
        };
        if closed || now.duration_since(self.fleet_sweep) >= Duration::from_secs(60) && self.fleet.forget_stale(now) {
            self.redraw_keys();
            self.dial_dirty = true;
        }
        let running_timer = self.timers.values().any(|t| t.running()) || self.pomodoros.values().any(|p| p.timer.running());
        // a change of page or a cover on the way: on a page where nothing else moves, too (2026-12-22: the cards stood
        // still half turned on a profile without a clock, a scene or a moving picture)
        let across = self.scenes.iter_mut().any(|s| s.motion.moving(now) || s.motion.lit(now) || s.motion_was != (false, false) || s.motion.singing());
        // each hub with its profile and page
        let worn: Vec<(usize, Arc<Profile>, Option<String>)> = {
            let mut s = self.lock();
            // nothing that moves (pictures, clocks, timers): no copy of the profile every tick
            let moving = (0..self.scenes.len()).filter_map(|h| Some((h, s.on_hub(h)?))).any(|(h, p)| {
                self.scenes[h].saver_on
                    || p.panel.is_some()
                    || s.shown_effects(p).is_some_and(|e| e.active())
                    || p.controls.values().any(|b| {
                        b.look.image.is_some()
                            || !b.look.rules.is_empty()
                            || b.look.label.as_deref().is_some_and(|l| l.contains('{'))
                            || b.look.motion.is_some()
                            || b.look_on.as_ref().is_some_and(|l| l.motion.is_some())
                            || b.action == actions::CLOCK
                            || b.action == actions::TIMER
                            || b.action == actions::POMODORO
                            || b.action == counter::ACTION
                            || b.action == savedclip::ACTION
                            || b.action == gallery::ACTION
                            || b.action == pet::ACTION
                            || (b.action == live::ACTION && actions::param_str(&b.params, "dial") == "scene")
                    })
            });
            // (with several hubs a change may wait for its hub's next picture)
            let waits = self.several() && self.scenes.iter().any(|s| s.keys_waiting);
            if !moving && !running_timer && !across && !waits {
                return;
            }
            (0..self.scenes.len()).filter(|h| !self.several() || self.seats.any_on(*h)).filter_map(|h| Some((h, s.profile_now(h)?, s.of(h).page.clone()))).collect()
        };
        if worn.is_empty() {
            return;
        }
        // the pictures on screen now: the panel picture, or the keys of this page, and the dial
        let dials = self.dial_ids();
        let shown: Vec<(Vec<String>, Vec<String>)> = worn
            .iter()
            .map(|(hub, profile, page)| {
                // the screensaver's own picture is the one that plays while it runs
                let saver_picture = if self.scenes[*hub].saver_on && self.arcade.is_none() { saver::picture(&self.saver_pick(*hub).0).map(str::to_string) } else { None };
                let mut names: Vec<String> = match &profile.panel {
                    _ if saver_picture.is_some() => saver_picture.into_iter().collect(),
                    Some(profile::PanelContent::Picture { image }) => vec![image.clone()],
                    Some(profile::PanelContent::Clock | profile::PanelContent::Graph { .. }) => Vec::new(),
                    None => self.keys_of(*hub).filter_map(|i| profile.controls.get(&self.face_id(profile, page.as_deref(), i))?.look.image.clone()).collect(),
                };
                // every dial's own picture: a second one's stood still (Discord, 2026-12-25)
                let dial_images = pictures_of(profile, &dials);
                names.extend(dial_images.iter().filter(|n| !names.contains(n)).cloned().collect::<Vec<_>>());
                (names, dial_images)
            })
            .collect();
        self.frames.retain(|n, _| shown.iter().any(|(names, _)| names.contains(n)));
        let mut dial_due = false;
        let mut turned: Vec<String> = Vec::new();
        for name in shown.iter().flat_map(|(names, _)| names) {
            if turned.contains(name) {
                continue;
            }
            let Some(delays) = images::animation(name) else { continue };
            let entry = self.frames.entry(name.clone()).or_insert((0, now + delays[0]));
            if now >= entry.1 {
                *entry = next_frame(&delays, *entry, now);
                dial_due |= shown.iter().any(|(_, dial_images)| dial_images.contains(name));
                turned.push(name.clone());
            }
        }
        let mut due: Vec<usize> = Vec::new();
        for ((hub, profile, page), (names, _)) in worn.iter().zip(&shown) {
            let hub = *hub;
            let mut keys_due = turned.iter().any(|n| names.contains(n));
            // keys with built-in motion on this page: a new picture at the moving keys' pace
            if profile.panel.is_none()
                && self
                    .keys_of(hub)
                    .any(|i| profile.controls.get(&self.face_id(profile, page.as_deref(), i)).is_some_and(|b| b.look.motion.is_some() || b.look_on.as_ref().is_some_and(|l| l.motion.is_some())))
            {
                keys_due = true;
            }
            if matches!(profile.panel, Some(profile::PanelContent::Clock)) && self.clock_shown != clock_now() {
                keys_due = true;
            }
            // the living deck's canvas: a new picture while it moves (at rest, a ripple that died out,
            // nothing is drawn)
            if profile.panel.is_none() && self.lock().shown_effects(profile).is_some_and(|e| e.active()) && self.canvas_due(hub, now) {
                keys_due = true;
            }
            // the screensaver's scene moves as the living deck does, the dial's clock with the minute
            if self.scenes[hub].saver_on && self.arcade.is_none() {
                let effect = self.saver_pick(hub).0;
                if self.lock().saver_effects(hub, &effect).is_some() && self.canvas_due(hub, now) {
                    keys_due = true;
                }
                // the dial's clock with its colon, twice a second
                if self.clock_beat != Self::blink_on() && self.saver_dial(hub).0 == "clock" {
                    self.clock_beat = !self.clock_beat;
                    self.dial_dirty = true;
                }
            }
            // a change of page, a new song's cover: pictures while they move, one more for what stands after them
            if self.scenes[hub].motion.singing() && self.cover_kept_off(hub).quiet() {
                self.scenes[hub].motion.hide_song();
            }
            let scene = &mut self.scenes[hub];
            let moves = (scene.motion.moving(now), scene.motion.lit(now));
            let was = std::mem::replace(&mut scene.motion_was, moves);
            if moves.0 || was.0 {
                keys_due = true;
            }
            if (moves.1 || was.1) && (!moves.1 || now.duration_since(scene.motion_lights) >= MOTION_LIGHTS_EVERY) {
                scene.motion_lights = now;
                scene.dial_due = true;
                self.update_leds();
            }
            if keys_due {
                due.push(hub);
            }
        }
        // a hub whose keys wait for their turn; one has it while another hub's scene was just drawn, so that what is pressed
        // meanwhile runs in between
        let mut drawn: Vec<usize> = Vec::new();
        for hub in 0..self.scenes.len() {
            // dark screens (the computer locked, the night): nothing moves behind them; 25 black pictures a second
            // were put together and thrown away (2026-12-17)
            // nor on a hub without keys
            if self.blanked || self.several() && self.keys_of(hub).next().is_none() {
                self.scenes[hub].keys_waiting = false;
                continue;
            }
            // moving keys: at most KEYS_MOVING_EVERY apart (the living deck's CANVAS_EVERY), the next
            // drawn while the last goes out but never while another waits (2026-10-14: 31.8 drawn a
            // second, 21 sent, a third of the drawing thrown away; 2026-10-26: drawing only after the
            // send held a 38 ms send and a 6.5 ms drawing to 16.5 a second)
            if due.contains(&hub) || self.scenes[hub].keys_waiting {
                let every = self.keys_every(hub);
                let waits = !drawn.is_empty() || self.keys_wait(hub) || now.duration_since(self.scenes[hub].keys_moved) < every;
                self.scenes[hub].keys_waiting = waits;
                if !waits {
                    // on the pace's own beat, not from the moment this woke: a few ms late each time
                    // added up to 20.6-21.5 a second against the living deck's 24 (2026-10-30 on the
                    // Mac); after a longer stop (a still deck, a slow send) the beat starts again here
                    let beat = self.scenes[hub].keys_moved + every;
                    self.scenes[hub].keys_moved = if now < beat + every { beat } else { now };
                    drawn.push(hub);
                }
            }
        }
        // Mochi: a dial frame every tick, ~25 a second (owner, 2026-10-14: 12 was too few, without
        // doubling the CPU): the moments and the dance are drawn live, the resting loop once (`pet_jpegs`)
        if !self.blanked && self.on_a_dial(|b| b.action == pet::ACTION) {
            let moving = self.mochi.live() || self.pet.acting(now).is_some();
            // resting: each step of the loop's grid once, woken for it (on the 40 ms tick a few ms
            // late each time held it to 23.4 a second, 2026-10-30)
            if moving || now >= pet::next_step(self.pet_frame) {
                self.pet_frame = now;
                dial_due = true;
            }
            self.pet_next = Some(pet::next_step(self.pet_frame));
        } else {
            self.pet_next = None;
        }
        // clocks and timers on keys and the dial: redraw when a shown text changes; looked at four
        // times a second (their texts change once a second), not on every engine tick
        if !self.live_dirty && now < self.live_next {
            self.draw_moving(&drawn);
            if dial_due {
                self.dial_dirty = true;
            }
            return;
        }
        self.live_dirty = false;
        self.live_next = now + LIVE_EVERY;
        // the dial gallery may be on a live look (time, load, track): look again
        // so may a weather scene (its sky moves)
        if self.on_a_dial(|b| b.action == gallery::ACTION || b.action == pet::ACTION || (b.action == live::ACTION && actions::param_str(&b.params, "dial") == "scene")) {
            dial_due = true;
        }
        let mut sig = String::new();
        let mut dial_live = false;
        let mut finished: Vec<(String, String)> = Vec::new();
        let ruled = self.rules_now();
        let shown: Vec<(Option<usize>, String, &Arc<Profile>)> = worn
            .iter()
            .flat_map(|(hub, profile, page)| {
                let keys = self.keys_of(*hub).map(|i| (Some(i), self.face_id(profile, page.as_deref(), i), profile)).collect::<Vec<_>>();
                keys.into_iter().chain(dials.iter().filter(|d| self.seats.at(d) == *hub).map(move |d| (None, d.clone(), profile)))
            })
            .collect();
        for (i, control, profile) in shown {
            let Some(b) = profile.controls.get(&control) else { continue };
            if i.is_some() && (!b.look.rules.is_empty() || b.look.label.as_deref().is_some_and(|l| l.contains('{'))) {
                let (sample, track, mic_muted, foreground) = &ruled;
                let at = rules::Now {
                    sample: sample.as_ref(),
                    track: track.as_ref().map(|(t, a, p)| (t.as_str(), a.as_str(), *p)),
                    mic_muted: *mic_muted,
                    foreground,
                    clock: chrono::Local::now().naive_local(),
                    values: &self.values,
                };
                sig.push_str(&control);
                sig.push('~');
                sig.push_str(&rules::apply(b.look.clone(), &at).1);
                sig.push(';');
            }
            if b.action == savedclip::ACTION {
                sig.push_str(savedclip::sign(&b.params));
            }
            if b.action == "vjoy.axis"
                && let Some(l) = self.level_at_rest(b)
            {
                sig.push_str(&format!("{control}>{:.0};", l.value * 100.0));
            }
            if let Some(face) = self.live_face(&control, b, now) {
                sig.push_str(&control);
                sig.push('=');
                sig.push_str(&face.main);
                if face.done {
                    // a timer that ran out blinks: each half second is a new picture
                    sig.push(if Self::blink_on() { '+' } else { '-' });
                }
                sig.push(';');
                dial_live |= i.is_none();
                if i.is_none() && b.action == actions::CLOCK && self.clock_beat != Self::blink_on() {
                    self.clock_beat = !self.clock_beat;
                    dial_due = true;
                }
                let key = self.lock().place(&control);
                if b.action == actions::TIMER && self.timers.get(&key).is_some_and(|t| t.finished(now) && t.running() && !t.rang) {
                    finished.push(key);
                }
            }
        }
        // a timer on another page or profile rings too
        for (key, t) in &self.timers {
            if t.running() && t.finished(now) && !t.rang && !finished.contains(key) {
                finished.push(key.clone());
            }
        }
        // a pomodoro whose phase ran out rings and waits on the next phase
        let ended: Vec<String> = self.pomodoros.iter().filter(|(_, p)| p.timer.running() && p.timer.finished(now)).map(|(c, _)| c.clone()).collect();
        for control in ended {
            if let Some(p) = self.pomodoros.get_mut(&control) {
                p.advance();
            }
            self.live_sig.clear();
            if self.lock().binding(&control).is_none_or(|b| actions::param_str(&b.params, "sound") != "off") {
                timer::ring();
            }
        }
        for key in finished {
            let binding = self.lock().store.profiles.get(&key.0).and_then(|p| p.controls.get(&key.1).cloned());
            // the key no longer holds a timer (changed in the editor): it stays quiet
            let Some(binding) = binding.filter(|b| b.action == actions::TIMER) else {
                self.timers.remove(&key);
                continue;
            };
            if let Some(t) = self.timers.get_mut(&key) {
                t.rang = true;
            }
            self.update_leds();
            if actions::param_str(&binding.params, "sound") != "off" {
                timer::ring();
            }
        }
        self.publish_ringing(now);
        if sig != self.live_sig {
            self.live_sig = sig;
            self.redraw_keys();
            dial_due |= dial_live;
        } else {
            self.draw_moving(&drawn);
        }
        if dial_due {
            self.dial_dirty = true;
        }
    }

    /// The keys of these hubs drawn, as [`Worker::redraw_keys`] draws all.
    fn draw_moving(&mut self, hubs: &[usize]) {
        if hubs.is_empty() {
            return;
        }
        self.publish_looks();
        self.publish_saver();
        for hub in hubs {
            self.draw_keys(*hub);
        }
    }

    /// Whether the dial's binding is such a one: the first dial's, or with several hubs any dial's.
    fn on_a_dial(&self, is: impl Fn(&Binding) -> bool) -> bool {
        let s = self.lock();
        if self.several() { self.dial_ids().iter().any(|d| s.binding(d).is_some_and(&is)) } else { s.binding("dial").is_some_and(is) }
    }

    /// The timers that ran out, for the window (which one rings, with Stop): written to the shared
    /// state and sent to the window only when the list changes.
    fn publish_ringing(&mut self, now: Instant) {
        let mut ringing: Vec<Ringing> = {
            let s = self.lock();
            self.timers
                .iter()
                .filter(|(_, t)| t.running() && t.finished(now))
                .filter_map(|((pid, control), _)| {
                    let p = s.store.profiles.get(pid)?;
                    let b = p.controls.get(control).filter(|b| b.action == actions::TIMER)?;
                    Some(Ringing {
                        profile: pid.clone(),
                        profile_name: p.name.clone(),
                        control: control.clone(),
                        label: b.look.label.clone().filter(|l| !l.trim().is_empty()),
                        page: control.split_once('/').map(|(page, _)| page.to_string()),
                    })
                })
                .collect()
        };
        ringing.sort_by(|a, b| (&a.profile, &a.control).cmp(&(&b.profile, &b.control)));
        let state = {
            let mut s = self.lock();
            if s.ringing == ringing {
                return;
            }
            s.ringing = ringing;
            s.state()
        };
        publish_state(&self.app, state);
    }

    /// The window's Stop on a timer that ran out: back to its full time, not running.
    fn stop_timer(&mut self, profile: String, control: String) {
        if let Some(t) = self.timers.get_mut(&(profile, control)) {
            t.apply(timer::TimerCmd::Reset, Instant::now());
        }
        self.live_sig.clear();
        self.live_dirty = true;
        self.update_leds();
        self.publish_ringing(Instant::now());
    }

    /// What a key's rules and the values in its label read now (`rules.rs`).
    fn rules_now(&self) -> RulesNow {
        let foreground = self.lock().foreground.clone();
        (self.samples.back().copied(), self.now_playing.clone(), self.states.get("mic").copied().unwrap_or(false), foreground)
    }

    /// The image reference to draw for a look: an animated GIF's current frame (`name#3`); a look
    /// with built-in motion gets the time it is drawn at.
    fn current_frame(&self, look: &mut Look) {
        if look.motion.is_some() {
            // in steps of 1/16 s: every motion's cycle is a whole number of steps, so its pictures
            // repeat and come from the tile cache instead of being drawn again
            let steps = ((MOTION_START.get_or_init(Instant::now).elapsed().as_secs_f64() * 16.0).floor() % 57600.0) as f32;
            look.t = steps / 16.0 + 0.001;
        }
        if let Some(name) = look.image.clone()
            && let Some((frame, _)) = self.frames.get(&name)
        {
            look.image = Some(format!("{name}#{frame}"));
        }
    }

    /// Knob and fader LEDs from the profile (colors, levels) and the base edge light. Only
    /// changes are sent; a module whose controls have no color keeps its own rainbow.
    fn update_leds(&mut self) {
        // a module whose LED reports failed on the LED thread gets all of them again
        for id in led_failures() {
            self.leds_sent.remove(&id);
        }
        // the values the local API reads (`GET /api/controls`)
        self.lock().levels = self.levels.clone();
        let snapshot = self.deck.snapshot();
        let caught: Vec<(String, Binding)> = self.catch.controls().filter_map(|(c, _)| Some((c.clone(), self.caught(c)?))).collect();
        let on = |k: &str| self.integration.get(k).copied().unwrap_or(false);
        let live = leds::Live {
            mic_muted: self.states.get("mic").copied().unwrap_or(false),
            on_air: on("obs:record") || on("obs:stream") || on("sl:record") || on("sl:stream"),
            agent_waiting: self.asking.asks(self.fleet.asking().chain(states::waiting(&self.values)).cloned().collect(), Instant::now()),
            // the edge only for a timer that ran out where it cannot be seen (another page or
            // profile): one on the deck blinks itself (owner's pick 1a, 2026-10-16)
            timer_done: {
                let done: Vec<&(String, String)> = self.timers.iter().filter(|(_, t)| t.running() && t.finished(Instant::now())).map(|(k, _)| k).collect();
                !done.is_empty() && {
                    let keys_n = self.keys_on_deck();
                    let s = self.lock();
                    let seen = |place: &(String, String)| {
                        s.shown_profiles().contains(&place.0.as_str()) && (place.1 == "dial" || place.1.starts_with("dial.") || (0..keys_n).any(|i| s.place(&s.id_of(&format!("keys.{i}"))) == *place))
                    };
                    done.into_iter().any(|k| !seen(k))
                }
            },
            in_call: self.in_call.is_some(),
        };
        let game = self.arcade.as_ref().map(|a| a.screen(Instant::now()));
        // a break: every light is out, as with the screens off
        let blanked = self.blanked || self.hush.on();
        // what each hub's lights are worked out from
        struct Lit {
            profile: Option<Profile>,
            cfg: profile::LightSettings,
            saver: Option<leds::Led>,
            song: Option<[[f32; 3]; 3]>,
        }
        let mut shown = Vec::new();
        let mut out = Vec::new();
        let mut rainbow_now = false;
        let mut music_now = false;
        // lights that follow the music flash only while something plays (the sound heard is the
        // whole computer's, so a call alone does not make them flash)
        let playing = self.now_playing.as_ref().is_some_and(|(_, _, playing)| *playing) || beat::testing(Instant::now());
        let now_glow = Instant::now();
        let says = live.mic_muted || live.on_air || live.agent_waiting || live.timer_done || live.in_call;
        let cover = images::cover_small().map(|(_, c)| c).filter(|_| !says);
        let hubs: Vec<Lit> = (0..self.scenes.len())
            .map(|hub| {
                // with a look being tried (Deck look), the lights take its colours as the keys take its
                // picture (owner, 2026-11-01: the base kept the saved preset's colour while he went through
                // the presets)
                let (profile, cfg) = {
                    let s = self.lock();
                    let profile = s.on_hub(hub).map(|p| {
                        let mut p = p.clone();
                        p.effects = s.shown_effects(&p).cloned();
                        p.controls.extend(caught.iter().filter(|(c, _)| s.seats.at(c) == hub).cloned());
                        p
                    });
                    (profile, s.store.settings.lights_on(hub).clone())
                };
                // the screensaver's lights: breathing in its colour, or dark
                let saver = self.scenes[hub].saver_on.then(|| self.saver_dial(hub)).and_then(|(_, lights, color)| match lights.as_str() {
                    "scene" => Some(leds::Led::new(leds::scale(leds::parse_hex(&color).unwrap_or([255, 255, 255]), f32::from(cfg.brightness.min(100)) / 100.0), LedMode::Breathing)),
                    "off" => Some(leds::Led::solid([0, 0, 0])),
                    _ => None,
                });
                Lit { profile, cfg, saver, song: cover.filter(|_| self.scenes[hub].motion.colours(playing)) }
            })
            .collect();
        for m in &snapshot.modules {
            let hub = self.hub_of(m);
            let Lit { profile, cfg: light_cfg, saver: saver_lights, song: song_colours } = &hubs[hub];
            let (saver_lights, song_colours) = (*saver_lights, *song_colours);
            let kind = (hub, m.kind);
            let count = match m.kind {
                "knobs" => 3,
                "faders" => 5,
                "base" => 1,
                _ => continue,
            };
            let wanted: Option<leds::Lights> = match (m.kind, &game) {
                (_, _) if blanked => Some(leds::Lights::solid(vec![[0, 0, 0]; count])),
                (_, None) if saver_lights.is_some() => Some(leds::Lights { leds: vec![saver_lights.expect("checked"); count], speed: None }),
                ("knobs", Some(g)) => g.knob_leds.clone().map(leds::Lights::solid),
                ("faders", Some(g)) => g.fader_leds.clone().map(leds::Lights::solid),
                (_, None) if self.lighting.contains_key(&kind) => self.lighting.get(&kind).map(|o| o.lights(count)),
                // a second module of the kind: its own controls, numbered on from the first's
                ("knobs", None) => leds::lights(profile.as_ref(), "knobs", usize::from(m.first), 3, &self.levels, light_cfg, &live),
                ("faders", None) => leds::lights(profile.as_ref(), "faders", usize::from(m.first), 5, &self.levels, light_cfg, &live),
                // the metronome test: the edge follows it whatever it shows otherwise
                ("base", _) if beat::testing(Instant::now()) => Some(leds::Lights { leds: vec![leds::Led::music(profile.as_ref().map(leds::profile_color).unwrap_or([255, 255, 255]))], speed: None }),
                ("base", _) => leds::edge_lights(profile.as_ref(), light_cfg, &live),
                _ => continue,
            };
            // LEDs set by plugins or the API go on top (not in games or while the screens are off)
            let wanted = if game.is_none() && !blanked {
                let ids: Vec<String> = if m.kind == "base" { vec!["base".into()] } else { (0..count).map(|i| format!("{}.{}", m.kind, usize::from(m.first) + i)).collect() };
                if ids.iter().any(|id| self.plugin_leds.contains_key(id)) {
                    let mut lights = wanted.clone().unwrap_or_else(|| leds::Lights::solid(vec![[0, 0, 0]; count]));
                    for (i, id) in ids.iter().enumerate() {
                        if let (Some((c, _)), Some(slot)) = (self.plugin_leds.get(id), lights.leds.get_mut(i)) {
                            *slot = leds::Led::solid(*c);
                        }
                    }
                    Some(lights)
                } else {
                    wanted
                }
            } else {
                wanted
            };
            // the tour points at a knob or fader: its LED blinks white
            let wanted = match self
                .highlight_shown
                .as_ref()
                .filter(|_| game.is_none() && !blanked)
                .and_then(|(c, lit)| Some((c.strip_prefix(m.kind)?.strip_prefix('.')?.parse::<usize>().ok()?.checked_sub(usize::from(m.first))?, *lit)))
            {
                Some((i, lit)) if i < count => {
                    let mut lights = wanted.unwrap_or_else(|| leds::Lights::solid(vec![[0, 0, 0]; count]));
                    if let Some(led) = lights.leds.get_mut(i) {
                        *led = leds::Led::solid(if lit { [255, 255, 255] } else { [0, 0, 0] });
                    }
                    Some(lights)
                }
                _ => wanted,
            };
            // a new song's colours, unless the lights have something to say
            let mut wanted = wanted;
            if let Some(colours) = song_colours
                && game.is_none()
                && !blanked
                && saver_lights.is_none()
                && !self.lighting.contains_key(&kind)
            {
                // a knob with a colour of its own keeps it, as it does under a preset's lights
                let own = |i: usize| m.kind != "base" && leds::has_own(profile.as_ref(), &format!("{}.{}", m.kind, usize::from(m.first) + i));
                motion::wear(m.kind, &mut wanted, count, colours, light_cfg.brightness, own);
            }
            // what matters now lights the edge, unless a program was given it or the screens are off
            if m.kind == "base"
                && game.is_none()
                && !blanked
                && !self.lighting.contains_key(&kind)
                && !self.plugin_leds.contains_key("base")
                // what his hand does is on the hub it is at, what matters by itself on all of them
                && let Some(edge) = Some(hub)
                    .filter(|h| !self.several() || *h == self.touched)
                    .and_then(|_| {
                        self.grip_edge(light_cfg.brightness)
                            .or_else(|| self.keep_edge(light_cfg.brightness))
                            .or_else(|| self.opening_edge(light_cfg.brightness))
                            .or_else(|| self.crank_edge(light_cfg.brightness))
                            .or_else(|| self.look_edge(light_cfg.brightness))
                    })
                    .or_else(|| self.moment_edge(light_cfg.brightness))
            {
                wanted = Some(edge);
            }
            // something a key shows has stopped: the edge brightens once
            if m.kind == "base"
                && game.is_none()
                && !blanked
                && let Some(at) = self.cut_stopped
            {
                let k = (1.0 - at.elapsed().as_secs_f32() / CUT_GLOW.as_secs_f32()).clamp(0.0, 1.0) * f32::from(light_cfg.brightness.min(100)) / 100.0;
                wanted = Some(leds::Lights::solid(vec![[75, 224, 141].map(|c: u8| (f32::from(c) * k) as u8)]));
            }
            // HubDeck's own rainbow: the color of this moment, the same the window works out
            let (wanted, replaced) =
                if light_cfg.hub_rainbow && !blanked && game.is_none() && (wanted.is_none() || wanted.as_ref().is_some_and(|l| l.leds.iter().any(|led| led.mode == LedMode::Rainbow))) {
                    let unix_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                    let (lights, replaced) = leds::hub_rainbow(wanted, count, unix_ms, light_cfg.brightness);
                    rainbow_now = true;
                    (Some(lights), replaced)
                } else {
                    (wanted, Vec::new())
                };
            // knobs and faders join the edge's music by their switch: every lit LED flashes in its
            // own color (the edge's state is the last module's step: base comes first)
            let joins = match m.kind {
                "knobs" => light_cfg.music_knobs,
                "faders" => light_cfg.music_faders,
                _ => false,
            };
            let mut wanted = wanted;
            if joins
                && self.scenes[hub].music_edge
                && let Some(lights) = wanted.as_mut()
            {
                for led in lights.leds.iter_mut().filter(|l| l.rgb != [0, 0, 0] && l.mode == LedMode::Static) {
                    led.pulse = true;
                }
            }
            if m.kind == "base" {
                self.scenes[hub].music_edge = wanted.as_ref().is_some_and(|l| l.leds.iter().any(|led| led.pulse));
            }
            // a press on the clockwork: the preset's lights flash warm and settle
            if let (Some(at), Some(lights)) = (self.scenes[hub].answered, wanted.as_mut())
                && !blanked
                && game.is_none()
                && profile.as_ref().is_some_and(|p| leds::wears_preset(p, m.kind))
            {
                leds::answer(lights, at.elapsed());
            }
            // the light of a page change passes
            if let Some(lights) = wanted.as_mut()
                && !blanked
                && game.is_none()
            {
                self.scenes[hub].motion.on_lamps(m.kind, lights, now_glow);
            }
            // lights that follow the music: their color at the brightness of this moment; the
            // window is told the color as it is, with the effect's name
            let music_view: Vec<bool> = wanted.as_ref().map(|l| l.leds.iter().map(|led| led.pulse).collect()).unwrap_or_default();
            let as_set = wanted.clone();
            if music_view.iter().any(|p| *p) && !blanked && game.is_none() {
                music_now = true;
                // one tuning for every light to the music (Settings > Lights)
                let tuning = beat::Tuning {
                    dim: light_cfg.music_dim.min(100) as f32 / 100.0,
                    from: light_cfg.music_from.min(100) as f32 / 100.0,
                    predict: light_cfg.music_mode != "react",
                    lead_ms: light_cfg.music_lead.min(300) as u64,
                    white_hits: light_cfg.music_white,
                };
                let glow = if playing { beat::glow(now_glow, &tuning) } else { None };
                if m.kind == "base"
                    && let Some(base) = wanted.as_ref().and_then(|l| l.leds.iter().find(|l| l.pulse))
                {
                    let ring = glow.map_or(0.35, |g| g.level);
                    let color = format!("#{:02x}{:02x}{:02x}", base.rgb[0], base.rgb[1], base.rgb[2]);
                    // only with the dial's ring on: a redraw that shows nothing new cost 16 dial
                    // pictures a second (20 % of a core, 2026-10-19)
                    let scene = &mut self.scenes[hub];
                    if light_cfg.music_dial && scene.music_glow.as_ref().is_none_or(|(c, l)| *c != color || ((l * 10.0).round() - (ring * 10.0).round()).abs() >= 1.0) {
                        scene.dial_due = true;
                    }
                    scene.music_glow = Some((color, ring));
                }
                // in twelfths: the eye sees no steps, and a fading flash need not go out every step
                let glow = glow.map(|g| beat::Glow { level: (g.level * 12.0).round() / 12.0, white: (g.white * 4.0).round() / 4.0 });
                if let (Some(g), Some(lights)) = (glow, wanted.as_mut()) {
                    for led in lights.leds.iter_mut().filter(|l| l.pulse) {
                        led.rgb = led.rgb.map(|c| ((c as f32 + (255.0 - c as f32) * g.white) * g.level).round().min(255.0) as u8);
                    }
                }
            }
            let before = self.leds_sent.get(&m.id).cloned();
            if before.as_ref() == Some(&wanted) {
                continue;
            }
            // only the music's brightness changed and the last LEDs are still going out, or knobs
            // and faders had one 40 ms ago (their firmware takes fewer: the faders dropped off the
            // bus at 50 a second, 2026-10-19): this moment is skipped, a later step sends its own
            let only_brightness = music_view.iter().any(|p| *p) && before.is_some() && self.leds_shown.get(&m.id) == Some(&as_set);
            let too_soon = m.kind != "base" && self.music_sent.get(&m.id).is_some_and(|at| at.elapsed() < Duration::from_millis(40));
            if only_brightness && (led_sender().busy(&m.id) || too_soon) {
                continue;
            }
            if only_brightness {
                self.music_sent.insert(m.id.clone(), Instant::now());
            }
            let view = as_set.as_ref().map(|l| {
                let mut v = leds::view(l);
                for (led, r) in v.iter_mut().zip(&replaced) {
                    if *r {
                        *led = leds::LedView { color: String::new(), effect: "hubRainbow" };
                    }
                }
                for (led, music) in v.iter_mut().zip(&music_view) {
                    if *music {
                        led.effect = "music";
                    }
                }
                v
            });
            // no device (a test copy's virtual module): the window and the API still see what it shows
            let Some(module) = self.deck.module(&m.id) else {
                shown.push((m.id.clone(), view));
                continue;
            };
            let kind = module.kind();
            let mut reports = Vec::new();
            match &wanted {
                None => reports.extend(report::led_mode(kind, LedTarget::All, LedMode::Rainbow, false)),
                Some(lights) => reports.extend(leds_reports(kind, lights, before.flatten().as_ref())),
            }
            // sent on the LED thread, in order (the reports are the change from what went before)
            led_sender().send((m.id.clone(), module, reports));
            self.perf.leds += 1;
            out.push((m.id.clone(), wanted.as_ref().map(|l| l.leds.iter().map(|led| format!("#{:02x}{:02x}{:02x}", led.rgb[0], led.rgb[1], led.rgb[2])).collect())));
            self.leds_sent.insert(m.id.clone(), wanted);
            self.leds_shown.insert(m.id.clone(), as_set);
            shown.push((m.id.clone(), view));
        }
        self.rainbow_running = rainbow_now;
        self.music_running = music_now;
        beat::want(music_now);
        // the window hears only real changes (HubDeck's rainbow turning is not one: it follows the clock)
        let all = {
            let mut s = self.lock();
            for (id, colors) in out {
                let entry = s.leds_out.entry(id).or_insert((None, 0));
                *entry = (colors, entry.1 + 1);
            }
            let changed = shown.iter().any(|(id, view)| s.leds.get(id) != Some(view));
            s.leds.extend(shown);
            changed.then(|| s.leds.clone())
        };
        if let Some(all) = all {
            let _ = self.app.emit(LEDS_EVENT, all);
        }
    }

    /// A call started or ended: the edge shows the microphone, and while it lasts the deck shows the
    /// call app's profile and stays on it.
    fn check_call(&mut self) {
        let now = call::pretended().unwrap_or_else(|| call::call_app(&volume::mic_users()));
        if now == self.in_call {
            return;
        }
        let started = now.is_some() && self.in_call.is_none();
        log::info!("call {}", if let Some(app) = &now { format!("on in {app}") } else { "over".to_string() });
        self.in_call = now.clone();
        tips::call(now.is_some());
        // each hub that has a profile for it shows it
        let targets: Vec<(usize, String)> = match (&now, started) {
            (Some(app), true) => {
                let s = self.lock();
                // "the deck stays on this profile" is said of a pinned one, and a draft is being looked at
                let may = s.store.settings.call_switch && !s.store.settings.pinned && s.trying.is_none();
                (0..s.hubs()).filter(|h| may && s.wearer(*h) == *h).filter_map(|h| Some((h, profile_for_app(&s.store, h, app, "")?))).collect()
            }
            _ => Vec::new(),
        };
        // a new call with a profile holds it; the same call goes on holding; no call, no hold
        let hold = !targets.is_empty() || (now.is_some() && self.lock().call_hold);
        self.lock().call_hold = hold;
        for (hub, id) in targets {
            let before = self.lock().of(hub).active.clone();
            if before.as_deref() != Some(id.as_str()) {
                self.before_call.extend(before.map(|b| (hub, b, id.clone())));
                self.activate(hub, &id);
            }
        }
        if now.is_none() {
            // the call is over: back to what the app in front asks for
            let exe = self.lock().foreground.clone();
            self.lock().foreground.clear();
            self.on_foreground(exe, String::new());
            // with apps not switching the deck nothing asks: back to the profile from before the call
            for (hub, before, call) in std::mem::take(&mut self.before_call) {
                let stays = {
                    let s = self.lock();
                    (!s.store.settings.auto_switch || s.store.settings.pinned) && hub < s.hubs() && s.of(hub).active.as_deref() == Some(call.as_str())
                };
                if stays {
                    self.activate(hub, &before);
                }
            }
        }
        self.update_leds();
    }

    /// Questions and statuses that ran out, and the end of a `notify` light.
    /// The control the tour points at, if it is lit at this moment.
    fn lit_highlight(&self) -> Option<&str> {
        self.highlight_shown.as_ref().filter(|(_, lit)| *lit).map(|(c, _)| c.as_str())
    }

    /// The tour's highlight: blink it, redraw what changed.
    fn update_highlight(&mut self, now: Instant) {
        let want = {
            let mut s = self.lock();
            if s.highlight.as_ref().is_some_and(|(_, _, until)| now >= *until) {
                s.highlight = None;
            }
            s.highlight.as_ref().map(|(c, from, _)| (c.clone(), (now.duration_since(*from).as_millis() / agents::PULSE.as_millis()).is_multiple_of(2)))
        };
        if want == self.highlight_shown {
            return;
        }
        let touched: Vec<String> = [&want, &self.highlight_shown].into_iter().flatten().map(|(c, _)| c.clone()).collect();
        self.highlight_shown = want;
        if touched.iter().any(|c| c.starts_with("keys.")) {
            self.redraw_keys();
        }
        if touched.iter().any(|c| c.starts_with("knobs.") || c.starts_with("faders.")) {
            self.update_leds();
        }
        if touched.iter().any(|c| c.starts_with("dial")) {
            self.dial_dirty = true;
        }
    }

    fn expire_deck_ui(&mut self, now: Instant) {
        if self.press_flash.is_some_and(|(_, at)| now.duration_since(at) >= PRESS_FLASH) {
            self.press_flash = None;
            self.redraw_keys();
        }
        if !self.press_springs && self.press_flash.is_some_and(|(_, at)| now.duration_since(at) >= PRESS_DOWN) {
            self.press_springs = true;
            self.redraw_keys();
        }
        if self.notify_until.is_some_and(|t| now >= t) {
            self.notify_until = None;
            self.set_lighting(None, exec::Lighting { target: "base".into(), effect: None });
        }
        let changed = {
            let mut s = self.lock();
            let mut changed = false;
            if let Some(p) = s.prompt.as_mut()
                && p.answer.is_none()
                && now >= p.until
            {
                p.answer = Some(None);
                changed = true;
            }
            if s.status.as_ref().is_some_and(|st| st.until.is_some_and(|t| now >= t)) {
                s.status = None;
                changed = true;
            }
            changed
        };
        if changed {
            self.redraw_keys();
            self.dial_dirty = true;
        }
    }

    /// The "Lighting effect" action: an effect on a module kind (or all) until the profile changes;
    /// `None` = back to the profile's own lights. On one hub, or on every one.
    fn set_lighting(&mut self, hub: Option<usize>, cmd: exec::Lighting) {
        let kinds = ["knobs", "faders", "base"].into_iter().filter(|k| cmd.target == "all" || cmd.target == *k);
        for hub in hub.map_or(0..self.scenes.len(), |h| h..h + 1) {
            for k in kinds.clone() {
                match &cmd.effect {
                    Some(o) => self.lighting.insert((hub, k), o.clone()),
                    None => self.lighting.remove(&(hub, k)),
                };
            }
        }
        self.update_leds();
    }

    /// A key puts Mochi on the dial of the profile on screen, or takes it off and gives the dial
    /// back what it had (kept in `pet.json` by profile; owner, 2026-10-14: a Mochi switch on the
    /// Fun page).
    fn toggle_pet_dial(&mut self, from: &str) {
        const GESTURES: [&str; 3] = ["dial", "dial:double", "dial:hold"];
        // Mochi is one: of several hubs it is on the one with the first dial
        let hub = self.seats.at(&self.main_dial());
        let profile = {
            let s = self.lock();
            s.of(hub).active.as_ref().and_then(|id| s.store.profiles.get(id).cloned())
        };
        let from = self.seats.owner(from).1;
        let Some(mut p) = profile else { return };
        if p.controls.get("dial").is_some_and(|b| b.action == pet::ACTION) {
            // its name and body set on the dial come back with it
            self.pet.needs.mochi = pet::kept_bindings(&p.controls, &GESTURES);
            for g in GESTURES {
                p.controls.remove(g);
            }
            if let Some(serde_json::Value::Object(before)) = self.pet.needs.dials.remove(&p.id) {
                for (g, b) in before {
                    if let Ok(b) = serde_json::from_value(b) {
                        p.controls.insert(g, b);
                    }
                }
            }
        } else {
            let Some(face) = gallery::faces().into_iter().find(|f| f.id == "pet") else { return };
            let kept: serde_json::Map<String, serde_json::Value> = GESTURES.iter().filter_map(|g| p.controls.get(*g).map(|b| (g.to_string(), serde_json::json!(b)))).collect();
            self.pet.needs.dials.insert(p.id.clone(), serde_json::Value::Object(kept));
            for g in GESTURES {
                p.controls.remove(g);
            }
            // Mochi as the user set it on the dial the last time, else the gallery's
            let mochi = self.pet.needs.mochi.clone();
            let kept = |g: &str| mochi.as_ref().and_then(|m| m.get(g)).and_then(|b| serde_json::from_value::<Binding>(b.clone()).ok());
            // the key that brought it: its body picture is Mochi's body on the dial
            let mut binding = kept("dial").unwrap_or_else(|| face.binding.clone());
            if let Some(params) = binding.params.as_object_mut() {
                params.insert(pet::FROM_PARAM.into(), serde_json::json!(from));
            }
            p.controls.insert("dial".into(), binding);
            // it comes onto the dial happy and full (owner's 2a, 2026-10-16), not as it was left
            self.pet.needs.joy = 1.0;
            self.pet.needs.fullness = 1.0;
            self.pet.needs.asleep = false;
            for (g, b) in face.extra {
                let b = kept(g).unwrap_or(b);
                p.controls.insert(g.to_string(), b);
            }
        }
        self.pet.save();
        let saved = self.lock().store.save_profile(p).is_ok();
        if saved {
            let state = self.lock().state();
            publish_state(&self.app, state);
        }
        self.dial_dirty = true;
    }

    /// The dial's picture to the window too, so its drawing shows what the hardware shows: kept
    /// for when the window opens, sent while it is open, at most every [`DIAL_MIRROR_EVERY`].
    fn mirror_dial(&mut self, profile: Option<&str>, module: &str, jpeg: &[u8]) {
        use base64::Engine as _;
        let frame = serde_json::json!({"profile": profile, "module": module, "jpeg": base64::engine::general_purpose::STANDARD.encode(jpeg)});
        {
            let mut shown = DIAL_SHOWN.lock().unwrap_or_else(|e| e.into_inner());
            shown.retain(|f| f["module"] != module);
            shown.push(frame);
        }
        if !self.dials_mirrored.iter().any(|m| m == module) {
            self.dials_mirrored.push(module.into());
        }
        self.dial_mirror_due = true;
        self.send_mirrors();
    }

    /// The key panel's picture to the window, with where each key's window sits in it, so the
    /// drawing shows what the keys show (live values, covers, clocks); like [`Self::mirror_dial`].
    fn mirror_keys(&mut self, profile: Option<&str>, page: Option<&str>, module: &str, jpeg: &[u8], geometry: &render::PanelGeometry) {
        use base64::Engine as _;
        let rects: Vec<[f32; 4]> = (0..15).map(|i| geometry.key_rect(i)).map(|(x, y, w, h)| [x, y, w, h]).collect();
        let frame = serde_json::json!({"profile": profile, "page": page, "module": module, "jpeg": base64::engine::general_purpose::STANDARD.encode(jpeg), "rects": rects});
        self.keys_mirror_pixmap = None;
        *KEYS_SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(frame);
        self.keys_mirror_due = true;
        self.send_mirrors();
    }

    /// The key panel's picture to the window like [`Self::mirror_keys`], its JPEG made only when
    /// it goes ([`Self::send_mirrors`]).
    fn mirror_keys_pixmap(&mut self, profile: Option<&str>, page: Option<&str>, module: &str, pixmap: &resvg::tiny_skia::Pixmap, geometry: &render::PanelGeometry) {
        let rects: Vec<[f32; 4]> = (0..15).map(|i| geometry.key_rect(i)).map(|(x, y, w, h)| [x, y, w, h]).collect();
        self.keys_mirror_pixmap = Some((pixmap.clone(), profile.map(str::to_string), page.map(str::to_string), module.to_string(), rects));
        self.keys_mirror_due = true;
        self.send_mirrors();
    }

    /// The newest dial and key panel pictures to an open window, each at most every
    /// [`DIAL_MIRROR_EVERY`]. A frame that comes sooner waits and goes on the engine's next turn:
    /// dropping it left the window on the screensaver's last frame once the keys stood still
    /// (owner, 2026-10-15).
    /// The screensaver now: a preview's, the active profile's own (owner's "1a", 2026-10-26) or
    /// the one all profiles share, and after how many idle minutes; an empty effect = none.
    fn saver_pick(&self, hub: usize) -> (String, u32) {
        let previews = self.previews(hub);
        let s = self.lock();
        let of_hub = s.store.settings.saver_on(hub);
        if let Some((effect, _)) = s.saver_preview.as_ref().filter(|_| previews) {
            return (saver::current(effect), of_hub.after_minutes);
        }
        // a saved one that was taken out runs as the scene that replaced it
        let shared = (Some(saver::current(&of_hub.effect)).filter(|e| saver::known(e)).unwrap_or_default(), of_hub.after_minutes);
        let (effect, minutes) = match s.on_hub(hub).and_then(|p| p.saver.as_ref()) {
            Some(own) => (Some(saver::current(&own.effect)).filter(|e| saver::known(e)).unwrap_or_default(), own.after_minutes.unwrap_or(shared.1)),
            None => shared,
        };
        // "the same scene" on a profile without one is no screensaver: the keys stay, and the first press is a press
        if effect == saver::FROM_LOOK && s.saver_effects(hub, &effect).is_none() {
            return (String::new(), minutes);
        }
        (effect, minutes)
    }

    /// What the dial and the lights do while the screensaver runs (`clock`/`same`/`off`,
    /// `scene`/`same`/`off`), and its colour for them.
    fn saver_dial(&self, hub: usize) -> (String, String, String) {
        let effect = self.saver_pick(hub).0;
        let s = self.lock();
        // a preset's own colour, as the scenes have theirs: every scene is a preset now (2026-12-23)
        let color =
            saver::color(&effect).map(str::to_string).or_else(|| s.saver_effects(hub, &effect).as_ref().and_then(saver::tint_of)).unwrap_or_else(|| s.store.settings.lights_on(hub).color.clone());
        let of_hub = s.store.settings.saver_on(hub);
        (of_hub.dial.unwrap_or_else(|| "clock".into()), of_hub.lights.unwrap_or_else(|| "scene".into()), color)
    }

    /// Whether a screensaver is shown for a moment on hub `hub`: on the one that asked, or the one the window shows.
    fn previews(&self, hub: usize) -> bool {
        let s = self.lock();
        let on = s.saver_preview_on.unwrap_or(s.window);
        s.saver_preview.as_ref().is_some_and(|(_, until)| *until > Instant::now()) && (!self.several() || on == hub)
    }

    /// Tells the window when the screensaver starts, changes or ends, so it draws it itself.
    fn publish_saver(&mut self) {
        // a preview (its panel, a key) shows in the window too; one that started by itself does not
        // (owner's pick 1a, 2026-10-18; 2026-10-27)
        let hub = if self.several() { self.lock().window.min(self.scenes.len() - 1) } else { 0 };
        let shown = (self.scenes[hub].saver_on && !self.blanked).then(|| {
            let effect = self.saver_pick(hub).0;
            let preview = self.previews(hub);
            (effect, self.lock().store.settings.lights_on(hub).color.clone(), preview)
        });
        if shown != self.saver_published {
            let value = shown.as_ref().map(|(effect, color, preview)| serde_json::json!({"effect": effect, "color": color, "preview": preview}));
            *SAVER_SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = value.clone();
            let _ = self.app.emit("engine://saver", value);
            self.saver_published = shown;
        }
    }

    fn send_mirrors(&mut self) {
        if !self.dial_mirror_due && !self.keys_mirror_due {
            return;
        }
        // a window hidden by its X counts as closed (`is_visible` stayed true for it on the test copy)
        let open = crate::tray::main_open(&self.app);
        if self.dial_mirror_due && self.dial_mirror_at.elapsed() >= DIAL_MIRROR_EVERY {
            self.dial_mirror_due = false;
            self.dial_mirror_at = Instant::now();
            // each dial that changed: with one frame for all, the first of two moving ones stood nearly still in the window
            let changed = std::mem::take(&mut self.dials_mirrored);
            if open {
                dials_shown().iter().filter(|f| changed.iter().any(|m| f["module"] == **m)).for_each(|f| send_mirror("dial", f));
            }
        }
        let keys_every = if self.keys_mirror_slow { KEYS_MIRROR_SLOW } else { KEYS_MIRROR_EVERY };
        if self.keys_mirror_due && self.keys_mirror_at.elapsed() >= keys_every {
            self.keys_mirror_due = false;
            self.keys_mirror_at = Instant::now();
            if let Some((pixmap, profile, page, module, rects)) = self.keys_mirror_pixmap.take() {
                use base64::Engine as _;
                match render::encode_jpeg(&pixmap, render::KEY_QUALITY) {
                    Ok(jpeg) => {
                        let frame = serde_json::json!({"profile": profile, "page": page, "module": module, "jpeg": base64::engine::general_purpose::STANDARD.encode(jpeg), "rects": rects});
                        *KEYS_SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(frame);
                    }
                    Err(e) => log::warn!("keys to the window: {e}"),
                }
            }
            if open && let Some(frame) = KEYS_SHOWN.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                send_mirror("keys", &frame);
            }
        }
    }

    /// How many keys the attached keys modules show: 15 a module (`keys.15` .. `keys.29` on a second
    /// one); 15 without a keys module, so a profile's keys still count.
    fn keys_on_deck(&self) -> usize {
        self.deck.snapshot().modules.iter().filter(|m| m.kind == "keys").map(|m| usize::from(m.first) + 15).max().unwrap_or(15).max(15)
    }

    /// The control ids of the attached dials (`dial`, `dial.1`); `dial` alone without one.
    fn dial_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.deck.snapshot().modules.iter().filter(|m| m.kind == "dial").map(|m| crate::deck::dial_id(u8::try_from(m.first).unwrap_or(0))).collect();
        if !ids.iter().any(|d| d == "dial") {
            ids.insert(0, "dial".into());
        }
        ids.sort();
        ids.dedup();
        ids
    }

    /// Hub `hub`'s dials.
    fn redraw_dial(&mut self, hub: usize) {
        let snapshot = self.deck.snapshot();
        let user = self.app.state::<Placements>().all();
        let profile = self.lock().profile_now(hub);
        // a dial's Now playing names its music app: its song shows and its player is steered (with two dials
        // the one that names one, whichever is drawn last)
        let player = {
            let dials = self.dial_ids();
            let s = self.lock();
            let playing = dials.iter().filter_map(|d| s.binding(d)).filter(|b| b.action == actions::NOW_PLAYING);
            playing.map(|b| actions::param_str(&b.params, "player").to_string()).find(|p| !p.is_empty())
        };
        media::prefer(player.as_deref().unwrap_or(""));
        self.draw_with(hub);
        let saver_on = self.scenes[hub].saver_on;
        let (main_dial, hand_dial, sheet_dial) = (self.main_dial(), self.dial_by(self.touched), self.dial_by(self.sheet_hub));
        let seats = self.seats.clone();
        for m in snapshot.modules.iter().filter(|m| m.kind == "dial" && seats.hub_of(&m.id) == hub) {
            // a second dial shows its own control, `dial.1` (owner, 2026-11-02); the first stays `dial`
            let dial_ctl = crate::deck::dial_id(u8::try_from(m.first).unwrap_or(0));
            // with several hubs one dial says what the hand does, one what matters, and one has the sheet
            let several = self.several();
            let (main, by_hand, sheet_here) = (dial_ctl == main_dial, dial_ctl == hand_dial, !several || dial_ctl == sheet_dial);
            let module = self.deck.module(&m.id);
            if module.is_none() && !mirror_only() {
                continue;
            }
            let rotation = content_rotation(m, &user, &self.slot_table);
            let stored = profile.as_ref().and_then(|p| p.controls.get(dial_ctl.as_str()));
            // the dial gallery draws the look it is on, as that look's own setting would
            let shown = stored.filter(|b| b.action == gallery::ACTION).map(|_| gallery::at(self.gallery));
            let binding = shown.as_ref().map(|f| &f.binding).or(stored);
            let mut look = self.plugin_look(&dial_ctl, binding.map(|b| b.look_for(self.state_of(b))).unwrap_or_default());
            if let Some(b) = binding {
                look = self.joystick_look(b, self.sd_look(&dial_ctl, b, look));
            }
            // a Stream Deck encoder action on the dial: its feedback stays on the screen
            let sd_face = binding.filter(|b| plugins::is_plugin_action(&b.action)).and_then(|_| self.plugin_looks.get(dial_ctl.as_str())).and_then(|p| p.feedback.clone());
            // the plugin's own picture, or the dial's look set to the cover of what plays now
            let sd_cover = binding.filter(|b| plugins::is_plugin_action(&b.action)).and_then(|b| {
                self.plugin_looks
                    .get(dial_ctl.as_str())
                    .and_then(|p| p.cover.clone())
                    .or_else(|| (b.look.image.as_deref() == Some(images::COVER_REF)).then(|| images::uri(images::COVER_REF)).flatten())
            });
            let sd_strip = binding.filter(|b| plugins::is_plugin_action(&b.action)).and_then(|_| self.plugin_looks.get(dial_ctl.as_str())?.strip.clone());
            self.current_frame(&mut look);
            let own_name = look.label.clone();
            // with modes, the dial names the current one
            if let Some(b) = binding.filter(|b| b.action == actions::MODES) {
                let modes = actions::modes(&b.params);
                if !modes.is_empty() {
                    look.label = Some(modes[self.modes.get(dial_ctl.as_str()).copied().unwrap_or(0) % modes.len()].label.clone());
                    look.icon = None;
                }
            }
            if look.label.is_none() && look.icon.is_none() {
                look.label = profile.as_ref().map(|p| p.name.clone());
            }
            let said = self.feedback.as_ref().filter(|_| !several || by_hand).map(|(f, _)| (f.value, f.caption.clone()));
            let value = said.as_ref().map(|(v, caption)| (*v, caption.as_str()));
            let calibration = self.lock().calibration.clone();
            let game = self.arcade.as_ref().filter(|_| !several || main).map(|a| a.screen(Instant::now()).dial);
            let mut mochi: Option<(mochi::Plan, String)> = None;
            let svg = match (calibration, game) {
                (None, Some(body)) => render::dial_body_svg(&body, rotation),
                (Some(c), _) => {
                    let (_, name) = render::GEOMETRY_PARAMS[c.selected];
                    render::calibration_dial_svg(name, c.geometry.get(c.selected), c.selected + 1, render::GEOMETRY_PARAMS.len(), rotation)
                }
                (None, None) if value.is_none() && sd_strip.is_some() => render::strip_dial_svg(sd_strip.as_deref().unwrap_or_default(), rotation),
                (None, None) if value.is_none() && sd_face.is_some() => {
                    let (v, main, title) = sd_face.clone().expect("checked");
                    let main = if main.is_empty() { look.label.clone().unwrap_or_default() } else { main };
                    match &sd_cover {
                        // a song's cover behind its title and time, the bar as a ring
                        Some(cover) => render::cover_dial_svg(cover, &title, &main, v, rotation),
                        None => render::time_dial_svg(&Look { icon: None, ..look.clone() }, &main, Some(title.as_str()).filter(|t| !t.is_empty()), v, rotation),
                    }
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| b.action == actions::MONITOR) => {
                    let (metric, v) = binding.and_then(|b| self.monitor_value(&dial_ctl, b)).expect("monitor binding");
                    // temperatures fill the ring up to 100 °C
                    use monitor::Metric;
                    let beside = match metric {
                        Metric::Cpu => Some(Metric::CpuTemp),
                        Metric::Gpu | Metric::Vram => Some(Metric::GpuTemp),
                        _ => None,
                    };
                    let beside = beside.and_then(|m| self.samples.back().and_then(|s| s.get(m)));
                    let history: Vec<f32> = self.samples.iter().filter_map(|s| s.get(metric)).collect();
                    let polish = self.lock().store.settings.language.starts_with("pl");
                    let ways = self.samples.back().and_then(|s| s.ways(metric));
                    render::monitor_dial_ways_svg(&Look { label: None, ..look }, metric, v, beside, ways.as_deref(), &history, polish, rotation)
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| b.action == pet::ACTION) => {
                    let now = Instant::now();
                    let mood = self.pet.shows(self.locked, chrono::Timelike::hour(&chrono::Local::now()), now);
                    // Mochi is one pet: a body picked on the key that brings it to the dial is its
                    // body there too (owner, 2026-10-18: set on the Fun page's Mochi key, the dial
                    // stayed purple)
                    let body = binding
                        .and_then(|b| pet::body_of(&b.params))
                        .or_else(|| profile.as_ref().and_then(|p| pet::body_on(&p.controls, binding.map(|b| actions::param_str(&b.params, pet::FROM_PARAM)))));
                    let set = |param: &str| binding.zip(profile.as_ref()).map_or("", |(b, p)| pet::set_on(&p.controls, b, param));
                    // it dances while a player plays (what is heard is the whole computer's: a call is no music), in the
                    // dial gallery it is only a picture. Listening has a cost: asked for only here, it ends 3 s after
                    let playing = self.now_playing.as_ref().is_some_and(|(_, _, playing)| *playing);
                    let dances = playing && mood != pet::Mood::Asleep && shown.is_none() && set(pet::DANCE_PARAM) != "off";
                    if dances {
                        beat::want_spectrum();
                    }
                    let heard = beat::bands().filter(|_| dances).map(|bands| mochi::Heard {
                        bands,
                        since_beat: beat::since_beat().into(),
                        grid: beat::grid().map(|(period, since)| (period.into(), since.into())),
                    });
                    let wish = mochi::Wish {
                        t: pet::loop_clock(),
                        mood,
                        look: self.pet.look,
                        act: self.pet.moment,
                        outfit: pet::outfit_today(set(pet::OUTFIT_PARAM)),
                        heard,
                        body: body.as_ref().map(|b| (b.name.as_str(), b.fit())),
                    };
                    let plan = self.mochi.plan(&wish, now);
                    self.mochi_frames += 1;
                    let svg = mochi_svg(plan.rest.unwrap_or(self.mochi_frames), rotation);
                    mochi = Some((plan, svg.clone()));
                    svg
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| b.action == actions::POMODORO) => {
                    let b = binding.expect("checked");
                    let fresh = timer::pomodoro_of(&b.params);
                    let pomo = self.pomodoros.get(dial_ctl.as_str()).unwrap_or(&fresh);
                    let polish = self.lock().store.settings.language.starts_with("pl");
                    render::pomodoro_dial_svg(&look, pomo, Instant::now(), pomo.phase(polish), rotation)
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| [actions::CLOCK, actions::TIMER, counter::ACTION].contains(&b.action.as_str())) => {
                    let b = binding.expect("checked");
                    let face = self.live_face(&dial_ctl, b, Instant::now()).unwrap_or_default();
                    let look = if face.done { b.look_for(Some(true)) } else { look };
                    let p = &b.params;
                    // hands tell this computer's time or another place's; a stopwatch and the date stay in words
                    let stopped = self.clocks.get(dial_ctl.as_str()).and_then(|c| c.stopwatch(Instant::now())).is_some();
                    if b.action == actions::CLOCK && !stopped {
                        use chrono::Timelike;
                        let there = timer::in_zone(actions::param_str(p, "zone"), chrono::Utc::now()).unwrap_or_else(|| chrono::Local::now().naive_local());
                        let words = self.clocks.get(dial_ctl.as_str()).and_then(|c| c.view).map_or(actions::param_str(p, "show"), |v| timer::CLOCK_VIEWS[v]);
                        if actions::param_str(p, "face") == "hands" && !["date", "week"].contains(&words) {
                            render::hands_dial_svg(&look, there, rotation)
                        } else {
                            render::clock_dial_svg(&look, &face.main, face.second.as_deref(), there.second() as f32, self.clock_beat, rotation)
                        }
                    } else {
                        // a timer that waits has its whole time before it
                        let ring = face.ring.or((b.action == actions::TIMER).then_some(1.0));
                        render::time_dial_svg(&look, &face.main, face.second.as_deref(), ring, rotation)
                    }
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| b.action == live::ACTION && actions::param_str(&b.params, "dial") == "scene") => {
                    let b = binding.expect("checked");
                    let reading = live::value_key(&b.params).and_then(|k| self.values.get(&k)).and_then(|r| serde_json::from_str::<live::Reading>(r).ok());
                    let polish = self.lock().store.settings.language.starts_with("pl");
                    let view = self.weather_view.get(dial_ctl.as_str()).copied().unwrap_or_default();
                    render::weather_dial_svg(&look, reading.as_ref().and_then(|r| r.forecast.as_ref()), reading.as_ref().and_then(|r| r.num), view, saver::clock(), polish, rotation)
                }
                (None, None)
                    if value.is_none()
                        && binding
                            .is_some_and(|b| b.action == live::ACTION && live::unset(&b.params).is_some() || b.action == states::ACTION && actions::param_str(&b.params, "name").trim().is_empty()) =>
                {
                    let (icon, what) = binding.and_then(|b| live::unset(&b.params).filter(|_| b.action == live::ACTION)).unwrap_or(("activity", "App state"));
                    let words = sheet::Words::of(&self.lock().store.settings.language);
                    let name = look.label.clone().filter(|l| !l.trim().is_empty()).unwrap_or_else(|| what.into()).replace('\n', " ");
                    render::unset_dial_svg(&look, icon, &name, words.pick("choose it in the window", "wybierz w oknie", "ウィンドウで選択"), rotation)
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| b.action == live::ACTION) => {
                    let b = binding.expect("checked");
                    // what they show says its own name; without it the dial would say the profile's
                    let own = ["obs", "battery"].contains(&actions::param_str(&b.params, "source")) && b.look.label.is_none();
                    let look = if own { Look { label: None, ..look } } else { look };
                    let f = live::face(&b.params, &look, live::value_key(&b.params).and_then(|k| self.values.get(&k)).map(String::as_str));
                    render::time_dial_svg(&Look { bg: f.bg.clone().or(look.bg.clone()), ..look.clone() }, &f.main, f.second.as_deref(), f.ring, rotation)
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| b.action == states::ACTION) => {
                    let b = binding.expect("checked");
                    let (main, second, color, _) = states::face(&b.params, &look, &self.values);
                    render::time_dial_svg(&Look { icon: None, image: None, fg: Some(color.to_string()), ..look.clone() }, &main, second.as_deref(), None, rotation)
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| b.action == actions::AGENTS) => {
                    let (main, second) = self.fleet.dial_text();
                    if self.fleet.quiet() {
                        let words = sheet::Words::of(&self.lock().store.settings.language);
                        render::unset_dial_svg(
                            &look,
                            "bot-message-square",
                            words.pick(&main, "Brak sesji", "セッションなし"),
                            words.pick(&second, "Claude Code milczy", "Claude Code は静かです"),
                            rotation,
                        )
                    } else {
                        render::time_dial_svg(&Look { icon: None, image: None, ..look.clone() }, &main, Some(&second), None, rotation)
                    }
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| b.action == actions::NOW_PLAYING) => {
                    let cover = images::uri(images::COVER_REF);
                    let track = self.now_playing.as_ref().map(|(t, a, p)| (t.as_str(), a.as_str(), *p, cover.as_deref()));
                    let share = self.progress_share();
                    self.progress_drawn = share.map(|v| (v * 1000.0) as u16);
                    render::now_playing_dial_svg(&look, track, share, rotation)
                }
                (None, None) if value.is_none() && binding.is_some_and(|b| look.image.is_none() && self.level_at_rest(b).is_some()) => {
                    let level = binding.and_then(|b| self.level_at_rest(b)).expect("checked");
                    let name = look.label.as_deref().map(|l| l.replace('\n', " ")).unwrap_or_default();
                    // as while it is turned: the number stays when the hand goes
                    let says = if level.muted { format!("{name}: {}", if self.lock().store.settings.language.starts_with("pl") { "wyciszone" } else { "muted" }) } else { name };
                    // a mute says itself; the key's red ground is not laid over the whole dial
                    let look = Look { bg: binding.and_then(|b| b.look.bg.clone()), ..look.clone() };
                    if binding.is_some_and(|b| b.action == "vjoy.axis") {
                        render::axis_dial_svg(&look, level.value, &says, rotation)
                    } else {
                        self.level_svg(&dial_ctl, &look, level.value, &says, false, rotation, Instant::now())
                    }
                }
                (None, None) if value.is_none() && look.image.is_none() && binding.is_some_and(rest::has_level) => render::unknown_level_svg(&look, rotation),
                (None, None) => {
                    // a value turned on a knob wears that knob's icon and colour, not the dial's own
                    let of = self.feedback_look.as_ref().filter(|_| value.is_some()).map(|l| Look { bg: look.bg.clone(), fg: look.fg.clone(), ..l.clone() });
                    let worn = of.as_ref().unwrap_or(&look);
                    match value {
                        Some((Some(v), caption)) => self.level_svg(&dial_ctl, worn, v, caption, true, rotation, Instant::now()),
                        Some((None, _)) => self.choice_svg(&look, rotation, Instant::now()).unwrap_or_else(|| render::dial_svg(worn, value, rotation)),
                        None => render::dial_svg(worn, None, rotation),
                    }
                }
            };
            // a question or a status from an assistant takes the dial
            let ui = {
                let s = self.lock();
                let asks = !several || main;
                let question = s.prompt.as_ref().filter(|p| asks && p.waiting()).map(|p| p.question.clone());
                // (drafts are compared on their own hub's dial)
                let status = s.status.clone().filter(|_| s.trying.as_ref().filter(|_| several && s.draft_compare.is_some()).map_or(asks, |t| t.hub == s.wearer(hub)));
                (question, status)
            };
            let house_look = Look { bg: Some(house::BG.into()), fg: Some(house::LABEL.into()), ..Look::default() };
            let svg = match ui {
                (Some(question), _) => render::question_dial_svg(&question, rotation),
                (None, Some(status)) => render::time_dial_svg(&house_look, &status.main, status.detail.as_deref(), None, rotation),
                // an empty key he holds, or what became of it
                _ if by_hand && self.arcade.is_none() && self.keep_svg(0).is_some() => {
                    mochi = None;
                    self.keep_svg(rotation).unwrap_or(svg)
                }
                // the key he holds has it before anything that came by itself
                _ if by_hand && self.arcade.is_none() && (self.lent_key().is_some() || self.crank.is_some()) => {
                    mochi = None;
                    self.grip_svg(rotation).or_else(|| self.crank_svg(rotation)).unwrap_or(svg)
                }
                // a value being turned elsewhere is said first; calibrating and games keep the dial
                _ if (by_hand || main) && value.is_none() && self.arcade.is_none() && self.lock().calibration.is_none() => {
                    let opens = if by_hand { self.opening_svg(rotation) } else { None };
                    match opens.or_else(|| if main { self.moment_svg(rotation, Instant::now()) } else { None }) {
                        Some(moment) => {
                            mochi = None;
                            moment
                        }
                        None => svg,
                    }
                }
                _ => svg,
            };
            let svg = match &shown {
                Some(face) => {
                    let language = self.lock().store.settings.language.clone();
                    let caption = face.caption_in(&language);
                    // a face that says its name already is not named twice, over its own arc
                    if own_name.as_deref().is_some_and(|l| l.eq_ignore_ascii_case(caption)) { svg } else { render::with_caption(&svg, caption, rotation) }
                }
                None => svg,
            };
            // the tour points at the dial: a white ring around its edge
            let svg = if self.lit_highlight() == Some(dial_ctl.as_str()) { render::with_ring(&svg, HIGHLIGHT) } else { svg };
            // lights to the music: a ring that flashes with the edge
            let ring = self.scenes[hub].music_glow.clone().filter(|_| self.music_running && self.lock().store.settings.lights_on(hub).music_dial);
            let svg = match ring {
                Some((color, level)) => render::with_music_ring(&svg, &color, level),
                None => svg,
            };
            // screens off: the dial shows black (its backlight is never set to 0, see apply_screens)
            // the screensaver: a clock in its colour on black, or the dial dark
            // what matters now is said over it, too (owner, 2026-12-22): the keys go on with their scene
            let told = main && self.moment_over_saver();
            let svg = match saver_on.then(|| self.saver_dial(hub)).filter(|_| !told) {
                Some((dial, _, color)) if dial == "clock" => {
                    let now = chrono::Local::now().naive_local();
                    let look = Look { bg: Some("#000000".into()), icon_color: Some(color), ..Look::default() };
                    render::clock_dial_svg(&look, &clock_now(), Some(&when::under_clock(now)), chrono::Timelike::second(&now) as f32, self.clock_beat, rotation)
                }
                Some((dial, _, _)) if dial == "off" => render::dial_body_svg(r##"<rect width="240" height="240" fill="#000"/>"##, 0),
                _ => svg,
            };
            let svg = match self.sheet.as_ref().filter(|_| sheet_here) {
                // what the dial just turned is said over a desk that stays
                Some(open) if open.stays() && shown.is_some() => svg,
                Some(open) => open.dial_svg(rotation),
                None => svg,
            };
            let beside = if !several || by_hand { self.beside_svg(rotation).or_else(|| self.desk_svg(rotation)) } else { None };
            let svg = beside.unwrap_or(svg);
            let svg = self.hush_svg(rotation).filter(|_| main).unwrap_or(svg);
            let svg = if self.blanked { render::dial_body_svg(r##"<rect width="240" height="240" fill="#000"/>"##, 0) } else { svg };
            let dial_started = Instant::now();
            // Mochi, unless something took the dial from it; its own SVG is empty, more in it is laid over it (a ring, a
            // caption)
            let mochi = mochi.filter(|_| svg.contains(MOCHI));
            let laid_over = mochi.as_ref().is_some_and(|(_, own)| *own != svg);
            let mochi = mochi.map(|(plan, _)| plan);
            // the preset's scene behind the face, unless something else took the whole dial
            let saver = saver_on.then(|| self.saver_dial(hub).0);
            let taken = self.blanked
                || self.hush.on()
                || self.sheet.is_some() && sheet_here
                || (!several || by_hand) && (self.beside.is_some() || self.desk_svg(0).is_some())
                || saver.as_deref() == Some("off")
                || self.arcade.is_some()
                || self.lock().calibration.is_some()
                || saver.as_deref() != Some("clock") && binding.is_some_and(|b| b.action == live::ACTION && actions::param_str(&b.params, "dial") == "scene");
            let scene = self.scenes[hub].dial_scene.as_mut().filter(|_| !taken).and_then(|d| match &mochi {
                Some(plan) => d.draw_face(plan.rest, rotation, || Some(self.mochi.draw(plan, false, pet::body_picture).clone())),
                None => d.draw(&self.renderer, &svg, rotation),
            });
            // the light of a page change passes over the dial, too
            let white = if taken || saver.is_some() { 0.0 } else { self.scenes[hub].motion.on_dial(Instant::now()) };
            if scene.is_none() && white == 0.0 && self.sent.get(&m.id) == Some(&svg) {
                continue;
            }
            let mut frame = scene.as_ref().map(std::borrow::Cow::Borrowed);
            // a frame of Mochi's loop is drawn once
            let key = mochi.as_ref().filter(|_| frame.is_none() && !laid_over && white == 0.0).and_then(|plan| plan.rest).map(|rest| (rest, rotation));
            let kept = key.and_then(|key| self.pet_jpegs.get(&key)).cloned();
            if let Some(plan) = mochi.as_ref().filter(|_| frame.is_none() && kept.is_none()) {
                frame = Some(mochi::upright(self.mochi.draw(plan, true, pet::body_picture), rotation));
            }
            if let Some(frame) = frame.as_mut().filter(|_| laid_over)
                && let Ok(top) = self.renderer.pixmap(&svg)
            {
                frame.to_mut().draw_pixmap(0, 0, top.as_ref(), &resvg::tiny_skia::PixmapPaint::default(), resvg::tiny_skia::Transform::identity(), None);
            }
            if white > 0.0 {
                if frame.is_none() {
                    frame = self.renderer.pixmap(&svg).ok().map(std::borrow::Cow::Owned);
                }
                if let Some(frame) = &mut frame {
                    motion::veil(frame.to_mut().data_mut(), white);
                }
            }
            let jpeg = match (kept, &frame) {
                (Some(jpeg), _) => Ok(jpeg),
                (None, Some(frame)) => render::encode_jpeg(frame, render::DIAL_QUALITY),
                (None, None) => self.renderer.jpeg(&svg),
            };
            if let (Some(key), Ok(jpeg)) = (key, &jpeg) {
                // a new mood, piece of clothing or turn makes another loop: start over rather than grow
                if self.pet_jpegs.len() >= PET_FRAMES_KEPT {
                    self.pet_jpegs.clear();
                }
                self.pet_jpegs.entry(key).or_insert_with(|| jpeg.clone());
            }
            self.perf.dial += 1;
            self.perf.watch.drawn(true, Instant::now());
            self.perf.dial_time += dial_started.elapsed();
            self.scenes[hub].drew(true, dial_started.elapsed());
            match jpeg {
                Ok(jpeg) => {
                    if let Some(module) = &module {
                        picture_sender(Screen::Dial, usize::from(m.first)).send(m.id.clone(), module.clone(), report::dial_image(&jpeg, module.output_len));
                    }
                    // with a scene every picture is a new one
                    self.sent.insert(m.id.clone(), if scene.is_some() || white > 0.0 { String::new() } else { svg });
                    self.mirror_dial(profile.as_ref().map(|p| p.id.as_str()), &m.id, &jpeg);
                }
                Err(e) => log::warn!("draw dial: {e}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_modules_of_a_kind_have_sixteen_senders() {
        let senders: HashSet<usize> = (0..api::DECK_MODULES).map(|g| std::ptr::from_ref(picture_sender(Screen::Dial, g)) as usize).collect();
        assert_eq!(senders.len(), 16);
    }

    #[test]
    fn a_toggle_follows_the_system_and_else_remembers_its_side() {
        // issue #10: headphones made the default before a restart, the key still said speakers
        assert!(toggle_side(&[true], Some(false)));
        assert!(!toggle_side(&[false], Some(true)));
        assert!(!toggle_side(&[true, false], None));
        assert!(toggle_side(&[], Some(true)));
        assert!(!toggle_side(&[], None));
        let b = Binding {
            action: actions::TOGGLE.into(),
            params: serde_json::json!({
                "first": [{"action": "core.audioDevice", "params": {"kind": "output", "device": "Headphones"}}, {"action": "core.text", "params": {"text": "x"}}],
                "second": [{"action": "core.audioDevice", "params": {"kind": "output", "device": "Speakers"}}]
            }),
            look: Look::default(),
            accel: false,
            look_on: None,
            swap_turns: false,
        };
        let first = toggle_first(&b);
        assert_eq!(first.len(), 2);
        // only the audio device has a state to read; the snippet is left out
        assert_eq!(first.iter().filter_map(Worker::state_key).collect::<Vec<_>>(), vec!["audio:output:headphones".to_string()]);
        assert_ne!(toggle_key(Some("a"), "keys.3"), toggle_key(Some("b"), "keys.3"));
        let dir = std::env::temp_dir().join(format!("hubdeck-toggles-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save_toggles(&dir, &HashMap::from([(toggle_key(Some("a"), "keys.3"), true)]));
        assert_eq!(load_toggles(&dir).get("a/keys.3"), Some(&true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_tour_highlight_is_found_on_any_page() {
        assert!(highlight_matches("keys.9", "keys.9"));
        assert!(highlight_matches("keys.9", "fun/keys.9"));
        assert!(!highlight_matches("keys.9", "keys.1"));
        assert!(highlight_matches("dial", "dial"));
        let ring = render::with_ring(&render::dial_svg(&Look::default(), None, 0), HIGHLIGHT);
        assert!(ring.contains(r##"stroke="#ffffff""##) && ring.ends_with("</svg>"));
    }

    #[test]
    fn a_second_dials_picture_moves_too() {
        let p: Profile = serde_json::from_value(serde_json::json!({"id": "a", "name": "A", "controls": {
            "dial": {"action": "core.volume", "look": {"image": "one.gif"}}, "dial.1": {"action": "core.volume", "look": {"image": "two.gif"}}}}))
        .unwrap();
        assert_eq!(pictures_of(&p, &["dial".into(), "dial.1".into()]), ["one.gif", "two.gif"]);
        assert_eq!(pictures_of(&p, &["dial.2".into()]), Vec::<String>::new());
    }

    #[test]
    fn animations_keep_their_pace_by_skipping_frames() {
        let ms = Duration::from_millis;
        let delays = [ms(20); 5];
        let t0 = Instant::now();
        // not due yet: stays
        assert_eq!(next_frame(&delays, (0, t0 + ms(20)), t0 + ms(10)), (0, t0 + ms(20)));
        // drawing took 70 ms: frames 1 and 2 are skipped, frame 3 shows until 80 ms
        assert_eq!(next_frame(&delays, (0, t0 + ms(20)), t0 + ms(70)), (3, t0 + ms(80)));
        // wraps around
        assert_eq!(next_frame(&delays, (4, t0 + ms(100)), t0 + ms(105)), (0, t0 + ms(120)));
        // a long stall: goes on from now
        assert_eq!(next_frame(&delays, (0, t0 + ms(20)), t0 + ms(5000)), (0, t0 + ms(5020)));
    }

    #[test]
    fn led_reports_send_colors_then_effects_then_speed() {
        use leds::{Led, Lights};
        use mh_protocol::ModuleKind;
        let red = Led::new([255, 0, 0], LedMode::Breathing);
        let lights = Lights { leds: vec![red; 3], speed: Some(40) };
        let bytes: Vec<Vec<u8>> = leds_reports(ModuleKind::Knobs, &lights, None).iter().map(|r| r.bytes().to_vec()).collect();
        assert_eq!(bytes.len(), 3, "one color for the three knobs, one effect for the module, the speed");
        assert_eq!(bytes[0][..4], [0x02, 0x2D, 2, 0xFF]);
        assert_eq!(bytes[1], vec![0x02, 0x2C, 2, 0xFF, LedMode::Breathing as u8, 0]);
        assert_eq!(bytes[2], vec![0x02, 0x30, 40]);
        // different colors: one each
        let mut colors = lights.clone();
        colors.leds[2].rgb = [0, 0, 255];
        let each: Vec<Vec<u8>> = leds_reports(ModuleKind::Knobs, &colors, Some(&lights)).iter().map(|r| r.bytes().to_vec()).collect();
        assert_eq!(each.len(), 1, "colors differ: only the changed knob's, by its own index");
        assert_eq!(each[0][..4], [0x02, 0x2D, 2, 2]);
        // nothing changed: nothing sent; one knob's effect changed: only its mode
        assert!(leds_reports(ModuleKind::Knobs, &lights, Some(&lights)).is_empty());
        let mut mixed = lights.clone();
        mixed.leds[1].mode = LedMode::Rainbow;
        let bytes: Vec<Vec<u8>> = leds_reports(ModuleKind::Knobs, &mixed, Some(&lights)).iter().map(|r| r.bytes().to_vec()).collect();
        assert_eq!(bytes.len(), 3, "a mode per knob when they differ");
        assert_eq!(bytes[1], vec![0x02, 0x2C, 2, 1, LedMode::Rainbow as u8, 0]);
    }

    #[test]
    fn turns_of_the_same_control_merge() {
        let turn = |c: &str, d| Msg::Input { control: c.into(), event: InputEvent::Turn(d) };
        let mut batch = vec![turn("dial", 1), turn("dial", 1), turn("dial", -1), turn("knobs.0", 1), turn("dial", 1), Msg::ProfilesChanged, turn("dial", 1)];
        coalesce_turns(&mut batch);
        let summary: Vec<String> = batch
            .iter()
            .map(|m| match m {
                Msg::Input { control, event: InputEvent::Turn(d) } => format!("{control}{d:+}"),
                _ => "other".into(),
            })
            .collect();
        assert_eq!(summary, ["dial+1", "knobs.0+1", "dial+1", "other", "dial+1"]);
    }

    #[test]
    fn app_profiles_take_over_and_give_back_to_home() {
        let dir = std::env::temp_dir().join(format!("hubdeck-home-{}", std::process::id()));
        let mut store = Store::load(&dir);
        for (id, apps) in [("desk", vec![]), ("test", vec![]), ("ps", vec!["Photoshop.exe".to_string()])] {
            let mut p = Profile::new(id);
            p.id = id.into();
            p.apps = apps;
            store.profiles.insert(id.into(), p);
        }
        let go = |s: &Store, home: &str, active: &str, exe: &str| switch_target(s, 0, &OnHub { home: Some(home.into()), active: Some(active.into()), ..Default::default() }, exe, "");
        // Photoshop in front takes over from the home profile
        assert_eq!(go(&store, "desk", "desk", "Photoshop.exe"), Some(("ps".into(), Some("Photoshop.exe".into()))));
        // another app without a profile gives back to home
        assert_eq!(go(&store, "desk", "ps", "chrome.exe"), Some(("desk".into(), None)));
        // a hand-picked profile stays while apps without a profile come and go
        assert_eq!(go(&store, "test", "test", "chrome.exe"), None);
        assert_eq!(go(&store, "test", "test", "explorer.exe"), None);
        // ... and Photoshop still takes over, then gives back to the hand-picked one
        assert_eq!(go(&store, "test", "ps", "chrome.exe"), Some(("test".into(), None)));
        // picking Photoshop's profile by hand makes it home: it stays outside Photoshop too
        assert_eq!(go(&store, "ps", "ps", "chrome.exe"), None);
        // a ready profile the user has not switched on stays out of switching
        store.profiles.get_mut("ps").unwrap().switch_in = Some(false);
        assert_eq!(go(&store, "desk", "desk", "Photoshop.exe"), None, "Switch in with the app is off");
        store.profiles.get_mut("ps").unwrap().switch_in = None;
        // pinned: nothing switches
        store.settings.pinned = true;
        assert_eq!(go(&store, "desk", "desk", "Photoshop.exe"), None);
        store.settings.pinned = false;
        store.settings.auto_switch = false;
        assert_eq!(go(&store, "desk", "desk", "Photoshop.exe"), None, "auto-switch off");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Two hubs with a keys module and a dial each, `B` with the numbers after `A`'s, and a store with these profiles.
    fn two_hubs(name: &str, profiles: serde_json::Value) -> (Shared, Vec<crate::deck::ModuleInfo>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("hubdeck-hubs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = Store::load(&dir);
        for p in profiles.as_array().unwrap() {
            store.save_profile(serde_json::from_value(p.clone()).unwrap()).unwrap();
        }
        store.settings.fallback = Some("desk".into());
        let modules = [("A", "keys", 0), ("A", "dial", 0), ("B", "keys", 15), ("B", "dial", 1)].map(|(hub, kind, first)| crate::deck::ModuleInfo::on_hub(hub, kind, first, 0)).to_vec();
        (Shared::new(store), modules, dir)
    }

    fn records(ids: &[&str]) -> Vec<hubs::HubRecord> {
        ids.iter().map(|id| hubs::HubRecord { id: id.to_string(), ..Default::default() }).collect()
    }

    /// Somebody with two hubs since 1.0: one profile for both, the second one's keys counted on.
    fn desk_of_1_0() -> serde_json::Value {
        let key = |label: &str| serde_json::json!({"action": "core.text", "look": {"label": label}});
        serde_json::json!([
            {"id": "desk", "name": "Desk", "pages": [{"id": "tools", "name": "Tools"}], "controls": {"keys.0": key("one"), "keys.16": key("two"), "tools/keys.17": key("page"), "dial.1": key("dial")}},
            {"id": "ps", "name": "Photoshop", "apps": ["Photoshop.exe"], "controls": {"keys.1": key("ps"), "keys.18:hold": key("ps two")}},
            {"id": "obs", "name": "OBS", "apps": ["obs64.exe"], "controls": {"keys.2": key("obs")}}
        ])
    }

    fn label(s: &Shared, id: &str) -> Option<String> {
        s.binding(id).and_then(|b| b.look.label.clone())
    }

    #[test]
    fn one_hub_is_told_and_kept_as_before() {
        let (mut s, _, dir) = two_hubs("one", desk_of_1_0());
        let state = serde_json::to_string(&s.state()).unwrap();
        assert!(!state.contains("\"hubs\"") && !state.contains("\"hub\""), "{state}");
        // its controls are the profile's own, whatever they are called, and the profile is not copied to read it
        assert_eq!((label(&s, "keys.16").as_deref(), s.id_of("keys.3"), s.place("keys.16:hold")), (Some("two"), "keys.3".to_string(), ("desk".to_string(), "keys.16:hold".to_string())));
        assert!(std::ptr::eq(s.on_hub(0).unwrap(), &s.store.profiles["desk"]));
        assert_eq!(s.hubs_met(Vec::new()), None);
        s.know_hubs();
        assert_eq!(s.on, vec![OnHub { active: Some("desk".into()), home: Some("desk".into()), ..Default::default() }]);
        assert_eq!(serde_json::to_value(&s.store.settings).unwrap().get("hubs"), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_second_hub_gets_what_stood_on_it_once_and_the_originals_stay() {
        let (mut s, modules, dir) = two_hubs("copies", desk_of_1_0());
        let before = s.store.profiles.clone();
        let new = s.hubs_met(records(&["A", "B"])).unwrap();
        assert_eq!(new, [1]);
        s.welcome(&new, &modules);
        assert!(before.iter().all(|(id, p)| s.store.profiles[id] == *p), "nothing of the user's is changed");
        let copies: Vec<&Profile> = s.store.profiles.values().filter(|p| p.hub.as_deref() == Some("B")).collect();
        assert_eq!(copies.len(), 2, "OBS had nothing on the second hub");
        let desk = copies.iter().find(|p| p.name == "Desk · Hub 2").unwrap();
        assert_eq!(desk.controls.keys().collect::<Vec<_>>(), ["dial", "keys.1", "tools/keys.2"]);
        // the same keys do the same as before, each from its own hub's profile
        assert_eq!((label(&s, "keys.0"), label(&s, "keys.16"), label(&s, "dial.1"), label(&s, "dial")), (Some("one".into()), Some("two".into()), Some("dial".into()), None));
        assert_eq!(s.place("tools/keys.17"), (desk.id.clone(), "tools/keys.2".into()));
        // told again, after a restart, and by a 1.0 that threw the list away: they are found, none is made twice
        assert_eq!(s.hubs_met(records(&["A", "B"])), None);
        s.store.settings.hubs.clear();
        assert_eq!(s.hubs_met(records(&["A", "B"])), Some(Vec::new()));
        // a third one had nothing: a ready profile
        s.hubs_met(records(&["A", "B", "C"])).map(|new| s.welcome(&new, &modules)).unwrap();
        let third = s.store.profiles[s.of(2).active.as_ref().unwrap()].clone();
        assert!(third.hub.as_deref() == Some("C") && third.name == "Hub 3" && third.controls.len() > 10);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_program_in_front_switches_every_hub_that_has_a_profile_for_it() {
        let (mut s, modules, dir) = two_hubs("switch", desk_of_1_0());
        let new = s.hubs_met(records(&["A", "B"])).unwrap();
        s.welcome(&new, &modules);
        let to = |s: &Shared, exe: &str| -> Vec<Option<String>> { (0..2).map(|h| switch_target(&s.store, h, s.of(h), exe, "").map(|(id, _)| s.store.profiles[&id].name.clone())).collect() };
        assert_eq!(to(&s, "Photoshop.exe"), [Some("Photoshop".into()), Some("Photoshop · Hub 2".into())]);
        assert_eq!(to(&s, "obs64.exe"), [Some("OBS".into()), None], "the hub without one stays");
        // each goes back to its own home
        for h in 0..2 {
            let id = switch_target(&s.store, h, s.of(h), "Photoshop.exe", "").unwrap().0;
            s.of_mut(h).active = Some(id);
        }
        assert_eq!(to(&s, "notepad.exe"), [Some("Desk".into()), Some("Desk · Hub 2".into())]);
        // a page of one hub is no page of the other's
        s.of_mut(1).page = Some("tools".into());
        assert_eq!((s.id_of("keys.17"), s.id_of("keys.2")), ("tools/keys.17".to_string(), "keys.2".to_string()));
        // a profile of a hub this computer does not know never comes by itself
        let mut away = s.store.profiles["ps"].clone();
        (away.id, away.hub) = ("away".into(), Some("Z".into()));
        away.apps = vec!["blender.exe".into()];
        s.store.save_profile(away).unwrap();
        assert_eq!(to(&s, "blender.exe"), to(&s, "notepad.exe"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn what_the_hubs_wear_is_laid_out_after_a_change_and_not_at_a_reading() {
        let (mut s, modules, dir) = two_hubs("laid", desk_of_1_0());
        let new = s.hubs_met(records(&["A", "B"])).unwrap();
        s.welcome(&new, &modules);
        let count = || hubs::LAID.with(std::cell::Cell::get);
        let first = count();
        for _ in 0..100 {
            assert!(s.binding("keys.16").is_some() && s.profile_now(1).is_some() && s.worn().count() == 2);
        }
        assert_eq!(count() - first, 2, "once for each hub");
        let id = s.of(1).active.clone().unwrap();
        let mut p = s.store.profiles[&id].clone();
        p.controls.remove("keys.1");
        s.store.save_profile(p).unwrap();
        assert!(s.binding("keys.16").is_none() && count() - first == 4, "a saved profile shows at once");
        // what is laid out is never written over the file
        let worn = s.on_hub(1).unwrap().clone();
        assert!(s.store.save_profile(worn).is_err() && s.store.profiles[&id].controls.contains_key("tools/keys.2"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_hub_can_wear_the_first_ones_profile_as_in_1_0() {
        let (mut s, mut modules, dir) = two_hubs("same", desk_of_1_0());
        let new = s.hubs_met(records(&["A", "B"])).unwrap();
        s.welcome(&new, &modules);
        // the device service counts both hubs' modules on
        modules.iter_mut().for_each(|m| m.own = Some(m.first));
        let mut hubs = records(&["A", "B"]);
        hubs[1].same = true;
        let own = s.of(1).active.clone();
        assert_eq!(s.hubs_met(hubs), Some(Vec::new()));
        s.welcome(&[], &modules);
        assert_eq!((s.of(1).active.as_deref(), label(&s, "keys.16").as_deref(), label(&s, "dial.1").as_deref()), (Some("desk"), Some("two"), Some("dial")));
        s.of_mut(1).page = Some("tools".into());
        assert_eq!(s.of(0).page.as_deref(), Some("tools"), "one page for both");
        assert!(s.hub_worn(own.as_ref().unwrap()).is_err(), "its own waits meanwhile");
        // and back
        modules.iter_mut().for_each(|m| m.own = Some(0));
        s.hubs_met(records(&["A", "B"])).unwrap();
        s.welcome(&[], &modules);
        assert_eq!((s.of(1).active.clone(), label(&s, "keys.16").as_deref()), (own, Some("two")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_hub_let_go_of_leaves_its_profiles_and_the_next_one_is_the_first() {
        let (mut s, modules, dir) = two_hubs("forget", desk_of_1_0());
        let new = s.hubs_met(records(&["A", "B"])).unwrap();
        s.welcome(&new, &modules);
        let (count, second) = (s.store.profiles.len(), s.of(1).active.clone().unwrap());
        s.store.settings.hubs[1].own.style.lights = Some(profile::LightSettings { style: "color".into(), ..Default::default() });
        s.hub_gone(records(&["B"]), Some(Some(90)));
        assert_eq!((s.hubs(), s.store.profiles.len(), s.of(0).active.as_ref(), s.store.fallback_id().as_ref()), (1, count, Some(&second), Some(&second)));
        assert_eq!((s.store.settings.base_turn, s.store.settings.lights.style.as_str()), (Some(90), "color"));
        // both hubs' profiles are the first one's now; of two for one program the one made for this hub
        let (ps, _) = switch_target(&s.store, 0, s.of(0), "Photoshop.exe", "").unwrap();
        assert_eq!(s.store.profiles[&ps].name, "Photoshop · Hub 2");
        // the second one let go of instead: its profiles stay, and do not come by themselves
        let (mut s, modules, other) = two_hubs("forget-second", desk_of_1_0());
        let new = s.hubs_met(records(&["A", "B"])).unwrap();
        s.welcome(&new, &modules);
        s.hub_gone(records(&["A"]), None);
        assert_eq!((s.hubs(), s.store.profiles.len(), s.of(0).active.as_deref()), (1, count, Some("desk")));
        assert_eq!(switch_target(&s.store, 0, s.of(0), "Photoshop.exe", "").unwrap().0, "ps");
        let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(other));
    }

    #[test]
    fn a_draft_tried_on_one_hub_goes_when_another_profile_is_picked_on_the_other() {
        let (mut s, modules, dir) = two_hubs("try", desk_of_1_0());
        let new = s.hubs_met(records(&["A", "B"])).unwrap();
        s.welcome(&new, &modules);
        s.show_hub(1);
        let draft = s.for_window(Profile { id: "draft".into(), ..Profile::new("Draft") });
        assert_eq!((draft.hub.as_deref(), s.hub_id(0)), (Some("B"), None));
        s.store.save_profile(draft).unwrap();
        let back = s.of(1).clone();
        assert_eq!(s.hub_worn("draft"), Ok(1));
        s.trying = Some(Trying { profile: "draft".into(), hub: 1, back: back.clone() });
        s.of_mut(1).active = Some("draft".into());
        assert_eq!(s.of(0).active.as_deref(), Some("desk"), "the other hub goes on with its own");
        assert!(s.end_try(0));
        assert_eq!(*s.of(1), back);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn use_this_puts_a_new_version_into_the_users_deck() {
        let dir = std::env::temp_dir().join(format!("hubdeck-version-{}", std::process::id()));
        let mut store = Store::load(&dir);
        let key = || Binding { action: "core.media".into(), params: serde_json::json!({}), look: Look::default(), accel: false, look_on: None, swap_turns: false };
        let mut mine = Profile::new("My deck · dial and knobs");
        mine.id = "mine".into();
        mine.apps = vec!["Spotify.exe".into()];
        mine.controls.insert("keys.0".into(), key());
        store.save_profile(mine).unwrap();
        // the assistant's version of it, linked by id
        let mut draft = Profile::new("Knobs for Spotify");
        draft.id = "d1".into();
        draft.assistant = true;
        draft.version_of = Some("mine".into());
        draft.controls.insert("knobs.1".into(), key());
        draft.edge = Some("#79ecc6".into());
        store.save_profile(draft.clone()).unwrap();
        store.settings.drafts.push("d1".into());
        assert_eq!(version_target(&store, &draft).as_deref(), Some("mine"));
        // a draft is never the profile another draft replaces; a new deck replaces nothing
        let mut other = Profile::new("Streaming");
        other.id = "d2".into();
        other.assistant = true;
        other.version_of = Some("d1".into());
        assert_eq!(version_target(&store, &other), None);
        // without the link, the same name (with or without " · sketch") says which one
        let mut named = Profile::new("My deck · dial and knobs · sketch");
        named.assistant = true;
        assert_eq!(version_target(&store, &named).as_deref(), Some("mine"));
        named.assistant = false;
        assert_eq!(version_target(&store, &named), None, "only the assistant's drafts by name");
        assert_eq!(put_version(&mut store, "d1", "mine").unwrap(), "My deck · dial and knobs");
        let p = &store.profiles["mine"];
        assert_eq!((p.apps.clone(), p.edge.as_deref()), (vec!["Spotify.exe".to_string()], Some("#79ecc6")), "its apps stay, the draft's lights come");
        assert!(p.controls.contains_key("knobs.1") && !p.controls.contains_key("keys.0"), "the draft's controls replace the old ones");
        assert!(!store.profiles.contains_key("d1") && store.settings.drafts.is_empty(), "the draft is gone");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn foreground_app_picks_its_profile_or_the_fallback() {
        let dir = std::env::temp_dir().join(format!("hubdeck-route-{}", std::process::id()));
        let mut store = Store::load(&dir);
        let mut desk = Profile::new("Desk");
        desk.id = "desk".into();
        let mut obs = Profile::new("OBS");
        obs.id = "obs".into();
        obs.apps = vec!["obs64.exe".into()];
        store.profiles.insert(desk.id.clone(), desk);
        store.profiles.insert(obs.id.clone(), obs);
        store.settings.fallback = Some("desk".into());
        assert_eq!(profile_for_app(&store, 0, "OBS64.EXE", "").as_deref(), Some("obs"));
        assert_eq!(profile_for_app(&store, 0, "notepad.exe", ""), None, "apps without a profile pick nothing");
        let mut chat = Profile::new("OBS chat");
        chat.id = "chat".into();
        chat.apps = vec!["obs64.exe: Chat".into()];
        store.profiles.insert(chat.id.clone(), chat);
        assert_eq!(profile_for_app(&store, 0, "obs64.exe", "Chat window").as_deref(), Some("chat"), "the title rule wins");
        assert_eq!(profile_for_app(&store, 0, "obs64.exe", "Studio").as_deref(), Some("obs"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn multi_action_delays_add_up() {
        let t = Instant::now();
        let params = serde_json::json!({"steps": [
            {"action": "core.media", "params": {"command": "next"}, "delay": 0},
            {"action": "core.text", "params": {"text": "a"}, "delay": 250},
            {"action": "core.text", "params": {"text": "b"}, "delay": 100}
        ]});
        let at: Vec<u128> = schedule_steps(t, &params).iter().map(|(due, _, _)| due.duration_since(t).as_millis()).collect();
        assert_eq!(at, [0, 250, 350]);
    }

    #[test]
    fn page_ids_only_move_keys() {
        assert_eq!(control_id(Some("p1"), "keys.3"), "p1/keys.3");
        assert_eq!(control_id(Some("p1"), "dial"), "dial");
        assert_eq!(control_id(Some("p1"), "knobs.0"), "knobs.0");
        assert_eq!(control_id(None, "keys.3"), "keys.3");
    }

    #[test]
    fn calibration_adjusts_and_clamps() {
        let mut g = render::PanelGeometry::default();
        g.adjust(2, 3.0);
        assert_eq!(g.dx, 103.0);
        g.adjust(4, 1000.0);
        assert_eq!(g.w, 200.0, "clamped");
        assert_eq!(g.key_rect(6), (103.0, 99.0, 200.0, 75.0), "row 2, column 2");
    }

    #[test]
    fn slot_table_is_embedded() {
        let table = parse_slot_table();
        assert!(table.len() > 80);
        assert_eq!(table.get("keys@2-3"), Some(&90));
    }
}
