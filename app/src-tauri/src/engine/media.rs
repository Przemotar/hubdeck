//! What is playing now: title, artist, cover art and play state of the app the system shows in its
//! media overlay (Spotify, a browser, a video player). Windows: the system media transport controls
//! (no API key, no app plugin). macOS: Spotify and Apple Music through AppleScript (the system's
//! own "now playing" is private there); the first time macOS asks the user to let HubDeck control
//! them. Elsewhere: not wired up yet, so nothing is reported.

use std::time::{Duration, Instant};

use crossbeam_channel::Sender;

use super::Msg;

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Cover art as `(mime type, bytes)`; None when the app gives none.
    pub cover: Option<(String, Vec<u8>)>,
    /// Where in the song: (seconds played, seconds long), when the player says.
    pub position: Option<(f32, f32)>,
    /// From a music program, not a film in a browser: a new song's cover and colours are for these ([`is_music`]).
    pub music: bool,
}

const POLL: Duration = Duration::from_millis(1000);

/// The music app the dial's Now playing is for (`player` of the action, e.g. "Spotify"); empty: any.
/// Windows: its session is shown and steered even when another app played last, and a press with
/// it closed opens it and plays (owner, 2026-10-14: nothing played, and a press paused a video in
/// Firefox instead of starting his Spotify).
static PREFER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Set the preferred player (the engine does it for the dial's Now playing).
pub fn prefer(player: &str) {
    // a player picked from the app list comes as `spotify.exe`; the session id may be `Spotify.exe`
    // or a Store id with `Spotify` in it
    let player = player.trim().to_lowercase().trim_end_matches(".exe").to_string();
    if let Ok(mut p) = PREFER.lock()
        && *p != player
    {
        *p = player;
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn preferred() -> String {
    PREFER.lock().map(|p| p.clone()).unwrap_or_default()
}

/// Music players by a piece of the name the system has for them (Windows: the app id, Linux: the name on the bus), so they come
/// before a browser or a video. "music" stands for Apple Music, YouTube Music's own app, MusicBee and the like. What is not here
/// is no music: Firefox gives a number for a name (308046B0AF4A39CB), so browsers cannot be listed instead (2026-12-28).
#[cfg_attr(target_os = "macos", allow(dead_code))]
const MUSIC_APPS: [&str; 30] = [
    "music",
    "spotify",
    "tidal",
    "deezer",
    "foobar2000",
    "itunes",
    "winamp",
    "aimp",
    "qobuz",
    "plexamp",
    "cider",
    "mediamonkey",
    "dopamine",
    "roon",
    "soundcloud",
    "bandcamp",
    "audirvana",
    "ytmdesktop",
    "feishin",
    "rhythmbox",
    "strawberry",
    "clementine",
    "amarok",
    "elisa",
    "lollypop",
    "audacious",
    "quodlibet",
    "deadbeef",
    "ncspot",
    "cmus",
];

/// Whether this player, by the system's name for it, is one for music: a known one, or the one picked on the dial.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn is_music(app: &str, preferred: &str) -> bool {
    let app = app.to_lowercase();
    MUSIC_APPS.iter().any(|m| app.contains(m)) || !preferred.is_empty() && app.contains(preferred)
}

/// Between two songs a browser's player stops or is gone for a second or two, and another app's paused song would be
/// shown for that long (owner's log, 2026-12-22: a paused Spotify song between every two songs of another player).
const GAP: Duration = Duration::from_millis(2500);

/// A song's cover is asked for again for so long.
const COVER_COMES: Duration = Duration::from_secs(8);

/// When the user last pressed play or pause on the deck: what stops then has not stopped between two songs.
static PRESSED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

fn pressed() {
    if let Ok(mut p) = PRESSED.lock() {
        *p = Some(Instant::now());
    }
}

/// True while what was `last` heard playing at `heard` is still shown, though the players now name `found` (title,
/// artist, playing) or nothing.
fn between_songs(last: Option<&(String, String, bool)>, found: Option<(&str, &str, bool)>, heard: Option<Instant>, pressed: Option<Instant>, now: Instant) -> bool {
    let recent = |t: Option<Instant>| t.is_some_and(|t| now.duration_since(t) < GAP);
    let same = last.zip(found).is_some_and(|(l, f)| l.0 == f.0 && l.1 == f.1);
    last.is_some_and(|l| l.2) && !same && !found.is_some_and(|f| f.2) && recent(heard) && !recent(pressed)
}

pub fn with_readable_cover(mut track: Track, say: bool) -> Track {
    if let Some((mime, bytes)) = track.cover.take() {
        track.cover = super::images::readable(&bytes);
        if track.cover.is_none() && say {
            log::warn!("the player's cover cannot be read: {mime}, {} B, starts with {:02x?}", bytes.len(), &bytes[..bytes.len().min(8)]);
        }
    }
    track
}

/// Report the current track to the engine whenever it changes. Runs on its own thread forever.
pub fn watch(tx: Sender<Msg>) {
    platform::init();
    let mut last: Option<(String, String, bool)> = None;
    let mut sent_nothing = false;
    let mut heard: Option<Instant> = None;
    // a player may give the cover some seconds after the title: since when it is missing
    let mut bare: Option<Instant> = None;
    loop {
        bare = bare.filter(|at| at.elapsed() < COVER_COMES);
        let found = platform::current(last.as_ref().filter(|_| bare.is_none()).map(|(t, a, _)| (t.as_str(), a.as_str()))).map(|t| with_readable_cover(t, bare.is_none()));
        let now = Instant::now();
        let pressed = PRESSED.lock().map(|p| *p).unwrap_or_default();
        if between_songs(last.as_ref(), found.as_ref().map(|t| (t.title.as_str(), t.artist.as_str(), t.playing)), heard, pressed, now) {
            std::thread::sleep(POLL);
            continue;
        }
        if found.as_ref().is_some_and(|t| t.playing) {
            heard = Some(now);
        }
        match found {
            Some(track) => {
                // where in the song, every poll (the dial's ring follows it)
                if tx.send(Msg::Progress(track.position.map(|(at, of)| (at, of, track.playing)))).is_err() {
                    return;
                }
                let key = (track.title.clone(), track.artist.clone(), track.playing);
                let same_song = last.as_ref().is_some_and(|l| (&l.0, &l.1) == (&key.0, &key.1));
                let came = bare.is_some() && track.cover.is_some();
                if track.cover.is_some() {
                    bare = None;
                } else if !same_song {
                    bare = Some(now);
                }
                if last.as_ref() != Some(&key) || came {
                    last = Some(key);
                    sent_nothing = false;
                    if tx.send(Msg::NowPlaying(Some(track))).is_err() {
                        return;
                    }
                }
            }
            None if !sent_nothing => {
                last = None;
                sent_nothing = true;
                if tx.send(Msg::NowPlaying(None)).is_err() {
                    return;
                }
            }
            None => {}
        }
        std::thread::sleep(POLL);
    }
}

#[cfg(windows)]
mod platform {
    use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager, GlobalSystemMediaTransportControlsSessionPlaybackStatus};
    use windows::Storage::Streams::DataReader;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    use super::Track;

    pub fn init() {
        // SAFETY: COM/WinRT initialisation for this thread only.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    thread_local! {
        /// Made once: asking Windows for the manager every second costs more than the poll itself.
        static MANAGER: std::cell::RefCell<Option<GlobalSystemMediaTransportControlsSessionManager>> = const { std::cell::RefCell::new(None) };
    }

    fn manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
        MANAGER.with(|m| {
            let mut m = m.borrow_mut();
            if m.is_none() {
                *m = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok().and_then(|op| op.join().ok());
            }
            m.clone()
        })
    }

    fn app_id(s: &Session) -> String {
        s.SourceAppUserModelId().map(|h| h.to_string().to_lowercase()).unwrap_or_default()
    }

    fn is_playing(s: &Session) -> bool {
        s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing).unwrap_or(false)
    }

    fn sessions(manager: &GlobalSystemMediaTransportControlsSessionManager) -> Vec<Session> {
        let Ok(list) = manager.GetSessions() else { return Vec::new() };
        (0..list.Size().unwrap_or(0)).filter_map(|i| list.GetAt(i).ok()).collect()
    }

    /// The session the dial shows and steers: the preferred player's; else what plays now (a music
    /// app first); else a paused music app; else the system's current one. With a preferred player
    /// that is not open, only something playing now is shown.
    fn pick() -> Option<Session> {
        let manager = manager()?;
        let all = sessions(&manager);
        let music = |s: &Session| super::is_music(&app_id(s), "");
        let prefer = super::preferred();
        if !prefer.is_empty() {
            if let Some(s) = all.iter().find(|s| app_id(s).contains(&prefer)) {
                return Some(s.clone());
            }
            return all.iter().find(|s| is_playing(s)).cloned();
        }
        all.iter().find(|s| is_playing(s) && music(s)).or_else(|| all.iter().find(|s| is_playing(s))).or_else(|| all.iter().find(|s| music(s))).cloned().or_else(|| manager.GetCurrentSession().ok())
    }

    /// `same`: the title and artist reported last time; the cover is read again only for a new track.
    pub fn current(same: Option<(&str, &str)>) -> Option<Track> {
        let session = pick()?;
        let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
        if title.is_empty() && artist.is_empty() {
            return None;
        }
        let playing = is_playing(&session);
        let cover = if same == Some((title.as_str(), artist.as_str())) { None } else { thumbnail(&props) };
        let position = session.GetTimelineProperties().ok().and_then(|t| {
            let at = t.Position().ok()?.Duration as f32 / 10_000_000.0;
            let end = t.EndTime().ok()?.Duration as f32 / 10_000_000.0;
            (end > 0.0).then_some((at, end))
        });
        let music = super::is_music(&app_id(&session), &super::preferred());
        Some(Track { title, artist, playing, cover, position, music })
    }

    pub fn seek(seconds: f64) -> Result<(), String> {
        let session = pick().ok_or_else(|| "nothing is playing".to_string())?;
        let timeline = session.GetTimelineProperties().map_err(|e| e.to_string())?;
        let now = timeline.Position().map_err(|e| e.to_string())?.Duration;
        let target = (now + (seconds * 10_000_000.0) as i64).max(0);
        session.TryChangePlaybackPositionAsync(target).map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?;
        Ok(())
    }

    /// The session the dial shows gets the command (not whatever app the media keys reach). A
    /// preferred player that is not open is opened and plays once its session shows up.
    pub fn command(command: super::Command) -> Option<Result<(), String>> {
        match pick() {
            Some(s) => Some(
                match command {
                    super::Command::PlayPause => s.TryTogglePlayPauseAsync().and_then(|op| op.join()),
                    super::Command::Next => s.TrySkipNextAsync().and_then(|op| op.join()),
                    super::Command::Previous => s.TrySkipPreviousAsync().and_then(|op| op.join()),
                }
                .map(|_| ())
                .map_err(|e| e.to_string()),
            ),
            None => {
                let prefer = super::preferred();
                if prefer.is_empty() || command != super::Command::PlayPause {
                    return None;
                }
                Some(open_and_play(prefer))
            }
        }
    }

    pub fn playing_players() -> Vec<String> {
        manager().map(|m| sessions(&m).iter().filter(|s| is_playing(s)).map(app_id).filter(|id| !id.is_empty()).collect()).unwrap_or_default()
    }

    pub fn set_playing(player: &str, play: bool) {
        let Some(manager) = manager() else { return };
        for s in sessions(&manager).into_iter().filter(|s| app_id(s) == player && is_playing(s) != play) {
            let asked = if play { s.TryPlayAsync() } else { s.TryPauseAsync() };
            if let Err(e) = asked.and_then(|op| op.join()) {
                log::info!("{player}: {}: {e}", if play { "play" } else { "pause" });
            }
        }
    }

    fn open_and_play(player: String) -> Result<(), String> {
        // Spotify opens by its own link; other players by name, as the Run box would
        let target = if player == "spotify" { "spotify:".to_string() } else { player.clone() };
        crate::system::shell_open(&target)?;
        log::info!("now playing: opening {player} to play");
        std::thread::spawn(move || {
            init();
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let Some(manager) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok().and_then(|op| op.join().ok()) else { continue };
                if let Some(s) = sessions(&manager).into_iter().find(|s| app_id(s).contains(&player)) {
                    if !is_playing(&s) {
                        let _ = s.TryPlayAsync().and_then(|op| op.join());
                    }
                    return;
                }
            }
            log::info!("now playing: {player} did not show a session within 15 s");
        });
        Ok(())
    }

    pub fn seek_to(seconds: f64) -> Result<(), String> {
        let session = pick().ok_or_else(|| "nothing is playing".to_string())?;
        session.TryChangePlaybackPositionAsync((seconds * 10_000_000.0) as i64).map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn thumbnail(props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<(String, Vec<u8>)> {
        let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
        let mime = stream.ContentType().map(|s| s.to_string()).unwrap_or_else(|_| "image/jpeg".into());
        let size = stream.Size().ok()? as u32;
        if size == 0 || size > 8 * 1024 * 1024 {
            return None;
        }
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        reader.LoadAsync(size).ok()?.join().ok()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        Some((if mime.starts_with("image/") { mime } else { "image/jpeg".into() }, bytes))
    }
}

/// Jump `seconds` forward (or back, negative) in what plays now. macOS: Spotify or Apple Music.
pub fn seek(seconds: f64) -> Result<(), String> {
    platform::seek(seconds)
}
/// What plays now, as the dial's Now playing shows it (the doctor and tests).
// only the doctor's Linux checks call it
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn current_now() -> Option<Track> {
    platform::current(None)
}

/// Go to `seconds` from the start of what plays now (the dial scrubbing a song).
pub fn seek_to(seconds: f64) -> Result<(), String> {
    platform::seek_to(seconds.max(0.0))
}

/// Play/pause, next or previous track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    PlayPause,
    Next,
    Previous,
}

/// Send `command` to the player whose song the dial shows. macOS: the system's media keys go to
/// the app that played last (a YouTube tab) while the dial shows Spotify or Music (owner,
/// 2026-10-14), so the player is told
/// directly. None: no such player here (the caller presses the media key).
pub fn command(command: Command) -> Option<Result<(), String>> {
    if command == Command::PlayPause {
        pressed();
    }
    platform::command(command)
}

/// The players that play now, by the system's name for each: what "Someone's here" pauses, and only those play again.
pub fn playing_players() -> Vec<String> {
    platform::playing_players()
}

/// Play or pause one of [`playing_players`]; one that is gone, or is so already, is left alone.
pub fn set_playing(player: &str, play: bool) {
    pressed();
    platform::set_playing(player, play);
}

#[cfg(target_os = "macos")]
mod platform {
    use super::Track;

    pub fn init() {}

    use std::ffi::{CStr, c_char};

    // src/macos/players.m
    unsafe extern "C" {
        fn mh_player_running(bundle: *const c_char) -> i32;
        fn mh_player_state(bundle: *const c_char) -> i32;
        fn mh_player_song(bundle: *const c_char, art: i32) -> *mut c_char;
        fn mh_player_command(bundle: *const c_char, class: u32, id: u32) -> i32;
        fn mh_player_seek(bundle: *const c_char, seconds: f64, by: i32) -> i32;
        fn mh_free(p: *mut c_char);
    }

    /// A player asked by Apple events: its name, its bundle id and the class of its commands' events.
    struct Player(&'static str, &'static CStr, &'static [u8; 4]);

    /// The players asked, in order; a player that is not running is not started by the question.
    const PLAYERS: [Player; 2] = [Player("Spotify", c"com.spotify.client", b"spfy"), Player("Music", c"com.apple.Music", b"hook")];

    impl Player {
        // SAFETY (all of them): plain C functions taking a NUL-terminated name that lives forever.
        fn running(&self) -> bool {
            unsafe { mh_player_running(self.1.as_ptr()) != 0 }
        }

        /// Some(true) plays, Some(false) paused, None: no song, or not open.
        fn plays(&self) -> Option<bool> {
            match unsafe { mh_player_state(self.1.as_ptr()) } {
                1 => Some(true),
                0 => Some(false),
                _ => None,
            }
        }

        fn song(&self) -> Option<String> {
            // SAFETY: an owned string or NULL; copied, then freed by the side that made it.
            unsafe {
                let said = mh_player_song(self.1.as_ptr(), i32::from(self.0 == "Spotify"));
                if said.is_null() {
                    return None;
                }
                let text = CStr::from_ptr(said).to_string_lossy().into_owned();
                mh_free(said);
                Some(text)
            }
        }

        fn command(&self, id: &[u8; 4]) -> bool {
            unsafe { mh_player_command(self.1.as_ptr(), u32::from_be_bytes(*self.2), u32::from_be_bytes(*id)) != 0 }
        }

        fn go(&self, seconds: f64, by: bool) -> Result<(), String> {
            let taken = unsafe { mh_player_seek(self.1.as_ptr(), seconds, i32::from(by)) != 0 };
            taken.then_some(()).ok_or_else(|| self.refused("seek"))
        }

        fn refused(&self, what: &str) -> String {
            let app = self.0;
            format!("{app} did not {what} (System Settings > Privacy & Security > Automation: allow HubDeck to control {app})")
        }
    }

    pub fn current(same: Option<(&str, &str)>) -> Option<Track> {
        for player in PLAYERS {
            let Some(said) = player.song() else { continue };
            let mut parts = said.split('\n');
            let (state, title, artist, art) = (parts.next()?, parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            let num = |s: Option<&str>| s.and_then(|v| v.parse::<f32>().ok());
            // Spotify gives the length in milliseconds
            let (at, of) = (num(parts.next()), num(parts.next()).map(|d| if player.0 == "Spotify" { d / 1000.0 } else { d }));
            let position = at.zip(of).filter(|(_, of)| *of > 0.0);
            if title.is_empty() && artist.is_empty() {
                continue;
            }
            let cover = if same == Some((title, artist)) || !art.starts_with("https://") { None } else { download(art) };
            return Some(Track { title: title.to_string(), artist: artist.to_string(), playing: state == "1", cover, position, music: true });
        }
        None
    }

    pub fn playing_players() -> Vec<String> {
        PLAYERS.iter().filter(|p| p.plays() == Some(true)).map(|p| p.0.to_string()).collect()
    }

    pub fn set_playing(player: &str, play: bool) {
        if let Some(p) = PLAYERS.iter().find(|p| p.0 == player && p.running()) {
            p.command(if play { b"Play" } else { b"Paus" });
        }
    }

    fn download(url: &str) -> Option<(String, Vec<u8>)> {
        let agent: ureq::Agent = crate::engine::calls::builder().timeout_global(Some(std::time::Duration::from_secs(5))).build().into();
        let mut res = agent.get(url).call().ok()?;
        let bytes = res.body_mut().with_config().limit(8 * 1024 * 1024).read_to_vec().ok()?;
        Some(("image/jpeg".to_string(), bytes))
    }

    /// The player whose song shows: the first running one with a song (as `current` picks it).
    fn shown() -> Option<Player> {
        PLAYERS.into_iter().find(|p| p.plays().is_some())
    }

    pub fn command(command: super::Command) -> Option<Result<(), String>> {
        let player = shown()?;
        let id = match command {
            super::Command::PlayPause => b"PlPs",
            super::Command::Next => b"Next",
            super::Command::Previous => b"Prev",
        };
        Some(player.command(id).then_some(()).ok_or_else(|| player.refused("answer")))
    }

    pub fn seek(seconds: f64) -> Result<(), String> {
        shown().ok_or("neither Spotify nor Music plays a song")?.go(seconds, true)
    }

    pub fn seek_to(seconds: f64) -> Result<(), String> {
        shown().ok_or("neither Spotify nor Music plays a song")?.go(seconds, false)
    }

    #[cfg(test)]
    mod tests {
        /// Reads only; by hand on a Mac with Spotify or Music open: `cargo test -p hubdeck asks_the_players -- --ignored --nocapture`.
        #[test]
        #[ignore]
        fn asks_the_players() {
            for p in super::PLAYERS {
                let at = std::time::Instant::now();
                println!("{}: running {}, plays {:?}, song {:?}, {:?}", p.0, p.running(), p.plays(), p.song(), at.elapsed());
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::process::Command as Process;

    use super::Track;

    const PATH: &str = "/org/mpris/MediaPlayer2";
    const IFACE: &str = "org.mpris.MediaPlayer2.Player";

    fn dbus(dest: &str, method: &str, args: &[String]) -> Result<String, String> {
        let mut cmd = Process::new("dbus-send");
        cmd.args(["--session", "--print-reply", &format!("--dest={dest}"), PATH, method]);
        cmd.args(args);
        let out = cmd.output().map_err(|e| format!("dbus-send: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    /// Every MPRIS player on the session bus (`Spotify`, a browser tab, a video player).
    fn players() -> Vec<String> {
        let out = Process::new("dbus-send").args(["--session", "--print-reply", "--dest=org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus.ListNames"]).output();
        let Ok(out) = out else { return Vec::new() };
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.trim().strip_prefix("string \"").and_then(|s| s.strip_suffix('"')))
            .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
            .map(str::to_string)
            .collect()
    }

    fn get(dest: &str, property: &str) -> Result<String, String> {
        dbus(dest, "org.freedesktop.DBus.Properties.Get", &[format!("string:{IFACE}"), format!("string:{property}")])
    }

    /// The body of a `Get` reply on its value line: `variant string "Playing"` -> `Playing`.
    fn variant(out: &str) -> Option<&str> {
        let line = out.lines().rev().find(|l| l.trim_start().starts_with("variant"))?;
        let rest = line.trim_start().strip_prefix("variant")?.trim();
        Some(rest)
    }

    fn string_property(out: &str) -> Option<String> {
        variant(out)?.strip_prefix("string ").map(|v| v.trim().trim_matches('"').to_string())
    }

    fn int_property(out: &str) -> Option<i64> {
        variant(out)?.strip_prefix("int64 ")?.trim().parse().ok()
    }

    /// One key of the MPRIS metadata dict (a string, an int64 or an array of strings).
    fn meta(meta: &str, key: &str) -> Option<String> {
        let lines: Vec<&str> = meta.lines().collect();
        let wanted = format!("string \"{key}\"");
        for (i, line) in lines.iter().enumerate() {
            if line.trim() != wanted {
                continue;
            }
            for next in lines.iter().skip(i + 1) {
                let t = next.trim();
                if let Some(rest) = t.strip_prefix("variant") {
                    let rest = rest.trim();
                    if let Some(v) = rest.strip_prefix("string ") {
                        return Some(v.trim().trim_matches('"').to_string());
                    }
                    if let Some(v) = rest.strip_prefix("int64 ") {
                        return Some(v.trim().to_string());
                    }
                    if rest.starts_with("array [") {
                        let mut parts = Vec::new();
                        for l in lines.iter().skip(i + 2) {
                            let t = l.trim();
                            if t == "]" {
                                break;
                            }
                            if let Some(v) = t.strip_prefix("string ") {
                                parts.push(v.trim().trim_matches('"').to_string());
                            }
                        }
                        return Some(parts.join(", "));
                    }
                    return None;
                }
                if t.starts_with("string ") {
                    break;
                }
            }
        }
        None
    }

    /// The player to show and steer: the preferred one, else the one playing, else the first.
    fn choose() -> Option<String> {
        let all = players();
        if all.is_empty() {
            return None;
        }
        let preferred = super::preferred();
        if !preferred.is_empty()
            && let Some(p) = all.iter().find(|p| p.to_lowercase().contains(&preferred))
        {
            return Some(p.clone());
        }
        all.iter().find(|p| get(p, "PlaybackStatus").ok().and_then(|s| string_property(&s)).as_deref() == Some("Playing")).cloned().or_else(|| all.first().cloned())
    }

    pub fn init() {}

    pub fn current(_same: Option<(&str, &str)>) -> Option<Track> {
        let player = choose()?;
        let status = get(&player, "PlaybackStatus").ok()?;
        let playing = string_property(&status).as_deref() == Some("Playing");
        let metadata = get(&player, "Metadata").ok()?;
        let title = meta(&metadata, "xesam:title").unwrap_or_default();
        if title.trim().is_empty() {
            return None;
        }
        let artist = meta(&metadata, "xesam:artist").unwrap_or_default();
        let length = meta(&metadata, "mpris:length").and_then(|v| v.parse::<i64>().ok()).map(|us| us as f32 / 1_000_000.0);
        let position = get(&player, "Position").ok().and_then(|s| int_property(&s)).map(|us| us as f32 / 1_000_000.0);
        let cover = meta(&metadata, "mpris:artUrl").and_then(|url| cover(&url));
        Some(Track { title, artist, playing, cover, position: position.zip(length), music: super::is_music(&player, &super::preferred()) })
    }

    /// The art a player points at: a local file or an http(s) URL.
    fn cover(url: &str) -> Option<(String, Vec<u8>)> {
        if let Some(path) = url.strip_prefix("file://") {
            let path = percent_decode(path);
            let bytes = std::fs::read(path).ok()?;
            return Some((mime(&bytes), bytes));
        }
        if url.starts_with("http://") || url.starts_with("https://") {
            let mut response = ureq::get(url).call().ok()?;
            let mime = response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("image/jpeg").to_string();
            let bytes = response.body_mut().read_to_vec().ok()?;
            return Some((mime, bytes));
        }
        None
    }

    fn mime(bytes: &[u8]) -> String {
        if bytes.starts_with(b"\x89PNG") {
            "image/png".into()
        } else if bytes.starts_with(b"GIF8") {
            "image/gif".into()
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "image/webp".into()
        } else {
            "image/jpeg".into()
        }
    }

    fn percent_decode(path: &str) -> String {
        let bytes = path.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%'
                && i + 2 < bytes.len()
                && let Ok(v) = u8::from_str_radix(&path[i + 1..i + 3], 16)
            {
                out.push(v);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).to_string()
    }

    fn call(player: &str, method: &str, args: &[String]) -> Result<(), String> {
        let mut cmd = Process::new("dbus-send");
        cmd.args(["--session", "--type=method_call", &format!("--dest={player}"), PATH, &format!("{IFACE}.{method}")]);
        cmd.args(args);
        let out = cmd.output().map_err(|e| format!("dbus-send: {e}"))?;
        if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
    }

    pub fn playing_players() -> Vec<String> {
        players().into_iter().filter(|p| get(p, "PlaybackStatus").ok().and_then(|s| string_property(&s)).as_deref() == Some("Playing")).collect()
    }

    pub fn set_playing(player: &str, play: bool) {
        if players().iter().any(|p| p == player) {
            let _ = call(player, if play { "Play" } else { "Pause" }, &[]);
        }
    }

    pub fn command(command: super::Command) -> Option<Result<(), String>> {
        let player = choose()?;
        let method = match command {
            super::Command::PlayPause => "PlayPause",
            super::Command::Next => "Next",
            super::Command::Previous => "Previous",
        };
        Some(call(&player, method, &[]))
    }

    pub fn seek(seconds: f64) -> Result<(), String> {
        let player = choose().ok_or("no player is running")?;
        call(&player, "Seek", &[format!("int64:{}", (seconds * 1_000_000.0) as i64)])
    }

    pub fn seek_to(seconds: f64) -> Result<(), String> {
        let player = choose().ok_or("no player is running")?;
        let now = get(&player, "Position").ok().and_then(|s| int_property(&s)).map(|us| us as f64 / 1_000_000.0).unwrap_or(0.0);
        call(&player, "Seek", &[format!("int64:{}", ((seconds - now) * 1_000_000.0) as i64)])
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::Track;

    pub fn init() {}

    pub fn current(_same: Option<(&str, &str)>) -> Option<Track> {
        None
    }

    pub fn seek(_seconds: f64) -> Result<(), String> {
        Err("seeking is not wired up on this system yet".into())
    }

    pub fn command(_command: super::Command) -> Option<Result<(), String>> {
        None
    }

    pub fn playing_players() -> Vec<String> {
        Vec::new()
    }

    pub fn set_playing(_player: &str, _play: bool) {}

    pub fn seek_to(_seconds: f64) -> Result<(), String> {
        Err("seeking is not wired up on this system yet".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_in_a_browser_is_no_music() {
        // as Windows named them on the owner's PC, 2026-12-28 (the number is Firefox)
        assert!(is_music("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "") && is_music("org.mpris.MediaPlayer2.rhythmbox", ""));
        for film in ["308046B0AF4A39CB", "Chrome", "MSEdge", "org.mpris.MediaPlayer2.firefox.instance_1_84", "vlc.exe", ""] {
            assert!(!is_music(film, ""), "{film}");
        }
        assert!(is_music("vlc.exe", "vlc") && !is_music("Chrome", "vlc"), "the one picked on the dial counts");
    }

    #[test]
    fn another_paused_song_is_not_shown_between_two_songs() {
        let t = Instant::now();
        let ago = |ms: u64| t.checked_sub(Duration::from_millis(ms));
        let film = ("Film".to_string(), "Kanal".to_string(), true);
        let other = Some(("Oranzada", "Zespol", false));
        assert!(between_songs(Some(&film), other, ago(1000), None, t), "the browser is between two films");
        assert!(between_songs(Some(&film), None, ago(1000), None, t), "nothing plays for a moment");
        assert!(!between_songs(Some(&film), other, ago(3000), None, t), "it stopped for good");
        assert!(!between_songs(Some(&film), other, ago(1000), ago(500), t), "paused from the deck");
        assert!(!between_songs(Some(&film), Some(("Drugi", "Kanal", true)), ago(1000), None, t), "the next one plays");
        assert!(!between_songs(Some(&film), Some(("Film", "Kanal", false)), ago(1000), None, t), "the same one paused is shown at once");
        let paused = ("Film".to_string(), "Kanal".to_string(), false);
        assert!(!between_songs(Some(&paused), other, ago(1000), None, t), "nothing played before");
    }
}
