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

/// The monitors' names, in the order [`Which::One`] counts them, as last read; empty where the
/// system gives none (the window then offers "Monitor 1" to "Monitor 3").
pub fn names() -> Vec<String> {
    #[cfg(target_os = "linux")]
    return platform::names();
    #[cfg(not(target_os = "linux"))]
    Vec::new()
}

/// Read the monitors' names again, in the background: at start and each time the window asks
/// for the actions, so the list it gets is never slowed down by asking the system.
pub fn refresh_names() {
    #[cfg(target_os = "linux")]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        static READING: AtomicBool = AtomicBool::new(false);
        if !READING.swap(true, Ordering::AcqRel) {
            let spawned = std::thread::Builder::new().name("brightness names".into()).spawn(|| {
                let _ = platform::get(Which::All);
                READING.store(false, Ordering::Release);
            });
            if spawned.is_err() {
                READING.store(false, Ordering::Release);
            }
        }
    }
}

#[cfg(windows)]
pub(super) mod platform {
    use windows::Win32::Devices::Display::{
        CapabilitiesRequestAndCapabilitiesReply, DestroyPhysicalMonitors, GetCapabilitiesStringLength, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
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
    pub(in crate::engine) fn with_monitors<T>(which: Which, mut f: impl FnMut(&PHYSICAL_MONITOR) -> Option<T>) -> Result<Vec<T>, String> {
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

    pub(in crate::engine) fn descriptions() -> Vec<String> {
        with_monitors(Which::All, |monitor| {
            let description = monitor.szPhysicalMonitorDescription;
            let end = description.iter().position(|&unit| unit == 0).unwrap_or(description.len());
            let fallback = String::from_utf16_lossy(&description[..end]).trim().to_owned();
            if !fallback.is_empty() && !fallback.to_ascii_lowercase().starts_with("generic ") {
                return Some(fallback);
            }
            let mut len = 0;
            // SAFETY: the handle is valid inside the callback, and the reply buffer is sized by DXVA2.
            unsafe {
                if GetCapabilitiesStringLength(monitor.hPhysicalMonitor, &mut len) != 0 && (1..=65536).contains(&len) {
                    let mut reply = vec![0; len as usize];
                    if CapabilitiesRequestAndCapabilitiesReply(monitor.hPhysicalMonitor, &mut reply) != 0 {
                        let reply = String::from_utf8_lossy(&reply);
                        if let Some((model, _)) = reply.split_once("model(").and_then(|(_, rest)| rest.split_once(')')) {
                            let model = model.trim();
                            if !model.is_empty() {
                                return Some(model.to_owned());
                            }
                        }
                    }
                }
            }
            Some(String::new())
        }).unwrap_or_default()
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

    /// One monitor whose brightness Plasma can set: its kscreen output number, connector (`DP-1`)
    /// and brightness.
    #[derive(Debug, PartialEq)]
    pub struct Output {
        pub id: u32,
        pub connector: String,
        pub brightness: u32,
    }

    /// The names of the monitors last read, for the window's list.
    static NAMES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

    pub fn names() -> Vec<String> {
        NAMES.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// "DELL U2720Q (DP-1)": the model from the monitor's EDID, else the connector alone.
    fn label(connector: &str) -> String {
        let edid = std::fs::read_dir("/sys/class/drm").ok().and_then(|dir| {
            dir.flatten()
                .find(|e| e.file_name().to_str().and_then(|n| n.strip_prefix("card")).and_then(|n| n.split_once('-')).is_some_and(|(_, c)| c == connector))
                .and_then(|e| std::fs::read(e.path().join("edid")).ok())
        });
        match edid.as_deref().and_then(edid_model) {
            Some(model) => format!("{model} ({connector})"),
            None => connector.to_string(),
        }
    }

    /// The monitor name descriptor (tag 0xFC) of an EDID: up to 13 characters, ended by a newline.
    pub fn edid_model(edid: &[u8]) -> Option<String> {
        if edid.len() < 128 {
            return None;
        }
        [54, 72, 90, 108].iter().find_map(|&at| {
            let d = &edid[at..at + 18];
            if d[..3] != [0, 0, 0] || d[3] != 0xFC {
                return None;
            }
            let text: String = d[5..].iter().take_while(|&&b| b != b'\n' && b != 0).map(|&b| b as char).collect();
            Some(text.trim().to_string()).filter(|t| !t.is_empty())
        })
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
                // "Output: 1 DP-1 enabled connected ...", on one line or one word a line. Plasma 6.4 and
                // newer write the output's UUID after the connector, so `disabled` is not always the
                // third word. Only the words before `connected` count: "HDR: disabled" comes later.
                let mut words = block.split_whitespace();
                let id = words.next()?.parse().ok()?;
                let connector = words.next()?.to_string();
                if words.take_while(|w| !matches!(*w, "connected" | "disconnected")).any(|w| w == "disabled") {
                    return None;
                }
                let after = block.split("Brightness control: supported, set to").nth(1)?;
                let brightness = after.trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
                Some(Output { id, connector, brightness })
            })
            .collect()
    }

    fn outputs(which: Which) -> Result<Vec<Output>, String> {
        let all = parse(&kscreen(&["-o"])?);
        *NAMES.lock().unwrap_or_else(|e| e.into_inner()) = all.iter().map(|o| label(&o.connector)).collect();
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
        assert_eq!(platform::parse(text), vec![platform::Output { id: 1, connector: "DP-1".into(), brightness: 80 }, platform::Output { id: 4, connector: "DP-2".into(), brightness: 35 }]);
        assert!(platform::parse("").is_empty());
    }

    /// Plasma 6.4 and newer write `Output: <id> <name> <uuid>`: a disabled monitor is still left
    /// out, and "HDR: disabled" does not leave an enabled one out.
    #[cfg(target_os = "linux")]
    #[test]
    fn kscreen_outputs_with_a_uuid_leave_the_disabled_one_out() {
        let text = "Output: 1 DP-1 11111111-aaaa-bbbb-cccc-000000000001\n\tenabled\n\tconnected\n\tpriority 1\n\tDisplayPort\n\tHDR: disabled\n\tBrightness control: supported, set to 80% and dimming to 100%\n\
            Output: 2 HDMI-A-1 11111111-aaaa-bbbb-cccc-000000000002\n\tdisabled\n\tconnected\n\tpriority 0\n\tBrightness control: supported, set to 50% and dimming to 100%\n";
        let got = platform::parse(text);
        assert_eq!(got, vec![platform::Output { id: 1, connector: "DP-1".into(), brightness: 80 }], "a disabled output must be left out");
    }

    /// The model name in an EDID's descriptors, wherever it sits; none when it has no name.
    #[cfg(target_os = "linux")]
    #[test]
    fn edid_model_name() {
        let mut edid = vec![0u8; 128];
        // a serial number descriptor first, then the name, padded as EDIDs do
        edid[72..77].copy_from_slice(&[0, 0, 0, 0xFF, 0]);
        edid[77..83].copy_from_slice(b"ABC123");
        edid[90..95].copy_from_slice(&[0, 0, 0, 0xFC, 0]);
        edid[95..108].copy_from_slice(b"DELL U2720Q\n ");
        assert_eq!(platform::edid_model(&edid).as_deref(), Some("DELL U2720Q"));
        edid[93] = 0xFE;
        assert_eq!(platform::edid_model(&edid), None);
        assert_eq!(platform::edid_model(&edid[..100]), None);
    }

    #[test]
    fn monitor_choice() {
        assert_eq!(Which::from_param("all"), Which::All);
        assert_eq!(Which::from_param("2"), Which::One(2));
        assert_eq!(Which::from_param("0"), Which::All);
    }
}
