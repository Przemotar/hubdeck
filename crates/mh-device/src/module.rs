use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use hidapi::HidDevice;
use mh_protocol::report::{self, FEATURE_LEN};
use mh_protocol::{ModuleKind, Query, Report, descriptor};
use parking_lot::FairMutex;

#[cfg(windows)]
use crate::overlapped::Pipelined;
#[cfg(target_os = "macos")]
use crate::pictures::Pipelined;
use crate::{Error, ModuleId, Result};

/// Time a module gets to switch to software mode before it is read (see `initialize`).
const MODE_SETTLE: Duration = Duration::from_millis(600);

/// Read timeout while holding the device lock; bounds how long a write waits for a reader.
pub(crate) const READ_SLICE: Duration = Duration::from_millis(20);

/// How many input reports a module sent: a base or a fader that reports while nobody touches it keeps
/// Windows' idle time at zero, so the screen never turns off (#26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heard {
    /// Since the module was opened.
    pub total: u64,
    /// In the last whole minute.
    pub minute: u32,
    at: Instant,
    now: u32,
}

impl Heard {
    fn new(at: Instant) -> Self {
        Heard { total: 0, minute: 0, at, now: 0 }
    }

    /// The count as it stands at `at`, after `reports` more.
    fn after(mut self, reports: u32, at: Instant) -> Self {
        let passed = at.duration_since(self.at);
        if passed >= Duration::from_secs(60) {
            // nothing came for a whole minute after the one being counted: that one was silent
            self.minute = if passed < Duration::from_secs(120) { self.now } else { 0 };
            (self.at, self.now) = (at, 0);
        }
        self.now += reports;
        self.total += u64::from(reports);
        self
    }
}

/// An open module. Reads and writes share one handle behind a mutex: the reader holds it for
/// at most [`READ_SLICE`], so writers interleave between reads.
///
/// Firmware bug (keys and dial, verified 2026-10-09): reading any feature report while the
/// module is in hardware mode wedges it until its power is cycled (the module is pulled off
/// the base): every later feature read comes back empty and its USB strings turn to garbage.
/// [`Module::query`] therefore refuses to read keys or dial outside software mode.
pub struct Module {
    pub id: ModuleId,
    /// Output report length including the report id, read from the HID descriptor.
    pub output_len: usize,
    /// The USB controller and the port numbers from its root hub, e.g. `[6, 1, 4, 3]`; see [`crate::location`].
    pub usb: Option<crate::location::UsbPlace>,
    /// Fair: the reader re-locks right after every 20 ms read, an unfair lock starves writers.
    device: FairMutex<HidDevice>,
    /// A second handle for output reports only (Windows): writes never wait for the reader's
    /// slice. Through the shared handle one 64-byte LED color took 34.8 ms on the owner's base
    /// (2026-10-19), through a handle of its own 2.7 ms (`tests/output_timing.rs`).
    writer: Option<FairMutex<HidDevice>>,
    /// Pictures several reports at a time (keys and dial; Windows `overlapped.rs`, macOS
    /// `pictures.rs`).
    #[cfg(any(windows, target_os = "macos"))]
    pictures: Option<FairMutex<Pipelined>>,
    /// Handed back to its firmware at exit: nothing more is sent (a picture after that, while the
    /// app was closing, may be what left a dial refusing commands on the next start, 2026-10-13).
    released: AtomicBool,
    software_mode: AtomicBool,
    heard: FairMutex<Heard>,
}

impl Module {
    pub(crate) fn new(kind: ModuleKind, serial: String, device: HidDevice) -> Self {
        let mut buf = [0u8; 4096];
        let output_len = device.get_report_descriptor(&mut buf).ok().and_then(|n| descriptor::output_report_len(&buf[..n], 0x02)).unwrap_or(64);
        Self {
            id: ModuleId { kind, serial },
            output_len,
            usb: None,
            device: FairMutex::new(device),
            writer: None,
            #[cfg(any(windows, target_os = "macos"))]
            pictures: None,
            software_mode: AtomicBool::new(false),
            released: AtomicBool::new(false),
            heard: FairMutex::new(Heard::new(Instant::now())),
        }
    }

    /// Output reports go through this handle (the same device opened again).
    pub(crate) fn set_writer(&mut self, device: HidDevice) {
        self.writer = Some(FairMutex::new(device));
    }

    /// Pictures go out several reports at a time through this handle.
    #[cfg(any(windows, target_os = "macos"))]
    pub(crate) fn set_pictures(&mut self, writer: Pipelined) {
        self.pictures = Some(FairMutex::new(writer));
    }

    /// Whether the module currently accepts commands and queries (always true for the M0 family).
    pub fn is_ready(&self) -> bool {
        !self.kind().needs_software_mode() || self.software_mode.load(Ordering::SeqCst)
    }

    fn track_mode(&self, report: &Report) {
        for on in [true, false] {
            if report::software_mode(self.kind(), on).as_ref() == Some(report) {
                self.software_mode.store(on, Ordering::SeqCst);
            }
        }
    }

    pub fn kind(&self) -> ModuleKind {
        self.id.kind
    }

    /// Send one report. Refuses forbidden commands even when built by hand.
    pub fn send(&self, report: &Report) -> Result<()> {
        self.send_all(std::slice::from_ref(report))
    }

    /// Send reports back to back under one lock. An image is ~100 reports; releasing the lock
    /// between them let the reader take it for a full read slice each time (2026-10-09: 3.3 s
    /// for a 33 KB panel image instead of tens of milliseconds).
    pub fn send_all(&self, reports: &[Report]) -> Result<()> {
        if reports.iter().any(Report::is_forbidden) {
            return Err(Error::Forbidden);
        }
        // a picture (many output reports): several at a time where the handle for it is open
        #[cfg(any(windows, target_os = "macos"))]
        if reports.len() > 1
            && let Some(pictures) = self.pictures.as_ref().filter(|_| reports.iter().all(|r| matches!(r, Report::Output(_))))
        {
            let mut w = pictures.lock();
            if self.released.load(Ordering::SeqCst) {
                return Ok(());
            }
            return w.write_all(reports.iter().filter_map(|r| if let Report::Output(b) = r { Some(b.as_slice()) } else { None }), self.output_len);
        }
        // only output reports (a picture, an LED color): through the writer, never waiting for a read
        if let Some(writer) = self.writer.as_ref().filter(|_| reports.iter().all(|r| matches!(r, Report::Output(_)))) {
            let device = writer.lock();
            if self.released.load(Ordering::SeqCst) {
                return Ok(());
            }
            for report in reports {
                if let Report::Output(bytes) = report {
                    let mut buf = bytes.clone();
                    buf.resize(self.output_len.max(bytes.len()), 0);
                    device.write(&buf)?;
                }
            }
            return Ok(());
        }
        let device = self.device.lock();
        if self.released.load(Ordering::SeqCst) {
            return Ok(());
        }
        for report in reports {
            match report {
                Report::Output(bytes) => {
                    let mut buf = bytes.clone();
                    buf.resize(self.output_len.max(bytes.len()), 0);
                    device.write(&buf)?;
                }
                Report::Feature(bytes) => {
                    let mut buf = bytes.clone();
                    buf.resize(FEATURE_LEN.max(bytes.len()), 0);
                    device.send_feature_report(&buf)?;
                }
            }
        }
        drop(device);
        reports.iter().for_each(|r| self.track_mode(r));
        Ok(())
    }

    /// Raw feature report answer (`[id, len, payload...]`). Refused on keys and dial in
    /// hardware mode, see the type-level docs.
    pub fn query_raw(&self, report_id: u8) -> Result<Vec<u8>> {
        if !self.is_ready() {
            return Err(Error::HardwareMode(self.kind().name()));
        }
        let mut buf = [0u8; FEATURE_LEN + 1];
        buf[0] = report_id;
        let device = self.device.lock();
        let n = device.get_feature_report(&mut buf)?;
        Ok(buf[..n].to_vec())
    }

    pub fn query(&self, query: Query) -> Result<Vec<u8>> {
        let id = report::query_id(self.kind(), query).ok_or(Error::Unsupported(self.kind().name()))?;
        self.query_raw(id)
    }

    pub fn firmware(&self) -> Result<Option<String>> {
        Ok(report::parse_firmware(&self.query(Query::Firmware)?))
    }

    /// One read slice; `Ok(None)` on timeout, `Err` when the module is gone.
    pub(crate) fn read(&self, buf: &mut [u8]) -> Result<Option<usize>> {
        let device = self.device.lock();
        let n = device.read_timeout(buf, READ_SLICE.as_millis() as i32)?;
        drop(device);
        if n > 0 {
            let mut heard = self.heard.lock();
            *heard = heard.after(1, Instant::now());
        }
        Ok((n > 0).then_some(n))
    }

    pub fn heard(&self) -> Heard {
        self.heard.lock().after(0, Instant::now())
    }

    /// Keys and dial: enter software mode and confirm the module answers. On 2026-10-09 a keys
    /// module once took every command but answered nothing; toggling the mode is the retry.
    ///
    /// The read that confirms it is the dangerous part: a read that lands while the module is still
    /// in hardware mode wedges it (PROTOCOL.md). On macOS, modules taken right after another app
    /// gave them back wedged now and then with a 200 ms wait (2026-10-13), so the mode is sent
    /// twice with time to settle before the first read, and a failed send is never followed by a read.
    pub(crate) fn initialize(&self) -> Result<()> {
        let Some(on) = report::software_mode(self.kind(), true) else { return Ok(()) };
        let name = self.kind().name();
        for attempt in 0..3 {
            if attempt > 0 {
                if let Some(off) = report::software_mode(self.kind(), false) {
                    self.send(&off).inspect_err(|e| log::warn!("init {name}: attempt {attempt}: hardware mode: {e}"))?;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            self.send(&on).inspect_err(|e| log::warn!("init {name}: attempt {attempt}: software mode: {e}"))?;
            std::thread::sleep(MODE_SETTLE);
            self.send(&on).inspect_err(|e| log::warn!("init {name}: attempt {attempt}: software mode again: {e}"))?;
            std::thread::sleep(Duration::from_millis(200));
            match self.firmware() {
                Ok(Some(_)) => return Ok(()),
                Ok(None) => log::warn!("init {name}: attempt {attempt}: no firmware answer"),
                Err(e) => {
                    log::warn!("init {name}: attempt {attempt}: firmware read: {e}");
                    return Err(e);
                }
            }
        }
        Err(Error::NoAnswer { kind: self.kind().name(), serial: self.id.serial.clone() })
    }

    /// Hand keys and dial back to their firmware (idle animation). Knobs, faders and the base keep the
    /// colour they were last sent, for as long as USB has power; `dark` turns their lights off first.
    /// Under the pictures' lock and the device's (and the writer's, for the lights), so it never lands inside
    /// a picture or between two colours, and nothing is sent after it. A picture is on its way 25 of every
    /// 40 ms while the deck moves, and since pictures have a handle of their own (2026-10-26) the device's
    /// lock alone did not wait for it.
    pub fn release(&self, dark: bool) -> Result<()> {
        // one handed back earlier (a hub too many) has only its lights left to go out
        let again = self.released.load(Ordering::SeqCst);
        let last = if again { lights_out(self.kind(), dark) } else { last_reports(self.kind(), dark) };
        // only for the lights: the LED thread's colours go through this handle
        let writer = self.writer.as_ref().filter(|_| last.iter().any(|r| matches!(r, Report::Output(_)))).map(|w| w.lock());
        #[cfg(any(windows, target_os = "macos"))]
        let _pictures = self.pictures.as_ref().map(|p| p.lock());
        let device = self.device.lock();
        if self.released.swap(true, Ordering::SeqCst) && !again {
            return Ok(());
        }
        for report in &last {
            match report {
                Report::Output(bytes) => {
                    let mut buf = bytes.clone();
                    buf.resize(self.output_len.max(bytes.len()), 0);
                    writer.as_deref().unwrap_or(&device).write(&buf)?;
                }
                Report::Feature(bytes) => {
                    let mut buf = bytes.clone();
                    buf.resize(FEATURE_LEN.max(bytes.len()), 0);
                    device.send_feature_report(&buf)?;
                    self.software_mode.store(false, Ordering::SeqCst);
                }
            }
        }
        Ok(())
    }
}

/// The last reports a module gets before it is let go: hardware mode for keys and dial, and the lights
/// off when nobody will look at the deck (`dark`: the computer sleeps or shuts down, #22).
fn last_reports(kind: ModuleKind, dark: bool) -> Vec<Report> {
    lights_out(kind, dark).into_iter().chain(report::software_mode(kind, false)).collect()
}

fn lights_out(kind: ModuleKind, dark: bool) -> Vec<Report> {
    if dark { report::lights_off(kind) } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_counted_by_the_minute() {
        let t = Instant::now();
        let s = |n: u64| t + Duration::from_secs(n);
        // a base that reports twice a second (#26)
        let mut h = Heard::new(t);
        for i in 0..240 {
            h = h.after(1, t + Duration::from_millis(500 * i));
        }
        assert_eq!((h.total, h.minute), (240, 120));
        // then it falls silent
        assert_eq!(h.after(0, s(125)).minute, 120);
        assert_eq!(h.after(0, s(300)).minute, 0);
        assert_eq!(h.after(0, s(300)).total, 240);
    }

    #[test]
    fn a_deck_left_for_the_night_has_its_lights_off() {
        for kind in [ModuleKind::Knobs, ModuleKind::Faders, ModuleKind::Base] {
            assert_eq!(last_reports(kind, true), report::lights_off(kind), "{}", kind.name());
            // a quit or a pause leaves the lights as they are
            assert!(last_reports(kind, false).is_empty(), "{}", kind.name());
        }
        // one handed back earlier (a hub too many) still has its lights put out, and nothing else is sent to it
        assert_eq!(lights_out(ModuleKind::Knobs, true), report::lights_off(ModuleKind::Knobs));
        assert!(lights_out(ModuleKind::Knobs, false).is_empty() && lights_out(ModuleKind::Keys, true).is_empty() && lights_out(ModuleKind::Dial, true).is_empty());
        for kind in [ModuleKind::Keys, ModuleKind::Dial] {
            for dark in [true, false] {
                assert_eq!(last_reports(kind, dark), report::software_mode(kind, false).into_iter().collect::<Vec<_>>(), "{}", kind.name());
            }
        }
        assert!([true, false].iter().flat_map(|d| ModuleKind::ALL.iter().flat_map(|k| last_reports(*k, *d))).all(|r| !r.is_forbidden()));
    }
}
