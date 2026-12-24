//! The crank (owner, 2026-12-22, "Korba"): do something once at the keyboard, then turn the dial and each detent does it
//! again: the next row, the next line, the next file. A turn back is the program's own undo, one step a detent.
//!
//! It can spoil someone's work, so: it repeats only in the window it was recorded in (and that window's own dialogs) and
//! stops between two keys when another one comes to the front; a press on "stop" ends the typing at once; at most a few
//! repeats wait, so it stands when the hand does; and it lets go by itself.
//! The keys are in memory alone while it lasts: never in a file, a log or a report.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::exec::{self, InputEvent};
use super::profile::{Binding, Look};
use super::recorder::{self, KeyEvent};
use super::{Worker, faces, leds};

pub const ACTION: &str = "core.crank";
/// Not turned this long, the dial is the user's again.
const RESTS: Duration = Duration::from_secs(120);
/// Repeats that may wait for the one being done.
const AHEAD: u32 = 3;
/// The light and the ring answer a repeat this long.
const FLASH: Duration = Duration::from_millis(350);

/// The keys of one round, ready to be sent: the key's code, down or up, and the pause before it.
type Round = Arc<Vec<(u32, bool, Duration)>>;

/// The recorded keys as a round: the user's pauses are kept only as far as a program needs them (a dialog that opens after
/// a shortcut or Enter), auto-repeat stays, and what was still held at the end comes up.
fn round(events: &[KeyEvent]) -> Vec<(u32, bool, Duration)> {
    const MODIFIERS: [u32; 11] = [0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C];
    let mut out: Vec<(u32, bool, Duration)> = Vec::new();
    let mut held: Vec<u32> = Vec::new();
    let mut last: Option<u64> = None;
    let mut opens = false;
    for e in events {
        // a key that was down before the recording began: its coming up is no part of it
        if !e.down && !held.contains(&e.vk) {
            continue;
        }
        let pause = last.map_or(0, |l| e.at.saturating_sub(l)).min(if opens { 160 } else { 25 });
        last = Some(e.at);
        out.push((e.vk, e.down, Duration::from_millis(pause)));
        if e.down {
            opens = e.vk == 0x0D || held.iter().any(|h| MODIFIERS.contains(h) && ![0x10, 0xA0, 0xA1].contains(h)) && !MODIFIERS.contains(&e.vk);
            if !held.contains(&e.vk) {
                held.push(e.vk);
            }
        } else {
            held.retain(|h| *h != e.vk);
        }
    }
    out.extend(held.into_iter().rev().map(|vk| (vk, false, Duration::from_millis(5))));
    out
}

/// Types one round through `key`, asking `may` before each key, after its pause. False: it was not allowed to go on; what
/// the round held down has come up.
#[cfg_attr(not(windows), allow(dead_code))]
fn type_round(keys: &[(u32, bool, Duration)], mut may: impl FnMut() -> bool, mut key: impl FnMut(u32, bool)) -> bool {
    let mut held: Vec<u32> = Vec::new();
    for (vk, down, pause) in keys {
        std::thread::sleep(*pause);
        if !may() {
            for vk in held.into_iter().rev() {
                key(vk, false);
            }
            return false;
        }
        key(*vk, *down);
        if *down {
            held.push(*vk);
        } else {
            held.retain(|h| h != vk);
        }
    }
    true
}

/// Whether the window in front is the recorded one or one it owns, of the same program: its "Save as", and the "Replace?"
/// that one owns in turn. `owner_of` gives 0 for a window nobody owns.
#[cfg_attr(not(windows), allow(dead_code))]
fn belongs(front: isize, window: isize, owner_of: impl Fn(isize) -> isize, process_of: impl Fn(isize) -> u32) -> bool {
    if window == 0 || front == 0 {
        return false;
    }
    if front == window {
        return true;
    }
    let process = process_of(window);
    if process == 0 || process_of(front) != process {
        return false;
    }
    // bounded: handles are reused, so a chain read while windows close must not turn in a circle
    std::iter::successors(Some(owner_of(front)), |at| Some(owner_of(*at))).take(16).take_while(|at| *at != 0).any(|at| at == window)
}

enum Cmd {
    Again(Round),
    Undo,
}

/// What the hand told of its work.
#[derive(Default)]
struct Told {
    done: u32,
    undone: u32,
    /// Another window came to the front.
    stopped: bool,
}

/// Sends the keys, on a thread of its own, into one window.
struct Hand {
    tx: Sender<Cmd>,
    waits: Arc<AtomicU32>,
    told: Arc<Mutex<Told>>,
    /// Set when the hand is let go: closing the channel alone would still type every round that waits in it.
    stop: Arc<AtomicBool>,
}

impl Drop for Hand {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Hand {
    fn new(window: isize, real: bool) -> Self {
        let (tx, rx) = channel::<Cmd>();
        let (waits, told) = (Arc::new(AtomicU32::new(0)), Arc::new(Mutex::new(Told::default())));
        let stop = Arc::new(AtomicBool::new(false));
        let (w, t, s) = (waits.clone(), told.clone(), stop.clone());
        let spawned = std::thread::Builder::new().name("crank".into()).spawn(move || {
            for cmd in rx {
                if s.load(Ordering::SeqCst) {
                    break;
                }
                let whole = match &cmd {
                    Cmd::Again(keys) => !real || platform::send(window, keys, &s),
                    // Ctrl+Z
                    Cmd::Undo => !real || platform::send(window, &[(0xA2, true), (0x5A, true), (0x5A, false), (0xA2, false)].map(|(vk, down)| (vk, down, Duration::from_millis(5))), &s),
                };
                w.fetch_sub(1, Ordering::SeqCst);
                let mut t = t.lock().unwrap_or_else(|e| e.into_inner());
                match cmd {
                    _ if !whole => t.stopped = true,
                    Cmd::Again(_) => t.done += 1,
                    Cmd::Undo => t.undone += 1,
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("crank: {e}");
        }
        Self { tx, waits, told, stop }
    }

    fn does(&self, cmd: Cmd) {
        if self.waits.fetch_add(1, Ordering::SeqCst) >= AHEAD || self.tx.send(cmd).is_err() {
            self.waits.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

enum Stage {
    Records { since: Instant },
    Turns { keys: Round, hand: Hand, touched: Instant, flash: Option<Instant>, times: u32, undone: u32 },
}

/// The crank while it is on.
pub(super) struct Crank {
    /// The key it was begun with, as the deck names it.
    control: String,
    window: isize,
    polish: bool,
    stage: Stage,
}

/// The key's own look while the crank is on: what a press on it does now.
pub(super) fn key_look(on: &Crank, look: &Look) -> Look {
    let polish = on.polish;
    let (icon, says, colour) = match on.stage {
        Stage::Records { .. } => ("check", if polish { "Gotowe" } else { "Done" }, "#ff5a4f"),
        Stage::Turns { .. } => ("x", if polish { "Koniec" } else { "Stop" }, "#6fe3ff"),
    };
    Look { icon: Some(icon.into()), label: Some(says.into()), icon_color: Some(colour.into()), image: None, ..look.clone() }
}

impl Worker {
    /// Its key was pressed: record, then turn, then over.
    pub(super) fn crank_press(&mut self, control: &str) {
        let real = !exec::test_copy_holds(ACTION);
        match self.crank.take() {
            None => {
                let window = platform::front();
                if real && let Err(e) = recorder::start() {
                    self.crank_says(&e);
                    return;
                }
                let polish = self.lock().store.settings.language.starts_with("pl");
                self.crank = Some(Crank { control: control.into(), window, polish, stage: Stage::Records { since: Instant::now() } });
            }
            Some(c) if matches!(c.stage, Stage::Records { .. }) => self.crank_ready(c),
            Some(_) => {}
        }
        self.crank_changed();
    }

    /// The recording is over: the dial repeats it from now on.
    fn crank_ready(&mut self, c: Crank) {
        let real = !exec::test_copy_holds(ACTION);
        // a test copy never listens to the owner's keyboard: its round is one letter that is not sent
        let events = if real { recorder::stop_raw() } else { vec![KeyEvent { at: 0, vk: 0x41, down: true }, KeyEvent { at: 40, vk: 0x41, down: false }] };
        let keys = round(&events);
        if keys.is_empty() {
            let polish = self.lock().store.settings.language.starts_with("pl");
            self.crank_says(if polish { "Nic nie nagrane" } else { "Nothing recorded" });
            return;
        }
        // begun from another window, it is the one the keys went to
        let window = if real { platform::front() } else { c.window };
        self.crank = Some(Crank { window, stage: Stage::Turns { keys: Arc::new(keys), hand: Hand::new(window, real), touched: Instant::now(), flash: None, times: 1, undone: 0 }, ..c });
    }

    fn crank_says(&mut self, caption: &str) {
        self.feedback = Some((exec::Feedback { value: None, caption: caption.into() }, Instant::now()));
        self.dial_dirty = true;
    }

    fn crank_changed(&mut self) {
        self.dial_dirty = true;
        self.redraw_keys();
        self.update_leds();
    }

    /// The dial while the crank is on. True: the touch was for it.
    pub(super) fn crank_dial(&mut self, event: InputEvent) -> bool {
        let Some(c) = &mut self.crank else { return false };
        match (&mut c.stage, event) {
            (Stage::Turns { keys, hand, touched, .. }, InputEvent::Turn(d)) => {
                *touched = Instant::now();
                for _ in 0..d.unsigned_abs().min(AHEAD as u8) {
                    hand.does(if d > 0 { Cmd::Again(keys.clone()) } else { Cmd::Undo });
                }
            }
            (Stage::Turns { .. }, InputEvent::Press(true)) => {
                self.crank = None;
                self.crank_changed();
            }
            (Stage::Records { .. }, InputEvent::Press(true)) => {
                let c = self.crank.take().expect("checked");
                self.crank_ready(c);
                self.crank_changed();
            }
            _ => {}
        }
        true
    }

    /// What the hand did since, and the ends nobody pressed for.
    pub(super) fn pace_crank(&mut self, now: Instant) {
        let Some(c) = &mut self.crank else { return };
        let polish = c.polish;
        match &mut c.stage {
            Stage::Records { since } if now.saturating_duration_since(*since) >= recorder::MAX_RECORDING => {
                let c = self.crank.take().expect("checked");
                self.crank_ready(c);
                self.crank_changed();
            }
            Stage::Records { .. } => {}
            Stage::Turns { hand, touched, flash, times, undone, .. } => {
                let told = std::mem::take(&mut *hand.told.lock().unwrap_or_else(|e| e.into_inner()));
                *times += told.done;
                *undone += told.undone;
                let faded = flash.is_some_and(|at| now.saturating_duration_since(at) >= FLASH);
                if told.done + told.undone > 0 {
                    *flash = Some(now);
                } else if faded {
                    *flash = None;
                }
                let over = told.stopped || now.saturating_duration_since(*touched) >= RESTS;
                if told.stopped {
                    log::info!("crank: another window came to the front, it stopped");
                    self.crank_says(if polish { "Inne okno: koniec" } else { "Another window: stopped" });
                }
                if over {
                    self.crank = None;
                }
                if over || faded || told.done + told.undone > 0 {
                    self.crank_changed();
                }
            }
        }
    }

    /// Whether `control` is the key the crank was begun with.
    pub(super) fn crank_on(&self, control: &str) -> Option<&Crank> {
        self.crank.as_ref().filter(|c| c.control == control)
    }

    /// The dial while the crank is on.
    pub(super) fn crank_svg(&self, rotation: i32) -> Option<String> {
        let c = self.crank.as_ref()?;
        let polish = self.lock().store.settings.language.starts_with("pl");
        let says = |en: &'static str, pl: &'static str| if polish { pl } else { en };
        Some(match &c.stage {
            Stage::Records { .. } => faces::moment(
                "circle-dot",
                says("Recording", "Nagrywam"),
                says("once, on keyboard", "raz, na klawiaturze"),
                Some(says("press: done", "wciśnij: gotowe")),
                None,
                1.0,
                (0, 0),
                "#ff5a4f",
                rotation,
            ),
            Stage::Turns { times, undone, .. } => {
                let under = if *undone > 0 { format!("{} {undone}", says("undone:", "cofnięte:")) } else { says("turn to repeat", "kręć, żeby powtórzyć").to_string() };
                faces::moment("refresh-cw", &format!("{times} ×"), &under, Some(says("press: stop", "wciśnij: koniec")), None, 1.0, (0, 0), "#6fe3ff", rotation)
            }
        })
    }

    /// The edge: red while it records, blue while it turns, green for a moment at each repeat.
    pub(super) fn crank_edge(&self, brightness: u8) -> Option<leds::Lights> {
        let colour: [u8; 3] = match &self.crank.as_ref()?.stage {
            Stage::Records { .. } => [255, 48, 36],
            Stage::Turns { flash: Some(_), .. } => [75, 224, 141],
            Stage::Turns { .. } => [40, 110, 130],
        };
        Some(leds::Lights::solid(vec![leds::scale(colour, f32::from(brightness.min(100)) / 100.0)]))
    }

    /// A press on a key with the crank's action; `id` with its page and gesture.
    pub(super) fn crank_fire(&mut self, id: &str, _: &Binding) {
        self.crank_press(id.split(':').next().unwrap_or(id));
    }
}

#[cfg(windows)]
mod platform {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetForegroundWindow, GetWindow, GetWindowThreadProcessId};

    pub fn front() -> isize {
        // SAFETY: a plain query.
        unsafe { GetForegroundWindow() }.0 as isize
    }

    /// Keys whose code the keypad has, too: without the mark they are the keypad's.
    fn extended(vk: u32) -> bool {
        matches!(vk, 0x21..=0x28 | 0x2C..=0x2E | 0x5B..=0x5D | 0x6F | 0x90 | 0xA3 | 0xA5)
    }

    fn key(vk: u32, down: bool) {
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if extended(vk) {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        // SAFETY: one input whose size goes with it.
        unsafe {
            let scan = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) as u16;
            let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk as u16), wScan: scan, dwFlags: flags, ..Default::default() } } };
            SendInput(&[input], size_of::<INPUT>() as i32);
        }
    }

    fn owner_of(window: isize) -> isize {
        // SAFETY: a plain query; a stale handle only fails.
        unsafe { GetWindow(HWND(window as *mut _), GW_OWNER) }.map_or(0, |w| w.0 as isize)
    }

    fn process_of(window: isize) -> u32 {
        let mut process = 0;
        // SAFETY: a plain query; a stale handle leaves the number at 0.
        unsafe { GetWindowThreadProcessId(HWND(window as *mut _), Some(&mut process)) };
        process
    }

    /// One round into `window` or a dialog of its own. False: neither is in front (any more), or `stop` was set; what
    /// was down is let go.
    pub fn send(window: isize, keys: &[(u32, bool, Duration)], stop: &AtomicBool) -> bool {
        super::type_round(keys, || !stop.load(Ordering::SeqCst) && super::belongs(front(), window, owner_of, process_of), key)
    }
}

/// The recorder is Windows' only so far (`docs/ROADMAP.md`).
#[cfg(not(windows))]
mod platform {
    pub fn front() -> isize {
        0
    }

    pub fn send(_: isize, _: &[(u32, bool, std::time::Duration)], _: &std::sync::atomic::AtomicBool) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(at: u64, vk: u32, down: bool) -> KeyEvent {
        KeyEvent { at, vk, down }
    }

    #[test]
    fn a_round_is_what_was_typed_without_the_thinking() {
        let keys = round(&[
            ev(0, 0xA2, false),    // let go of what was held before the recording
            ev(3000, 0x46, true),  // F
            ev(3080, 0x46, false), //
            ev(9000, 0xA2, true),  // a long thought, Ctrl
            ev(9100, 0x56, true),  // V
            ev(9150, 0x56, false), //
            ev(9200, 0xA2, false), //
            ev(9900, 0x28, true),  // Down, still held at the end
        ]);
        let codes: Vec<(u32, bool)> = keys.iter().map(|(vk, down, _)| (*vk, *down)).collect();
        assert_eq!(codes, [(0x46, true), (0x46, false), (0xA2, true), (0x56, true), (0x56, false), (0xA2, false), (0x28, true), (0x28, false)]);
        let ms: Vec<u128> = keys.iter().map(|(_, _, p)| p.as_millis()).collect();
        assert_eq!(ms[..7], [0, 25, 25, 25, 50, 50, 160], "after a shortcut the program gets its time");
        assert!(round(&[ev(5, 0x41, false)]).is_empty());
    }

    #[test]
    fn a_fast_turn_leaves_no_long_tail() {
        let h = Hand::new(0, false);
        let keys: Round = Arc::new(vec![(0x41, true, Duration::ZERO)]);
        h.waits.store(AHEAD, Ordering::SeqCst);
        h.does(Cmd::Again(keys.clone()));
        assert_eq!(h.waits.load(Ordering::SeqCst), AHEAD, "as many wait as may");
        h.waits.store(0, Ordering::SeqCst);
        h.does(Cmd::Again(keys));
        h.does(Cmd::Undo);
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(5));
            let t = h.told.lock().unwrap();
            if t.done + t.undone == 2 {
                assert!(t.done == 1 && !t.stopped);
                return;
            }
        }
        panic!("the hand did nothing");
    }

    #[test]
    #[cfg(windows)]
    fn nothing_is_sent_to_a_window_that_is_not_in_front() {
        let go = AtomicBool::new(false);
        assert!(!platform::send(1, &[(0x41, true, Duration::ZERO)], &go));
        assert!(!platform::send(0, &[(0x41, true, Duration::ZERO)], &go));
    }

    #[test]
    fn stop_ends_the_typing_and_lets_the_keys_up() {
        let keys = [(0xA2, true), (0x53, true), (0x53, false), (0xA2, false)].map(|(vk, down)| (vk, down, Duration::ZERO));
        let stop = AtomicBool::new(false);
        let mut typed = Vec::new();
        // the press comes while Ctrl and S are down
        let whole = type_round(
            &keys,
            || !stop.load(Ordering::SeqCst),
            |vk, down| {
                typed.push((vk, down));
                if vk == 0x53 {
                    stop.store(true, Ordering::SeqCst);
                }
            },
        );
        assert!(!whole);
        assert_eq!(typed, [(0xA2, true), (0x53, true), (0x53, false), (0xA2, false)]);

        let hand = Hand::new(0, false);
        let told = hand.stop.clone();
        assert!(!told.load(Ordering::SeqCst));
        drop(hand);
        assert!(told.load(Ordering::SeqCst), "the thread is told to type no round that waits");
    }

    #[test]
    fn a_dialog_of_the_recorded_window_is_let_in() {
        // 1 the program; 2 its Save as; 3 the Replace over that; 4 its other window; 5 another program's, owned by 1
        let owner = |w: isize| match w {
            2 | 5 => 1,
            3 => 2,
            _ => 0,
        };
        let process = |w: isize| if w == 5 { 20 } else { 10 };
        for front in [1, 2, 3] {
            assert!(belongs(front, 1, owner, process), "{front}");
        }
        for front in [0, 4, 5] {
            assert!(!belongs(front, 1, owner, process), "{front}");
        }
        assert!(!belongs(1, 2, owner, process), "the owner of the recorded window is another window");
        assert!(!belongs(6, 1, |_| 6, process), "a chain that turns in a circle ends");
        assert!(!belongs(0, 0, owner, process));
    }
}
