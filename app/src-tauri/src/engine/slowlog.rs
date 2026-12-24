//! When the deck went slower than it can, and why (owner, 2026-12-21: to collect when the deck or the app
//! stutters). The log's `deck:` line says how fast it was, not whether that was as fast as it could be. Here a line
//! of JSON goes to `slow.jsonl` beside the log for every ten seconds in which a moving screen fell under its own
//! pace or stood for a fifth of a second, with the most likely cause and what the PC was doing; a module that left
//! USB and a window that stuttered get a line, too. `scripts/slow-report.py` reads it. Test builds only: nothing of
//! this is written on users' computers.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

static FILE: OnceLock<PathBuf> = OnceLock::new();
/// Then the file becomes `slow-old.jsonl`.
const FULL: u64 = 1024 * 1024;
/// Under this share of its pace a screen is slow.
const SLOW: f32 = 0.88;
/// A picture that stands this long is seen as a stop.
const STOOD: Duration = Duration::from_millis(200);
/// Waits that end this late (ms, the middle one) are the system's coarse clock.
const LATE: f32 = 6.0;
/// What the living deck aims at on both screens.
const PACE: f32 = 24.0;

/// Where the lines go; only a test build has a place for them.
pub fn keep_in(dir: PathBuf) {
    if option_env!("HUBDECK_TEST_BUILD").is_some() {
        let _ = FILE.set(dir.join("slow.jsonl"));
    }
}

pub fn write(mut line: Value) {
    let Some(file) = FILE.get() else { return };
    line["at"] = json!(chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
    if std::fs::metadata(file).is_ok_and(|m| m.len() > FULL) {
        let _ = std::fs::rename(file, file.with_file_name("slow-old.jsonl"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{line}");
    }
}

/// One screen in the ten seconds: whether it moved all of them, and its longest stop.
#[derive(Default)]
struct Moving {
    broken: bool,
    last: Option<Instant>,
    stood: Duration,
}

/// What the engine's loop tells while it runs; keys, then the dial.
#[derive(Default)]
pub struct Watch {
    screens: [Moving; 2],
    /// How late each wait ended, ms.
    late: Vec<f32>,
}

/// A screen's numbers for the ten seconds, as the log's `deck:` line has them.
#[derive(Clone, Copy)]
pub struct Rate {
    pub drawn: f32,
    pub draw_ms: f32,
    pub send_ms: f32,
}

impl Watch {
    pub fn waited(&mut self, asked: Duration, took: Duration) {
        self.late.push(took.saturating_sub(asked).as_secs_f32() * 1000.0);
    }

    /// Whether the keys and the dial are to move now.
    pub fn moving(&mut self, keys: bool, dial: bool) {
        for (s, on) in self.screens.iter_mut().zip([keys, dial]) {
            if !on {
                (s.broken, s.last) = (true, None);
            }
        }
    }

    pub fn drawn(&mut self, dial: bool, now: Instant) {
        let s = &mut self.screens[usize::from(dial)];
        if let Some(last) = s.last.replace(now) {
            s.stood = s.stood.max(now.duration_since(last));
        }
    }

    /// The ten seconds are over: the line, if one of the screens was slow. `cpu`: the whole PC's, %.
    pub fn end(&mut self, rates: [Rate; 2], cpu: Option<f32>) -> Option<Value> {
        let was = std::mem::take(self);
        // the stop may reach over the end of these ten seconds
        for (s, old) in self.screens.iter_mut().zip(&was.screens) {
            s.last = old.last;
        }
        let mut late = was.late;
        late.sort_by(f32::total_cmp);
        let late_mid = late.get(late.len() / 2).copied().unwrap_or(0.0);
        let mut line = json!({"late_ms": round(late_mid), "late_max_ms": round(late.last().copied().unwrap_or(0.0))});
        let (mut slow, mut heavy) = (false, false);
        for ((name, s), r) in ["keys", "dial"].into_iter().zip(&was.screens).zip(rates) {
            // a big picture takes its time over USB: that is its pace, not a fault
            let pace = if r.send_ms > 0.0 { PACE.min(1000.0 / r.send_ms) } else { PACE };
            if s.broken || r.drawn == 0.0 || (r.drawn >= pace * SLOW && s.stood < STOOD) {
                continue;
            }
            slow = true;
            heavy |= r.draw_ms > 500.0 / pace;
            line[name] = json!({"rate": round(r.drawn), "pace": round(pace), "stood_ms": s.stood.as_millis() as u64, "draw_ms": round(r.draw_ms), "send_ms": round(r.send_ms)});
        }
        if !slow {
            return None;
        }
        line["cause"] = json!(if late_mid > LATE {
            "clock"
        } else if cpu.is_some_and(|c| c >= 90.0) {
            "pc busy"
        } else if heavy {
            "drawing"
        } else {
            "unknown"
        });
        Some(line)
    }
}

fn round(v: f32) -> f64 {
    (f64::from(v) * 10.0).round() / 10.0
}

/// The window's own count of its slow frames (`main.tsx`, every 5 s): a line when it stuttered.
pub fn window(message: &str) {
    let over = message.strip_prefix("smoothness:").and_then(|m| m.split(", ").find_map(|p| p.strip_suffix(" over 50 ms"))).and_then(|n| n.trim().parse::<u32>().ok());
    if over.is_some_and(|n| n >= 3) {
        write(json!({"stutter": message}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FINE: Rate = Rate { drawn: 23.8, draw_ms: 5.0, send_ms: 10.0 };
    /// A scene of much detail on the keys: 137 KB take 63 ms, so 16 a second is all there is.
    const BIG: Rate = Rate { drawn: 16.5, draw_ms: 6.0, send_ms: 63.0 };

    #[test]
    fn a_screen_at_its_own_pace_leaves_no_line() {
        assert_eq!(Watch::default().end([BIG, FINE], Some(99.0)), None);
    }

    #[test]
    fn a_slow_dial_names_its_cause() {
        let slow = Rate { drawn: 16.3, ..FINE };
        let mut w = Watch::default();
        w.waited(Duration::from_millis(50), Duration::from_millis(62));
        let line = w.end([BIG, slow], Some(99.0)).unwrap();
        assert_eq!((line["cause"].as_str(), line["dial"]["rate"].as_f64()), (Some("clock"), Some(16.3)));
        assert!(line.get("keys").is_none());
        assert_eq!(Watch::default().end([BIG, slow], Some(95.0)).unwrap()["cause"], "pc busy");
        assert_eq!(Watch::default().end([BIG, Rate { draw_ms: 30.0, ..slow }], Some(40.0)).unwrap()["cause"], "drawing");
    }

    #[test]
    fn a_stop_counts_and_a_still_screen_does_not() {
        let t = Instant::now();
        let mut w = Watch::default();
        w.drawn(true, t);
        w.drawn(true, t + Duration::from_millis(400));
        assert_eq!(w.end([BIG, FINE], None).unwrap()["dial"]["stood_ms"], 400);
        // the dial stood still for a part of the time: its low rate means nothing
        w.moving(true, false);
        assert_eq!(w.end([BIG, Rate { drawn: 3.0, ..FINE }], None), None);
    }
}
