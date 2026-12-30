//! The `run` message (docs/PLUGINS.md): a plugin or a local API client runs a binding stored in a
//! profile, or an action with settings of its own, as a press, turn or slide would. [`check`]
//! reads the message against the profiles; the engine then runs what it gives the way it runs a
//! control's binding once found, and the HTTP route checks with it first to answer 400 or 404.
//! Nothing runs until the user switches it on in Settings > Plugins (setting `apiRun`).

use serde_json::{Value, json};

use super::actions::{self, InputKind};
use super::exec::InputEvent;
use super::plugins;
use super::profile::{Binding, Look, Store};
use super::sdplugins;

/// A `run` message, checked: the binding, the place it runs as, and the inputs it gets.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The control itself when the binding is one of the active profile's: it acts as a press of
    /// that control would (its red corner, its toggle's side, its timer, the context its plugin
    /// hears). Else a place no control of the deck has: `run.<profile id>/<control>` or
    /// `run.<action>` ([`action_place`]).
    pub id: String,
    pub binding: Binding,
    /// A press is a down, then an up for the actions that hear the release on the deck too.
    pub events: Vec<InputEvent>,
    /// The number of the hub whose profile the control is in.
    pub hub: usize,
}

/// Actions whose whole effect is what their own control shows (a countdown, a clock, a
/// stopwatch): on no control of the deck nobody would see it, so they run only as one. A system
/// monitor is one of them except for its press that opens the system's monitor (below).
const ON_ITS_CONTROL: [&str; 3] = [actions::TIMER, actions::CLOCK, actions::POMODORO];

/// The answer to any `run` while it is switched off, with 403. It names the switch as the window
/// shows it (`plugins.run` in app/src/i18n.ts) and where it is.
const OFF: &str = "run is switched off: switch on \"Let other programs run your controls and actions\" under \"Services, plugins\" in HubDeck";

fn bad(message: impl Into<String>) -> (u16, String) {
    (400, message.into())
}

fn not_found(message: impl Into<String>) -> (u16, String) {
    (404, message.into())
}

/// Where an action run with its own settings runs: `run.<action>`. A Stream Deck plugin tells a key
/// from a dial by the control's name (`place` in sdplugins.rs), so its action gets one after that:
/// pressed, a key if it can sit on one, else the knob it is also turned on. What the plugin then
/// sets for that place is not drawn: it is on no control on screen (`late` in sdplugins.rs).
fn action_place(action: &str, input: InputKind) -> String {
    if !sdplugins::is_sd_action(action) {
        return format!("run.{action}");
    }
    let control = if input == InputKind::Press && sdplugins::sits_on_keys(action) { "keys.0" } else { "knobs.0" };
    format!("run.{action}/{control}")
}

/// Check a `run` message, `active` being the profiles on the deck, the first hub's first: `{profile?, control}` runs the
/// binding stored under `control` in `profile` (an id or a name; omitted = the active one),
/// `{action, params?}` an action with those settings; both take `kind` (`press`, the default:
/// down and up; `down`, `up`, `turn`, `slide`) and `value` (a turn's detents, a slide's 0..100).
/// An error is an HTTP status (400 a wrong message, 404 no such profile, binding or action) and
/// what is wrong. While `run` is switched off every message is 403 `OFF`, before it is read: an
/// empty one tells a client "off" (403) from "on" (400) without running anything.
pub fn check(store: &Store, active: &[&str], m: &Value) -> Result<Run, (u16, String)> {
    if !store.settings.api_run {
        return Err((403, OFF.into()));
    }
    let given = |key: &str| m.get(key).filter(|v| !v.is_null());
    // `control` only: the `context` a plugin sends along is its own control, not what it runs
    let mut hub = 0;
    let (id, binding, on_deck) = match (given("control"), given("action")) {
        (Some(_), Some(_)) => return Err(bad("give a control or an action, not both")),
        (None, None) => return Err(bad("give a control (a binding stored in a profile) or an action")),
        (Some(control), None) => {
            let control = control.as_str().filter(|c| !c.is_empty()).ok_or_else(|| bad("control is a control id, e.g. keys.3"))?;
            let profile = match given("profile") {
                None => active.first().and_then(|id| store.profiles.get(*id)).ok_or_else(|| not_found("no profile is active"))?,
                Some(p) => {
                    let name = p.as_str().ok_or_else(|| bad("profile is a profile id or name"))?;
                    store.profiles.get(name).or_else(|| store.profiles.values().find(|p| p.name == name)).ok_or_else(|| not_found(format!("no profile {name:?}")))?
                }
            };
            let binding = profile.controls.get(control).filter(|b| !b.action.is_empty()).ok_or_else(|| not_found(format!("{control} runs nothing in profile {:?}", profile.name)))?;
            let on_deck = active.contains(&profile.id.as_str());
            hub = store.hub_of(profile);
            let id = if on_deck { control.to_string() } else { format!("run.{}/{control}", profile.id) };
            (Some(id), binding.clone(), on_deck)
        }
        (None, Some(action)) => {
            if given("profile").is_some() {
                return Err(bad("profile goes with control; an action runs with its own params"));
            }
            let action = action.as_str().filter(|a| !a.is_empty()).ok_or_else(|| bad("action is an action id (GET /api/catalog lists them)"))?;
            let params = match given("params") {
                None => json!({}),
                Some(p) if p.is_object() => p.clone(),
                Some(_) => return Err(bad("params is an object")),
            };
            // its place goes with the input (below)
            (None, Binding { action: action.to_string(), params, look: Look::default(), accel: false, look_on: None, swap_turns: false }, false)
        }
    };
    // what GET /api/catalog lists: game mode only while games are enabled
    let def = actions::find(&binding.action)
        .filter(|_| super::games::GAMES_ENABLED || binding.action != actions::GAMES)
        .ok_or_else(|| not_found(format!("unknown action {:?} (GET /api/catalog lists them)", binding.action)))?;
    if !on_deck && ON_ITS_CONTROL.contains(&binding.action.as_str()) {
        return Err(bad(format!("{} shows on its own control: run it as a control of the active profile", binding.action)));
    }
    // a page key turns the pages of the profile on the deck
    let page = actions::param_str(&binding.params, "page");
    let turns = active.iter().filter_map(|id| store.profiles.get(*id)).find(|p| store.hub_of(p) == hub);
    if binding.action == "core.page" && !page.is_empty() && !turns.is_some_and(|p| p.pages.iter().any(|pg| pg.id == page)) {
        return Err(not_found(format!("no page {page:?} in the active profile")));
    }
    let kind = match given("kind") {
        None => "press",
        Some(k) => k.as_str().unwrap_or(""),
    };
    let value = given("value").and_then(Value::as_i64);
    // as on the deck, only these hear the release: any other action would take it for nothing (and
    // clear the red corner its press left)
    let release = binding.action == "midi.note" || plugins::is_plugin_action(&binding.action) || actions::while_held(&binding.action, &binding.params);
    let (input, events): (InputKind, Vec<InputEvent>) = match kind {
        "press" => (InputKind::Press, std::iter::once(InputEvent::Press(true)).chain(release.then_some(InputEvent::Press(false))).collect()),
        "down" => (InputKind::Press, vec![InputEvent::Press(true)]),
        "up" => (InputKind::Press, if release { vec![InputEvent::Press(false)] } else { Vec::new() }),
        "turn" => {
            let detents = value.filter(|v| *v != 0 && v.abs() <= 127).ok_or_else(|| bad("a turn's value is its detents, -127 to 127 and not 0"))?;
            (InputKind::Turn, vec![InputEvent::Turn(detents as i8)])
        }
        "slide" => {
            let at = value.filter(|v| (0..=100).contains(v)).ok_or_else(|| bad("a slide's value is 0 to 100"))?;
            (InputKind::Slide, vec![InputEvent::Slide(at as u8)])
        }
        _ => return Err(bad("kind is press, down, up, turn or slide")),
    };
    // a key standing in for a turn (`turnOnPress`) is pressed
    let on_press = input == InputKind::Press && def.inputs.contains(&InputKind::Turn) && actions::param_f64(&binding.params, "turnOnPress", 0.0) as i8 != 0;
    if !on_press && !def.inputs.contains(&input) {
        return Err(bad(format!("{} reacts to {}, not to {kind}", binding.action, json!(def.inputs))));
    }
    // a system monitor's turn, and a press set to show the next value, only change what its own
    // control shows; its other press opens the system's monitor, on a control or not
    if !on_deck && binding.action == actions::MONITOR && (input != InputKind::Press || actions::param_str(&binding.params, "press") == "next") {
        return Err(bad(format!("{} shows its values on its own control: run it as a control of a profile the deck shows", binding.action)));
    }
    let id = id.unwrap_or_else(|| action_place(&binding.action, input));
    Ok(Run { id, binding, events, hub })
}

/// The same with its control under the deck's number: with several hubs the message has the profile's own.
pub fn on_deck(run: Run, seats: &super::hubs::Seats) -> Result<Run, (u16, String)> {
    if run.id.starts_with("run.") {
        return Ok(run);
    }
    let id = seats.to_deck(run.hub, &run.id).ok_or_else(|| not_found(format!("{}: its module is not attached", run.id)))?;
    Ok(Run { id, ..run })
}

#[cfg(test)]
mod tests {
    use super::super::profile::{Page, Profile, Settings};
    use super::*;

    /// Two profiles, "Desk" (the active one, with a page) and "Stream", in a store whose folder does
    /// not exist (nothing is written), with `run` switched on.
    fn store() -> Store {
        let dir = std::env::temp_dir().join(format!("hubdeck-run-{}", std::process::id()));
        let mut store = Store::load(&dir);
        store.settings.api_run = true;
        let binding = |v: Value| serde_json::from_value::<Binding>(v).unwrap();
        let mut desk = Profile::new("Desk");
        desk.id = "desk".into();
        desk.pages.push(Page { id: "tools".into(), name: "Tools".into() });
        desk.controls.insert("keys.0".into(), binding(json!({"action": "core.media", "params": {"command": "next"}})));
        desk.controls.insert("tools/keys.2:hold".into(), binding(json!({"action": "core.mic", "params": {"mode": "pushToTalk"}})));
        desk.controls.insert("keys.4".into(), binding(json!({"action": "core.timer", "params": {"minutes": 5}})));
        desk.controls.insert("knobs.0".into(), binding(json!({"action": "", "look": {"led": "#ff0000"}})));
        desk.controls.insert("keys.5".into(), binding(json!({"action": "com.example.gone/count"})));
        desk.controls.insert("keys.6".into(), binding(json!({"action": "core.monitor", "params": {"press": "next"}})));
        let mut stream = Profile::new("Stream");
        stream.id = "stream".into();
        stream.controls.insert("keys.3".into(), binding(json!({"action": "core.toggle", "params": {"first": [], "second": []}})));
        stream.controls.insert("keys.4".into(), binding(json!({"action": "core.timer"})));
        stream.controls.insert("dial".into(), binding(json!({"action": "core.volume", "params": {"target": "system"}})));
        store.profiles.insert(desk.id.clone(), desk);
        store.profiles.insert(stream.id.clone(), stream);
        store
    }

    fn run(m: Value) -> Result<Run, (u16, String)> {
        check(&store(), &["desk"], &m)
    }

    #[test]
    fn with_several_hubs_a_control_is_run_on_the_hub_that_shows_its_profile() {
        use crate::deck::ModuleInfo;
        use crate::engine::hubs::{HubRecord, Seats};
        let mut store = store();
        store.settings.hubs = ["A", "B"].map(|id| HubRecord { id: id.into(), ..HubRecord::default() }).to_vec();
        store.profiles.get_mut("stream").unwrap().hub = Some("B".into());
        let seats = Seats::of(&[ModuleInfo::on_hub("A", "keys", 0, 0), ModuleInfo::on_hub("B", "keys", 15, 0)], &store.settings.hubs);
        let run = |m: Value| check(&store, &["desk", "stream"], &m).and_then(|r| on_deck(r, &seats));
        assert_eq!(run(json!({"control": "keys.0"})).unwrap().id, "keys.0", "none named: the first hub's");
        assert_eq!(run(json!({"profile": "stream", "control": "keys.3"})).unwrap().id, "keys.18");
        assert_eq!(run(json!({"profile": "stream", "control": "dial", "kind": "turn", "value": 1})).unwrap_err().0, 404, "no dial is attached there");
        assert!(run(json!({"action": "core.text", "params": {"text": "x"}})).unwrap().id.starts_with("run."));
    }

    #[test]
    fn nothing_runs_until_the_user_switches_run_on() {
        // off in a new HubDeck and in a settings file from before the switch
        assert!(!Settings::default().api_run);
        let dir = std::env::temp_dir().join(format!("hubdeck-run-off-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"active": "desk", "callSwitch": false}"#).unwrap();
        let mut store = Store::load(&dir);
        assert!(!store.settings.api_run && !store.settings.call_switch, "the file was read");
        store.profiles = self::store().profiles;
        // every message is refused before it is read, so nothing runs, and the answer says what to
        // switch on and where: an empty one tells a client "off" from "on" (400) and from no `run`
        for m in [json!({"control": "keys.0"}), json!({"action": "core.media", "params": {"command": "next"}}), json!({"control": "keys.9"}), json!({})] {
            assert_eq!(check(&store, &["desk"], &m), Err((403, OFF.to_string())), "{m}");
        }
        assert!(OFF.contains("\"Let other programs run your controls and actions\" under \"Services, plugins\" in HubDeck"));
        // switched on (the window saves it), the same messages are read and run as before
        store.settings.api_run = true;
        store.save_settings().unwrap();
        assert_eq!(check(&store, &["desk"], &json!({"control": "keys.0"})).unwrap().id, "keys.0");
        assert_eq!(check(&store, &["desk"], &json!({"control": "keys.9"})).unwrap_err().0, 404);
        assert_eq!(check(&store, &["desk"], &json!({})).unwrap_err().0, 400);
        // kept for the next start; switched off again, it is left out of the file as before
        assert!(Store::load(&dir).settings.api_run);
        store.settings.api_run = false;
        store.save_settings().unwrap();
        let file: Value = serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
        assert!(file.get("apiRun").is_none() && !Store::load(&dir).settings.api_run);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_binding_of_the_active_profile_runs_as_its_control() {
        let r = run(json!({"control": "keys.0"})).unwrap();
        assert_eq!((r.id.as_str(), r.binding.action.as_str()), ("keys.0", "core.media"));
        assert_eq!(r.binding.params, json!({"command": "next"}));
        assert_eq!(r.events, [InputEvent::Press(true)], "a media key does not hear the release");
        // the profile named, by id or name, is the same; a page key and a gesture by their ids
        assert_eq!(run(json!({"profile": "Desk", "control": "keys.0"})).unwrap().id, "keys.0");
        let held = run(json!({"profile": "desk", "control": "tools/keys.2:hold", "kind": "press"})).unwrap();
        assert_eq!(held.id, "tools/keys.2:hold");
        assert_eq!(held.events, [InputEvent::Press(true), InputEvent::Press(false)], "push to talk hears the release");
        assert_eq!(run(json!({"control": "tools/keys.2:hold", "kind": "down"})).unwrap().events, [InputEvent::Press(true)]);
        assert_eq!(run(json!({"control": "tools/keys.2:hold", "kind": "up"})).unwrap().events, [InputEvent::Press(false)]);
        assert!(run(json!({"control": "keys.0", "kind": "up"})).unwrap().events.is_empty(), "a release alone does nothing to a media key");
        // a timer on the deck shows on its key, and so does a system monitor's next value
        assert_eq!(run(json!({"control": "keys.4"})).unwrap().id, "keys.4");
        assert!(run(json!({"control": "keys.6", "kind": "turn", "value": 1})).is_ok());
        assert!(run(json!({"control": "keys.6"})).is_ok());
    }

    #[test]
    fn a_binding_of_another_profile_runs_on_no_control() {
        let r = run(json!({"profile": "Stream", "control": "keys.3"})).unwrap();
        assert_eq!(r.id, "run.stream/keys.3", "not the active profile's keys.3");
        assert_eq!(r.binding.action, "core.toggle");
        assert_eq!(r.events, [InputEvent::Press(true)]);
        let turn = run(json!({"profile": "stream", "control": "dial", "kind": "turn", "value": -3})).unwrap();
        assert_eq!((turn.id.as_str(), turn.events), ("run.stream/dial", vec![InputEvent::Turn(-3)]));
        // the same profile while it is the active one runs as the control
        assert_eq!(check(&store(), &["stream"], &json!({"control": "keys.3"})).unwrap().id, "keys.3");
        // with no active profile only a named one can be meant
        assert_eq!(check(&store(), &[], &json!({"control": "keys.3"})).unwrap_err().0, 404);
        assert_eq!(check(&store(), &[], &json!({"profile": "Stream", "control": "keys.3"})).unwrap().id, "run.stream/keys.3");
    }

    #[test]
    fn an_action_runs_with_its_own_settings() {
        let r = run(json!({"action": "core.media", "params": {"command": "next"}})).unwrap();
        assert_eq!(r.id, "run.core.media");
        assert_eq!((r.binding.action.as_str(), &r.binding.params), ("core.media", &json!({"command": "next"})));
        assert_eq!(r.events, [InputEvent::Press(true)]);
        assert_eq!(run(json!({"action": "core.media", "params": null})).unwrap().binding.params, json!({}), "no params: the action's defaults");
        let slide = run(json!({"action": "core.volume", "params": {"target": "system"}, "kind": "slide", "value": 40})).unwrap();
        assert_eq!(slide.events, [InputEvent::Slide(40)]);
        assert_eq!(run(json!({"action": "midi.note", "params": {"note": 60}})).unwrap().events, [InputEvent::Press(true), InputEvent::Press(false)], "a note ends");
        // a key standing in for a turn is pressed; a page of the active profile is turned to
        assert!(run(json!({"action": "core.scroll", "params": {"turnOnPress": 1}})).is_ok());
        assert!(run(json!({"action": "core.page", "params": {"page": "tools"}})).is_ok());
        assert!(run(json!({"action": "core.page", "params": {"page": ""}})).is_ok(), "the main page");
        // a plugin's own context beside the action is not a control to run
        assert_eq!(run(json!({"action": "core.media", "context": "keys.0"})).unwrap().id, "run.core.media");
        // a system monitor's press opens the system's monitor, on no control too
        assert!(run(json!({"action": "core.monitor"})).is_ok());
        assert!(run(json!({"action": "core.monitor", "params": {"press": "open"}})).is_ok());
    }

    #[test]
    fn a_stream_deck_action_is_pressed_as_a_key_and_turned_as_a_dial() {
        // one action for keys and dials, one for dials alone, heard as the plugin hears them
        let manifest = json!({"UUID": "com.example.runs", "CodePath": "plugin.js", "Actions": [
            {"UUID": "com.example.runs.both", "Controllers": ["Keypad", "Encoder"]},
            {"UUID": "com.example.runs.dial", "Controllers": ["Encoder"]}
        ]});
        let _ = sdplugins::to_manifest(sdplugins::read(&manifest, &std::env::temp_dir().join("com.example.runs.sdPlugin")).unwrap());
        let heard = |action: &str, input: InputKind, event: &str| {
            let place = action_place(&format!("com.example.runs/{action}"), input);
            let m = sdplugins::outgoing(&json!({"event": event, "action": action, "context": place, "settings": {}, "ticks": 1})).unwrap();
            [place, m["event"].as_str().unwrap_or("").to_string(), m["payload"]["controller"].as_str().unwrap_or("").to_string(), m["payload"]["pressed"].to_string()]
        };
        // pressed on a key, turned on a knob: two places, as on a Stream Deck
        assert_eq!(heard("com.example.runs.both", InputKind::Press, "keyDown"), ["run.com.example.runs/com.example.runs.both/keys.0", "keyDown", "Keypad", "null"]);
        assert_eq!(heard("com.example.runs.both", InputKind::Press, "keyUp"), ["run.com.example.runs/com.example.runs.both/keys.0", "keyUp", "Keypad", "null"]);
        assert_eq!(heard("com.example.runs.both", InputKind::Turn, "dialRotate"), ["run.com.example.runs/com.example.runs.both/knobs.0", "dialRotate", "Encoder", "false"]);
        // on dials alone it is pressed on its knob too, so a turn while it is held down is a pressed one
        assert_eq!(heard("com.example.runs.dial", InputKind::Press, "keyDown"), ["run.com.example.runs/com.example.runs.dial/knobs.0", "dialDown", "Encoder", "null"]);
        assert_eq!(heard("com.example.runs.dial", InputKind::Turn, "dialRotate"), ["run.com.example.runs/com.example.runs.dial/knobs.0", "dialRotate", "Encoder", "true"]);
        assert_eq!(heard("com.example.runs.dial", InputKind::Press, "keyUp"), ["run.com.example.runs/com.example.runs.dial/knobs.0", "dialUp", "Encoder", "null"]);
        // any other action keeps one place
        assert_eq!(action_place("core.volume", InputKind::Turn), "run.core.volume");
        assert_eq!(action_place("com.example.native/count", InputKind::Press), "run.com.example.native/count");
    }

    #[test]
    fn a_wrong_run_says_what_is_wrong() {
        let error = |m: Value| run(m).unwrap_err();
        let not_found = [
            (json!({"profile": "Nope", "control": "keys.0"}), "no profile \"Nope\""),
            (json!({"control": "keys.9"}), "keys.9 runs nothing in profile \"Desk\""),
            (json!({"control": "knobs.0"}), "knobs.0 runs nothing"),
            (json!({"control": "tools/keys.2"}), "tools/keys.2 runs nothing"),
            (json!({"action": "core.nothing"}), "unknown action \"core.nothing\""),
            (json!({"control": "keys.5"}), "unknown action \"com.example.gone/count\""),
            (json!({"action": "core.games"}), "unknown action"),
            (json!({"action": "core.page", "params": {"page": "other"}}), "no page \"other\""),
        ];
        for (m, says) in not_found {
            let (code, message) = error(m.clone());
            assert_eq!(code, 404, "{m}: {message}");
            assert!(message.contains(says), "{m}: {message}");
        }
        let bad = [
            (json!({}), "give a control"),
            (json!({"event": "run"}), "give a control"),
            (json!({"context": "keys.0"}), "give a control"),
            (json!({"control": "keys.0", "action": "core.media"}), "not both"),
            (json!({"control": 3}), "control is"),
            (json!({"control": ""}), "control is"),
            (json!({"profile": 1, "control": "keys.0"}), "profile is"),
            (json!({"action": 3}), "action is"),
            (json!({"action": "core.media", "params": "next"}), "params is an object"),
            (json!({"action": "core.media", "profile": "Desk"}), "profile goes with control"),
            (json!({"control": "keys.0", "kind": "tap"}), "kind is press"),
            (json!({"control": "keys.0", "kind": 1}), "kind is press"),
            (json!({"control": "keys.0", "kind": "turn"}), "detents"),
            (json!({"control": "keys.0", "kind": "turn", "value": 0}), "detents"),
            (json!({"control": "keys.0", "kind": "turn", "value": 128}), "detents"),
            (json!({"control": "keys.0", "kind": "turn", "value": 1.5}), "detents"),
            (json!({"control": "keys.0", "kind": "slide", "value": 101}), "0 to 100"),
            (json!({"control": "keys.0", "kind": "slide", "value": -1}), "0 to 100"),
            (json!({"control": "keys.0", "kind": "slide", "value": 50}), "core.media reacts to [\"press\",\"turn\"], not to slide"),
            (json!({"action": "core.scroll"}), "not to press"),
            // what only shows on its own control is not run on none
            (json!({"action": "core.timer"}), "core.timer shows on its own control"),
            (json!({"profile": "Stream", "control": "keys.4"}), "core.timer shows on its own control"),
            (json!({"action": "core.monitor", "kind": "turn", "value": 1}), "core.monitor shows its values on its own control"),
            (json!({"action": "core.monitor", "params": {"press": "next"}}), "core.monitor shows its values on its own control"),
        ];
        for (m, says) in bad {
            let (code, message) = error(m.clone());
            assert_eq!(code, 400, "{m}: {message}");
            assert!(message.contains(says), "{m}: {message}");
        }
    }
}
