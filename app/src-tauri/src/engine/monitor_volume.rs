//! The monitor's own speaker volume over DDC/CI on Windows.

use std::sync::{Mutex, OnceLock};

use crossbeam_channel::{Sender, unbounded};
use windows::Win32::Devices::Display::{GetVCPFeatureAndVCPFeatureReply, PHYSICAL_MONITOR, SetVCPFeature};

use super::brightness::{Levels, Which, level, newest, platform::with_monitors};

const SPEAKER_VOLUME: u8 = 0x62;
static WORKER: OnceLock<Sender<(Which, u32)>> = OnceLock::new();
static KNOWN: Mutex<Levels> = Mutex::new(Levels::new());

fn read_level(monitor: &PHYSICAL_MONITOR) -> Option<(u32, u32)> {
    let (mut current, mut max) = (0, 0);
    // SAFETY: the handle is valid for the duration of the `with_monitors` callback.
    let read = unsafe { GetVCPFeatureAndVCPFeatureReply(monitor.hPhysicalMonitor, SPEAKER_VOLUME, None, &mut current, Some(&mut max)) };
    (read != 0 && max > 0).then_some((current, max))
}

fn write_level(which: Which, percent: u32) {
    let result = with_monitors(which, |monitor| {
        let (_, max) = read_level(monitor)?;
        let level = (u64::from(max) * u64::from(percent) / 100) as u32;
        // SAFETY: the handle is valid for the duration of the `with_monitors` callback.
        let written = unsafe { SetVCPFeature(monitor.hPhysicalMonitor, SPEAKER_VOLUME, level) };
        (written != 0).then_some(())
    });
    match result {
        Ok(written) if written.is_empty() => log::warn!("no selected monitor accepted a volume change over DDC/CI"),
        Err(error) => log::warn!("monitor volume: {error}"),
        _ => {}
    }
}

fn worker() -> &'static Sender<(Which, u32)> {
    WORKER.get_or_init(|| {
        let (tx, rx) = unbounded::<(Which, u32)>();
        std::thread::Builder::new()
            .name("monitor-volume".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    for (which, percent) in newest(std::iter::once(job).chain(rx.try_iter())) {
                        write_level(which, percent);
                    }
                }
            })
            .expect("spawn monitor volume thread");
        tx
    })
}

pub fn get(which: Which) -> Result<f32, String> {
    level(&KNOWN, which, || {
        let levels = with_monitors(which, |monitor| {
            let (current, max) = read_level(monitor)?;
            (current <= max).then_some(current as f32 * 100.0 / max as f32)
        })?;
        levels.first().copied().ok_or_else(|| "no selected monitor reports volume over DDC/CI".into())
    })
}

pub fn set(which: Which, value: f32) {
    let value = value.clamp(0.0, 100.0);
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).set(which, value);
    let _ = worker().send((which, value.round() as u32));
}
