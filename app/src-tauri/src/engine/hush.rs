//! "Someone's here" (owner, 2026-12-22, his pick): one press and the computer goes quiet: the players that play are
//! paused, the microphone is muted, the open windows go down to the taskbar and the deck goes dark but for this key and a
//! clock of the break on the dial. Another press puts back exactly what that one took, the microphone aside: nobody is to
//! be heard before they mean to.
//!
//! What was taken is written down before it is done (`hush.json`): HubDeck that quits in between goes on with the break at
//! its next start. The windows are only minimised, so they are in the taskbar whatever happens here.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::exec::InputEvent;
use super::profile::Binding;
use super::volume::{self, Target};
use super::wins::{self, Win};
use super::{Worker, exec, faces, media, timer};

pub const ACTION: &str = "core.away";

/// A window that was put away: its handle, and its program, for a handle can come to stand for another one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    id: isize,
    exe: String,
}

/// What a press took away, as it is written down.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Taken {
    /// Seconds since 1970.
    pub since: u64,
    /// The key that did it and what it looks like.
    pub control: String,
    pub binding: Option<Binding>,
    /// The one used last first.
    pub windows: Vec<Kept>,
    pub players: Vec<String>,
    /// Programs without a pause (a game, a call) that could be heard: silent for the break.
    pub silenced: Vec<String>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The windows to bring back, the one used last at the end, so it lies on top again: those still there, of the same program
/// and still down. One he opened himself meanwhile stays as he has it.
fn to_bring_back(kept: &[Kept], open: &[Win]) -> Vec<isize> {
    kept.iter().rev().filter(|k| open.iter().any(|w| w.id == k.id && w.minimised && w.exe.eq_ignore_ascii_case(&k.exe))).map(|k| k.id).collect()
}

/// The windows to put away.
fn to_put_away(open: &[Win]) -> Vec<Kept> {
    open.iter().filter(|w| !w.minimised && w.id != 0).map(|w| Kept { id: w.id, exe: w.exe.clone() }).collect()
}

/// The programs that can still be heard after the players were paused, each once, by its file.
fn to_silence(heard: &[super::catch::Sound]) -> Vec<String> {
    let mut all: Vec<String> = heard.iter().filter(|s| s.loud && !s.muted).filter_map(|s| s.path.rsplit(['\\', '/']).next()).filter(|f| !f.is_empty()).map(str::to_string).collect();
    all.sort();
    all.dedup();
    all
}

/// `0:12`, `1:04:30`.
fn clock(seconds: u64) -> String {
    timer::format_secs(seconds)
}

enum Cmd {
    Away(Box<Taken>),
    Back,
}

/// The break's own thread: players and windows may take their time, and the deck never waits for them.
struct Hand {
    tx: Sender<Cmd>,
    /// Said when all is back: whether the microphone is muted.
    done: Arc<Mutex<Option<bool>>>,
}

impl Hand {
    fn new(file: PathBuf, real: bool, left: Option<Taken>) -> Self {
        let (tx, rx) = channel();
        let done = Arc::new(Mutex::new(None));
        let tell = done.clone();
        let spawned = std::thread::Builder::new().name("someone is here".into()).spawn(move || {
            volume::init_thread();
            let mut taken = left.unwrap_or_default();
            for cmd in rx {
                match cmd {
                    Cmd::Away(t) => {
                        taken = *t;
                        away(&mut taken, &file, real);
                    }
                    Cmd::Back => {
                        let muted = back(&taken, real);
                        taken = Taken::default();
                        let _ = std::fs::remove_file(&file);
                        *tell.lock().unwrap_or_else(|e| e.into_inner()) = Some(muted);
                    }
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("someone's here: {e}");
        }
        Self { tx, done }
    }
}

fn write(taken: &Taken, file: &Path) {
    if let Err(e) = serde_json::to_string(taken).map_err(|e| e.to_string()).and_then(|t| std::fs::write(file, t).map_err(|e| e.to_string())) {
        log::warn!("someone's here: not written down: {e}");
    }
}

fn away(taken: &mut Taken, file: &Path, real: bool) {
    if !real {
        // a test copy's walk: the whole way but his windows, music and microphone
        return write(taken, file);
    }
    // to be heard is the worst of it, so that ends first
    if let Err(e) = volume::set_mute(&Target::Mic, true) {
        log::info!("someone's here: the microphone: {e}");
    }
    taken.players = media::playing_players();
    taken.windows = to_put_away(&wins::everything());
    write(taken, file);
    for p in &taken.players {
        media::set_playing(p, false);
    }
    // from the back, so the ones behind do not come up on the way
    for w in taken.windows.iter().rev() {
        wins::set_minimised(w.id, true);
    }
    // what has no pause goes on sounding: silent until he is back. What he had muted himself stays his
    std::thread::sleep(Duration::from_millis(400));
    taken.silenced = to_silence(&volume::heard());
    write(taken, file);
    for app in &taken.silenced {
        if let Err(e) = volume::set_mute(&Target::App(app.clone()), true) {
            log::info!("someone's here: {app} goes on sounding: {e}");
        }
    }
    // a window that did not go (its program hangs or runs as administrator) is none to bring back
    std::thread::sleep(Duration::from_millis(600));
    let open = wins::everything();
    let stayed = taken.windows.iter().filter(|k| open.iter().any(|w| w.id == k.id && !w.minimised)).count();
    log::info!("someone's here: {} windows put away, {stayed} stayed, {} players paused", taken.windows.len() - stayed, taken.players.len());
}

/// Whether the microphone is muted after it.
fn back(taken: &Taken, real: bool) -> bool {
    if !real {
        return true;
    }
    for id in to_bring_back(&taken.windows, &wins::everything()) {
        wins::set_minimised(id, false);
        // each comes up before the next: else their order is the programs' speed
        std::thread::sleep(Duration::from_millis(30));
    }
    // shown again is not yet in front on a Mac: the one he worked in is opened, which brings it there
    #[cfg(target_os = "macos")]
    if let Some(front) = taken.windows.first().and_then(|k| wins::everything().into_iter().find(|w| w.id == k.id)) {
        wins::choose(&front);
    }
    for app in &taken.silenced {
        if let Err(e) = volume::set_mute(&Target::App(app.clone()), false) {
            log::info!("someone's here: {app} stays silent: {e}");
        }
    }
    for p in &taken.players {
        media::set_playing(p, true);
    }
    volume::is_muted(&Target::Mic).unwrap_or(false)
}

/// A break that HubDeck's last run left behind, when there is still something of it to put back.
fn left(file: &Path, real: bool) -> Option<Taken> {
    let taken: Taken = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    if real && to_bring_back(&taken.windows, &wins::everything()).is_empty() {
        // the computer was started anew, or he has put it right himself
        let _ = std::fs::remove_file(file);
        return None;
    }
    Some(taken)
}

/// Whether a break goes on, for a test copy's walk.
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Default)]
pub struct Hush {
    hand: Option<Hand>,
    /// The break that goes on now.
    pub taken: Option<Taken>,
    /// The seconds the dial shows.
    shown: u64,
}

impl Hush {
    /// At HubDeck's start.
    pub fn start(data_dir: &Path) -> Self {
        let (file, real) = (data_dir.join("hush.json"), !exec::test_copy_holds(ACTION));
        let taken = left(&file, real);
        ON.store(taken.is_some(), std::sync::atomic::Ordering::Relaxed);
        if taken.is_some() {
            log::info!("someone's here: the break from before HubDeck's restart goes on");
        }
        Self { hand: taken.is_some().then(|| Hand::new(file, real, taken.clone())), taken, shown: 0 }
    }

    pub fn on(&self) -> bool {
        self.taken.is_some()
    }

    /// The key that stays lit, by its number.
    pub fn key(&self) -> Option<usize> {
        self.taken.as_ref()?.control.strip_prefix("keys.")?.parse().ok()
    }
}

/// Whether a touch during the break ends it: its own key or the dial; any press when neither is there any more.
fn ends(control: &str, event: InputEvent, own: &str, reachable: bool) -> bool {
    matches!(event, InputEvent::Press(true)) && (!reachable || control == own || control.starts_with("dial"))
}

impl Worker {
    pub(super) fn hush_begin(&mut self, control: &str, binding: &Binding) {
        let file = self.data_dir.join("hush.json");
        let taken = Taken { since: now(), control: control.into(), binding: Some(binding.clone()), ..Taken::default() };
        let hand = self.hush.hand.get_or_insert_with(|| Hand::new(file, !exec::test_copy_holds(ACTION), None));
        *hand.done.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = hand.tx.send(Cmd::Away(Box::new(taken.clone())));
        self.hush.taken = Some(taken);
        self.hush.shown = 0;
        ON.store(true, std::sync::atomic::Ordering::Relaxed);
        self.close_sheet();
        self.dress_again();
    }

    /// A touch of the deck during the break: all but its key and the dial sleep.
    pub(super) fn hush_input(&mut self, control: &str, event: InputEvent) {
        let Some(own) = self.hush.taken.as_ref().map(|t| t.control.clone()) else { return };
        let modules = self.deck.snapshot().modules;
        let firsts: Vec<(&str, u16)> = modules.iter().map(|m| (m.kind, m.first)).collect();
        let reachable = firsts.iter().any(|(k, _)| *k == "dial") || super::gestures::attached(&firsts, &own);
        if ends(control, event, &own, reachable) {
            if let Some(hand) = &self.hush.hand {
                let _ = hand.tx.send(Cmd::Back);
            }
            self.hush.taken = None;
            ON.store(false, std::sync::atomic::Ordering::Relaxed);
            self.dress_again();
        }
    }

    /// The break's clock, and what is said when all is back.
    pub(super) fn pace_hush(&mut self) {
        if let Some(muted) = self.hush.hand.as_ref().and_then(|h| h.done.lock().unwrap_or_else(|e| e.into_inner()).take())
            && muted
            && !self.hush.on()
        {
            let says = if self.lock().store.settings.language.starts_with("pl") { "Mikrofon nadal wyciszony" } else { "Microphone still muted" };
            self.feedback = Some((exec::Feedback { value: None, caption: says.into() }, std::time::Instant::now()));
            self.dial_dirty = true;
        }
        if let Some(t) = &self.hush.taken {
            let seconds = now().saturating_sub(t.since);
            if seconds != self.hush.shown {
                self.hush.shown = seconds;
                self.dial_dirty = true;
            }
        }
    }

    /// The dial during the break.
    pub(super) fn hush_svg(&self, rotation: i32) -> Option<String> {
        self.hush.taken.as_ref()?;
        let polish = self.lock().store.settings.language.starts_with("pl");
        let (sub, verb) = if polish { ("przerwa", "wróć") } else { ("break", "back") };
        // the ring goes round once a minute
        let ring = (self.hush.shown % 60) as f32 / 60.0;
        Some(faces::moment("pause", &clock(self.hush.shown), sub, Some(verb), None, ring, (0, 0), "#cfd6de", rotation))
    }

    /// The key that ends it, as it stands alone on the dark deck.
    pub(super) fn hush_look(&self) -> super::profile::Look {
        let label = if self.lock().store.settings.language.starts_with("pl") { "Wróć" } else { "Back" };
        let own = self.hush.taken.as_ref().and_then(|t| t.binding.as_ref()).map(|b| b.look.clone()).unwrap_or_default();
        super::profile::Look { label: Some(label.into()), icon: Some("undo-2".into()), image: None, bg: own.bg, fg: own.fg, icon_color: own.icon_color, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real break of two seconds on this computer: its programs go and come back, the microphone's level is put back after.
    /// By hand, when nobody works at it: `cargo test -p hubdeck a_real_break -- --ignored --nocapture`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn a_real_break() {
        let up = || wins::everything().into_iter().filter(|w| !w.minimised).map(|w| w.exe).collect::<Vec<_>>();
        let (file, mic, before) = (std::env::temp_dir().join("hubdeck-real-break.json"), volume::get(&Target::Mic).unwrap(), up());
        let mut taken = Taken::default();
        away(&mut taken, &file, true);
        std::thread::sleep(Duration::from_secs(1));
        let (during, muted) = (up(), volume::is_muted(&Target::Mic).unwrap());
        let stays_muted = back(&taken, true);
        std::thread::sleep(Duration::from_secs(1));
        volume::set(&Target::Mic, mic).unwrap();
        let _ = std::fs::remove_file(&file);
        let after = up();
        println!("before {before:?}\nduring {during:?}, microphone muted {muted}\nafter {after:?}, microphone {:?}", volume::get(&Target::Mic));
        assert!(muted && stays_muted && during.len() < before.len());
        assert_eq!((before.len(), &before[0]), (after.len(), &after[0]), "all are back, the front one in front");
    }

    fn win(id: isize, exe: &str, minimised: bool) -> Win {
        Win { id, exe: exe.into(), minimised, ..Win::default() }
    }

    #[test]
    fn only_what_was_put_away_comes_back_and_in_its_order() {
        let open = [win(1, "code.exe", false), win(2, "chrome.exe", false), win(3, "slack.exe", true), win(4, "vlc.exe", false)];
        let kept = to_put_away(&open);
        assert_eq!(kept.iter().map(|k| k.id).collect::<Vec<_>>(), [1, 2, 4], "one that was down already is not this press's");
        // meanwhile: 2 he opened himself, 4 was closed and its handle is another program's now
        let later = [win(2, "chrome.exe", false), win(1, "Code.exe", true), win(3, "slack.exe", true), win(4, "calc.exe", true)];
        assert_eq!(to_bring_back(&kept, &later), [1]);
        // the one used last comes last, so it lies on top
        let all_down = [win(1, "code.exe", true), win(2, "chrome.exe", true), win(4, "vlc.exe", true)];
        assert_eq!(to_bring_back(&kept, &all_down), [4, 2, 1]);
        // macOS and Linux give programs without a window's handle
        assert!(to_put_away(&[win(0, "Mail.app", false)]).is_empty());
    }

    #[test]
    fn what_has_no_pause_is_silenced_and_what_he_muted_is_left() {
        let sound = |path: &str, loud, muted| super::super::catch::Sound { path: path.into(), loud, level: None, muted };
        let heard = [sound("C:\\g\\cs2.exe", true, false), sound("C:\\g\\cs2.exe", true, false), sound("C:\\d\\Discord.exe", true, true), sound("C:\\v\\vlc.exe", false, false)];
        assert_eq!(to_silence(&heard), ["cs2.exe"]);
    }

    #[test]
    fn what_was_taken_is_read_back_after_a_restart() {
        let dir = std::env::temp_dir().join(format!("hubdeck-hush-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hush.json");
        assert_eq!(left(&file, false), None);
        let taken = Taken { since: 5, control: "keys.14".into(), windows: vec![Kept { id: 7, exe: "a.exe".into() }], players: vec!["spotify.exe".into()], ..Taken::default() };
        write(&taken, &file);
        assert_eq!(left(&file, false).as_ref(), Some(&taken));
        // after the computer's restart no window of it is left: nothing goes on, and the note is gone
        assert_eq!((left(&file, true), file.exists()), (None, false));
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(left(&file, false), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn its_key_and_the_dial_end_it_and_nothing_else() {
        let down = InputEvent::Press(true);
        assert!(ends("keys.14", down, "keys.14", true) && ends("dial", down, "keys.14", true) && ends("dial.1", down, "keys.14", true));
        assert!(!ends("keys.3", down, "keys.14", true) && !ends("knobs.0", down, "keys.14", true));
        // letting go of the key that began it, or a turn, is no press
        assert!(!ends("keys.14", InputEvent::Press(false), "keys.14", true) && !ends("dial", InputEvent::Turn(1), "keys.14", true));
        assert!(ends("keys.3", down, "keys.14", false), "its module was taken off and there is no dial");
    }
}
