//! Monitor brightness over DDC/CI (the monitor's own setting, not a dimmed picture). Talking to a
//! monitor takes 50-200 ms, so a worker thread does it; the engine keeps the value it asked for
//! and shows that right away. Monitors without DDC/CI (most laptop panels, some TVs) are skipped;
//! on Linux KDE Plasma does the talking (`kscreen-doctor`).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crossbeam_channel::{Sender, unbounded};

/// Which monitors to change: all, or the n-th one (1-based, in the order the system lists them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Which {
    All,
    One(usize),
}

impl Which {
    pub fn from_param(s: &str) -> Which {
        s.parse::<usize>().ok().filter(|n| *n >= 1).map(Which::One).unwrap_or(Which::All)
    }
}

static WORKER: OnceLock<Sender<(Which, u32)>> = OnceLock::new();
/// Last value we set (or read) per target, 0..=100.
static KNOWN: Mutex<Option<HashMap<Which, f32>>> = Mutex::new(None);

fn worker() -> &'static Sender<(Which, u32)> {
    WORKER.get_or_init(|| {
        let (tx, rx) = unbounded::<(Which, u32)>();
        std::thread::Builder::new()
            .name("brightness".into())
            .spawn(move || {
                while let Ok(mut job) = rx.recv() {
                    // only the newest value per target matters when the dial spins
                    for next in rx.try_iter() {
                        if next.0 == job.0 {
                            job = next;
                        } else if let Err(e) = platform::set(job.0, job.1) {
                            log::warn!("brightness: {e}");
                        }
                    }
                    if let Err(e) = platform::set(job.0, job.1) {
                        log::warn!("brightness: {e}");
                    }
                }
            })
            .expect("spawn brightness thread");
        tx
    })
}

/// The brightness we believe the target has now, reading it from the monitor the first time.
pub fn get(which: Which) -> Result<f32, String> {
    if let Some(v) = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|k| k.get(&which)) {
        return Ok(*v);
    }
    let v = platform::get(which)? as f32;
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(which, v);
    Ok(v)
}

/// Ask for a new brightness (0..=100); returns at once, the worker talks to the monitor.
pub fn set(which: Which, value: f32) {
    let value = value.clamp(0.0, 100.0);
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(which, value);
    let _ = worker().send((which, value.round() as u32));
}

#[cfg(windows)]
mod platform {
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
    };
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::core::BOOL;

    use super::Which;

    unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the Vec passed by `with_monitors`, alive for the whole enumeration.
        let list = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
        list.push(monitor);
        BOOL(1)
    }

    /// Run `f` on every physical monitor of the target with its 1-based number; handles are freed after.
    fn with_monitors<T>(which: Which, mut f: impl FnMut(&PHYSICAL_MONITOR) -> Option<T>) -> Result<Vec<T>, String> {
        let mut displays: Vec<HMONITOR> = Vec::new();
        // SAFETY: the callback only pushes into `displays`, which outlives the call.
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut displays as *mut _ as isize));
        }
        let mut out = Vec::new();
        let mut number = 0usize;
        for display in displays {
            let mut count = 0u32;
            // SAFETY: plain dxva2 calls; the array is sized from the count and destroyed below.
            unsafe {
                if GetNumberOfPhysicalMonitorsFromHMONITOR(display, &mut count).is_err() || count == 0 {
                    continue;
                }
                let mut physical = vec![PHYSICAL_MONITOR::default(); count as usize];
                if GetPhysicalMonitorsFromHMONITOR(display, &mut physical).is_err() {
                    continue;
                }
                for m in &physical {
                    number += 1;
                    if which == Which::All || which == Which::One(number) {
                        out.extend(f(m));
                    }
                }
                let _ = DestroyPhysicalMonitors(&physical);
            }
        }
        Ok(out)
    }

    pub fn get(which: Which) -> Result<u32, String> {
        let values = with_monitors(which, |m| {
            let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
            // SAFETY: the handle is valid inside `with_monitors`.
            (unsafe { GetMonitorBrightness(m.hPhysicalMonitor, &mut min, &mut cur, &mut max) } != 0 && max > min).then(|| (cur - min) * 100 / (max - min))
        })?;
        values.first().copied().ok_or_else(|| "no monitor answers brightness over DDC/CI (laptop screens and some monitors do not)".into())
    }

    pub fn set(which: Which, value: u32) -> Result<(), String> {
        let done = with_monitors(which, |m| {
            let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
            // SAFETY: as above.
            unsafe {
                if GetMonitorBrightness(m.hPhysicalMonitor, &mut min, &mut cur, &mut max) == 0 || max <= min {
                    return None;
                }
                (SetMonitorBrightness(m.hPhysicalMonitor, min + (max - min) * value / 100) != 0).then_some(())
            }
        })?;
        if done.is_empty() { Err("no monitor took the brightness over DDC/CI".into()) } else { Ok(()) }
    }
}

/// macOS: the built-in screen (DisplayServices) first, then external monitors over DDC/CI
/// (Apple silicon), through `machw`.
#[cfg(target_os = "macos")]
mod platform {
    use super::Which;

    pub fn get(which: Which) -> Result<u32, String> {
        let index = match which {
            Which::All => 0,
            Which::One(n) => n - 1,
        };
        super::super::machw::get(index)
            .ok_or_else(|| if super::super::machw::monitors() == 0 { "no monitor whose brightness can be set".to_string() } else { format!("monitor {} did not answer", index + 1) })
    }

    pub fn set(which: Which, value: u32) -> Result<(), String> {
        let index = match which {
            Which::All => None,
            Which::One(n) => Some(n - 1),
        };
        if super::super::machw::set(index, value) {
            Ok(())
        } else {
            Err("no monitor took the brightness: an external one needs DDC/CI switched on in its own menu, and some connections (docks, some HDMI adapters) do not pass it".into())
        }
    }
}

/// Linux: KDE Plasma's own brightness control through `kscreen-doctor` (Plasma 6.2 or newer). KWin
/// drives DDC/CI for external monitors and the backlight for laptop panels, so HubDeck needs no
/// access to the I2C buses. The outputs are read again at each call: KDE's output numbers change
/// when monitors come and go. Other desktops are not supported yet.
#[cfg(target_os = "linux")]
mod platform {
    use super::Which;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// One monitor whose brightness Plasma can set: its kscreen output number and brightness.
    #[derive(Debug, PartialEq)]
    pub struct Output {
        pub id: u32,
        pub brightness: u32,
    }

    const NONE: &str = "no monitor whose brightness can be set: HubDeck sets it through KDE Plasma 6.2 or newer (kscreen-doctor); other Linux desktops are not supported yet";

    /// `kscreen-doctor` with a time limit, its output as text.
    fn kscreen(args: &[&str]) -> Result<String, String> {
        let mut child = Command::new("kscreen-doctor").args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => NONE.to_string(),
            _ => format!("kscreen-doctor would not start: {e}"),
        })?;
        let mut out = child.stdout.take().ok_or("kscreen-doctor gave no output")?;
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = out.read_to_string(&mut text);
            text
        });
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(10)),
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("kscreen-doctor did not answer in 5 s".into());
                }
                Err(e) => return Err(e.to_string()),
            }
        };
        let text = reader.join().unwrap_or_default();
        if status.success() { Ok(text) } else { Err(format!("kscreen-doctor failed ({status})")) }
    }

    /// The enabled outputs with brightness control in `kscreen-doctor -o`, in its order.
    pub fn parse(text: &str) -> Vec<Output> {
        // colors are written even into a pipe on some versions
        let mut clean = String::with_capacity(text.len());
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                clean.push(c);
            }
        }
        clean
            .split("Output:")
            .skip(1)
            .filter_map(|block| {
                // "Output: 1 DP-1 enabled connected ...", on one line or one word a line
                let mut words = block.split_whitespace();
                let id = words.next()?.parse().ok()?;
                let _name = words.next()?;
                if words.next() == Some("disabled") {
                    return None;
                }
                let after = block.split("Brightness control: supported, set to").nth(1)?;
                let brightness = after.trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
                Some(Output { id, brightness })
            })
            .collect()
    }

    fn outputs(which: Which) -> Result<Vec<Output>, String> {
        let all = parse(&kscreen(&["-o"])?);
        if all.is_empty() {
            return Err(NONE.into());
        }
        match which {
            Which::All => Ok(all),
            Which::One(n) => {
                let count = all.len();
                all.into_iter().nth(n - 1).map(|o| vec![o]).ok_or_else(|| format!("monitor {n} not found: KDE lists {count} whose brightness can be set"))
            }
        }
    }

    pub fn get(which: Which) -> Result<u32, String> {
        Ok(outputs(which)?[0].brightness)
    }

    pub fn set(which: Which, value: u32) -> Result<(), String> {
        for o in outputs(which)? {
            kscreen(&[&format!("output.{}.brightness.{}", o.id, value.min(100))])?;
        }
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::Which;

    pub fn get(_: Which) -> Result<u32, String> {
        Err("monitor brightness is not available on this system yet".into())
    }

    pub fn set(_: Which, _: u32) -> Result<(), String> {
        Err("monitor brightness is not available on this system yet".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads (never sets) the brightness of the attached monitors:
    /// `cargo test -p hubdeck read_brightness -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn read_brightness() {
        for which in [Which::All, Which::One(1), Which::One(2)] {
            println!("{which:?}: {:?}", platform::get(which));
        }
    }

    /// `kscreen-doctor -o` as Plasma 6 writes it: the enabled monitors with brightness control,
    /// colors and all; a disabled one and one without control are left out.
    #[cfg(target_os = "linux")]
    #[test]
    fn kscreen_outputs() {
        let text = "\x1b[01;32mOutput: \x1b[0;0m1 DP-1\n\tenabled\n\tconnected\n\tpriority 1\n\tDisplayPort\n\tHDR: disabled\n\tBrightness control: supported, set to 80% and dimming to 100%\n\
            Output: 2 HDMI-A-1\n\tdisabled\n\tconnected\n\tBrightness control: supported, set to 50%\n\
            Output: 3 eDP-1 enabled connected priority 2 Panel Brightness control: unsupported\n\
            Output: 4 DP-2 enabled connected priority 3 HDR: incapable Brightness control: supported, set to 35%\n";
        assert_eq!(platform::parse(text), vec![platform::Output { id: 1, brightness: 80 }, platform::Output { id: 4, brightness: 35 }]);
        assert!(platform::parse("").is_empty());
    }

    #[test]
    fn monitor_choice() {
        assert_eq!(Which::from_param("all"), Which::All);
        assert_eq!(Which::from_param("2"), Which::One(2));
        assert_eq!(Which::from_param("0"), Which::All);
    }
}
