//! The moments (`moments.rs`) on the deck: what the engine knows becomes one, a press on the dial does what it is for,
//! the dial's picture and the edge's light. Looked at once a second and when something changes; without a moment and
//! with nothing going on it costs a few comparisons.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::moments::{self, Do, Kind};
use super::volume::{self, Target};
use super::wins::Win;
use super::{Binding, InputEvent, Msg, Worker, agents, exec, faces, images, leds, timer};

/// What the engine keeps for them.
#[derive(Default)]
pub struct Desk {
    pub list: moments::Moments,
    /// Told once: a session or a timer put away does not come back until it waits anew.
    told: std::collections::HashSet<(Kind, String)>,
    looked: Option<Instant>,
    call: Option<(String, Instant)>,
    call_level: Option<(f32, Instant)>,
    song: Option<String>,
    /// The dial's own press is on its way past the moment.
    passes: bool,
    /// The next picture of the dial while the ring moves or the edge breathes.
    next: Option<Instant>,
}

/// What has the dial, for the walk on a test copy (`scripts/ui/moments.mjs`).
static NOW: std::sync::Mutex<Option<(Kind, String)>> = std::sync::Mutex::new(None);

pub fn shown_now() -> serde_json::Value {
    let now = NOW.lock().unwrap_or_else(|e| e.into_inner()).clone();
    serde_json::json!({"kind": now.as_ref().map(|n| n.0), "title": now.as_ref().map(|n| n.1.clone())})
}

/// A download's news from the watching thread.
#[derive(Debug, Clone, PartialEq)]
pub enum File {
    /// Being written, so many bytes so far.
    Growing(String, u64),
    Whole(String, PathBuf),
    /// Broken off, or its folder is gone.
    Gone(String),
}

/// A PNG as the round screen shows it.
pub fn dial_picture(png: std::sync::Arc<Vec<u8>>) -> Option<String> {
    use base64::Engine as _;
    let img = image::load_from_memory(&png).ok()?.resize_to_fill(240, 240, image::imageops::FilterType::Triangle).to_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(out.into_inner())))
}

/// Programs and scripts are shown in their folder; a press on the deck never starts what came from the net.
fn opens_itself(path: &std::path::Path) -> bool {
    const SHOWN: [&str; 24] =
        ["pdf", "txt", "md", "csv", "png", "jpg", "jpeg", "gif", "webp", "tif", "tiff", "bmp", "svg", "mp3", "wav", "flac", "ogg", "m4a", "mp4", "mkv", "mov", "webm", "docx", "xlsx"];
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| SHOWN.contains(&e.to_ascii_lowercase().as_str()))
}

/// The window to show for a session that waits, and whether it is surely its own: a terminal named after its project, the
/// only window named so, else the terminal Claude Code runs in, else Claude's own program. `all`: the one used last first.
fn claude_window(all: &[Win], project: &str) -> Option<(Win, bool)> {
    const TERMINALS: [&str; 14] = ["windowsterminal", "wezterm-gui", "alacritty", "conhost", "cmd", "powershell", "pwsh", "mintty", "warp", "kitty", "ghostty", "tabby", "terminal", "iterm2"];
    let stem = |w: &Win| w.exe.to_lowercase().trim_end_matches(".exe").to_string();
    let terminal = |w: &&Win| TERMINALS.contains(&stem(w).as_str());
    let project = project.to_lowercase();
    let named: Vec<&Win> = all.iter().filter(|w| !project.is_empty() && w.title.to_lowercase().contains(&project)).collect();
    if let Some(own) = named.iter().copied().find(terminal).or_else(|| named.first().copied().filter(|_| named.len() == 1)) {
        return Some((own.clone(), true));
    }
    let says_claude = |w: &&Win| w.title.to_lowercase().contains("claude");
    all.iter().filter(terminal).find(says_claude).or_else(|| all.iter().find(|w| stem(w) == "claude")).map(|w| (w.clone(), false))
}

/// The window a file was opened in: the one that names it. One only shown in its folder: the folder's.
fn file_window(all: &[Win], path: &std::path::Path, opened: bool) -> Option<Win> {
    let named = |name: Option<&std::ffi::OsStr>| {
        let name = name?.to_string_lossy().to_lowercase();
        (name.chars().count() >= 3).then(|| all.iter().find(|w| w.title.to_lowercase().contains(&name))).flatten().cloned()
    };
    if opened {
        return named(path.file_name()).or_else(|| named(path.file_stem()));
    }
    all.iter().find(|w| w.exe.eq_ignore_ascii_case("explorer.exe")).cloned()
}

fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1000.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else if mb < 9.95 {
        format!("{mb:.1} MB")
    } else {
        format!("{mb:.0} MB")
    }
}

impl Worker {
    fn says(&self, en: &'static str, pl: &'static str, ja: &'static str) -> &'static str {
        super::sheet::Words::of(&self.lock().store.settings.language).pick(en, pl, ja)
    }

    /// What goes on now, against the moments that are there.
    pub(super) fn see_moments(&mut self, now: Instant) {
        let set = self.lock().store.settings.motion.moments.clone();
        let mut changed = self.moments.list.over_all(|k| set.wants(k)) | self.moments.list.tick(now);
        if self.moments.looked.is_none_or(|at| now.duration_since(at) >= Duration::from_millis(500)) {
            self.moments.looked = Some(now);
            // Spotify tells a moment after the song began whether it is liked
            if let Some((id, was)) = self.moments.list.shown().filter(|m| m.kind == Kind::Song).map(|m| (m.id.clone(), m.ready)) {
                let likes = self.can_like(&id);
                if likes != was {
                    self.moments.list.set_ready(Kind::Song, &id, likes);
                    changed = true;
                }
            }
            changed |= self.see_call(set.wants(Kind::Call), now) | self.see_waiting(set.wants(Kind::Claude), now) | self.see_timers(set.wants(Kind::Timer), now);
        }
        // the ring runs down and the edge breathes: a few pictures a second are enough for both
        let moves = self.moments.list.shown().is_some_and(|m| m.share.is_none() && m.stays().is_some() || m.kind.asks());
        if moves && self.moments.next.is_none_or(|at| now >= at) {
            self.moments.next = Some(now + Duration::from_millis(100));
            changed = true;
        }
        if crate::automation::get().is_some() {
            *NOW.lock().unwrap_or_else(|e| e.into_inner()) = self.moments.list.shown().map(|m| (m.kind, m.title.clone()));
        }
        if changed {
            self.dial_dirty = true;
            self.update_leds();
        }
    }

    fn see_call(&mut self, wanted: bool, now: Instant) -> bool {
        let Some(app) = self.in_call.clone().filter(|_| wanted) else {
            return match self.moments.call.take() {
                Some((app, _)) => {
                    self.moments.told.remove(&(Kind::Call, app.clone()));
                    self.moments.list.over(Kind::Call, &app)
                }
                None => false,
            };
        };
        let since = match &self.moments.call {
            Some((a, at)) if *a == app => *at,
            before => {
                // straight from one call into another: the first one is over
                if let Some((old, _)) = before.clone() {
                    self.moments.told.remove(&(Kind::Call, old.clone()));
                    self.moments.list.over(Kind::Call, &old);
                }
                self.moments.call = Some((app.clone(), now));
                now
            }
        };
        let new = self.moments.told.insert((Kind::Call, app.clone()));
        if !new && !self.moments.list.has(Kind::Call, &app) {
            return false; // put away for this call
        }
        if new {
            self.tip("call");
        }
        let muted = volume::is_muted(&Target::Mic).unwrap_or(false);
        let title = if muted { self.says("Muted", "Wyciszony", "ミュート中") } else { self.says("Mic is on", "Mówisz", "マイクオン") };
        let level = self.moments.call_level.filter(|(_, at)| now.duration_since(*at) < Duration::from_secs(3)).map(|(v, _)| v);
        let sub = level.map_or_else(|| timer::format_secs(now.duration_since(since).as_secs()), |v| format!("{:.0} %", v * 100.0));
        // a picture of the user's own is what they want to see there: the call shows for a while and gives it back
        let picture = self.lock().binding(&self.main_dial()).is_some_and(|b| b.look.image.is_some());
        let before = self.moments.list.shown().map(|m| (m.sub.clone(), m.ready));
        let m = self.moments.list.happen(Kind::Call, &app, title, &sub, now);
        // muted, unmuted or turned just now: the while begins again
        let touched = m.ready == muted || level.is_some();
        m.brief = picture.then(|| m.brief.filter(|_| !touched).unwrap_or(now));
        (m.ready, m.share) = (!muted, level);
        before != self.moments.list.shown().map(|m| (m.sub.clone(), m.ready))
    }

    /// Claude Code sessions that wait for the user (the hooks must be connected: Services > Claude Code).
    fn see_waiting(&mut self, wanted: bool, now: Instant) -> bool {
        let waits: Vec<(String, String, bool)> =
            if wanted { self.fleet.all().filter(|(_, s)| s.state.waits()).map(|(id, s)| (id.to_string(), s.project.clone(), s.state == agents::State::Permission)).collect() } else { Vec::new() };
        let gone: Vec<String> = self.moments.told.iter().filter(|(k, id)| *k == Kind::Claude && !waits.iter().any(|(w, ..)| w == id)).map(|(_, id)| id.clone()).collect();
        let mut changed = false;
        for id in gone {
            self.moments.told.remove(&(Kind::Claude, id.clone()));
            changed |= self.moments.list.over(Kind::Claude, &id);
        }
        for (id, project, asks) in waits {
            if self.moments.told.insert((Kind::Claude, id.clone())) {
                // he is looking at it: that it waits is before his eyes
                let all = super::wins::list();
                if claude_window(&all, &project).is_some_and(|(win, own)| own && all.first().is_some_and(|front| front.id == win.id && !front.minimised)) {
                    continue;
                }
                let title = if asks { self.says("Claude asks", "Claude pyta", "Claude が質問") } else { self.says("Claude waits", "Claude czeka", "Claude が待機中") };
                self.moments.list.happen(Kind::Claude, &id, title, &project, now);
                changed = true;
            }
        }
        changed
    }

    fn see_timers(&mut self, wanted: bool, now: Instant) -> bool {
        let rang: Vec<(String, String)> = if wanted { self.timers.iter().filter(|(_, t)| t.rang && t.running()).map(|(k, _)| k.clone()).collect() } else { Vec::new() };
        let id = |k: &(String, String)| format!("{}\n{}", k.0, k.1);
        let gone: Vec<String> = self.moments.told.iter().filter(|(k, i)| *k == Kind::Timer && !rang.iter().any(|r| id(r) == *i)).map(|(_, i)| i.clone()).collect();
        let mut changed = false;
        for i in gone {
            self.moments.told.remove(&(Kind::Timer, i.clone()));
            changed |= self.moments.list.over(Kind::Timer, &i);
        }
        for r in rang {
            if self.moments.told.insert((Kind::Timer, id(&r))) {
                let label = self.lock().store.profiles.get(&r.0).and_then(|p| p.controls.get(&r.1)).and_then(|b| b.look.label.clone()).filter(|l| !l.contains('{') && !l.trim().is_empty());
                let title = label.unwrap_or_else(|| self.says("Time is up", "Koniec czasu", "時間です").to_string());
                self.moments.list.happen(Kind::Timer, &id(&r), &title, "", now);
                changed = true;
            }
        }
        changed
    }

    /// The player names a song: a new one is a moment, the first after a start is not.
    pub(super) fn see_song(&mut self, just_started: bool, now: Instant) {
        let Some((title, artist, true)) = self.now_playing.clone() else { return };
        let track = format!("{artist}\n{title}");
        if self.moments.song.replace(track.clone()).is_none_or(|was| was == track) || just_started || title.trim().is_empty() {
            return;
        }
        let motion = self.lock().store.settings.motion.clone();
        if !self.now_music && !motion.song_any {
            return;
        }
        let set = motion.moments;
        // the dial that shows what plays shows it already
        let shows = self.lock().binding(&self.main_dial()).is_some_and(|b| b.action == super::actions::NOW_PLAYING);
        // the dial says it over the screensaver, too; the keys keep their scene then
        let around = super::motion::Around { saver: false, ..self.cover_kept_off(self.seats.at(&self.main_dial())) };
        if set.wants(Kind::Song) && !shows && !around.quiet() {
            let picture = images::uri(images::COVER_REF);
            let likes = self.can_like(&track);
            let m = self.moments.list.happen(Kind::Song, &track, &title, &artist, now);
            (m.picture, m.ready) = (picture, likes);
            self.dial_dirty = true;
            self.update_leds();
        }
    }

    /// A download's news.
    pub(super) fn see_file(&mut self, file: File, now: Instant) {
        if !self.lock().store.settings.motion.moments.wants(Kind::Download) {
            return;
        }
        match file {
            File::Growing(id, bytes) => {
                if self.moments.told.insert((Kind::Download, id.clone())) || self.moments.list.has(Kind::Download, &id) {
                    // how much of it is here, and which file it is
                    let m = self.moments.list.happen(Kind::Download, &id, &size(bytes), &id, now);
                    // how large it will be the browser does not say: the ring only shows that it goes on
                    (m.ready, m.share) = (false, Some(0.0));
                }
            }
            File::Whole(id, path) => {
                self.moments.told.remove(&(Kind::Download, id.clone()));
                self.moments.list.over(Kind::Download, &id);
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let m = self.moments.list.happen(Kind::Download, &path.to_string_lossy(), "", &name, now);
                m.ready = true;
                let title = self.says("Downloaded", "Pobrane", "ダウンロード完了");
                self.tip("download");
                self.moments.list.happen(Kind::Download, &path.to_string_lossy(), title, &name, now);
            }
            File::Gone(id) => {
                self.moments.told.remove(&(Kind::Download, id.clone()));
                self.moments.list.over(Kind::Download, &id);
            }
        }
        self.dial_dirty = true;
    }

    /// A screenshot is on the clipboard; None: something else is now, so a paste would not be the picture.
    pub(super) fn see_shot(&mut self, picture: Option<String>, now: Instant) {
        self.moments.list.over(Kind::Shot, "shot");
        if picture.is_some() && self.lock().store.settings.motion.moments.wants(Kind::Shot) {
            let title = self.says("Screenshot", "Zrzut ekranu", "スクリーンショット");
            self.moments.list.happen(Kind::Shot, "shot", title, "", now).picture = picture;
            self.tip("shot");
        }
        self.dial_dirty = true;
        self.update_leds();
    }

    /// The dial is touched while a moment has it. True: the touch was the moment's.
    pub(super) fn moment_input(&mut self, event: InputEvent) -> bool {
        let now = Instant::now();
        if self.moments.passes || self.game_front {
            return false; // in a game the dial stays the game's, only the edge tells (his page of 2026-12-21)
        }
        let what = match event {
            InputEvent::Press(down) => self.moments.list.press(down, now),
            InputEvent::Turn(d) => self.moments.list.turn(d.into(), now),
            InputEvent::Slide(_) => None,
        };
        let Some(what) = what else { return false };
        if let Some(step) = what.step() {
            super::insights::note_step(step);
        }
        self.dial_dirty = true;
        if what == Do::Own {
            // known only when the dial comes up: held, it would have put the moment away
            self.moments.passes = true;
            let dial = self.main_dial();
            self.on_input(&dial, InputEvent::Press(true));
            self.on_input(&dial, InputEvent::Press(false));
            self.moments.passes = false;
            return true;
        }
        if let Err(e) = self.do_moment(what, now) {
            log::info!("moment: {e}");
            self.feedback = Some((exec::Feedback { value: None, caption: e }, now));
        }
        self.update_leds();
        true
    }

    pub(super) fn do_moment(&mut self, what: Do, now: Instant) -> Result<(), String> {
        match what {
            Do::Nothing | Do::Own => {}
            Do::Mic => {
                volume::toggle_mute(&Target::Mic)?;
                self.moments.looked = None;
                self.see_moments(now);
            }
            Do::CallVolume(by) => {
                let Some(app) = self.in_call.clone() else { return Ok(()) };
                let app = Target::App(app);
                let level = (volume::get(&app)? + by as f32 * 0.02).clamp(0.0, 1.0);
                volume::turn_to(&app, level)?;
                self.moments.call_level = Some((level, now));
                self.moments.looked = None;
                self.see_moments(now);
            }
            Do::Paste => {
                let keys = if cfg!(target_os = "macos") { "Cmd+V" } else { "Ctrl+V" };
                self.run_moment("core.hotkey", serde_json::json!({"keys": keys}));
            }
            Do::Window(session) => {
                let project = self.fleet.all().find(|(id, _)| *id == session).map(|(_, s)| s.project.clone()).unwrap_or_default();
                let found = claude_window(&super::wins::list(), &project);
                // not in a window of its own (a session in the background): the dial says which one to look for there
                if !found.as_ref().is_some_and(|(_, own)| *own) {
                    self.feedback = Some((exec::Feedback { value: None, caption: project }, now));
                }
                if let Some((win, _)) = found.filter(|_| !exec::test_copy_holds(super::sheet::WINDOWS)) {
                    self.sheet_answer = Some(super::sheet::bring(win));
                }
            }
            Do::TimerStop(id) | Do::TimerMore(id) if self.timer_of(&id).is_none() => {}
            Do::TimerStop(id) => {
                let key = self.timer_of(&id).expect("checked");
                self.timers.remove(&key);
                self.live_dirty = true;
            }
            Do::TimerMore(id) => {
                let key = self.timer_of(&id).expect("checked");
                let mut t = timer::Timer::new(Duration::from_secs(60));
                t.apply(timer::TimerCmd::StartPause, now);
                self.timers.insert(key, t);
                self.live_dirty = true;
            }
            Do::Open(path) => {
                let path = PathBuf::from(path);
                if !path.is_file() {
                    return Err(self.says("The file is not there any more", "Tego pliku już nie ma", "ファイルがもうありません").into());
                }
                let opens = opens_itself(&path);
                // beside the engine: a slow program or folder is not to hold the keys and the dial
                let file = path.clone();
                std::thread::Builder::new()
                    .name("open a file".into())
                    .spawn(move || {
                        if let Err(e) = if opens { tauri_plugin_opener::open_path(&file, None::<&str>) } else { tauri_plugin_opener::reveal_item_in_dir(&file) } {
                            log::warn!("the downloaded file does not open: {e}");
                        }
                    })
                    .map_err(|e| e.to_string())?;
                // what he asked for stands in front, also when its program ran already (owner, 2026-12-22: it opened behind)
                if cfg!(windows) {
                    self.sheet_answer = Some(super::sheet::bring_soon(move |all| file_window(all, &path, opens)));
                }
            }
            Do::Like(track) => {
                // this song by its own name, and only ever liked: the key's action is a switch, and what Spotify has open may
                // be another song than the one that plays
                if let Some((uri, title)) = self.likeable(&track) {
                    if exec::test_copy_holds("spotify.like") {
                        self.songs.liked(&uri, true);
                    } else {
                        super::spotify::request(super::spotify::Request::Like { uri, title });
                    }
                }
            }
        }
        Ok(())
    }

    /// An action of a key's kind, pressed for the moment.
    fn run_moment(&mut self, action: &str, params: serde_json::Value) {
        match serde_json::from_value::<Binding>(serde_json::json!({"action": action, "params": params})) {
            Ok(binding) => self.run_binding(&self.main_dial(), &binding, InputEvent::Press(true)),
            Err(e) => log::warn!("moment {action}: {e}"),
        }
    }

    /// Spotify's name for the song `track` (its artist and title) and its title, when it is known there and not liked yet.
    fn likeable(&self, track: &str) -> Option<(String, String)> {
        let (artist, title) = track.split_once('\n')?;
        let s = (0..3).filter_map(|i| self.songs.get(i)).find(|s| s.title == title && s.artist == artist)?;
        Some((s.uri.clone().filter(|_| s.liked == Some(false))?, s.title.clone()))
    }

    fn can_like(&self, track: &str) -> bool {
        self.likeable(track).is_some()
    }

    fn timer_of(&self, id: &str) -> Option<(String, String)> {
        let (profile, control) = id.split_once('\n')?;
        let key = (profile.to_string(), control.to_string());
        self.timers.contains_key(&key).then_some(key)
    }

    /// A moment is on the dial while the screensaver runs. Not on a locked computer: anyone could read it there.
    pub(super) fn moment_over_saver(&self) -> bool {
        self.scenes[self.seats.at(&self.main_dial())].saver_on && !self.locked && !self.blanked && self.arcade.is_none() && self.moments.list.shown().is_some()
    }

    /// The dial's picture while a moment has it.
    pub(super) fn moment_svg(&self, rotation: i32, now: Instant) -> Option<String> {
        let m = self.moments.list.shown().filter(|_| !self.game_front)?;
        let (icon, verb) = match m.kind {
            Kind::Call if m.ready => ("mic", self.says("mute", "wycisz", "ミュート")),
            Kind::Call => ("mic-off", self.says("unmute", "włącz", "ミュート解除")),
            Kind::Shot => ("camera", self.says("paste", "wklej", "貼り付け")),
            Kind::Claude => ("bot", self.says("show", "pokaż", "表示")),
            Kind::Download if m.ready => ("check", self.says("open", "otwórz", "開く")),
            Kind::Download => ("download", ""),
            Kind::Timer => ("bell", self.says("stop", "wyłącz", "止める")),
            Kind::Song if m.ready => ("music", self.says("like", "lubię to", "いいね")),
            Kind::Song => ("music", ""),
        };
        let tone = if m.kind == Kind::Call && !m.ready { "#ff6a5a" } else { m.kind.colour() };
        // with others waiting a turn goes to them
        let more = self.says("turn: a minute more", "obrót: jeszcze minuta", "回すと 1 分追加");
        let sub = if m.kind == Kind::Timer && self.moments.list.place().0 == 1 { more } else { m.sub.as_str() };
        Some(faces::moment(icon, &m.title, sub, Some(verb).filter(|v| !v.is_empty()), m.picture.as_deref(), self.moments.list.ring(now), self.moments.list.place(), tone, rotation))
    }

    /// The edge in the moment's colour, breathing when it asks for the user.
    pub(super) fn moment_edge(&self, brightness: u8) -> Option<leds::Lights> {
        // nothing on the deck could put it away
        let dial = self.deck.snapshot().modules.iter().any(|m| m.kind == "dial");
        let m = self.moments.list.shown().filter(|_| dial)?;
        // a session that waits asks for ten seconds; the dial goes on saying it (`leds::ASKS_FOR`)
        if m.kind == Kind::Claude && m.came.elapsed() >= leds::ASKS_FOR {
            return None;
        }
        let tone = if m.kind == Kind::Call && !m.ready { "#ff4d4d" } else { m.kind.colour() };
        let rgb = leds::parse_hex(tone)?;
        let beat = if m.kind.asks() { 0.35 + 0.65 * (0.5 + 0.5 * (self.begun.elapsed().as_secs_f32() * 4.2).sin()) } else { 1.0 };
        let k = beat * f32::from(brightness) / 100.0;
        Some(leds::Lights::solid(vec![rgb.map(|c| (f32::from(c) * k) as u8)]))
    }
}

/// Watch the downloads folder while the moment is wanted: names and sizes only, every two seconds.
pub fn watch_downloads(tx: crossbeam_channel::Sender<Msg>, wanted: impl Fn() -> bool + Send + 'static) {
    let spawned = std::thread::Builder::new().name("downloads".into()).spawn(move || {
        let Some(folder) = folder() else { return };
        let mut going: Vec<(String, u64)> = Vec::new();
        let mut growing = moments::Growing::default();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if !wanted() {
                going.clear();
                growing = moments::Growing::default();
                continue;
            }
            let Ok(files) = std::fs::read_dir(&folder) else { continue };
            let mut fresh: Option<(std::time::SystemTime, PathBuf)> = None;
            let mut names = Vec::new();
            for f in files.flatten() {
                let Ok(meta) = f.metadata() else { continue };
                let name = f.file_name().to_string_lossy().to_string();
                let when = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                // a file still being written: Windows' folder list keeps the size it had when it was opened (it said 0 MB
                // to the end, 2026-12-22), the file itself tells the real one
                let growing = !moments::downloads(&[(name.clone(), 1)]).is_empty();
                let bytes = if growing { std::fs::metadata(f.path()).map_or(meta.len(), |m| m.len()) } else { meta.len() };
                names.push((name, bytes));
                if meta.is_file() && meta.len() > 0 && fresh.as_ref().is_none_or(|(t, _)| when > *t) {
                    fresh = Some((when, f.path()));
                }
            }
            let all = moments::downloads(&names);
            let now = growing.of(all.clone(), Instant::now());
            for (name, bytes) in &now {
                if tx.send(Msg::File(File::Growing(name.clone(), *bytes))).is_err() {
                    return;
                }
            }
            for (name, _) in going.iter().filter(|(n, _)| !now.iter().any(|(m, _)| m == n)) {
                // its own name when it has one, else the newest whole file (Chrome writes "Unconfirmed 1234" first)
                let own = folder.join(name);
                // it only stands: Firefox keeps an empty file of the whole one's name beside it
                let stands = all.iter().any(|(n, _)| n == name);
                let whole = own.is_file().then_some(own).or_else(|| {
                    fresh.clone().filter(|(t, p)| t.elapsed().is_ok_and(|e| e < Duration::from_secs(8)) && moments::downloads(&[(p.to_string_lossy().to_string(), 1)]).is_empty()).map(|(_, p)| p)
                });
                let news = whole.filter(|_| !stands).map_or_else(|| File::Gone(name.clone()), |p| File::Whole(name.clone(), p));
                if tx.send(Msg::File(news)).is_err() {
                    return;
                }
            }
            going = now;
        }
    });
    if let Err(e) = spawned {
        log::warn!("downloads thread: {e}");
    }
}

#[cfg(windows)]
fn folder() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: the returned string is copied, then freed as the documentation asks.
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0.cast_const().cast()));
        path
    }
}

/// macOS asks before a program reads the folder; Linux names it in the user's own settings.
#[cfg(not(windows))]
fn folder() -> Option<PathBuf> {
    std::env::var_os("XDG_DOWNLOAD_DIR").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Downloads"))).filter(|p| p.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_never_starts_a_program_from_the_net() {
        for f in ["setup.exe", "a.msi", "x.bat", "y.PS1", "z.lnk", "page.html", "macro.xlsm", "noend", "a.pdf.exe", "k.zip"] {
            assert!(!opens_itself(std::path::Path::new(f)), "{f}");
        }
        assert!(opens_itself(std::path::Path::new("Raport.PDF")));
    }

    #[test]
    fn a_waiting_session_leads_to_a_window() {
        let win = |id, exe: &str, title: &str| Win { id, exe: exe.into(), path: String::new(), title: title.into(), minimised: false };
        let all = [
            win(1, "chrome.exe", "What Claude can do - Chrome"),
            win(2, "notepad++.exe", "hubdeck.txt"),
            win(3, "WindowsTerminal.exe", "claude"),
            win(4, "Code.exe", "alpha - Code"),
            win(5, "WindowsTerminal.exe", "hubdeck"),
        ];
        let to = |p: &str| claude_window(&all, p).map(|(w, own)| (w.id, own));
        assert_eq!(to("hubdeck"), Some((5, true)), "the terminal of two so named");
        assert_eq!(to("alpha"), Some((4, true)));
        assert_eq!(to("guide-builder"), Some((3, false)), "a session in the background: where Claude Code runs, no web page");
        assert_eq!(claude_window(&all[..2], "guide-builder").map(|(w, _)| w.id), None);
        let file = |f: &str, opened| file_window(&all, std::path::Path::new(f), opened).map(|w| w.id);
        assert_eq!((file("C:/d/HubDeck.txt", true), file("C:/d/b.txt", true), file("C:/d/a.zip", false)), (Some(2), None, None));
    }

    #[test]
    fn sizes_are_said_shortly() {
        assert_eq!((size(12_600_000).as_str(), size(3_500_000_000).as_str(), size(1_700_000).as_str()), ("12 MB", "3.3 GB", "1.6 MB"));
    }
}
