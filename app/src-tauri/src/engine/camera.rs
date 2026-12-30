//! A webcam's own controls on knobs, faders and the dial: zoom, brightness, focus and warmth, through the interfaces Windows
//! documents for them (DirectShow's `IAMCameraControl` and `IAMVideoProcAmp`). They work beside a call: the camera is asked
//! for a value, never for a picture, so its light stays as it is.
//!
//! One thread starts at the first turn. It opens the camera's controls for the turning and lets go of them a few seconds
//! after; turns that came meanwhile are one change.

use std::sync::OnceLock;
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use serde_json::{Value, json};

use super::Msg;
use super::actions::{ActionDef, InputKind, ParamDef, ParamKind, options, p, param_f64, param_str};
use super::exec::InputEvent;
use super::profile::Binding;
use super::sheet::Words;

pub const ACTION: &str = "core.camera";
/// The list of cameras for the window (`names_list`).
pub const NAMES: &str = "camera.device";

/// The camera is let go of this long after the last turn.
const HELD_FOR: Duration = Duration::from_secs(4);

// offered on Windows alone (`actions.rs`)
#[cfg_attr(not(windows), allow(dead_code))]
pub fn def() -> ActionDef {
    use InputKind::*;
    ActionDef {
        id: ACTION,
        name: "Camera",
        group: "Media",
        description: "Zoom, brightness, focus or warmth of your webcam, also during a call: knobs and the dial turn it, faders set it, a press gives it back to the camera. Which of them there are depends on the camera.",
        inputs: vec![Turn, Slide, Press],
        params: vec![
            p("what", "What to change", ParamKind::Select { options: options(&[("zoom", "Zoom"), ("brightness", "Brightness"), ("focus", "Focus"), ("warmth", "Warmth")]) }, json!("zoom")),
            ParamDef { help: Some("Empty: the first one found."), ..p("camera", "Camera", ParamKind::Named { what: NAMES.into() }, json!("")) },
            p("step", "Step per detent (%)", ParamKind::Number { min: 1.0, max: 25.0, step: 1.0 }, json!(4)),
        ],
        icon: "webcam",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Zoom,
    Brightness,
    Focus,
    Warmth,
}

impl What {
    fn of(params: &Value) -> Self {
        match param_str(params, "what") {
            "brightness" => What::Brightness,
            "focus" => What::Focus,
            "warmth" => What::Warmth,
            _ => What::Zoom,
        }
    }

    fn name(self, words: Words) -> &'static str {
        match self {
            What::Zoom => words.pick("Zoom", "Zoom", "ズーム"),
            What::Brightness => words.pick("Brightness", "Jasność", "明るさ"),
            What::Focus => words.pick("Focus", "Ostrość", "ピント"),
            What::Warmth => words.pick("Warmth", "Ciepło", "色温度"),
        }
    }
}

/// What a camera says of one of its controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub default: i32,
    /// The camera can look after it by itself.
    pub auto: bool,
}

impl Range {
    fn share(self, v: i32) -> f32 {
        ((v - self.min) as f32 / (self.max - self.min).max(1) as f32).clamp(0.0, 1.0)
    }

    /// The nearest value the camera takes.
    fn at(self, v: f64) -> i32 {
        let step = f64::from(self.step.max(1));
        let v = f64::from(self.min) + ((v - f64::from(self.min)) / step).round() * step;
        (v as i32).clamp(self.min, self.max)
    }

    /// `by` percent of the way from `now`: at least one of the camera's own steps, or a slow turn would do nothing.
    fn turned(self, now: i32, by: f64) -> i32 {
        let whole = f64::from(self.max - self.min) * by / 100.0;
        let least = f64::from(self.step.max(1)) * by.signum();
        self.at(f64::from(now) + if whole.abs() < least.abs() { least } else { whole })
    }
}

/// A camera whose controls are open. Its own type, so that the turning is tested without one.
pub trait Controls {
    fn range(&self, what: What) -> Option<Range>;
    fn value(&self, what: What) -> Option<i32>;
    /// `auto`: the camera looks after it from now on.
    fn set(&self, what: What, v: i32, auto: bool) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Change {
    /// Percent of the whole way.
    By(f64),
    To(f32),
    /// Back to what the camera does itself.
    Own,
}

/// Two changes of the same control, one after the other, as one.
fn together(a: Change, b: Change) -> Option<Change> {
    match (a, b) {
        (_, Change::To(_) | Change::Own) => Some(b),
        (Change::By(a), Change::By(b)) => Some(Change::By(a + b)),
        // a turn after a fader's place or a press: first that one
        _ => None,
    }
}

/// Does it: the share of the way (0..=1) and what the dial says beside the control's name.
fn change(camera: &dyn Controls, what: What, change: Change, words: Words) -> Result<(f32, String), String> {
    let name = what.name(words);
    let r = camera.range(what).filter(|r| r.max > r.min).ok_or_else(|| format!("this camera has no {} to set", What::name(what, Words::English).to_lowercase()))?;
    let v = match change {
        Change::By(by) => r.turned(camera.value(what).unwrap_or(r.default), by),
        Change::To(share) => r.at(f64::from(r.min) + f64::from(r.max - r.min) * f64::from(share)),
        Change::Own => r.default,
    };
    let own = change == Change::Own;
    camera.set(what, v, own && r.auto)?;
    let says = match what {
        _ if own && r.auto => format!("{name}: {}", words.pick("automatic", "automatycznie", "自動")),
        What::Zoom if r.min > 0 => format!("{name} {:.1}×", v as f32 / r.min as f32),
        What::Warmth if r.min >= 1000 => format!("{name} {v} K"),
        _ => name.to_string(),
    };
    Ok((r.share(v), says))
}

struct Job {
    camera: String,
    what: What,
    change: Change,
    place: String,
    binding: Binding,
}

static ENGINE: OnceLock<Sender<Msg>> = OnceLock::new();
static WORKER: OnceLock<Sender<Job>> = OnceLock::new();

/// Where the answers go; no thread starts until something is turned.
pub fn init(engine: Sender<Msg>) {
    let _ = ENGINE.set(engine);
}

pub fn run(b: &Binding, place: &str, input: InputEvent) {
    let change = match input {
        InputEvent::Turn(d) => Change::By(param_f64(&b.params, "step", 4.0) * f64::from(d)),
        InputEvent::Slide(v) => Change::To(f32::from(v) / 100.0),
        InputEvent::Press(true) => Change::Own,
        InputEvent::Press(false) => return,
    };
    let Some(engine) = ENGINE.get() else { return };
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = unbounded();
        let engine = engine.clone();
        std::thread::Builder::new().name("camera".into()).spawn(move || work(&engine, &rx)).expect("spawn camera thread");
        tx
    });
    let _ = worker.send(Job { camera: param_str(&b.params, "camera").trim().to_string(), what: What::of(&b.params), change, place: place.into(), binding: b.clone() });
}

fn work(engine: &Sender<Msg>, rx: &Receiver<Job>) {
    platform::begin();
    let mut open: Option<(String, Box<dyn Controls>)> = None;
    loop {
        let first = match &open {
            Some(_) => match rx.recv_timeout(HELD_FOR) {
                Ok(job) => job,
                Err(RecvTimeoutError::Timeout) => {
                    open = None;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(job) => job,
                Err(_) => return,
            },
        };
        for job in merged(std::iter::once(first).chain(rx.try_iter())) {
            if open.as_ref().is_none_or(|(name, _)| *name != job.camera) {
                open = None;
            }
            let result = match &open {
                Some((_, c)) => change(c.as_ref(), job.what, job.change, Words::now()),
                None => platform::open(&job.camera).and_then(|c| {
                    let (_, c) = open.insert((job.camera.clone(), c));
                    change(c.as_ref(), job.what, job.change, Words::now())
                }),
            };
            if result.is_err() {
                // unplugged, or another one now: asked for anew next time
                open = None;
            }
            let _ = engine.send(Msg::Turned { place: job.place, binding: Box::new(job.binding), result });
        }
    }
}

/// Jobs that came while the last one was done: one for each control, in their order.
fn merged(jobs: impl Iterator<Item = Job>) -> Vec<Job> {
    let mut out: Vec<Job> = Vec::new();
    for job in jobs {
        if let Some(last) = out.iter_mut().rev().find(|j| j.camera == job.camera && j.what == job.what)
            && let Some(both) = together(last.change, job.change)
        {
            *last = Job { change: both, ..job };
        } else {
            out.push(job);
        }
    }
    out
}

/// The cameras' names for the window; reading them opens none.
pub fn names() -> Vec<super::names::Name> {
    // a thread of its own: what is asked here stays set for it
    std::thread::spawn(|| {
        platform::begin();
        platform::names()
    })
    .join()
    .unwrap_or_default()
    .iter()
    .map(|n| super::names::Name::same(n))
    .collect()
}

#[cfg(windows)]
mod platform {
    use windows::Win32::Media::DirectShow::{
        CameraControl_Flags_Auto, CameraControl_Flags_Manual, CameraControl_Focus, CameraControl_Zoom, IAMCameraControl, IAMVideoProcAmp, IBaseFilter, ICreateDevEnum, VideoProcAmp_Brightness,
        VideoProcAmp_WhiteBalance,
    };
    use windows::Win32::System::Com::StructuredStorage::IPropertyBag;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, IEnumMoniker, IMoniker};
    use windows::Win32::System::Variant::VARIANT;
    use windows::core::{GUID, Interface, w};

    use super::{Controls, Range, What};

    /// `CLSID_SystemDeviceEnum` and `CLSID_VideoInputDeviceCategory` (strmiids.h).
    const DEVICES: GUID = GUID::from_u128(0x62be5d10_60eb_11d0_bd3b_00a0c911ce86);
    const CAMERAS: GUID = GUID::from_u128(0x860bb310_5d01_11d0_bd3b_00a0c911ce86);

    pub fn begin() {
        // SAFETY: once for this thread, which keeps it to its end.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }

    fn all() -> windows::core::Result<Vec<IMoniker>> {
        // SAFETY: plain COM calls; every pointer is a local out-param.
        unsafe {
            let devices: ICreateDevEnum = CoCreateInstance(&DEVICES, None, CLSCTX_INPROC_SERVER)?;
            let mut list: Option<IEnumMoniker> = None;
            // S_FALSE and no list: there is none
            devices.CreateClassEnumerator(&CAMERAS, &mut list, 0)?;
            let Some(list) = list else { return Ok(Vec::new()) };
            let mut out = Vec::new();
            loop {
                let mut one = [None];
                if list.Next(&mut one, None).is_err() {
                    break;
                }
                let [Some(m)] = one else { break };
                out.push(m);
            }
            Ok(out)
        }
    }

    fn name(m: &IMoniker) -> Option<String> {
        // SAFETY: as above.
        unsafe {
            let bag: IPropertyBag = m.BindToStorage(None, None).ok()?;
            let mut v = VARIANT::default();
            bag.Read(w!("FriendlyName"), &mut v, None).ok()?;
            Some(windows::core::BSTR::try_from(&v).ok()?.to_string())
        }
    }

    pub fn names() -> Vec<String> {
        all().unwrap_or_default().iter().filter_map(name).collect()
    }

    struct Camera {
        lens: Option<IAMCameraControl>,
        picture: Option<IAMVideoProcAmp>,
    }

    pub fn open(wanted: &str) -> Result<Box<dyn Controls>, String> {
        let cameras = all().map_err(|e| format!("the cameras cannot be read: {}", e.message()))?;
        let found = if wanted.is_empty() { cameras.first() } else { cameras.iter().find(|m| name(m).is_some_and(|n| n == wanted)) };
        let camera = found.ok_or_else(|| if wanted.is_empty() { "no camera found".to_string() } else { format!("{wanted} is not connected") })?;
        // SAFETY: as above. The filter is only bound, no graph runs: the camera sends no picture.
        let filter: IBaseFilter = unsafe { camera.BindToObject(None, None) }.map_err(|e| format!("the camera does not answer: {}", e.message()))?;
        Ok(Box::new(Camera { lens: filter.cast().ok(), picture: filter.cast().ok() }))
    }

    impl Controls for Camera {
        fn range(&self, what: What) -> Option<Range> {
            let (mut min, mut max, mut step, mut default, mut flags) = (0, 0, 0, 0, 0);
            // SAFETY: five valid out-pointers.
            unsafe {
                match what {
                    What::Zoom => self.lens.as_ref()?.GetRange(CameraControl_Zoom.0, &mut min, &mut max, &mut step, &mut default, &mut flags),
                    What::Focus => self.lens.as_ref()?.GetRange(CameraControl_Focus.0, &mut min, &mut max, &mut step, &mut default, &mut flags),
                    What::Brightness => self.picture.as_ref()?.GetRange(VideoProcAmp_Brightness.0, &mut min, &mut max, &mut step, &mut default, &mut flags),
                    What::Warmth => self.picture.as_ref()?.GetRange(VideoProcAmp_WhiteBalance.0, &mut min, &mut max, &mut step, &mut default, &mut flags),
                }
            }
            .ok()?;
            Some(Range { min, max, step, default, auto: flags & CameraControl_Flags_Auto.0 != 0 })
        }

        fn value(&self, what: What) -> Option<i32> {
            let (mut v, mut flags) = (0, 0);
            // SAFETY: two valid out-pointers.
            unsafe {
                match what {
                    What::Zoom => self.lens.as_ref()?.Get(CameraControl_Zoom.0, &mut v, &mut flags),
                    What::Focus => self.lens.as_ref()?.Get(CameraControl_Focus.0, &mut v, &mut flags),
                    What::Brightness => self.picture.as_ref()?.Get(VideoProcAmp_Brightness.0, &mut v, &mut flags),
                    What::Warmth => self.picture.as_ref()?.Get(VideoProcAmp_WhiteBalance.0, &mut v, &mut flags),
                }
            }
            .ok()?;
            Some(v)
        }

        fn set(&self, what: What, v: i32, auto: bool) -> Result<(), String> {
            // the two interfaces have the same two flags
            let flags = if auto { CameraControl_Flags_Auto.0 } else { CameraControl_Flags_Manual.0 };
            let none = || "this camera has no such control".to_string();
            // SAFETY: plain calls on an interface of a filter that is held.
            unsafe {
                match what {
                    What::Zoom => self.lens.as_ref().ok_or_else(none)?.Set(CameraControl_Zoom.0, v, flags),
                    What::Focus => self.lens.as_ref().ok_or_else(none)?.Set(CameraControl_Focus.0, v, flags),
                    What::Brightness => self.picture.as_ref().ok_or_else(none)?.Set(VideoProcAmp_Brightness.0, v, flags),
                    What::Warmth => self.picture.as_ref().ok_or_else(none)?.Set(VideoProcAmp_WhiteBalance.0, v, flags),
                }
            }
            .map_err(|e| format!("the camera did not take it: {}", e.message()))
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn begin() {}

    pub fn names() -> Vec<String> {
        Vec::new()
    }

    pub fn open(_: &str) -> Result<Box<dyn super::Controls>, String> {
        Err("the camera's controls work on Windows only so far".into())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// A camera with a zoom from 100 to 400, warmth in kelvins and nothing else.
    struct Made {
        zoom: Cell<i32>,
        warmth: Cell<(i32, bool)>,
    }

    impl Controls for Made {
        fn range(&self, what: What) -> Option<Range> {
            match what {
                What::Zoom => Some(Range { min: 100, max: 400, step: 10, default: 100, auto: false }),
                What::Warmth => Some(Range { min: 2800, max: 6500, step: 1, default: 4600, auto: true }),
                // some drivers answer with an empty range for what the camera has not
                What::Focus => Some(Range { min: 0, max: 0, step: 0, default: 0, auto: false }),
                What::Brightness => None,
            }
        }
        fn value(&self, what: What) -> Option<i32> {
            Some(if what == What::Zoom { self.zoom.get() } else { self.warmth.get().0 })
        }
        fn set(&self, what: What, v: i32, auto: bool) -> Result<(), String> {
            if what == What::Zoom {
                self.zoom.set(v)
            } else {
                self.warmth.set((v, auto))
            }
            Ok(())
        }
    }

    #[test]
    fn a_turn_a_place_and_a_press() {
        let c = Made { zoom: Cell::new(100), warmth: Cell::new((4600, true)) };
        let does = |what, how| change(&c, what, how, Words::English);
        assert_eq!(does(What::Zoom, Change::By(40.0)), Ok((0.4, "Zoom 2.2×".into())));
        assert_eq!(does(What::Zoom, Change::By(1.0)), Ok((130.0 / 300.0, "Zoom 2.3×".into())), "one percent is less than the camera's step: one step");
        assert_eq!(does(What::Zoom, Change::By(-500.0)), Ok((0.0, "Zoom 1.0×".into())));
        assert_eq!(does(What::Zoom, Change::To(1.0)), Ok((1.0, "Zoom 4.0×".into())));
        assert_eq!(does(What::Zoom, Change::Own).unwrap().0, 0.0);
        assert_eq!(does(What::Warmth, Change::To(0.0)), Ok((0.0, "Warmth 2800 K".into())));
        assert_eq!(c.warmth.get(), (2800, false), "set by hand");
        assert_eq!(does(What::Warmth, Change::Own).unwrap().1, "Warmth: automatic");
        assert_eq!(c.warmth.get(), (4600, true));
        assert_eq!(does(What::Focus, Change::By(4.0)), Err("this camera has no focus to set".into()));
        assert_eq!(does(What::Brightness, Change::By(4.0)), Err("this camera has no brightness to set".into()));
    }

    #[test]
    fn turns_that_came_meanwhile_are_one() {
        let b: Binding = serde_json::from_value(json!({"action": ACTION})).unwrap();
        let job = |what, change| Job { camera: String::new(), what, change, place: String::new(), binding: b.clone() };
        let of = |jobs: Vec<Job>| merged(jobs.into_iter()).into_iter().map(|j| (j.what, j.change)).collect::<Vec<_>>();
        use Change::*;
        assert_eq!(of(vec![job(What::Zoom, By(4.0)), job(What::Zoom, By(4.0)), job(What::Focus, By(1.0)), job(What::Zoom, By(-2.0))]), [(What::Zoom, By(6.0)), (What::Focus, By(1.0))]);
        assert_eq!(of(vec![job(What::Zoom, By(4.0)), job(What::Zoom, To(0.5)), job(What::Zoom, By(4.0))]), [(What::Zoom, To(0.5)), (What::Zoom, By(4.0))]);
    }

    /// What this computer's cameras say, nothing set and no picture asked for:
    /// `cargo test -p hubdeck cameras_here -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn cameras_here() {
        platform::begin();
        for name in platform::names() {
            let t = std::time::Instant::now();
            let c = platform::open(&name);
            println!("{name}: opened in {:?}", t.elapsed());
            let Ok(c) = c.map_err(|e| println!("  {e}")) else { continue };
            for what in [What::Zoom, What::Brightness, What::Focus, What::Warmth] {
                let t = std::time::Instant::now();
                println!("  {what:?}: {:?} now {:?} ({:?})", c.range(what), c.value(what), t.elapsed());
            }
        }
    }
}
