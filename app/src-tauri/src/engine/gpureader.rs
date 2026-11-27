//! NVIDIA readings (load, temperature, memory) in a process of their own: `hubdeck --gpu-reader`.
//!
//! NVML is a part of the NVIDIA driver loaded into the process that asks it. After the PC wakes
//! from sleep it can fault inside `nvml.dll` (#15: an access violation there ended HubDeck 0.2.3
//! about 90 s after a wake, on an RTX 4090, three times). A fault in a driver's code cannot be
//! caught, so it is kept out of HubDeck: the reader prints one line a second, HubDeck reads the
//! lines, and when the reader dies HubDeck starts it again and carries on without GPU values
//! meanwhile. The reader ends by itself once HubDeck is gone (its stdin closes).

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const ARG: &str = "--gpu-reader";

/// How often the reader reads the card.
const EVERY: Duration = Duration::from_millis(1000);
/// A reading older than this is not shown (the reader stopped or hangs).
const FRESH: Duration = Duration::from_secs(3);
/// After the reader died: wait this long, or `SLOW_RESTART` after `MANY` deaths in `WINDOW`.
const RESTART: Duration = Duration::from_secs(5);
const SLOW_RESTART: Duration = Duration::from_secs(60);
const MANY: usize = 3;
const WINDOW: Duration = Duration::from_secs(10 * 60);

/// One reading of the first NVIDIA GPU; None where the driver did not tell.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub load: Option<f32>,
    pub temp: Option<f32>,
    /// Memory in use, 0..=100.
    pub vram: Option<f32>,
}

static LAST: Mutex<Option<(Instant, Reading)>> = Mutex::new(None);

/// The newest reading, if the reader gave one in the last few seconds.
pub fn latest() -> Option<Reading> {
    let last = *LAST.lock().unwrap_or_else(|e| e.into_inner());
    last.filter(|(at, _)| at.elapsed() < FRESH).map(|(_, r)| r)
}

fn field(v: Option<f32>) -> String {
    v.map_or("-".into(), |v| format!("{v:.1}"))
}

/// `gpu <load> <temp> <vram>`, `-` for a value the driver did not give.
fn line(r: &Reading) -> String {
    format!("gpu {} {} {}", field(r.load), field(r.temp), field(r.vram))
}

/// What a line from the reader says.
#[derive(Debug, PartialEq)]
enum Line {
    Reading(Reading),
    /// No NVIDIA GPU or driver here, and why: the reader has ended for good.
    None(String),
}

fn parse(text: &str) -> Option<Line> {
    let mut words = text.split_whitespace();
    match words.next()? {
        "gpu" => {
            let mut value = || words.next().and_then(|w| w.parse::<f32>().ok()).filter(|v| v.is_finite());
            Some(Line::Reading(Reading { load: value(), temp: value(), vram: value() }))
        }
        "none" => Some(Line::None(text.trim_start_matches("none").trim().to_string())),
        _ => None,
    }
}

/// `hubdeck --gpu-reader`: one line a second on stdout until HubDeck closes stdin.
pub fn run() {
    std::thread::spawn(|| {
        let mut buf = [0u8; 64];
        let mut stdin = std::io::stdin();
        while matches!(stdin.read(&mut buf), Ok(n) if n > 0) {}
        std::process::exit(0);
    });
    let mut out = std::io::stdout().lock();
    let nvml = match nvml_wrapper::Nvml::init() {
        Ok(n) => n,
        Err(e) => {
            let _ = writeln!(out, "none {e}").and_then(|_| out.flush());
            return;
        }
    };
    loop {
        let text = match nvml.device_by_index(0) {
            Ok(d) => line(&Reading {
                load: d.utilization_rates().ok().map(|u| u.gpu as f32),
                temp: d.temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu).ok().map(|t| t as f32),
                vram: d.memory_info().ok().filter(|m| m.total > 0).map(|m| m.used as f32 / m.total as f32 * 100.0),
            }),
            // a card that does not answer now (it may be coming back after a wake): no values
            Err(_) => line(&Reading::default()),
        };
        if writeln!(out, "{text}").and_then(|_| out.flush()).is_err() {
            return;
        }
        std::thread::sleep(EVERY);
    }
}

/// Keep a reader running for HubDeck (once, from the monitor thread). Not in tests, where the
/// program is the test binary; not on macOS, which has no NVIDIA driver.
pub fn start() {
    if cfg!(test) || cfg!(target_os = "macos") {
        return;
    }
    let _ = std::thread::Builder::new().name("gpu-reader".into()).spawn(supervise);
}

fn supervise() {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut deaths: Vec<Instant> = Vec::new();
    // "no NVIDIA here" is final only if no reader ever gave a reading (a driver still loading
    // after a wake can say so too)
    let mut ever_gave = false;
    loop {
        let mut cmd = Command::new(&exe);
        cmd.arg(ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                log::warn!("the NVIDIA reader did not start: {e}");
                return;
            }
        };
        // held while the reader runs: dropping it (or HubDeck ending) closes its stdin, so it ends
        let _stdin = child.stdin.take();
        let mut gave = false;
        let mut none = None;
        if let Some(stdout) = child.stdout.take() {
            for text in BufReader::new(stdout).lines() {
                let Ok(text) = text else { break };
                match parse(&text) {
                    Some(Line::Reading(r)) => {
                        if !gave {
                            log::info!("NVIDIA readings from their own process (pid {}): {r:?}", child.id());
                            gave = true;
                            ever_gave = true;
                        }
                        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), r));
                    }
                    Some(Line::None(why)) => none = Some(why),
                    None => {}
                }
            }
        }
        let status = child.wait();
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(why) = &none
            && !ever_gave
        {
            log::info!("no NVIDIA GPU readings ({why})");
            return;
        }
        deaths.retain(|t| t.elapsed() < WINDOW);
        deaths.push(Instant::now());
        let wait = if deaths.len() >= MANY { SLOW_RESTART } else { RESTART };
        log::warn!("the NVIDIA reader stopped ({}), {} in the last 10 min; starting it again in {wait:?}", status.map_or_else(|e| e.to_string(), |s| s.to_string()), deaths.len());
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_goes_through_its_line_and_back() {
        let r = Reading { load: Some(37.0), temp: Some(61.0), vram: Some(42.5) };
        assert_eq!(line(&r), "gpu 37.0 61.0 42.5");
        assert_eq!(parse(&line(&r)), Some(Line::Reading(r)));
        let partial = Reading { load: Some(3.0), temp: None, vram: None };
        assert_eq!(parse(&line(&partial)), Some(Line::Reading(partial)));
        assert_eq!(parse("gpu NaN x"), Some(Line::Reading(Reading::default())));
        assert_eq!(parse("none NVML not found"), Some(Line::None("NVML not found".into())));
        assert_eq!(parse("something else"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn an_old_reading_is_not_shown() {
        *LAST.lock().unwrap() = Some((Instant::now() - FRESH - Duration::from_millis(10), Reading { load: Some(1.0), ..Reading::default() }));
        assert_eq!(latest(), None);
        *LAST.lock().unwrap() = Some((Instant::now(), Reading { load: Some(2.0), ..Reading::default() }));
        assert_eq!(latest().and_then(|r| r.load), Some(2.0));
    }
}
