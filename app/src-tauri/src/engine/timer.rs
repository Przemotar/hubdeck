//! Countdown timers and clock faces for a single key or the dial. The engine keeps one timer per
//! control (a hold or double press of the same key reaches the same timer) and redraws a key when
//! its text changes; nothing here touches the hardware.

use std::time::{Duration, Instant};

/// Longest timer: the official app's limit (99 h 59 min 59 s).
pub const MAX: Duration = Duration::from_secs(359_999);

#[derive(Debug, Clone, PartialEq)]
pub struct Timer {
    pub total: Duration,
    /// Left when it was last paused (or the total, when never started).
    left: Duration,
    /// Running since then, with `left` remaining at that moment.
    running_since: Option<Instant>,
    /// The end was signalled (sound played) for this run.
    pub rang: bool,
}

/// What a press, a hold or a turn does to a timer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimerCmd {
    /// Start, pause or resume; once it ran out, back to the full time.
    StartPause,
    Reset,
    /// Detents of a knob or the dial: one minute each while it is not running.
    Adjust(i32),
    /// One more minute, running or not (the dial's double press).
    AddMinute,
}

impl Timer {
    pub fn new(total: Duration) -> Self {
        let total = total.min(MAX).max(Duration::from_secs(1));
        Self { total, left: total, running_since: None, rang: false }
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        match self.running_since {
            Some(since) => self.left.saturating_sub(now.duration_since(since)),
            None => self.left,
        }
    }

    pub fn running(&self) -> bool {
        self.running_since.is_some()
    }

    pub fn finished(&self, now: Instant) -> bool {
        self.remaining(now).is_zero()
    }

    pub fn apply(&mut self, cmd: TimerCmd, now: Instant) {
        match cmd {
            TimerCmd::StartPause if self.finished(now) => self.reset(),
            TimerCmd::StartPause => match self.running_since {
                Some(_) => {
                    self.left = self.remaining(now);
                    self.running_since = None;
                }
                None => self.running_since = Some(now),
            },
            TimerCmd::Reset => self.reset(),
            TimerCmd::AddMinute => {
                let left = self.remaining(now) + Duration::from_secs(60);
                self.total = (self.total + Duration::from_secs(60)).min(MAX);
                self.left = left.min(MAX);
                if self.running_since.is_some() {
                    self.running_since = Some(now);
                }
                self.rang = false;
            }
            TimerCmd::Adjust(_) if self.running() => {}
            TimerCmd::Adjust(d) => {
                let secs = (self.left.as_secs() as i64 + d as i64 * 60).clamp(60, MAX.as_secs() as i64);
                self.total = Duration::from_secs(secs as u64);
                self.left = self.total;
                self.rang = false;
            }
        }
    }

    fn reset(&mut self) {
        self.left = self.total;
        self.running_since = None;
        self.rang = false;
    }

    /// 0..=1 of the time left, for the ring on the dial.
    pub fn fraction(&self, now: Instant) -> f32 {
        self.remaining(now).as_secs_f32() / self.total.as_secs_f32().max(1.0)
    }

    pub fn label(&self, now: Instant) -> String {
        // round up, so "0:00" shows only once it really ran out
        let left = self.remaining(now);
        let secs = left.as_secs() + u64::from(left.subsec_nanos() > 0);
        format_secs(secs)
    }
}

/// `4:05`, `1:02:03`.
pub fn format_secs(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// The timer's length from its params (`minutes`, `seconds`).
pub fn total_of(params: &serde_json::Value) -> Duration {
    let n = |k: &str, d: f64| super::actions::param_f64(params, k, d).max(0.0) as u64;
    Duration::from_secs(n("minutes", 5.0) * 60 + n("seconds", 0.0)).min(MAX).max(Duration::from_secs(1))
}

/// A pomodoro as a binding sets it up (`focus`, `short`, `long` in minutes, `rounds`).
pub fn pomodoro_of(params: &serde_json::Value) -> Pomodoro {
    let mins = |k: &str, d: f64| Duration::from_secs((super::actions::param_f64(params, k, d).clamp(1.0, 180.0) * 60.0) as u64);
    Pomodoro::new(mins("focus", 25.0), mins("short", 5.0), mins("long", 15.0), super::actions::param_f64(params, "rounds", 4.0).clamp(1.0, 12.0) as u8)
}

/// A clock face: the main text and the date line (None when only one is shown).
/// `show`: `time`, `timeDate`, `date`; `hours`: `24` or `12`.
pub fn clock_text(now: chrono::NaiveDateTime, show: &str, hours: &str) -> (String, Option<String>) {
    let time = if hours == "12" { now.format("%-I:%M%p").to_string() } else { now.format("%H:%M").to_string() };
    let date = super::localize::date(now, "%a %-d %b");
    match show {
        "date" => (super::localize::date(now, "%a %-d"), Some(super::localize::date(now, "%B %Y"))),
        "timeDate" => (time, Some(date)),
        "seconds" => (if hours == "12" { now.format("%-I:%M:%S").to_string() } else { now.format("%H:%M:%S").to_string() }, Some(date)),
        "week" => (super::localize::date(now, "Week %V"), Some(super::localize::date(now, "Day %-j of %Y"))),
        _ => (time, None),
    }
}

/// The places a clock can show (#25), west to east: the IANA zone and the city on the face.
pub const ZONES: &[(&str, &str)] = &[
    ("Pacific/Honolulu", "Honolulu"),
    ("America/Anchorage", "Anchorage"),
    ("America/Los_Angeles", "Los Angeles"),
    ("America/Phoenix", "Phoenix"),
    ("America/Denver", "Denver"),
    ("America/Chicago", "Chicago"),
    ("America/Mexico_City", "Mexico City"),
    ("America/New_York", "New York"),
    ("America/Toronto", "Toronto"),
    ("America/Bogota", "Bogota"),
    ("America/Halifax", "Halifax"),
    ("America/Santiago", "Santiago"),
    ("America/St_Johns", "St. John's"),
    ("America/Sao_Paulo", "São Paulo"),
    ("America/Argentina/Buenos_Aires", "Buenos Aires"),
    ("Etc/UTC", "UTC"),
    ("Atlantic/Reykjavik", "Reykjavik"),
    ("Europe/London", "London"),
    ("Europe/Lisbon", "Lisbon"),
    ("Europe/Paris", "Paris"),
    ("Europe/Berlin", "Berlin"),
    ("Europe/Madrid", "Madrid"),
    ("Europe/Rome", "Rome"),
    ("Europe/Warsaw", "Warsaw"),
    ("Africa/Lagos", "Lagos"),
    ("Europe/Athens", "Athens"),
    ("Europe/Kyiv", "Kyiv"),
    ("Africa/Cairo", "Cairo"),
    ("Africa/Johannesburg", "Johannesburg"),
    ("Asia/Jerusalem", "Jerusalem"),
    ("Europe/Istanbul", "Istanbul"),
    ("Africa/Nairobi", "Nairobi"),
    ("Asia/Riyadh", "Riyadh"),
    ("Asia/Dubai", "Dubai"),
    ("Asia/Karachi", "Karachi"),
    ("Asia/Kolkata", "Mumbai / Delhi"),
    ("Asia/Kathmandu", "Kathmandu"),
    ("Asia/Dhaka", "Dhaka"),
    ("Asia/Bangkok", "Bangkok"),
    ("Asia/Jakarta", "Jakarta"),
    ("Asia/Shanghai", "Beijing / Shanghai"),
    ("Asia/Hong_Kong", "Hong Kong"),
    ("Asia/Singapore", "Singapore"),
    ("Asia/Manila", "Manila"),
    ("Australia/Perth", "Perth"),
    ("Asia/Seoul", "Seoul"),
    ("Asia/Tokyo", "Tokyo"),
    ("Australia/Adelaide", "Adelaide"),
    ("Australia/Brisbane", "Brisbane"),
    ("Australia/Sydney", "Sydney"),
    ("Pacific/Auckland", "Auckland"),
];

/// The city of a zone id, as the face says it ("Mumbai / Delhi" -> "Mumbai").
fn city(zone: &str) -> &'static str {
    ZONES.iter().find(|(z, _)| *z == zone).map_or("", |(_, name)| name.split(" / ").next().unwrap_or(name))
}

/// The time now in `zone`; None for the computer's own time ("" or a zone this version does not know).
pub fn in_zone(zone: &str, now: chrono::DateTime<chrono::Utc>) -> Option<chrono::NaiveDateTime> {
    zone.parse::<chrono_tz::Tz>().ok().map(|tz| now.with_timezone(&tz).naive_local())
}

/// What fits on a key's second line; longer text ends in "…", and on the first try that was the hour
/// ("New York -1 16…").
const LINE: usize = 14;

/// `text`, with `+1` when it is already tomorrow there (`-1`: still yesterday) if the line has room for it.
fn with_day(text: String, there: chrono::NaiveDateTime, here: chrono::NaiveDateTime) -> String {
    match (there.date() - here.date()).num_days() {
        d if d != 0 && text.chars().count() + 3 <= LINE => format!("{text} {d:+}"),
        _ => text,
    }
}

/// A clock face that may show another place (`zone`) and a second one under it (`zone2`); either may be
/// "" = none. `local` is the computer's own time.
pub fn world_clock(now: chrono::DateTime<chrono::Utc>, local: chrono::NaiveDateTime, show: &str, hours: &str, zone: &str, zone2: &str) -> (String, Option<String>) {
    let there = in_zone(zone, now);
    let (main, line) = clock_text(there.unwrap_or(local), show, hours);
    // the second place takes the second line; the first one's city then has no room
    if let Some(other) = in_zone(zone2, now) {
        return (main, Some(with_day(format!("{} {}", clock_text(other, "time", hours).0, city(zone2)), other, there.unwrap_or(local))));
    }
    match there {
        Some(t) if show == "timeDate" || show == "seconds" => (main, Some(format!("{} · {}", city(zone), super::localize::date(t, "%a %-d")))),
        Some(t) if !matches!(show, "date" | "week") => (main, Some(with_day(city(zone).to_string(), t, local))),
        _ => (main, line),
    }
}

/// A pomodoro on one control (owner's pick P1, 2026-10-14): focus, a short break, again; after
/// `rounds` focus sessions a long break. A phase that ends rings and waits for a press.
#[derive(Debug, Clone, PartialEq)]
pub struct Pomodoro {
    pub focus: Duration,
    pub short: Duration,
    pub long: Duration,
    pub rounds: u8,
    /// Focus sessions finished in this set.
    pub done: u8,
    pub on_break: bool,
    pub timer: Timer,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PomodoroCmd {
    StartPause,
    /// On to the next phase (a break now, or the next focus).
    Skip,
    /// Back to the first focus session.
    Reset,
    /// Detents: the focus length, a minute each, while it is not running.
    Adjust(i32),
}

impl Pomodoro {
    pub fn new(focus: Duration, short: Duration, long: Duration, rounds: u8) -> Self {
        Self { focus, short, long, rounds: rounds.clamp(1, 12), done: 0, on_break: false, timer: Timer::new(focus) }
    }

    /// The phase after this one, paused.
    pub fn advance(&mut self) {
        if self.on_break {
            self.on_break = false;
            if self.done >= self.rounds {
                self.done = 0;
            }
            self.timer = Timer::new(self.focus);
        } else {
            self.done = (self.done + 1).min(self.rounds);
            self.on_break = true;
            self.timer = Timer::new(if self.done >= self.rounds { self.long } else { self.short });
        }
    }

    pub fn apply(&mut self, cmd: PomodoroCmd, now: Instant) {
        match cmd {
            PomodoroCmd::StartPause => self.timer.apply(TimerCmd::StartPause, now),
            PomodoroCmd::Skip => self.advance(),
            PomodoroCmd::Reset => *self = Pomodoro::new(self.focus, self.short, self.long, self.rounds),
            PomodoroCmd::Adjust(_) if self.timer.running() || self.on_break => {}
            PomodoroCmd::Adjust(d) => {
                let mins = (self.focus.as_secs() as i64 / 60 + d as i64).clamp(1, 180) as u64;
                self.focus = Duration::from_secs(mins * 60);
                self.timer = Timer::new(self.focus);
            }
        }
    }

    /// The phase's name: `Focus`, `Break`, `Long break` (Polish too).
    pub fn phase(&self, polish: bool) -> &'static str {
        match (self.on_break, self.done >= self.rounds, polish) {
            (false, _, false) => "Focus",
            (false, _, true) => "Skupienie",
            (true, false, false) => "Break",
            (true, false, true) => "Przerwa",
            (true, true, false) => "Long break",
            (true, true, true) => "Długa przerwa",
        }
    }
}

/// What turning a clock flips through.
pub const CLOCK_VIEWS: [&str; 4] = ["timeDate", "seconds", "date", "week"];

/// A clock's own state on one control (the dial's gestures): what it shows, the hours, a stopwatch.
#[derive(Debug, Clone, Default)]
pub struct ClockState {
    /// An index into `CLOCK_VIEWS` once turned; None = the binding's own setting.
    pub view: Option<usize>,
    /// 12-hour (true) or 24-hour once switched; None = the binding's own setting.
    pub h12: Option<bool>,
    since: Option<Instant>,
    acc: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClockCmd {
    /// Start or stop the stopwatch.
    Stopwatch,
    StopwatchReset,
    /// Flip through the views (detents).
    View(i32),
    /// 12 <-> 24 hours.
    Hours,
}

impl ClockState {
    /// The stopwatch's time, while it runs or after it stopped (None once reset).
    pub fn stopwatch(&self, now: Instant) -> Option<Duration> {
        (self.since.is_some() || !self.acc.is_zero()).then(|| self.acc + self.since.map(|s| now.saturating_duration_since(s)).unwrap_or_default())
    }

    pub fn running(&self) -> bool {
        self.since.is_some()
    }

    pub fn apply(&mut self, cmd: ClockCmd, now: Instant, own_view: &str, own_h12: bool) {
        match cmd {
            ClockCmd::Stopwatch => match self.since.take() {
                Some(s) => self.acc += now.saturating_duration_since(s),
                None => self.since = Some(now),
            },
            ClockCmd::StopwatchReset => (self.since, self.acc) = (None, Duration::ZERO),
            ClockCmd::View(d) => {
                let n = CLOCK_VIEWS.len() as i32;
                let at = self.view.unwrap_or_else(|| CLOCK_VIEWS.iter().position(|v| *v == own_view).unwrap_or(0)) as i32;
                self.view = Some((at + d).rem_euclid(n) as usize);
            }
            ClockCmd::Hours => self.h12 = Some(!self.h12.unwrap_or(own_h12)),
        }
    }
}

/// A stopwatch's time: `1:05.3` under an hour, `1:02:05` after.
pub fn stopwatch_text(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}.{}", s / 60, s % 60, d.subsec_millis() / 100) }
}

/// Play the end-of-timer sound without blocking the engine.
pub fn ring() {
    std::thread::spawn(|| {
        #[cfg(windows)]
        {
            use windows::Win32::System::Diagnostics::Debug::MessageBeep;
            use windows::Win32::UI::WindowsAndMessaging::MB_ICONEXCLAMATION;
            for _ in 0..3 {
                // SAFETY: plays the system's own sound; no pointers involved.
                let _ = unsafe { MessageBeep(MB_ICONEXCLAMATION) };
                std::thread::sleep(Duration::from_millis(600));
            }
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("afplay").arg("/System/Library/Sounds/Glass.aiff").status();
        }
        #[cfg(target_os = "linux")]
        {
            // The sound module plays it (rodio: ALSA, PipeWire or PulseAudio, whatever the desktop has).
            // The file lives in the user's own runtime folder, which no other user can write to.
            let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
            let file = dir.join("hubdeck-timer-alarm.wav");
            if !file.exists() {
                let _ = std::fs::write(&file, alarm_wav());
            }
            super::sound::send(super::sound::Cmd::Play { file: file.to_string_lossy().into_owned(), volume: 0.8, device: String::new(), mode: super::sound::Mode::Restart });
        }
    });
}

/// Three short beeps (880 Hz, 16-bit mono WAV), each faded in and out so that it does not click.
#[cfg(target_os = "linux")]
fn alarm_wav() -> Vec<u8> {
    const RATE: u32 = 44_100;
    let (beep, gap) = ((RATE as f32 * 0.18) as usize, (RATE as f32 * 0.12) as usize);
    let mut samples: Vec<i16> = Vec::new();
    for _ in 0..3 {
        for n in 0..beep {
            let fade = (n.min(beep - n) as f32 / (RATE as f32 * 0.01)).min(1.0);
            let wave = (2.0 * std::f32::consts::PI * 880.0 * n as f32 / RATE as f32).sin();
            samples.push((wave * fade * 0.5 * i16::MAX as f32) as i16);
        }
        samples.extend(std::iter::repeat_n(0, gap));
    }
    let data = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_shows_other_places() {
        use chrono::TimeZone;
        let utc = |m, d, h, min| chrono::Utc.with_ymd_and_hms(2026, m, d, h, min, 0).unwrap();
        // a December evening in Warsaw
        let now = utc(12, 15, 20, 5);
        let local = in_zone("Europe/Warsaw", now).unwrap();
        let face = |show, hours, zone, zone2| world_clock(now, local, show, hours, zone, zone2);
        assert_eq!(face("time", "24", "", ""), ("21:05".into(), None), "as before without a zone");
        assert_eq!(face("timeDate", "24", "", "").1.as_deref(), Some("Tue 15 Dec"));
        assert_eq!(face("time", "24", "America/New_York", ""), ("15:05".into(), Some("New York".into())));
        assert_eq!(face("time", "12", "Asia/Kolkata", ""), ("1:35AM".into(), Some("Mumbai +1".into())), "half an hour off, and tomorrow");
        assert_eq!(face("timeDate", "24", "Asia/Tokyo", ""), ("05:05".into(), Some("Tokyo · Wed 16".into())));
        // two places on one key
        assert_eq!(face("time", "24", "", "Asia/Tokyo"), ("21:05".into(), Some("05:05 Tokyo +1".into())));
        assert_eq!(face("time", "24", "America/New_York", "Europe/London"), ("15:05".into(), Some("20:05 London".into())));
        // the hour is never what a narrow key cuts off: it comes first, the day's mark only where it fits
        assert_eq!(face("time", "24", "Asia/Tokyo", "America/New_York").1.as_deref(), Some("15:05 New York"));
        assert_eq!(face("time", "24", "", "America/Argentina/Buenos_Aires").1.as_deref(), Some("17:05 Buenos Aires"));
        // a date or the week stays what it says, there
        assert_eq!(face("date", "24", "Asia/Tokyo", "").0, "Wed 16");
        // summer time: New York is 5 h behind London in winter, 4 h in the weeks between their changes
        let march = utc(3, 20, 12, 0);
        assert_eq!(world_clock(march, local, "time", "24", "America/New_York", "").0, "08:00");
        // a zone from a newer version's profile: the computer's own time, never a wrong one
        assert_eq!(face("time", "24", "Mars/Olympus", ""), ("21:05".into(), None));
    }

    #[test]
    fn every_zone_offered_is_known_and_named_once() {
        let mut names = std::collections::HashSet::new();
        for (zone, name) in ZONES {
            assert!(in_zone(zone, chrono::Utc::now()).is_some(), "{zone}");
            assert!(names.insert(*name), "{name} twice");
        }
    }

    #[test]
    fn a_pomodoro_goes_focus_break_and_a_long_break_after_its_rounds() {
        let m = |n: u64| Duration::from_secs(n * 60);
        let mut p = Pomodoro::new(m(25), m(5), m(15), 2);
        let now = Instant::now();
        assert_eq!((p.on_break, p.timer.total), (false, m(25)));
        p.apply(PomodoroCmd::Adjust(5), now);
        assert_eq!(p.focus, m(30), "turning sets the focus while stopped");
        p.advance();
        assert_eq!((p.on_break, p.done, p.timer.total), (true, 1, m(5)));
        assert!(!p.timer.running(), "a new phase waits for a press");
        p.advance();
        assert_eq!((p.on_break, p.timer.total), (false, m(30)));
        p.advance();
        assert_eq!((p.done, p.timer.total, p.phase(false)), (2, m(15), "Long break"));
        p.advance();
        assert_eq!((p.done, p.on_break), (0, false), "after the long break a new set");
        p.apply(PomodoroCmd::Skip, now);
        p.apply(PomodoroCmd::Reset, now);
        assert_eq!((p.done, p.on_break, p.timer.total), (0, false, m(30)));
    }
    use serde_json::json;

    #[test]
    fn timer_runs_pauses_and_resets() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut t = Timer::new(Duration::from_secs(90));
        assert_eq!(t.label(t0), "1:30");
        t.apply(TimerCmd::StartPause, t0);
        assert_eq!(t.label(at(31)), "0:59");
        t.apply(TimerCmd::StartPause, at(31)); // pause
        assert_eq!(t.label(at(100)), "0:59", "paused time stands still");
        t.apply(TimerCmd::StartPause, at(100)); // resume
        assert!(t.finished(at(160)));
        assert_eq!(t.label(at(160)), "0:00");
        t.apply(TimerCmd::StartPause, at(161));
        assert_eq!(t.label(at(200)), "1:30", "a finished timer goes back to the full time");
        assert!(!t.running());
    }

    #[test]
    fn turning_sets_minutes_only_while_stopped() {
        let t0 = Instant::now();
        let mut t = Timer::new(Duration::from_secs(300));
        t.apply(TimerCmd::Adjust(2), t0);
        assert_eq!(t.label(t0), "7:00");
        t.apply(TimerCmd::Adjust(-20), t0);
        assert_eq!(t.label(t0), "1:00", "never below a minute");
        t.apply(TimerCmd::StartPause, t0);
        t.apply(TimerCmd::Adjust(5), t0);
        assert_eq!(t.total, Duration::from_secs(60));
    }

    #[test]
    fn lengths_and_labels() {
        assert_eq!(total_of(&json!({"minutes": 1, "seconds": 30})), Duration::from_secs(90));
        assert_eq!(total_of(&json!({})), Duration::from_secs(300));
        assert_eq!(total_of(&json!({"minutes": 0, "seconds": 0})), Duration::from_secs(1));
        assert_eq!(format_secs(3723), "1:02:03");
        let t = chrono::NaiveDate::from_ymd_opt(2026, 10, 11).unwrap().and_hms_opt(21, 5, 0).unwrap();
        assert_eq!(clock_text(t, "time", "24"), ("21:05".into(), None));
        assert_eq!(clock_text(t, "time", "12").0, "9:05PM");
        assert_eq!(clock_text(t, "timeDate", "24"), ("21:05".into(), Some("Sun 11 Oct".into())));
        assert_eq!(clock_text(t, "date", "24"), ("Sun 11".into(), Some("October 2026".into())));
    }
}
