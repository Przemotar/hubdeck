//! Lamps on the home network without Home Assistant: Elgato Key Light, Philips Hue and Govee, each by the interface it has
//! on the network itself; nothing goes through a maker's cloud. A turn is the brightness, a press and turn the warmth or
//! the colour, a press alone switches the lamp on or off. Up to three lamps are one knob, a Hue room is one lamp.
//!
//! What was read for it (2026-12-29, `docs/KNOWLEDGE.md` > "Functions for 1.1"): Govee's LAN guide, Hue's CLIP v2 as the
//! openhue project writes it down (Hue's own pages need an account), and for Elgato, which publishes nothing, the calls its
//! users have written down.
//!
//! One thread starts at the first turn. Turns are added up in what the lamp is to have and shown at once; the lamp gets one
//! command with all of it as soon as it may have the next ([`Kind::gap`]).

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use serde_json::{Value, json};

use super::actions::{ActionDef, InputKind, ParamDef, ParamKind, options, p, param_f64, param_str};
use super::exec::InputEvent;
use super::names::Name;
use super::profile::Binding;
use super::sheet::Words;
use super::{Msg, lampfind, secrets};

pub const ACTION: &str = "core.lamp";
/// The list of lamps for the window (`names.rs`).
pub const NAMES: &str = "lamp.any";
/// The last part of a Hue bridge's entry that has no key yet.
const PAIR: &str = "pair";

const TIMEOUT: Duration = Duration::from_secs(3);
/// What a lamp said is believed this long after the last touch: somebody else may have changed it.
const BELIEVED: Duration = Duration::from_secs(20);
/// A lamp that did not answer is left alone this long.
const AWAY: Duration = Duration::from_secs(3);
/// Below this a turn does not go: off is a press.
const LEAST: f32 = 1.0;

pub fn def() -> ActionDef {
    use InputKind::*;
    let lamp = |key, label| p(key, label, ParamKind::Named { what: NAMES.into() }, json!(""));
    ActionDef {
        id: ACTION,
        name: "Lamp",
        group: "Lamps",
        description: "An Elgato Key Light, a Philips Hue lamp or room, or a Govee lamp, without Home Assistant: turn for the brightness, press and turn for the warmth or the color, press to switch it on or off. Everything stays on your network.",
        inputs: vec![Turn, Slide, Press],
        params: vec![
            ParamDef {
                help: Some("Opening this list looks for lamps on your network. Philips Hue: press the round button on the bridge, then look again. Govee: switch on LAN Control in its app."),
                ..lamp("lamp", "Lamp or room")
            },
            lamp("lamp2", "Together with"),
            lamp("lamp3", "And with"),
            p("held", "Press and turn", ParamKind::Select { options: options(&[("warmth", "Changes the warmth"), ("colour", "Changes the color")]) }, json!("warmth")),
            p("step", "Step per detent (%)", ParamKind::Number { min: 1.0, max: 25.0, step: 1.0 }, json!(5)),
        ],
        icon: "lightbulb",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Elgato,
    Hue,
    Govee,
}

impl Kind {
    /// The least time between two commands. Hue: ten a second for a lamp, one a second for a room, as its guide asks.
    fn gap(self, room: bool) -> Duration {
        Duration::from_millis(match self {
            Kind::Hue if room => 1000,
            Kind::Hue => 100,
            Kind::Elgato | Kind::Govee => 60,
        })
    }

    /// The warmth it can have, in kelvins from cold to warm.
    fn kelvins(self) -> (f32, f32) {
        match self {
            // both have mireds for it: 143 to 344, 153 to 500
            Kind::Elgato => (1e6 / 143.0, 1e6 / 344.0),
            Kind::Hue => (1e6 / 153.0, 1e6 / 500.0),
            Kind::Govee => (9000.0, 2000.0),
        }
    }
}

/// `elgato:192.168.1.5`, `hue:192.168.1.2/grouped_light/<id>`, `govee:192.168.1.7`.
#[derive(Debug, Clone, PartialEq)]
struct Address {
    kind: Kind,
    ip: IpAddr,
    port: Option<u16>,
    /// Hue: `light/<id>` or `grouped_light/<id>`.
    path: String,
}

impl Address {
    fn of(text: &str) -> Result<Self, String> {
        // without the address in it: this goes to the log
        let bad = || "this is not a lamp's address: pick the lamp from the list, or write it like elgato:192.168.1.5".to_string();
        let (kind, rest) = text.trim().split_once(':').ok_or_else(bad)?;
        let kind = match kind.to_lowercase().as_str() {
            "elgato" => Kind::Elgato,
            "hue" => Kind::Hue,
            "govee" => Kind::Govee,
            _ => return Err(bad()),
        };
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let (ip, port) = match host.parse::<SocketAddr>() {
            Ok(a) => (a.ip(), Some(a.port())),
            Err(_) => (host.parse().map_err(|_| bad())?, None),
        };
        let own = match ip {
            IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
            IpAddr::V6(v6) => v6.is_unique_local() || v6.is_unicast_link_local() || v6.is_loopback(),
        };
        if !own {
            return Err("a lamp's address has to be on your own network".into());
        }
        let path_ok = path.split_once('/').is_some_and(|(what, id)| ["light", "grouped_light"].contains(&what) && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        if kind == Kind::Hue && !path_ok {
            return Err("press the round button on the Hue bridge, then pick a lamp or a room from the list".into());
        }
        Ok(Self { kind, ip, port, path: path.to_string() })
    }

    fn host(&self, port: u16) -> String {
        SocketAddr::new(self.ip, self.port.unwrap_or(port)).to_string()
    }

    fn room(&self) -> bool {
        self.path.starts_with("grouped_light")
    }
}

/// What a lamp has, or is to have.
#[derive(Debug, Clone, Copy, PartialEq)]
struct State {
    on: bool,
    /// Percent.
    bright: f32,
    /// 0..=1 from the coldest to the warmest.
    warm: f32,
    /// Degrees; None for a lamp that has no colours, as far as it says.
    hue: Option<f32>,
}

impl Default for State {
    fn default() -> Self {
        Self { on: true, bright: 50.0, warm: 0.5, hue: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Change {
    Bright(f32),
    To(f32),
    Warm(f32),
    Colour(f32),
    Switch,
}

/// What of a lamp's state it has to be told.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct News {
    on: bool,
    bright: bool,
    warm: bool,
    colour: bool,
}

/// The state after a change, and how much of the way it is with what the dial says: `Warmth 3200 K`, "" for the brightness.
fn changed(s: &mut State, news: &mut News, change: Change, kind: Kind, words: Words) -> Result<(f32, String), String> {
    let was = s.on;
    let says = match change {
        // off, and turned further down
        Change::Bright(by) if !s.on && by < 0.0 => (0.0, String::new()),
        Change::Bright(by) => {
            s.bright = (if s.on { s.bright + by } else { by }).clamp(LEAST, 100.0);
            s.on = true;
            news.bright = true;
            (s.bright / 100.0, String::new())
        }
        Change::To(v) => {
            s.on = v >= LEAST;
            if s.on {
                s.bright = v;
                news.bright = true;
            }
            (v / 100.0, String::new())
        }
        Change::Warm(by) => {
            s.warm = (s.warm + by / 100.0).clamp(0.0, 1.0);
            s.on = true;
            (news.warm, news.colour) = (true, false);
            (s.warm, format!("{} {} K", words.pick("Warmth", "Ciepło", "色温度"), (kelvin(*s, kind) / 50.0).round() * 50.0))
        }
        Change::Colour(by) => {
            let Some(hue) = s.hue else { return Err("this lamp has no colors".into()) };
            let hue = (hue + by * 3.6).rem_euclid(360.0);
            s.hue = Some(hue);
            s.on = true;
            (news.warm, news.colour) = (false, true);
            (hue / 360.0, words.pick("Color", "Kolor", "色").to_string())
        }
        Change::Switch => {
            s.on = !s.on;
            (if s.on { s.bright / 100.0 } else { 0.0 }, if s.on { String::new() } else { words.pick("off", "wyłączona", "消灯").to_string() })
        }
    };
    news.on |= s.on != was;
    Ok(says)
}

fn kelvin(s: State, kind: Kind) -> f32 {
    let (cold, warm) = kind.kelvins();
    match kind {
        // even steps of the lamp's own scale
        Kind::Govee => cold + (warm - cold) * s.warm,
        _ => 1e6 / mired(s, kind),
    }
}

fn mired(s: State, kind: Kind) -> f32 {
    let (cold, warm) = kind.kelvins();
    let (a, b) = (1e6 / cold, 1e6 / warm);
    a + (b - a) * s.warm
}

/// How warm (0..=1) so many mireds are.
fn warm_of(mired: f64, kind: Kind) -> f32 {
    let (cold, warm) = kind.kelvins();
    let (a, b) = (1e6 / cold, 1e6 / warm);
    ((mired as f32 - a) / (b - a)).clamp(0.0, 1.0)
}

fn rgb(hue: f32) -> [f32; 3] {
    let x = 1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs();
    match hue as i32 / 60 {
        0 => [1.0, x, 0.0],
        1 => [x, 1.0, 0.0],
        2 => [0.0, 1.0, x],
        3 => [0.0, x, 1.0],
        4 => [x, 0.0, 1.0],
        _ => [1.0, 0.0, x],
    }
}

/// CIE xy, as Hue takes a colour; the bridge brings it into what the lamp can do.
fn xy(hue: f32) -> (f32, f32) {
    let [r, g, b] = rgb(hue).map(|v| if v > 0.04045 { ((v + 0.055) / 1.055).powf(2.4) } else { v / 12.92 });
    let (x, y, z) = (0.4124 * r + 0.3576 * g + 0.1805 * b, 0.2126 * r + 0.7152 * g + 0.0722 * b, 0.0193 * r + 0.1192 * g + 0.9505 * b);
    let sum = (x + y + z).max(1e-6);
    (x / sum, y / sum)
}

/// About the hue of a lamp's xy, enough to turn on from.
fn hue_of(x: f64, y: f64) -> f32 {
    ((y - 0.329).atan2(x - 0.3127).to_degrees() as f32 + 12.0).rem_euclid(360.0)
}

// ---------- the three makers ----------

fn elgato_body(s: State, news: News) -> Value {
    let mut light = json!({"on": u8::from(s.on)});
    if news.bright {
        light["brightness"] = json!(s.bright.round() as i64);
    }
    if news.warm {
        light["temperature"] = json!(mired(s, Kind::Elgato).round() as i64);
    }
    if news.colour {
        light["hue"] = json!(s.hue.unwrap_or(0.0).round());
        light["saturation"] = json!(100);
    }
    json!({"numberOfLights": 1, "lights": [light]})
}

fn elgato_state(v: &Value) -> Option<State> {
    let l = v["lights"].get(0)?;
    Some(State {
        on: l["on"].as_i64()? != 0,
        bright: l["brightness"].as_f64()? as f32,
        warm: l["temperature"].as_f64().map_or(0.5, |t| warm_of(t, Kind::Elgato)),
        hue: l["hue"].as_f64().map(|h| h as f32),
    })
}

fn hue_body(s: State, news: News, room: bool) -> Value {
    let mut b = json!({});
    if news.on {
        b["on"] = json!({"on": s.on});
    }
    if news.bright {
        b["dimming"] = json!({"brightness": (f64::from(s.bright) * 10.0).round() / 10.0});
    }
    if news.warm {
        b["color_temperature"] = json!({"mirek": mired(s, Kind::Hue).round() as i64});
    }
    if news.colour {
        let (x, y) = xy(s.hue.unwrap_or(0.0));
        b["color"] = json!({"xy": {"x": (f64::from(x) * 1e4).round() / 1e4, "y": (f64::from(y) * 1e4).round() / 1e4}});
    }
    // a room is told once a second: it glides from one to the next
    if room {
        b["dynamics"] = json!({"duration": 800});
    }
    b
}

fn hue_state(v: &Value, room: bool) -> Option<State> {
    let d = v["data"].get(0)?;
    let (x, y) = (d["color"]["xy"]["x"].as_f64(), d["color"]["xy"]["y"].as_f64());
    Some(State {
        on: d["on"]["on"].as_bool()?,
        // a room that is off says 0, and a lamp that only switches nothing
        bright: d["dimming"]["brightness"].as_f64().map_or(100.0, |b| (b as f32).max(LEAST)),
        warm: d["color_temperature"]["mirek"].as_f64().map_or(0.5, |m| warm_of(m, Kind::Hue)),
        // a room does not say whether a lamp in it has colours: it is tried
        hue: x.zip(y).map(|(x, y)| hue_of(x, y)).or(room.then_some(0.0)),
    })
}

fn govee_messages(s: State, news: News) -> Vec<Value> {
    let msg = |cmd: &str, data: Value| json!({"msg": {"cmd": cmd, "data": data}});
    let mut out = Vec::new();
    if news.on {
        out.push(msg("turn", json!({"value": u8::from(s.on)})));
    }
    if s.on && news.bright {
        out.push(msg("brightness", json!({"value": s.bright.round() as i64})));
    }
    if s.on && news.warm {
        out.push(msg("colorwc", json!({"color": {"r": 0, "g": 0, "b": 0}, "colorTemInKelvin": kelvin(s, Kind::Govee).round() as i64})));
    }
    if s.on && news.colour {
        let [r, g, b] = rgb(s.hue.unwrap_or(0.0)).map(|v| (v * 255.0).round() as i64);
        out.push(msg("colorwc", json!({"color": {"r": r, "g": g, "b": b}, "colorTemInKelvin": 0})));
    }
    out
}

fn govee_state(b: &[u8]) -> Option<State> {
    let v: Value = serde_json::from_slice(b).ok()?;
    (v["msg"]["cmd"] == "devStatus").then_some(())?;
    let d = &v["msg"]["data"];
    let (cold, warm) = Kind::Govee.kelvins();
    let k = d["colorTemInKelvin"].as_f64().unwrap_or(0.0) as f32;
    let c = |n: &str| d["color"][n].as_f64().unwrap_or(0.0) as f32 / 255.0;
    Some(State {
        on: d["onOff"].as_i64()? != 0,
        bright: (d["brightness"].as_f64()? as f32).clamp(LEAST, 100.0),
        warm: if k > 0.0 { ((k - cold) / (warm - cold)).clamp(0.0, 1.0) } else { 0.5 },
        hue: Some(hue_of_rgb([c("r"), c("g"), c("b")])),
    })
}

fn hue_of_rgb([r, g, b]: [f32; 3]) -> f32 {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d < 1e-3 {
        return 0.0;
    }
    let h = if max == r {
        (g - b) / d
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0).rem_euclid(360.0)
}

/// What the lamps are reached with.
struct Net {
    plain: ureq::Agent,
    bridge: ureq::Agent,
    /// Govee's port, 4003; another one in tests.
    govee: u16,
}

impl Net {
    fn new() -> Self {
        // not counted and named in the log as the calls to services are (`calls.rs`): these addresses are of his home
        let config = || ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).http_status_as_error(false).proxy(None).max_redirects(0);
        // a Hue bridge signs its certificate itself, for its number and not its address: it cannot be checked the usual
        // way. Only addresses on the home network get here ([`Address::of`])
        let own = ureq::tls::TlsConfig::builder().disable_verification(true).build();
        Self { plain: config().build().into(), bridge: config().tls_config(own).build().into(), govee: 4003 }
    }

    fn bridge(&self, a: &Address, path: &str) -> String {
        // a stand-in in a test may speak without a certificate
        let scheme = if cfg!(test) && a.port.is_some_and(|p| p != 443 && p != TLS_STAND_IN) { "http" } else { "https" };
        format!("{scheme}://{}/{path}", a.host(443))
    }

    fn read(&self, a: &Address) -> Result<Option<State>, String> {
        match a.kind {
            Kind::Elgato => {
                let mut r = self.plain.get(format!("http://{}/elgato/lights", a.host(9123))).call().map_err(|e| silent(a, &e))?;
                Ok(r.body_mut().read_json::<Value>().ok().as_ref().and_then(elgato_state))
            }
            Kind::Hue => {
                let r = self.bridge.get(self.bridge(a, &format!("clip/v2/resource/{}", a.path))).header("hue-application-key", key(a)?).call();
                Ok(hue_state(&answered(a, r)?, a.room()))
            }
            Kind::Govee => {
                let Ok(socket) = UdpSocket::bind(("0.0.0.0", lampfind::GOVEE_ANSWERS)) else { return Ok(None) };
                let ask = json!({"msg": {"cmd": "devStatus", "data": {}}});
                let _ = socket.set_read_timeout(Some(Duration::from_millis(400)));
                let _ = socket.send_to(ask.to_string().as_bytes(), a.host(self.govee));
                let mut b = [0u8; 2048];
                // a lamp that says nothing may still listen: it is turned from a guess
                Ok(socket.recv_from(&mut b).ok().filter(|(_, from)| from.ip() == a.ip).and_then(|(n, _)| govee_state(&b[..n])))
            }
        }
    }

    fn write(&self, a: &Address, s: State, news: News) -> Result<(), String> {
        match a.kind {
            Kind::Elgato => {
                let r = self.plain.put(format!("http://{}/elgato/lights", a.host(9123))).send_json(elgato_body(s, news)).map_err(|e| silent(a, &e))?;
                if r.status().is_success() { Ok(()) } else { Err(format!("the lamp refused it ({})", r.status().as_u16())) }
            }
            Kind::Hue => {
                let r = self.bridge.put(self.bridge(a, &format!("clip/v2/resource/{}", a.path))).header("hue-application-key", key(a)?).send_json(hue_body(s, news, a.room()));
                answered(a, r).map(|_| ())
            }
            Kind::Govee => {
                let socket = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| e.to_string())?;
                for m in govee_messages(s, news) {
                    socket.send_to(m.to_string().as_bytes(), a.host(self.govee)).map_err(|_| "the lamp is not on this network now".to_string())?;
                }
                Ok(())
            }
        }
    }
}

/// The port of the stand-in that speaks as a bridge does, with a certificate of its own (`scripts/device/lamps-standin.py`).
const TLS_STAND_IN: u16 = 18443;

fn silent(a: &Address, e: &ureq::Error) -> String {
    log::info!("lamps: {:?} did not answer: {}", a.kind, e.to_string().replace(&a.ip.to_string(), "<lamp>"));
    match a.kind {
        Kind::Hue => "the Hue bridge does not answer: is it on, and on this network?".into(),
        _ => "the lamp does not answer: does it have power, and is it on this network?".into(),
    }
}

/// A bridge's answer, or what is wrong in plain words.
fn answered(a: &Address, r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let mut r = r.map_err(|e| silent(a, &e))?;
    let v = r.body_mut().read_json::<Value>().unwrap_or(Value::Null);
    match r.status().as_u16() {
        401 | 403 => Err("the Hue bridge does not know HubDeck any more: press its round button and open the list of lamps again".into()),
        404 => Err("the Hue bridge has no such lamp or room now: pick it from the list again".into()),
        // too much at once: the next command has everything
        429 | 503 => Ok(Value::Null),
        s if s >= 400 => Err(match v["errors"][0]["description"].as_str() {
            Some(why) => format!("the Hue bridge says: {why}"),
            None => format!("the Hue bridge refused it ({s})"),
        }),
        _ => Ok(v),
    }
}

fn key(a: &Address) -> Result<String, String> {
    kept(&secret(a)).ok_or_else(|| secrets::missing(&secret(a), "press the round button on the Hue bridge, then open the list of lamps on this control"))
}

/// A bridge's key; tests keep theirs away from this computer's password store.
#[cfg(not(test))]
use secrets::{get as kept, set as keep};
#[cfg(test)]
use tests::{keep, kept};

fn secret(a: &Address) -> String {
    format!("hue:{}", a.host(443))
}

// ---------- the list for the window ----------

/// Looks on the network and gives the window what there is. Blocks for about a second.
pub fn list() -> Vec<Name> {
    static LAST: Mutex<Option<(Instant, Vec<Name>)>> = Mutex::new(None);
    // a test copy asks nobody on the user's network
    if crate::automation::get().is_some() {
        return Vec::new();
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, names)) = last.as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(4)) {
        log::debug!("lamps: the list of {:?} ago", at.elapsed());
        return names.clone();
    }
    let (found, govee) = lampfind::all();
    let net = Net::new();
    let mut names = Vec::new();
    for f in found {
        let host = match f.port {
            Some(p) if p != 9123 && p != 443 => SocketAddr::new(f.ip, p).to_string(),
            _ => f.ip.to_string(),
        };
        if f.service == lampfind::HUE {
            names.extend(hue_names(&net, &host));
        } else {
            names.push(Name { value: format!("elgato:{host}"), label: format!("{} (Elgato)", f.name) });
        }
    }
    names.extend(govee.into_iter().map(|(ip, model)| Name { value: format!("govee:{ip}"), label: format!("Govee {model} ({ip})") }));
    names.sort_by_key(|n| n.label.to_lowercase());
    *last = Some((Instant::now(), names.clone()));
    names
}

/// A bridge's rooms and lamps; without a key it is asked for one, which it gives only after its button was pressed.
fn hue_names(net: &Net, host: &str) -> Vec<Name> {
    let Ok(a) = Address::of(&format!("hue:{host}/light/0")) else { return Vec::new() };
    let pair = |says: &str| vec![Name { value: format!("hue:{host}/{PAIR}"), label: format!("Philips Hue: {says}") }];
    let press = Words::now().pick(
        "press the round button on the bridge, then look again",
        "naciśnij okrągły przycisk na mostku, potem poszukaj jeszcze raz",
        "ブリッジの丸いボタンを押してから、もう一度探してください",
    );
    let key = match kept(&secret(&a)) {
        Some(key) => key,
        None => match pair_with(net, &a) {
            Ok(key) => key,
            Err(_) => return pair(press),
        },
    };
    let get = |what: &str| answered(&a, net.bridge.get(net.bridge(&a, &format!("clip/v2/resource/{what}"))).header("hue-application-key", &key).call());
    match (get("room"), get("light")) {
        (Ok(rooms), Ok(lights)) => names_of(host, &rooms, &lights),
        (Err(e), _) | (_, Err(e)) => {
            // a key the bridge forgot: a new one after its button
            if e.contains("does not know") {
                let _ = keep(&secret(&a), "");
                return pair(press);
            }
            pair(&e)
        }
    }
}

fn pair_with(net: &Net, a: &Address) -> Result<String, String> {
    let v = answered(a, net.bridge.post(net.bridge(a, "api")).send_json(json!({"devicetype": "hubdeck#computer", "generateclientkey": true})))?;
    let key = v[0]["success"]["username"].as_str().ok_or_else(|| v[0]["error"]["description"].as_str().unwrap_or("the bridge gave no key").to_string())?;
    keep(&secret(a), key)?;
    Ok(key.to_string())
}

fn names_of(host: &str, rooms: &Value, lights: &Value) -> Vec<Name> {
    let name = |v: &Value| v["metadata"]["name"].as_str().unwrap_or("?").to_string();
    let rooms = rooms["data"].as_array().into_iter().flatten().filter_map(|r| {
        let group = r["services"].as_array()?.iter().find(|s| s["rtype"] == "grouped_light")?["rid"].as_str()?;
        Some(Name { value: format!("hue:{host}/grouped_light/{group}"), label: format!("{} (Hue, {})", name(r), Words::now().pick("room", "pokój", "部屋")) })
    });
    let lights = lights["data"].as_array().into_iter().flatten().filter_map(|l| Some(Name { value: format!("hue:{host}/light/{}", l["id"].as_str()?), label: format!("{} (Hue)", name(l)) }));
    rooms.chain(lights).collect()
}

// ---------- turning ----------

struct Job {
    /// The lamp as the control names it.
    lamp: String,
    change: Change,
    place: String,
    binding: Binding,
    /// The first of a control's lamps speaks for all.
    says: bool,
}

/// Controls held down: whether they were turned since ("press and turn" is not a press). By the control alone: the profile
/// may change under a hand that holds it.
static HELD: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

fn held<T>(f: impl FnOnce(&mut HashMap<String, bool>) -> T) -> T {
    f(HELD.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new))
}

/// What an input on this control means; None for nothing yet.
fn meant(params: &Value, place: &str, input: InputEvent) -> Option<Change> {
    let by = |d: i8| param_f64(params, "step", 5.0) as f32 * f32::from(d);
    let place = place.split_once('|').map_or(place, |(_, control)| control);
    match input {
        InputEvent::Turn(d) => Some(match held(|h| h.get_mut(place).map(|turned| *turned = true)) {
            Some(()) if param_str(params, "held") == "colour" => Change::Colour(by(d)),
            Some(()) => Change::Warm(by(d)),
            None => Change::Bright(by(d)),
        }),
        InputEvent::Slide(v) => Some(Change::To(f32::from(v))),
        InputEvent::Press(true) => {
            held(|h| h.insert(place.to_string(), false));
            None
        }
        InputEvent::Press(false) => held(|h| h.remove(place)).filter(|turned| !turned).map(|_| Change::Switch),
    }
}

static ENGINE: OnceLock<Sender<Msg>> = OnceLock::new();
static WORKER: OnceLock<Sender<Job>> = OnceLock::new();

/// Where the answers go; no thread and no connection until something is turned.
pub fn init(engine: Sender<Msg>) {
    let _ = ENGINE.set(engine);
}

pub fn run(b: &Binding, place: &str, input: InputEvent) -> Result<(), String> {
    let lamps: Vec<&str> = ["lamp", "lamp2", "lamp3"].iter().map(|k| param_str(&b.params, k).trim()).filter(|l| !l.is_empty()).collect();
    let Some(change) = meant(&b.params, place, input) else { return Ok(()) };
    if lamps.is_empty() {
        return Err("pick the lamp for this control in the window".into());
    }
    lamps.iter().try_for_each(|l| Address::of(l).map(|_| ()))?;
    let Some(engine) = ENGINE.get() else { return Ok(()) };
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = unbounded();
        let engine = engine.clone();
        std::thread::Builder::new().name("lamps".into()).spawn(move || work(&Net::new(), &engine, &rx)).expect("spawn lamps thread");
        tx
    });
    for (i, lamp) in lamps.iter().enumerate() {
        let _ = worker.send(Job { lamp: lamp.to_string(), change, place: place.into(), binding: b.clone(), says: i == 0 });
    }
    Ok(())
}

/// Whether a control's lamps are all stand-ins on this computer (`scripts/device/lamps-standin.py`): a test copy may turn those.
pub fn stand_ins(params: &Value) -> bool {
    let mut lamps = ["lamp", "lamp2", "lamp3"].iter().map(|k| param_str(params, k).trim()).filter(|l| !l.is_empty()).peekable();
    lamps.peek().is_some() && lamps.all(|l| Address::of(l).is_ok_and(|a| a.ip.is_loopback()))
}

struct Lamp {
    address: Address,
    state: State,
    news: News,
    /// The last touch, and when it may be told the next thing.
    touched: Instant,
    next: Instant,
    /// Who turned it last: told when the lamp refuses.
    by: (String, Binding),
}

fn work(net: &Net, engine: &Sender<Msg>, rx: &Receiver<Job>) {
    let mut lamps: HashMap<String, Lamp> = HashMap::new();
    // who did not answer, and when: a hand that goes on turning does not wait for it at every detent, nor do the others
    let mut gone: HashMap<String, Instant> = HashMap::new();
    let tell = |by: &(String, Binding), result| {
        let _ = engine.send(Msg::Turned { place: by.0.clone(), binding: Box::new(by.1.clone()), result });
    };
    loop {
        // to the first lamp that has something to be told, else until something is turned
        let due = lamps.values().filter(|l| l.news != News::default()).map(|l| l.next).min();
        let first = match due {
            Some(at) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(job) => Some(job),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(job) => Some(job),
                Err(_) => return,
            },
        };
        for job in first.into_iter().chain(rx.try_iter()) {
            let Ok(address) = Address::of(&job.lamp) else { continue };
            let by = (job.place, job.binding);
            if gone.get(&job.lamp).is_some_and(|at| at.elapsed() < AWAY) {
                continue;
            }
            let known = lamps.get(&job.lamp).filter(|l| l.touched.elapsed() < BELIEVED || l.news != News::default()).is_some();
            if !known {
                let state = match net.read(&address) {
                    // a lamp with colours that did not say so, as Govee's that is silent
                    Ok(s) => s.unwrap_or(State { hue: (address.kind != Kind::Elgato).then_some(0.0), ..State::default() }),
                    Err(e) => {
                        tell(&by, Err(e));
                        gone.insert(job.lamp, Instant::now());
                        continue;
                    }
                };
                lamps.insert(job.lamp.clone(), Lamp { address, state, news: News::default(), touched: Instant::now(), next: Instant::now(), by: by.clone() });
            }
            let Some(l) = lamps.get_mut(&job.lamp) else { continue };
            l.touched = Instant::now();
            l.by = by;
            let result = changed(&mut l.state, &mut l.news, job.change, l.address.kind, Words::now());
            if job.says || result.is_err() {
                tell(&l.by, result);
            }
        }
        for l in lamps.values_mut().filter(|l| l.news != News::default() && l.next <= Instant::now()) {
            let news = std::mem::take(&mut l.news);
            if let Err(e) = net.write(&l.address, l.state, news) {
                tell(&l.by, Err(e));
                // what it has now is not known
                l.touched = Instant::now().checked_sub(BELIEVED).unwrap_or(l.touched);
            }
            l.next = Instant::now() + l.address.kind.gap(l.address.room());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    static KEPT: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

    pub fn kept(name: &str) -> Option<String> {
        KEPT.lock().unwrap().iter().rev().find(|(n, _)| n == name).map(|(_, v)| v.clone()).filter(|v| !v.is_empty())
    }

    pub fn keep(name: &str, value: &str) -> Result<(), String> {
        KEPT.lock().unwrap().push((name.into(), value.into()));
        Ok(())
    }

    /// A stand-in: remembers what it was asked and answers from a list.
    struct StandIn {
        at: SocketAddr,
        asked: Arc<Mutex<Vec<(String, String, Value)>>>,
    }

    fn stand_in(delay: u64, answer: impl Fn(&str, &str) -> (u16, Value) + Send + 'static) -> StandIn {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let at = server.server_addr().to_ip().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = asked.clone();
        std::thread::spawn(move || {
            for mut r in server.incoming_requests() {
                let (method, path) = (r.method().to_string(), r.url().to_string());
                let mut body = String::new();
                r.as_reader().read_to_string(&mut body).unwrap();
                std::thread::sleep(Duration::from_millis(delay));
                let (code, v) = answer(&method, &path);
                kept.lock().unwrap().push((method, path, serde_json::from_str(&body).unwrap_or(Value::Null)));
                let _ = r.respond(tiny_http::Response::from_string(v.to_string()).with_status_code(code));
            }
        });
        StandIn { at, asked }
    }

    impl StandIn {
        fn asked(&self) -> Vec<(String, String, Value)> {
            self.asked.lock().unwrap().clone()
        }
    }

    fn b(params: Value) -> Binding {
        serde_json::from_value(json!({"action": ACTION, "params": params})).unwrap()
    }

    /// Runs changes through a worker of its own and gives what the engine was told, once it is quiet.
    fn turn(net: Net, lamp: &str, changes: &[Change], wait: u64) -> Vec<Result<(f32, String), String>> {
        let ((tx, rx), (engine, told)) = (unbounded(), unbounded());
        let worker = std::thread::spawn(move || work(&net, &engine, &rx));
        for c in changes {
            tx.send(Job { lamp: lamp.into(), change: *c, place: "p|knobs.0".into(), binding: b(json!({})), says: true }).unwrap();
        }
        std::thread::sleep(Duration::from_millis(wait));
        drop(tx);
        worker.join().unwrap();
        told.try_iter().filter_map(|m| if let Msg::Turned { result, .. } = m { Some(result) } else { None }).collect()
    }

    #[test]
    fn addresses_are_of_the_home_network_alone() {
        assert_eq!(Address::of("elgato:192.168.1.5").unwrap().host(9123), "192.168.1.5:9123");
        assert_eq!(Address::of("Govee: 10.0.0.7").map_err(|_| ()), Err(()), "no space inside");
        let hue = Address::of("hue:192.168.1.2/grouped_light/ab-12").unwrap();
        assert!(hue.room() && hue.path == "grouped_light/ab-12");
        assert!(Address::of("hue:192.168.1.2/pair").unwrap_err().contains("round button"));
        assert!(stand_ins(&json!({"lamp": "elgato:127.0.0.1:19123", "lamp3": "govee:127.0.0.1:14003"})));
        assert!(!stand_ins(&json!({"lamp": "elgato:127.0.0.1", "lamp2": "elgato:192.168.1.5"})) && !stand_ins(&json!({})), "no lamp of the user's from a test copy");
        for bad in ["", "192.168.1.5", "lamp:192.168.1.5", "elgato:example.com", "elgato:8.8.8.8", "hue:192.168.1.2/light/../../config", "govee:[2001:db8::1]:4003"] {
            assert!(Address::of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_turn_a_press_and_a_press_with_a_turn() {
        let p = json!({"step": 5});
        let does = |place: &str, i| meant(&p, place, i);
        assert_eq!(does("t|knobs.0", InputEvent::Turn(2)), Some(Change::Bright(10.0)));
        assert_eq!(does("t|knobs.0", InputEvent::Press(true)), None, "not known yet which");
        assert_eq!(does("t|knobs.0", InputEvent::Turn(1)), Some(Change::Warm(5.0)));
        assert_eq!(does("t|knobs.1", InputEvent::Turn(1)), Some(Change::Bright(5.0)), "another knob is not held");
        assert_eq!(does("t|knobs.0", InputEvent::Press(false)), None, "it was turned: no switch");
        assert_eq!(does("t|knobs.0", InputEvent::Press(true)), None);
        assert_eq!(does("t|knobs.0", InputEvent::Press(false)), Some(Change::Switch));
        assert_eq!(does("t|knobs.0", InputEvent::Press(false)), None, "a release nobody pressed");
        does("t|knobs.2", InputEvent::Press(true));
        assert_eq!(does("another|knobs.2", InputEvent::Turn(1)), Some(Change::Warm(5.0)), "still held when the profile changed");
        assert_eq!(meant(&json!({"held": "colour"}), "t|knobs.2", InputEvent::Turn(-1)), Some(Change::Colour(-5.0)));
    }

    #[test]
    fn a_key_light_gets_one_command_for_many_turns() {
        let lamp = stand_in(80, |m, _| {
            let v = json!({"numberOfLights": 1, "lights": [{"on": 1, "brightness": 20, "temperature": 213}]});
            (200, if m == "GET" { v } else { json!({}) })
        });
        let told = turn(Net::new(), &format!("elgato:{}", lamp.at), &[Change::Bright(5.0); 12], 900);
        assert_eq!((told.len(), told[11].clone()), (12, Ok((0.8, String::new()))), "every detent is on the dial at once");
        let asked = lamp.asked();
        assert_eq!((asked[0].0.as_str(), asked[0].1.as_str()), ("GET", "/elgato/lights"));
        assert_eq!(asked[1..], [("PUT".to_string(), "/elgato/lights".to_string(), json!({"numberOfLights": 1, "lights": [{"on": 1, "brightness": 80}]}))], "twelve turns, one command");
    }

    #[test]
    fn warmth_and_the_switch_in_elgatos_words() {
        let mut s = elgato_state(&json!({"lights": [{"on": 1, "brightness": 20, "temperature": 344}]})).unwrap();
        assert_eq!((s.bright, s.warm, s.hue), (20.0, 1.0, None));
        let mut news = News::default();
        assert_eq!(changed(&mut s, &mut news, Change::Warm(-100.0), Kind::Elgato, Words::English), Ok((0.0, "Warmth 7000 K".into())));
        assert_eq!(elgato_body(s, news), json!({"numberOfLights": 1, "lights": [{"on": 1, "temperature": 143}]}));
        assert!(changed(&mut s, &mut news, Change::Colour(5.0), Kind::Elgato, Words::English).unwrap_err().contains("no colors"));
        let mut news = News::default();
        assert_eq!(changed(&mut s, &mut news, Change::Switch, Kind::Elgato, Words::English), Ok((0.0, "off".into())));
        assert_eq!((elgato_body(s, news)["lights"][0].clone(), news.on), (json!({"on": 0}), true));
        // a turn up from off begins at the bottom, a turn down leaves it off and as bright as it was
        let mut none = News::default();
        assert_eq!(changed(&mut s, &mut none, Change::Bright(-5.0), Kind::Elgato, Words::English).unwrap().0, 0.0);
        assert_eq!((s.on, s.bright, none), (false, 20.0, News::default()));
        assert_eq!(changed(&mut s, &mut news, Change::Bright(5.0), Kind::Elgato, Words::English).unwrap().0, 0.05);
        assert!(s.on);
        // a fader at the bottom is off, its brightness is kept for the next press
        assert_eq!(changed(&mut s, &mut news, Change::To(0.0), Kind::Elgato, Words::English).unwrap().0, 0.0);
        assert_eq!((s.on, s.bright), (false, 5.0));
    }

    #[test]
    fn a_bridge_is_paired_after_its_button_and_lists_rooms_and_lamps() {
        // the names of both makers' files: `POST /api` as v1, then CLIP v2
        let pressed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let button = pressed.clone();
        let bridge = stand_in(0, move |m, path| match (m, path) {
            ("POST", "/api") if button.load(std::sync::atomic::Ordering::Relaxed) => (200, json!([{"success": {"username": "test-key", "clientkey": "x"}}])),
            ("POST", "/api") => (200, json!([{"error": {"type": 101, "address": "", "description": "link button not pressed"}}])),
            ("GET", "/clip/v2/resource/room") => (
                200,
                json!({"errors": [], "data": [{"id": "r1", "metadata": {"name": "Living room"}, "services": [{"rid": "g1", "rtype": "grouped_light"}]}, {"id": "r2", "metadata": {"name": "Empty"}, "services": []}]}),
            ),
            ("GET", "/clip/v2/resource/light") => (200, json!({"errors": [], "data": [{"id": "l1", "metadata": {"name": "Desk"}}]})),
            ("GET", _) => (200, json!({"errors": [], "data": [{"on": {"on": true}, "dimming": {"brightness": 40.0}}]})),
            _ => (200, json!({"errors": [], "data": []})),
        });
        let (net, host) = (Net::new(), bridge.at.to_string());
        let names = || hue_names(&net, &host).into_iter().map(|n| (n.value, n.label)).collect::<Vec<_>>();
        let before = names();
        assert!(before.len() == 1 && before[0].0 == format!("hue:{host}/pair") && before[0].1.contains("round button"), "{before:?}");
        pressed.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(names(), [(format!("hue:{host}/grouped_light/g1"), "Living room (Hue, room)".into()), (format!("hue:{host}/light/l1"), "Desk (Hue)".into())]);
        assert_eq!(names().len(), 2, "with the key it has, no second pairing");
        assert_eq!(bridge.asked().iter().filter(|a| a.0 == "POST").count(), 2);
        // a room: the first command at once, the rest a second later as one
        let told = turn(net, &format!("hue:{host}/grouped_light/g1"), &[Change::Bright(5.0), Change::Bright(5.0), Change::Bright(5.0)], 400);
        assert_eq!(told.last(), Some(&Ok((0.55, String::new()))));
        let puts: Vec<Value> = bridge.asked().into_iter().filter(|a| a.0 == "PUT").map(|a| a.2).collect();
        assert_eq!(puts, [json!({"dimming": {"brightness": 55.0}, "dynamics": {"duration": 800}})]);
    }

    #[test]
    fn hue_in_its_own_words() {
        let mut s = hue_state(&json!({"data": [{"on": {"on": false}, "dimming": {"brightness": 0.0}}]}), true).unwrap();
        assert_eq!((s.on, s.bright, s.hue), (false, LEAST, Some(0.0)));
        let mut news = News::default();
        changed(&mut s, &mut news, Change::Bright(30.0), Kind::Hue, Words::English).unwrap();
        assert_eq!(hue_body(s, news, true), json!({"on": {"on": true}, "dimming": {"brightness": 30.0}, "dynamics": {"duration": 800}}));
        let mut news = News::default();
        changed(&mut s, &mut news, Change::Warm(100.0), Kind::Hue, Words::English).unwrap();
        assert_eq!(hue_body(s, news, false), json!({"color_temperature": {"mirek": 500}}));
        changed(&mut s, &mut news, Change::Colour(0.0), Kind::Hue, Words::English).unwrap();
        let red = hue_body(s, news, false);
        assert_eq!(red, json!({"color": {"xy": {"x": 0.6401, "y": 0.33}}}), "red, and no warmth beside it");
        // what a bridge refuses, in plain words
        let a = Address::of("hue:192.168.1.2/light/1").unwrap();
        let says = |code: u16, v: Value| answered(&a, Ok(ureq::http::Response::builder().status(code).body(ureq::Body::builder().data(v.to_string())).unwrap()));
        assert!(says(403, Value::Null).unwrap_err().contains("round button"));
        assert_eq!(says(429, Value::Null), Ok(Value::Null), "too many at once is no trouble");
        assert_eq!(says(400, json!({"errors": [{"description": "device (light) is \"soft off\""}]})).unwrap_err(), "the Hue bridge says: device (light) is \"soft off\"");
    }

    #[test]
    fn govee_gets_its_messages_one_by_one() {
        let lamp = UdpSocket::bind("127.0.0.1:0").unwrap();
        lamp.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let net = Net { govee: lamp.local_addr().unwrap().port(), ..Net::new() };
        let a = Address::of("govee:127.0.0.1").unwrap();
        let mut s = govee_state(br#"{"msg":{"cmd":"devStatus","data":{"onOff":0,"brightness":100,"color":{"r":0,"g":0,"b":255},"colorTemInKelvin":7200}}}"#).unwrap();
        assert_eq!((s.on, s.bright, s.hue), (false, 100.0, Some(240.0)));
        let mut news = News::default();
        changed(&mut s, &mut news, Change::Bright(25.0), Kind::Govee, Words::English).unwrap();
        changed(&mut s, &mut news, Change::Colour(-100.0 / 3.0), Kind::Govee, Words::English).unwrap();
        net.write(&a, s, news).unwrap();
        let mut got = Vec::new();
        let mut b = [0; 1024];
        for _ in 0..3 {
            let n = lamp.recv(&mut b).unwrap();
            got.push(serde_json::from_slice::<Value>(&b[..n]).unwrap()["msg"].clone());
        }
        assert_eq!(got[0], json!({"cmd": "turn", "data": {"value": 1}}));
        assert_eq!(got[1], json!({"cmd": "brightness", "data": {"value": 25}}));
        assert_eq!(got[2], json!({"cmd": "colorwc", "data": {"color": {"r": 0, "g": 255, "b": 0}, "colorTemInKelvin": 0}}));
        s.warm = 0.0;
        assert_eq!(govee_messages(s, News { warm: true, ..News::default() })[0]["msg"]["data"]["colorTemInKelvin"], 9000);
    }

    #[test]
    fn a_lamp_that_is_gone_says_so_once() {
        // nobody listens there: the port was free a moment ago
        let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let told = turn(Net::new(), &format!("elgato:{gone}"), &[Change::Bright(5.0); 6], 3500);
        assert_eq!(told.len(), 1, "six detents, one question and one word: {told:?}");
        assert!(told[0].as_ref().unwrap_err().starts_with("the lamp does not answer"), "{told:?}");
        assert!(!told[0].as_ref().unwrap_err().contains("127.0.0.1"), "no address of the user's home in it");
    }

    /// All three over the network's own ways, a bridge's certificate too, against `scripts/device/lamps-standin.py` (start it
    /// first): `cargo test -p hubdeck lamps_stand_in -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn lamps_stand_in() {
        let net = || Net { govee: 14003, ..Net::new() };
        let began = Instant::now();
        let list = hue_names(&net(), &format!("127.0.0.1:{TLS_STAND_IN}"));
        println!("the bridge's list: {list:?} in {:?}", began.elapsed());
        assert_eq!(list.len(), 2, "its button is pressed two seconds after the start");
        for (lamp, first) in [("elgato:127.0.0.1:19123", 0.4), (list[0].value.as_str(), 0.6), ("govee:127.0.0.1", 0.5)] {
            let told = turn(net(), lamp, &[Change::Bright(20.0), Change::Warm(10.0), Change::Switch], 1500);
            println!("{lamp}: {told:?}");
            assert_eq!(told[0], Ok((first, String::new())), "{lamp}");
            assert!(told.iter().all(Result::is_ok), "{lamp}: {told:?}");
        }
    }

    #[test]
    fn colours_there_and_back() {
        for hue in [0.0, 60.0, 120.0, 200.0, 300.0] {
            let back = hue_of_rgb(rgb(hue));
            assert!((back - hue).abs() < 0.5, "{hue}: {back}");
        }
        let (x, y) = xy(240.0);
        assert!(x < 0.2 && y < 0.1, "blue: {x} {y}");
    }
}
