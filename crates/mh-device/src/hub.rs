use std::collections::{BTreeMap, HashMap};
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, unbounded};
use hidapi::HidApi;
use log::{debug, info, warn};
use mh_protocol::{ModuleKind, Query, VENDOR_ID, input, report};

use crate::events::EdgeState;
use crate::location::UsbPlace;
use crate::{Event, Module, ModuleId, Result};

/// A scan (HID enumeration) costs ~150 ms of CPU on Windows, so the hub does not poll every
/// second: it scans when the system reports a HID device arriving or leaving, every second for a
/// short while after that (modules attach one after another) and while a module is retrying, and
/// otherwise only every `IDLE_RESCAN` as a safety net. Without notifications it polls every second.
const RESCAN: Duration = Duration::from_secs(1);
const IDLE_RESCAN: Duration = Duration::from_secs(15);
/// Keep scanning every second this long after a device change.
const BUSY_FOR: Duration = Duration::from_secs(10);
/// After a failed open or init, wait this long before trying the same module again.
const RETRY_AFTER: Duration = Duration::from_secs(2);
/// macOS: after this many failed starts in a row, re-enumerate the module (as reseating it does),
/// at most once a minute per kind of module.
const RESET_AFTER_FAILURES: u32 = 3;
const RESET_AT_MOST_EVERY: Duration = Duration::from_secs(60);
/// A scan or a module's start that takes this long is logged with where the time went.
const SLOW: Duration = Duration::from_secs(2);

/// Retry state per OS path: when to try again and how many starts failed in a row.
type Backoff = HashMap<CString, (Instant, u32)>;

struct Shared {
    modules: Mutex<BTreeMap<ModuleId, Arc<Module>>>,
    paths: Mutex<HashMap<CString, ModuleId>>,
    readers: Mutex<Vec<JoinHandle<()>>>,
    stop: AtomicBool,
    /// Turn the lights off when the modules are let go ([`Hub::leave_dark`]).
    dark: AtomicBool,
    tx: Sender<Event>,
}

/// Owns every connected module. A scanner thread opens modules as they appear (every second),
/// one reader thread per module turns reports into [`Event`]s, and a read error closes the
/// module and emits [`Event::Disconnected`]. Dropping the hub hands keys and dial back to
/// hardware mode.
pub struct Hub {
    shared: Arc<Shared>,
    events: Receiver<Event>,
    scanner: Option<JoinHandle<()>>,
    /// Closed by the scanner when it will open no more modules.
    scans_ended: Option<Receiver<()>>,
    /// Dropped once the modules are closed: the scanner waits for it before it lets the HID library go.
    released: Option<Sender<()>>,
}

impl Hub {
    /// Start the hub; returns after the first scan, so already attached modules are ready.
    pub fn start() -> Result<Self> {
        let (tx, events) = unbounded();
        let shared = Arc::new(Shared {
            modules: Mutex::new(BTreeMap::new()),
            paths: Mutex::new(HashMap::new()),
            readers: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
            dark: AtomicBool::new(false),
            tx,
        });
        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<()>>(1);
        let (scans_tx, scans_ended) = crossbeam_channel::bounded::<()>(0);
        let (released, released_rx) = crossbeam_channel::bounded::<()>(0);
        let scanner_shared = shared.clone();
        let scanner = std::thread::Builder::new().name("mh-scan".into()).spawn(move || scan_loop(scanner_shared, ready_tx, scans_tx, released_rx)).expect("spawn scanner thread");
        ready_rx.recv().unwrap_or(Ok(()))?;
        Ok(Self { shared, events, scanner: Some(scanner), scans_ended: Some(scans_ended), released: Some(released) })
    }

    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }

    pub fn modules(&self) -> Vec<Arc<Module>> {
        lock(&self.shared.modules).values().cloned().collect()
    }

    pub fn module(&self, id: &ModuleId) -> Option<Arc<Module>> {
        lock(&self.shared.modules).get(id).cloned()
    }

    /// First connected module of a kind (most setups have one of each).
    pub fn first(&self, kind: ModuleKind) -> Option<Arc<Module>> {
        lock(&self.shared.modules).values().find(|m| m.kind() == kind).cloned()
    }

    /// When this hub closes, knobs, faders and the base go dark instead of keeping their last colour:
    /// for a computer that sleeps or shuts down while USB keeps its power (#22).
    pub fn leave_dark(&self) {
        self.shared.dark.store(true, Ordering::SeqCst);
    }

    /// Stop all threads and hand keys and dial back to hardware mode.
    pub fn close(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if self.shared.stop.swap(true, Ordering::SeqCst) {
            return;
        }
        // each step timed (2026-10-14: an app that quit before the hand-back finished left the
        // dial refusing commands at the next start)
        let started = Instant::now();
        // no scan may be under way when the modules are handed back: it would open one of them again
        // and leave it in software mode. A scanner that is gone (it panicked) ends the wait too.
        if let Some(done) = self.scans_ended.take() {
            let _ = done.recv();
        }
        let scans = started.elapsed();
        for r in std::mem::take(&mut *lock(&self.shared.readers)) {
            let _ = r.join();
        }
        let readers = started.elapsed();
        let dark = self.shared.dark.load(Ordering::SeqCst);
        for (id, m) in std::mem::take(&mut *lock(&self.shared.modules)) {
            let t = Instant::now();
            if let Err(e) = m.release(dark) {
                warn!("release {id}: {e} (after {:?})", t.elapsed());
            }
        }
        let handback = started.elapsed();
        // the modules are closed: the scanner may let the HID library go (`scan_loop`)
        drop(self.released.take());
        if let Some(s) = self.scanner.take() {
            let _ = s.join();
        }
        log::info!(
            "hub closed{}: scanner {scans:?}, readers {:?}, hand-back {:?}, HID library {:?}",
            if dark { ", lights off" } else { "" },
            readers - scans,
            handback - readers,
            started.elapsed() - handback
        );
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn scan_loop(shared: Arc<Shared>, ready: Sender<Result<()>>, scans_ended: Sender<()>, released: Receiver<()>) {
    let mut api = match HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            let _ = ready.send(Err(e.into()));
            return;
        }
    };
    // macOS opens HID devices exclusively by default; `MH_HID_SHARED=1` opens them shared (the
    // system's own driver stays attached), to find out what wedges modules after a restart there
    #[cfg(target_os = "macos")]
    if std::env::var_os("MH_HID_SHARED").is_some() {
        api.set_open_exclusive(false);
        info!("HID devices opened shared");
    }
    let mut backoff: Backoff = HashMap::new();
    let mut last_reset: HashMap<ModuleKind, Instant> = HashMap::new();
    scan_once(&shared, &mut api, &mut backoff, &mut last_reset);
    let _ = ready.send(Ok(()));
    let notified = crate::notify::watch();
    let mut busy_until = Instant::now() + BUSY_FOR;
    let mut last_scan = Instant::now();
    while !shared.stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(50));
        if crate::notify::changed() {
            busy_until = Instant::now() + BUSY_FOR;
        }
        let busy = !notified || Instant::now() < busy_until || !backoff.is_empty();
        let every = if busy { RESCAN } else { IDLE_RESCAN };
        if last_scan.elapsed() >= every && !shared.stop.load(Ordering::SeqCst) {
            last_scan = Instant::now();
            scan_once(&shared, &mut api, &mut backoff, &mut last_reset);
            // a module that answered is done retrying
            backoff.retain(|_, (t, _)| Instant::now() < *t + RETRY_AFTER * 5);
        }
    }
    // no more scans: `Hub::shutdown` hands the modules back now, and says when they are closed
    drop(scans_ended);
    let _ = released.recv();
    drop(api);
    // macOS: hidapi keeps one IOHIDManager for the process, scheduled on this thread's CFRunLoop.
    // Tear it down here so the next hub's HidApi::new can set it up on a live thread (pause,
    // sleep and wake); left on a dead run loop it traps in CFRunLoopAddSource. The rust crate never
    // calls hid_exit itself.
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn hid_exit() -> i32;
        }
        // SAFETY: called on the manager's own thread, after the hub closed its modules (above).
        let _ = unsafe { hid_exit() };
    }
}

/// The modules the system lists now: kind, serial number where the list has it, OS path. Keyed by the path: the USB
/// serial string of a wedged keys/dial module is garbage and changes between scans, so it cannot tell "already
/// open" apart from "new".
fn attached(api: &mut HidApi) -> Option<Vec<(ModuleKind, Option<String>, CString)>> {
    #[cfg(windows)]
    if let Some(list) = crate::listed::modules() {
        return Some(list.into_iter().map(|(kind, path)| (kind, None, path)).collect());
    }
    if let Err(e) = api.reset_devices().and_then(|_| api.add_devices(VENDOR_ID, 0)) {
        warn!("enumerate: {e}");
        return None;
    }
    let module = |d: &hidapi::DeviceInfo| Some((ModuleKind::from_product_id(d.product_id())?, Some(d.serial_number().unwrap_or_default().to_string()), d.path().to_owned()));
    Some(api.device_list().filter_map(module).collect())
}

/// Whether a module at `here` is a second one with the serial number of the open one at `open`: another place, and
/// the open one is still attached (`listed`). One module moved to another slot can be back before the old handle
/// failed; its old path is not in the system's list by then.
fn is_second(open: Option<&UsbPlace>, here: Option<&UsbPlace>, listed: impl FnOnce() -> bool) -> bool {
    open.is_some() && here.is_some() && open != here && listed()
}

fn scan_once(shared: &Arc<Shared>, api: &mut HidApi, backoff: &mut Backoff, last_reset: &mut HashMap<ModuleKind, Instant>) {
    // `MH_HID_SHARED=1` already opens every module shared (scan_loop)
    #[cfg(target_os = "macos")]
    let shared_open = std::env::var_os("MH_HID_SHARED").is_some();
    let scan = Instant::now();
    let Some(found) = attached(api) else { return };
    if scan.elapsed() >= SLOW {
        info!("looking for modules took {:.1?}", scan.elapsed());
    }
    for (kind, descriptor_serial, path) in found {
        // the hub is closing: what is not open yet stays closed
        if shared.stop.load(Ordering::SeqCst) {
            return;
        }
        if lock(&shared.paths).contains_key(&path) || backoff.get(&path).is_some_and(|(t, _)| Instant::now() < *t) {
            continue;
        }
        // macOS: keys and dial are opened shared, so a second device object of ours can keep
        // several picture reports in flight (`pictures.rs`); an exclusive open cuts every other
        // object off (0xe00002c5, 2026-10-30). Their reports are opaque byte arrays (usage
        // 0xFF00), so the system's own driver has nothing to act on.
        #[cfg(target_os = "macos")]
        let pictured = matches!(kind, ModuleKind::Keys | ModuleKind::Dial) && std::env::var("HUBDECK_PIPELINE").as_deref() != Ok("0");
        #[cfg(target_os = "macos")]
        if pictured && !shared_open {
            api.set_open_exclusive(false);
        }
        // timed, so a slow start can be logged step by step
        let started = Instant::now();
        let opened = api.open_path(&path);
        let open = started.elapsed();
        #[cfg(target_os = "macos")]
        if pictured && !shared_open {
            api.set_open_exclusive(true);
        }
        let mut module = match opened {
            Ok(device) => {
                // asked of a module that is only starting: nothing is sent to it yet
                let descriptor_serial = descriptor_serial.unwrap_or_else(|| device.get_serial_number_string().ok().flatten().unwrap_or_default());
                let mut m = Module::new(kind, descriptor_serial, device);
                // Windows: a second handle for output reports, so pictures and LED colors never
                // wait for the reader (`Module::writer`)
                if cfg!(windows)
                    && let Ok(writer) = api.open_path(&path)
                {
                    m.set_writer(writer);
                }
                #[cfg(windows)]
                if matches!(kind, ModuleKind::Keys | ModuleKind::Dial)
                    && let Some(pictures) = crate::overlapped::Pipelined::open(&path)
                {
                    m.set_pictures(pictures);
                }
                #[cfg(target_os = "macos")]
                if pictured && let Some(pictures) = crate::pictures::Pipelined::open(&path) {
                    m.set_pictures(pictures);
                }
                m
            }
            Err(e) => {
                debug!("open {}: {e} (module still attaching?)", kind.name());
                let failures = backoff.get(&path).map_or(0, |b| b.1);
                backoff.insert(path, (Instant::now() + RETRY_AFTER, failures));
                continue;
            }
        };
        let described = started.elapsed();
        if let Err(e) = module.initialize() {
            warn!("init {}: {e}", kind.name());
            let failures = backoff.get(&path).map_or(0, |b| b.1) + 1;
            backoff.insert(path.clone(), (Instant::now() + RETRY_AFTER, failures));
            if failures == 1 && matches!(e, crate::Error::NoAnswer { .. }) {
                let _ = shared.tx.send(Event::Unresponsive(module.id.clone()));
            }
            // a module that keeps refusing its start is stuck in its firmware; on macOS bring it
            // back the way reseating it does (the owner had to pull keys and dial off, 2026-10-13)
            if cfg!(target_os = "macos") && failures >= RESET_AFTER_FAILURES && last_reset.get(&kind).is_none_or(|t| t.elapsed() >= RESET_AT_MOST_EVERY) {
                last_reset.insert(kind, Instant::now());
                drop(module);
                match crate::recover::reenumerate(&path) {
                    Ok(()) => info!("re-enumerated {} after {failures} failed starts", kind.name()),
                    Err(e) => warn!("re-enumerate {}: {e}", kind.name()),
                }
            }
            continue;
        }
        let initialized = started.elapsed();
        // the serial from the module itself is reliable once it answers
        if let Ok(answer) = module.query(Query::SerialNumber)
            && let Some(serial) = report::parse_serial_number(&answer)
        {
            module.id.serial = serial;
        }
        let asked = started.elapsed();
        module.usb = crate::location::usb_place(&path);
        // Two modules with one serial number (or none): the place tells them apart, or the second would
        // take the first one's entry
        let before = lock(&shared.modules).get(&module.id).cloned();
        let still_listed = || {
            let old = lock(&shared.paths).iter().find(|(_, id)| **id == module.id).map(|(path, _)| path.clone());
            attached(api).is_some_and(|now| now.iter().any(|(.., path)| Some(path) == old.as_ref()))
        };
        if is_second(before.as_ref().and_then(|m| m.usb.as_ref()), module.usb.as_ref(), still_listed)
            && let Some(usb) = &module.usb
        {
            warn!("two {} modules say the serial number {:?}; this one goes by its place, {usb}", kind.name(), module.id.serial);
            module.id.serial = format!("{}@{}", module.id.serial, usb.tag());
        }
        // macOS never sends SET_IDLE; without it the rollers stay silent (Windows sends it itself)
        if cfg!(target_os = "macos")
            && kind.is_m0()
            && let Err(e) = crate::recover::set_idle(&path)
        {
            warn!("SET_IDLE {}: {e}", kind.name());
        }
        backoff.remove(&path);
        let module = Arc::new(module);
        let id = module.id.clone();
        info!("connected {id} (output report {} B, port path {:?})", module.output_len, module.usb.as_ref().map(|u| &u.ports));
        if started.elapsed() >= SLOW {
            info!(
                "connecting {id} took {:.1?}: open {open:.1?}, descriptor {:.1?}, software mode {:.1?}, serial {:.1?}, port path {:.1?}",
                started.elapsed(),
                described - open,
                initialized - described,
                asked - initialized,
                started.elapsed() - asked
            );
        }
        // the same module back before its old handle failed: it goes first, so its end is not taken for the new one's
        if lock(&shared.modules).insert(id.clone(), module.clone()).is_some() {
            lock(&shared.paths).retain(|_, open| *open != id);
            let _ = shared.tx.send(Event::Disconnected(id.clone()));
        }
        lock(&shared.paths).insert(path.clone(), id.clone());
        let reader_shared = shared.clone();
        let reader = std::thread::Builder::new().name(format!("mh-read-{}", id.kind.name())).spawn(move || read_loop(reader_shared, module, path)).expect("spawn reader thread");
        let mut readers = lock(&shared.readers);
        readers.retain(|r| !r.is_finished());
        readers.push(reader);
        let _ = shared.tx.send(Event::Connected(id));
    }
}

fn read_loop(shared: Arc<Shared>, module: Arc<Module>, path: CString) {
    let id = module.id.clone();
    let mut edges = EdgeState::default();
    let mut buf = [0u8; 64];
    while !shared.stop.load(Ordering::SeqCst) {
        match module.read(&mut buf) {
            Ok(Some(n)) => {
                for inp in input::parse(id.kind, &buf[..n]) {
                    for ev in edges.apply(&id, inp) {
                        let _ = shared.tx.send(ev);
                    }
                }
            }
            Ok(None) => {}
            Err(e) => {
                info!("disconnected {id} ({e})");
                let mut modules = lock(&shared.modules);
                // else it is back already, and was said to have gone (`scan_once`)
                let mine = modules.get(&id).is_some_and(|m| Arc::ptr_eq(m, &module));
                if mine {
                    modules.remove(&id);
                }
                drop(modules);
                if mine {
                    lock(&shared.paths).remove(&path);
                    let _ = shared.tx.send(Event::Disconnected(id));
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_moved_to_another_slot_is_not_a_second_one() {
        let at = |port: u8| UsbPlace { controller: "c".into(), ports: vec![6, port, 3] };
        // two with one serial number: both listed
        assert!(is_second(Some(&at(2)), Some(&at(3)), || true));
        // one moved before its old handle failed: the old path is gone from the list
        assert!(!is_second(Some(&at(2)), Some(&at(3)), || false));
        // back in the same place, none open, or the system does not say where: nothing is asked
        for (open, here) in [(Some(at(2)), Some(at(2))), (None, Some(at(3))), (Some(at(2)), None), (None, None)] {
            assert!(!is_second(open.as_ref(), here.as_ref(), || panic!("asked for the list")));
        }
    }
}
