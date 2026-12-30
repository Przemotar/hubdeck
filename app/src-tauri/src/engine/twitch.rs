//! Twitch through the Helix API: chat message, clear chat, chat modes (followers, subscribers,
//! emotes, slow), Shield Mode, ads, stream title and game, stream markers, clips. Sign-in is
//! Twitch's device code flow (no secret anywhere): the browser opens Twitch's activation page, the user
//! approves, HubDeck receives the tokens. The refresh token goes to the system's credential store. A worker
//! thread does every call.
//!
//! The app it signs in through is the user's own, as with Spotify (owner, 2026-12-29: "for now the safe way: an identifier
//! of their own for everyone"); its Client ID is in the settings. A release may be built with one of HubDeck's
//! ([`BUILT_IN`]); there is none now, and the user's own wins.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, unbounded};
use serde_json::{Value, json};

use super::{Msg, secrets};

/// HubDeck's own app on Twitch, put in when a release is built; none so far.
const BUILT_IN: Option<&str> = option_env!("HUBDECK_TWITCH_CLIENT_ID");

/// The user's own app.
static CLIENT: Mutex<String> = Mutex::new(String::new());

const NOT_SET_UP: &str = "connect Twitch first (Services, plugins)";
/// Twitch, or a stand-in on this computer in a test copy and in tests.
struct Hosts {
    id: String,
    api: String,
}

fn hosts() -> Hosts {
    #[cfg(test)]
    let stand_in = tests::STAND_IN.with_borrow(Clone::clone);
    #[cfg(not(test))]
    let stand_in = crate::automation::get().and_then(|_| std::env::var("HUBDECK_TWITCH_STAND_IN").ok()).filter(|u| u.starts_with("http://127.0.0.1:"));
    match stand_in {
        Some(at) => Hosts { id: format!("{at}/oauth2"), api: format!("{at}/helix") },
        None => Hosts { id: "https://id.twitch.tv/oauth2".into(), api: "https://api.twitch.tv/helix".into() },
    }
}

/// The app to sign in through: the user's own, else the one of this build; "" = none.
fn client() -> String {
    let own = CLIENT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if own.is_empty() { BUILT_IN.unwrap_or_default().trim().to_string() } else { own }
}

/// The saved sign-in; a test keeps its own, away from this computer's password store.
#[cfg(not(test))]
fn saved() -> Option<String> {
    secrets::get(SECRET)
}
#[cfg(not(test))]
fn save(token: &str) -> Result<(), String> {
    secrets::set(SECRET, token)
}
#[cfg(test)]
use tests::{save, saved};

/// What went wrong with a sign-in, by a word the window has a sentence for (`connections.tsx`, `TWITCH_TROUBLE`).
mod trouble {
    /// The app is of the type Confidential: its sign-in cannot be renewed without a secret.
    pub const TYPE: &str = "type";
    pub const ID: &str = "id";
    pub const EXPIRED: &str = "expired";
    pub const DENIED: &str = "denied";
    pub const OFFLINE: &str = "offline";
}

const SCOPES: &str = "user:write:chat moderator:manage:chat_settings moderator:manage:chat_messages moderator:manage:shield_mode channel:edit:commercial channel:manage:broadcast clips:edit";
const SECRET: &str = "twitch";

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Chat(String),
    ClearChat,
    /// Turn a chat mode on or off: `followers` (with minutes), `subscribers`, `emote`, `slow` (with seconds).
    ChatMode {
        mode: String,
        duration: u32,
    },
    Shield,
    Ad(u32),
    /// Empty fields stay as they are.
    TitleGame {
        title: String,
        game: String,
    },
    Marker(String),
    Clip,
    OpenLastClip,
    /// Categories (games) whose name has this text, for the window's list (`names`); quiet.
    SearchCategories(String),
    /// Somebody signed in anew: what is remembered of the one before goes.
    SignedIn,
}

/// The category names in a `/search/categories` reply.
pub fn category_names(v: &Value) -> Vec<super::names::Name> {
    v["data"].as_array().into_iter().flatten().filter_map(|c| c["name"].as_str()).map(super::names::Name::same).collect()
}

static WORKER: OnceLock<Sender<Request>> = OnceLock::new();

pub fn start(engine: Sender<Msg>, client_id: String) {
    *CLIENT.lock().unwrap_or_else(|e| e.into_inner()) = client_id.trim().to_string();
    let (tx, rx) = unbounded();
    if WORKER.set(tx).is_ok() {
        std::thread::Builder::new().name("twitch".into()).spawn(move || Worker::new(engine).run(rx)).expect("spawn twitch thread");
    }
}

pub fn request(r: Request) -> Result<(), String> {
    if client().is_empty() {
        return Err(NOT_SET_UP.into());
    }
    if let Some(tx) = WORKER.get() {
        let _ = tx.send(r);
    }
    Ok(())
}

/// For the window: the user's own ID, whether this build has one of HubDeck's, and whether somebody is signed in.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    client_id: String,
    built_in: bool,
    connected: bool,
}

pub fn status() -> Status {
    let client_id = CLIENT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Status { client_id, built_in: BUILT_IN.is_some_and(|b| !b.trim().is_empty()), connected: !client().is_empty() && saved().is_some() }
}

pub fn disconnect() -> Result<(), String> {
    save("")
}

fn agent() -> ureq::Agent {
    crate::engine::calls::builder().timeout_global(Some(Duration::from_secs(10))).http_status_as_error(false).build().into()
}

fn post_form(url: &str, form: &[(&str, &str)]) -> Result<(u16, Value), String> {
    let mut resp = agent().post(url).send_form(form.iter().copied()).map_err(|e| {
        log::info!("Twitch: {e}");
        trouble::OFFLINE.to_string()
    })?;
    let status = resp.status().as_u16();
    let body: Value = resp.body_mut().read_json().unwrap_or_default();
    Ok((status, body))
}

fn renew(client: &str, refresh: &str) -> Result<(u16, Value), String> {
    post_form(&format!("{}/token", hosts().id), &[("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", client)])
}

/// Sign in through the app `client_id` ("" = the one of this build) with the device code flow: `ask` opens Twitch's page and
/// shows its code, then this waits until the user approved, and says their name. Blocking; run it on a blocking thread.
///
/// The new sign-in is renewed once at once: an app of the type Confidential signs in like any other and fails only at the
/// first renewal, four hours later and without anybody at the window.
pub fn connect(client_id: &str, ask: impl Fn(&str, &str)) -> Result<String, String> {
    let own = client_id.trim();
    let client = if own.is_empty() { BUILT_IN.unwrap_or_default().trim() } else { own };
    if client.is_empty() {
        return Err(NOT_SET_UP.into());
    }
    let (status, start) = post_form(&format!("{}/device", hosts().id), &[("client_id", client), ("scopes", SCOPES)])?;
    let (device_code, uri) = match (start["device_code"].as_str(), start["verification_uri"].as_str()) {
        (Some(d), Some(u)) if status < 300 => (d.to_string(), u.to_string()),
        _ => {
            let says = start["message"].as_str().unwrap_or("unknown error");
            return Err(if says.to_lowercase().contains("client") { trouble::ID.into() } else { format!("Twitch did not start the sign-in: {says}") });
        }
    };
    ask(&uri, start["user_code"].as_str().unwrap_or(""));
    let mut interval = Duration::from_secs_f64(start["interval"].as_f64().unwrap_or(5.0).max(0.01));
    let deadline = Instant::now() + Duration::from_secs(start["expires_in"].as_u64().unwrap_or(300).min(900));
    let refresh = loop {
        if Instant::now() >= deadline {
            return Err(trouble::EXPIRED.into());
        }
        std::thread::sleep(interval);
        // the approval takes minutes: a network that is away for a moment does not end it
        let Ok((status, body)) = post_form(
            &format!("{}/token", hosts().id),
            &[("client_id", client), ("scopes", SCOPES), ("device_code", device_code.as_str()), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code")],
        ) else {
            continue;
        };
        if status < 300 {
            break body["refresh_token"].as_str().ok_or("no token from Twitch")?.to_string();
        }
        let says = body["message"].as_str().unwrap_or("").to_lowercase();
        match says.as_str() {
            "authorization_pending" => {}
            _ if status >= 500 => {}
            "slow_down" => interval *= 2,
            // used up, or too old
            "invalid device code" => return Err(trouble::EXPIRED.into()),
            s if s.contains("denied") => return Err(trouble::DENIED.into()),
            s if s.contains("secret") => return Err(trouble::TYPE.into()),
            other => return Err(format!("Twitch did not allow it ({other})")),
        }
    };
    let (status, renewed) = renew(client, &refresh)?;
    if status >= 300 {
        let says = renewed["message"].as_str().unwrap_or("").to_lowercase();
        return Err(if says.contains("secret") || says.contains("client") { trouble::TYPE.into() } else { format!("Twitch did not renew the sign-in ({says})") });
    }
    save(renewed["refresh_token"].as_str().unwrap_or(&refresh))?;
    *CLIENT.lock().unwrap_or_else(|e| e.into_inner()) = own.to_string();
    if let Some(tx) = WORKER.get() {
        // what it knew is of the sign-in before
        let _ = tx.send(Request::SignedIn);
    }
    Ok(renewed["access_token"].as_str().and_then(|t| name_of(client, t)).unwrap_or_default())
}

/// Who signed in, by their name on Twitch.
fn name_of(client: &str, token: &str) -> Option<String> {
    let mut r = agent().get(format!("{}/users", hosts().api)).header("Authorization", format!("Bearer {token}")).header("Client-Id", client).call().ok()?;
    let v: Value = r.body_mut().read_json().ok()?;
    v["data"][0]["display_name"].as_str().or(v["data"][0]["login"].as_str()).map(String::from)
}

/// The chat settings change that turns `mode` on or off, given the current settings.
pub fn chat_mode_body(mode: &str, current: &Value, duration: u32) -> Result<(Value, bool), String> {
    let (field, extra) = match mode {
        "followers" => ("follower_mode", Some(("follower_mode_duration", duration.min(129_600)))),
        "subscribers" => ("subscriber_mode", None),
        "emote" => ("emote_mode", None),
        "slow" => ("slow_mode", Some(("slow_mode_wait_time", duration.clamp(3, 120)))),
        other => return Err(format!("unknown chat mode {other:?}")),
    };
    let on = !(current[field] == true);
    let mut body = json!({});
    body[field] = json!(on);
    if let (true, Some((k, v))) = (on, extra) {
        body[k] = json!(v);
    }
    Ok((body, on))
}

fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

struct Worker {
    engine: Sender<Msg>,
    access: Option<(String, Instant)>,
    /// (user id, login) of the signed-in broadcaster.
    me: Option<(String, String)>,
    last_clip: Option<String>,
}

impl Worker {
    fn new(engine: Sender<Msg>) -> Self {
        Self { engine, access: None, me: None, last_clip: None }
    }

    fn token(&mut self) -> Result<String, String> {
        if let Some((t, until)) = &self.access
            && Instant::now() < *until
        {
            return Ok(t.clone());
        }
        let refresh = saved().ok_or_else(|| secrets::missing(SECRET, NOT_SET_UP))?;
        let (status, body) = renew(&client(), &refresh).map_err(|_| "Twitch does not answer: is the internet there?")?;
        if status == 429 || status >= 500 {
            return Err(format!("Twitch has trouble of its own now ({status}): try again in a moment"));
        }
        if status >= 300 {
            // it ends by itself after 30 days without use, too
            self.me = None;
            let _ = save("");
            return Err("Twitch ended the sign-in: connect Twitch again (Services, plugins)".into());
        }
        let access = body["access_token"].as_str().ok_or("no token from Twitch")?.to_string();
        // a public client's refresh token works once: keep the new one
        if let Some(r) = body["refresh_token"].as_str() {
            save(r).unwrap_or_else(|e| log::warn!("Twitch: the renewed sign-in is not kept, so it ends with this one: {e}"));
        }
        let ttl = body["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60);
        self.access = Some((access.clone(), Instant::now() + Duration::from_secs(ttl)));
        Ok(access)
    }

    /// A call to Twitch; a token it refuses is renewed once.
    fn call(&mut self, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
        match self.ask(method, path, body.as_ref())? {
            (401, says) if !says.to_lowercase().contains("scope") => {
                self.access = None;
                self.ask(method, path, body.as_ref())
            }
            other => Ok(other),
        }
        .and_then(|(status, text)| match status {
            s if s < 300 => Ok(serde_json::from_str(&text).unwrap_or(Value::Null)),
            _ if text.to_lowercase().contains("missing scope") => Err("Twitch did not give HubDeck this right: connect Twitch again (Services, plugins)".into()),
            _ => {
                let v: Value = serde_json::from_str(&text).unwrap_or_default();
                Err(v["message"].as_str().map(str::to_string).filter(|m| !m.is_empty()).unwrap_or_else(|| format!("Twitch answered {status}")))
            }
        })
    }

    fn ask(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<(u16, String), String> {
        let token = self.token()?;
        let url = format!("{}{path}", hosts().api);
        let client = client();
        let request = ureq::http::Request::builder().method(method).uri(&url).header("Authorization", format!("Bearer {token}")).header("Client-Id", &client);
        let text = body.map(Value::to_string).unwrap_or_default();
        let request = if body.is_some() { request.header("Content-Type", "application/json") } else { request };
        let mut resp = agent().run(request.body(text).map_err(|e| e.to_string())?).map_err(|e| {
            log::info!("Twitch: {e}");
            "Twitch does not answer: is the internet there?".to_string()
        })?;
        let status = resp.status().as_u16();
        Ok((status, resp.body_mut().read_to_string().unwrap_or_default()))
    }

    fn me(&mut self) -> Result<(String, String), String> {
        if let Some(me) = &self.me {
            return Ok(me.clone());
        }
        let v = self.call("GET", "/users", None)?;
        let user = &v["data"][0];
        let me = (user["id"].as_str().ok_or("Twitch did not say who is signed in")?.to_string(), user["login"].as_str().unwrap_or("").to_string());
        self.me = Some(me.clone());
        Ok(me)
    }

    fn feedback(&self, caption: &str) {
        let _ = self.engine.send(Msg::IntegrationFeedback(caption.to_string()));
    }

    fn perform(&mut self, r: Request) -> Result<(), String> {
        if let Request::SearchCategories(text) = &r {
            let v = self.call("GET", &format!("/search/categories?first=20&query={}", urlencode(text)), None)?;
            super::names::set("twitch.category", category_names(&v));
            return Ok(());
        }
        if r == Request::SignedIn {
            (self.access, self.me, self.last_clip) = (None, None, None);
            return Ok(());
        }
        let (id, login) = self.me()?;
        let ids = format!("broadcaster_id={id}&moderator_id={id}");
        match r {
            Request::Chat(text) => {
                self.call("POST", "/chat/messages", Some(json!({"broadcaster_id": id, "sender_id": id, "message": text})))?;
            }
            Request::ClearChat => {
                self.call("DELETE", &format!("/moderation/chat?{ids}"), None)?;
                self.feedback("Chat cleared");
            }
            Request::ChatMode { mode, duration } => {
                let current = self.call("GET", &format!("/chat/settings?{ids}"), None)?;
                let (body, on) = chat_mode_body(&mode, &current["data"][0], duration)?;
                self.call("PATCH", &format!("/chat/settings?{ids}"), Some(body))?;
                let _ = self.engine.send(Msg::IntegrationState { key: format!("twitch:mode:{mode}"), on });
            }
            Request::Shield => {
                let current = self.call("GET", &format!("/moderation/shield_mode?{ids}"), None)?;
                let on = current["data"][0]["is_active"] != true;
                self.call("PUT", &format!("/moderation/shield_mode?{ids}"), Some(json!({"is_active": on})))?;
                let _ = self.engine.send(Msg::IntegrationState { key: "twitch:shield".into(), on });
            }
            Request::Ad(length) => {
                self.call("POST", "/channels/commercial", Some(json!({"broadcaster_id": id, "length": length.clamp(30, 180)})))?;
                self.feedback("Ad started");
            }
            Request::TitleGame { title, game } => {
                let mut body = json!({});
                if !title.trim().is_empty() {
                    body["title"] = json!(title.trim());
                }
                if !game.trim().is_empty() {
                    let g = self.call("GET", &format!("/games?name={}", urlencode(game.trim())), None)?;
                    body["game_id"] = json!(g["data"][0]["id"].as_str().ok_or_else(|| format!("Twitch knows no game named {:?}", game.trim()))?);
                }
                self.call("PATCH", &format!("/channels?broadcaster_id={id}"), Some(body))?;
                self.feedback("Stream info set");
            }
            Request::Marker(description) => {
                let mut body = json!({"user_id": id});
                if !description.trim().is_empty() {
                    body["description"] = json!(description.trim().chars().take(140).collect::<String>());
                }
                self.call("POST", "/streams/markers", Some(body))?;
                self.feedback("Marker added");
            }
            Request::Clip => {
                let v = self.call("POST", &format!("/clips?broadcaster_id={id}"), None)?;
                let clip = v["data"][0]["id"].as_str().ok_or("Twitch made no clip (are you live?)")?;
                self.last_clip = Some(format!("https://clips.twitch.tv/{clip}"));
                self.feedback("Clip created");
            }
            Request::OpenLastClip => {
                let url = self.last_clip.clone().unwrap_or_else(|| format!("https://www.twitch.tv/{login}/clips"));
                crate::system::shell_open(&url)?;
            }
            // answered above, without the broadcaster
            Request::SearchCategories(_) | Request::SignedIn => {}
        }
        Ok(())
    }

    fn run(mut self, rx: Receiver<Request>) {
        while let Ok(r) = rx.recv() {
            // a list the window asked for fails quietly: the field stays typed
            let quiet = matches!(r, Request::SearchCategories(_));
            if let Err(e) = self.perform(r)
                && !quiet
            {
                let _ = self.engine.send(Msg::IntegrationError { source: "Twitch".into(), message: e });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_from_the_search_reply() {
        // GET /helix/search/categories: {"data": [{"id", "name", "box_art_url"}]}
        let v = json!({"data": [{"id": "509658", "name": "Just Chatting", "box_art_url": "x"}, {"id": "33214", "name": "Fortnite"}]});
        assert_eq!(category_names(&v).iter().map(|n| n.value.as_str()).collect::<Vec<_>>(), ["Just Chatting", "Fortnite"]);
    }

    #[test]
    fn chat_modes_toggle_from_the_current_settings() {
        let off = json!({"follower_mode": false, "slow_mode": false});
        assert_eq!(chat_mode_body("followers", &off, 10).unwrap(), (json!({"follower_mode": true, "follower_mode_duration": 10}), true));
        assert_eq!(chat_mode_body("slow", &off, 1).unwrap(), (json!({"slow_mode": true, "slow_mode_wait_time": 3}), true), "Twitch's minimum");
        let on = json!({"emote_mode": true});
        assert_eq!(chat_mode_body("emote", &on, 0).unwrap(), (json!({"emote_mode": false}), false));
        assert!(chat_mode_body("nope", &off, 0).is_err());
    }

    #[test]
    fn a_name_goes_into_an_address_whole() {
        assert_eq!(urlencode("Just Chatting"), "Just%20Chatting");
        assert_eq!(connect("", |_, _| {}).unwrap_err(), NOT_SET_UP, "no ID of the user's and none in this build");
    }

    thread_local! {
        /// Where Twitch stands in for the test that runs on this thread.
        pub static STAND_IN: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    }

    thread_local! {
        static KEPT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    }

    pub fn saved() -> Option<String> {
        KEPT.with_borrow(|k| Some(k.clone()).filter(|k| !k.is_empty()))
    }

    pub fn save(token: &str) -> Result<(), String> {
        KEPT.set(token.to_string());
        Ok(())
    }

    type Asked = std::sync::Arc<Mutex<Vec<(String, String, String)>>>;

    /// id.twitch.tv and api.twitch.tv in one, on this computer: answers from `answer(method, path, body)`, and what it was asked.
    fn stand_in(answer: impl Fn(&str, &str, &str) -> (u16, Value) + Send + 'static) -> Asked {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        STAND_IN.set(Some(format!("http://{}", server.server_addr().to_ip().unwrap())));
        let asked = Asked::default();
        let kept = asked.clone();
        std::thread::spawn(move || {
            for mut r in server.incoming_requests() {
                let mut body = String::new();
                std::io::Read::read_to_string(r.as_reader(), &mut body).unwrap();
                let (method, path) = (r.method().to_string(), r.url().to_string());
                let (code, v) = answer(&method, &path, &body);
                kept.lock().unwrap().push((method, path, body));
                let _ = r.respond(tiny_http::Response::from_string(if v.is_null() { String::new() } else { v.to_string() }).with_status_code(code));
            }
        });
        asked
    }

    fn says(message: &str) -> Value {
        json!({"status": 400, "message": message})
    }

    /// A sign-in that Twitch lets wait once; `renews`: what the first renewal gets.
    fn sign_in(token: (u16, Value), renews: (u16, Value)) -> Result<String, String> {
        let waited = std::sync::atomic::AtomicBool::new(false);
        let asked = stand_in(move |_, path, body| match path {
            "/oauth2/device" => {
                (200, json!({"device_code": "dev", "expires_in": 1800, "interval": 0.02, "user_code": "ABCDEFGH", "verification_uri": "https://www.twitch.tv/activate?device-code=ABCDEFGH"}))
            }
            "/oauth2/token" if body.contains("device_code") && !waited.swap(true, std::sync::atomic::Ordering::Relaxed) => (400, says("authorization_pending")),
            "/oauth2/token" if body.contains("device_code") => token.clone(),
            "/oauth2/token" => renews.clone(),
            "/helix/users" => (200, json!({"data": [{"id": "42", "login": "anna", "display_name": "Anna"}]})),
            _ => (500, Value::Null),
        });
        let shown = Mutex::new(String::new());
        let result = connect("abcdefghij0123456789abcdefghij", |uri, code| *shown.lock().unwrap() = format!("{uri} {code}"));
        assert_eq!(*shown.lock().unwrap(), "https://www.twitch.tv/activate?device-code=ABCDEFGH ABCDEFGH");
        let asked = asked.lock().unwrap();
        assert!(asked[0].2.contains("client_id=abcdefghij0123456789abcdefghij") && asked[0].2.contains("clips%3Aedit"), "{:?}", asked[0]);
        assert!(asked.iter().all(|(.., body)| !body.contains("secret")), "no secret is ever sent");
        result
    }

    #[test]
    fn a_sign_in_keeps_the_token_of_its_first_renewal() {
        let made = sign_in((200, json!({"access_token": "a", "refresh_token": "first", "expires_in": 14400})), (200, json!({"access_token": "b", "refresh_token": "second", "expires_in": 14400})));
        assert_eq!(made, Ok("Anna".into()), "who signed in");
        assert_eq!(saved().as_deref(), Some("second"), "the first one works once");
        // a hiccup while the user is still at the approval ends nothing
        let asked = std::sync::atomic::AtomicU8::new(0);
        stand_in(move |_, path, body| match path {
            "/oauth2/device" => (200, json!({"device_code": "dev", "interval": 0.01, "user_code": "A", "verification_uri": "https://www.twitch.tv/activate"})),
            "/oauth2/token" if body.contains("device_code") && asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 2 => (502, Value::Null),
            "/oauth2/token" => (200, json!({"access_token": "a", "refresh_token": "after", "expires_in": 14400})),
            _ => (200, json!({"data": [{"display_name": "Anna"}]})),
        });
        assert_eq!((connect("abcdefghij0123456789abcdefghij", |_, _| {}), saved().as_deref()), (Ok("Anna".into()), Some("after")));
    }

    /// What goes wrong with a sign-in, each by its own word.
    #[test]
    fn a_sign_in_that_fails_says_why() {
        let ok = (200, json!({"access_token": "a", "refresh_token": "r", "expires_in": 14400}));
        assert_eq!(sign_in(ok.clone(), (403, says("missing client secret"))).unwrap_err(), trouble::TYPE, "Confidential: found at once, not in four hours");
        assert_eq!(sign_in(ok.clone(), (400, says("invalid client secret"))).unwrap_err(), trouble::TYPE);
        assert_eq!(sign_in((400, says("invalid device code")), ok.clone()).unwrap_err(), trouble::EXPIRED);
        assert_eq!(sign_in((400, says("access_denied")), ok).unwrap_err(), trouble::DENIED);
        stand_in(|_, _, _| (400, says("invalid client")));
        assert_eq!(connect("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", |_, _| panic!("no page is opened")).unwrap_err(), trouble::ID);
        STAND_IN.set(Some("http://127.0.0.1:9".into()));
        assert_eq!(connect("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", |_, _| {}).unwrap_err(), trouble::OFFLINE);
        assert_eq!(saved(), None, "nothing is kept of a sign-in that failed");
    }

    #[test]
    fn an_old_token_is_renewed_once_and_a_dead_sign_in_ends() {
        // the access token is refused, the renewal gives another one, the call goes through
        let asked = stand_in(|_, path, body| match path {
            "/oauth2/token" if body.contains("refresh_token=r1") => (200, json!({"access_token": "new", "refresh_token": "r2", "expires_in": 14400})),
            "/oauth2/token" => (400, says("Invalid refresh token")),
            p if p.starts_with("/helix/users") => (200, json!({"data": [{"id": "42", "login": "anna"}]})),
            _ => (200, json!({"data": [{}]})),
        });
        save("r1").unwrap();
        let (tx, _told) = unbounded();
        let mut w = Worker::new(tx);
        assert_eq!(w.perform(Request::Marker(String::new())), Ok(()));
        assert_eq!((saved().as_deref(), w.access.as_ref().map(|a| a.0.as_str())), (Some("r2"), Some("new")));
        assert_eq!(asked.lock().unwrap().iter().filter(|a| a.1 == "/oauth2/token").count(), 1);
        // refused later: renewed with r2, which Twitch does not know any more
        w.access = None;
        assert!(w.perform(Request::Marker(String::new())).unwrap_err().starts_with("Twitch ended the sign-in"));
        assert_eq!(saved(), None, "the window offers the sign-in again");
        assert_eq!(w.perform(Request::Marker(String::new())).unwrap_err(), NOT_SET_UP);
        // too many questions, or trouble of Twitch's own, ends no sign-in
        for busy in [429, 503] {
            stand_in(move |_, _, _| (busy, Value::Null));
            save("r3").unwrap();
            assert!(w.perform(Request::ClearChat).unwrap_err().contains("trouble of its own"));
            assert_eq!(saved().as_deref(), Some("r3"), "{busy}");
        }
    }

    #[test]
    fn a_refused_token_is_asked_for_anew_in_the_same_press() {
        let refused = std::sync::atomic::AtomicBool::new(false);
        let asked = stand_in(move |_, path, _| match path {
            "/oauth2/token" => (200, json!({"access_token": "new", "refresh_token": "r2", "expires_in": 14400})),
            "/helix/users" if !refused.swap(true, std::sync::atomic::Ordering::Relaxed) => (401, json!({"status": 401, "message": "Invalid OAuth token"})),
            p if p.starts_with("/helix/users") => (200, json!({"data": [{"id": "42", "login": "anna"}]})),
            _ => (204, Value::Null),
        });
        save("r1").unwrap();
        let (mut w, _told) = worker("old");
        assert_eq!(w.perform(Request::ClearChat), Ok(()));
        let paths: Vec<String> = asked.lock().unwrap().iter().map(|a| a.1.split('?').next().unwrap_or("").to_string()).collect();
        assert_eq!(paths, ["/helix/users", "/oauth2/token", "/helix/users", "/helix/moderation/chat"]);
    }

    fn worker(token: &str) -> (Worker, crossbeam_channel::Receiver<Msg>) {
        let (tx, rx) = unbounded();
        let mut w = Worker::new(tx);
        w.access = Some((token.into(), Instant::now() + Duration::from_secs(60)));
        (w, rx)
    }

    #[test]
    fn every_action_asks_twitch_for_the_right_thing() {
        let asked = stand_in(|method, path, _| match (method, path.split('?').next().unwrap_or("")) {
            ("GET", "/helix/users") => (200, json!({"data": [{"id": "42", "login": "anna", "display_name": "Anna"}]})),
            ("GET", "/helix/chat/settings") => (200, json!({"data": [{"slow_mode": false, "emote_mode": true}]})),
            ("GET", "/helix/moderation/shield_mode") => (200, json!({"data": [{"is_active": false}]})),
            ("GET", "/helix/games") => (200, json!({"data": [{"id": "509658", "name": "Just Chatting"}]})),
            ("POST", "/helix/clips") => (202, json!({"data": [{"id": "Funny", "edit_url": "x"}]})),
            ("DELETE" | "PATCH", _) => (204, Value::Null),
            _ => (200, json!({"data": [{}]})),
        });
        let (mut w, told) = worker("good");
        let both = "broadcaster_id=42&moderator_id=42";
        let cases = [
            (Request::Chat("Hi".into()), "POST", "/helix/chat/messages".to_string(), json!({"broadcaster_id": "42", "sender_id": "42", "message": "Hi"})),
            (Request::ClearChat, "DELETE", format!("/helix/moderation/chat?{both}"), Value::Null),
            (Request::ChatMode { mode: "slow".into(), duration: 10 }, "PATCH", format!("/helix/chat/settings?{both}"), json!({"slow_mode": true, "slow_mode_wait_time": 10})),
            (Request::ChatMode { mode: "emote".into(), duration: 0 }, "PATCH", format!("/helix/chat/settings?{both}"), json!({"emote_mode": false})),
            (Request::Shield, "PUT", format!("/helix/moderation/shield_mode?{both}"), json!({"is_active": true})),
            (Request::Ad(60), "POST", "/helix/channels/commercial".into(), json!({"broadcaster_id": "42", "length": 60})),
            (Request::TitleGame { title: "New".into(), game: "Just Chatting".into() }, "PATCH", "/helix/channels?broadcaster_id=42".into(), json!({"title": "New", "game_id": "509658"})),
            (Request::Marker("here".into()), "POST", "/helix/streams/markers".into(), json!({"user_id": "42", "description": "here"})),
            (Request::Clip, "POST", "/helix/clips?broadcaster_id=42".into(), Value::Null),
        ];
        for (request, method, path, body) in cases {
            let name = format!("{request:?}");
            assert_eq!(w.perform(request), Ok(()), "{name}");
            let last = asked.lock().unwrap().last().cloned().unwrap();
            assert_eq!((last.0.as_str(), last.1), (method, path), "{name}");
            assert_eq!(serde_json::from_str(&last.2).unwrap_or(Value::Null), body, "{name}");
        }
        assert_eq!(w.last_clip.as_deref(), Some("https://clips.twitch.tv/Funny"), "for Open last clip");
        assert_eq!(asked.lock().unwrap().iter().filter(|a| a.1 == "/helix/users").count(), 1, "who it is, asked once");
        let states: Vec<(String, bool)> = told.try_iter().filter_map(|m| if let Msg::IntegrationState { key, on } = m { Some((key, on)) } else { None }).collect();
        assert_eq!(states, [("twitch:mode:slow".into(), true), ("twitch:mode:emote".into(), false), ("twitch:shield".into(), true)]);
    }

    #[test]
    fn a_right_that_is_missing_and_what_twitch_refuses() {
        stand_in(
            |_, path, _| if path.starts_with("/helix/users") { (200, json!({"data": [{"id": "42", "login": "anna"}]})) } else { (401, json!({"status": 401, "message": "Missing scope: clips:edit"})) },
        );
        let (mut w, _told) = worker("good");
        assert!(w.perform(Request::Clip).unwrap_err().starts_with("Twitch did not give HubDeck this right"));
        assert!(w.access.is_some(), "the token itself is good");
        stand_in(|_, _, _| (400, says("Channel is not live")));
        assert_eq!(w.perform(Request::Marker(String::new())).unwrap_err(), "Channel is not live", "Twitch's own word");
        STAND_IN.set(Some("http://127.0.0.1:9".into()));
        assert!(w.perform(Request::ClearChat).unwrap_err().contains("does not answer"));
    }
}
