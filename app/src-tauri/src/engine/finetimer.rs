//! Waits that end on time while the deck moves (Windows). By default a wait there ends on a 15.6 ms grid: 50 ms
//! took 61.6 (measured 2026-12-21), so the dial's scene went at 16 pictures a second instead of 20, and whether
//! it did changed by the hour with what else in the process asked for a finer clock. `timeBeginPeriod` counts for
//! this process alone (Windows 10 2004 and later) and is given back when the deck stands still. Windows 11 ignores
//! it for a process whose window nobody sees, which HubDeck in the tray always is; the documented way out is
//! `PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION` switched off. macOS and Linux wait to the millisecond.

#[derive(Default)]
pub struct FineTimer {
    on: bool,
}

impl FineTimer {
    /// Something on the deck moves (`on`) or all of it stands still.
    pub fn want(&mut self, on: bool) {
        if on != self.on {
            self.on = on;
            set(on);
        }
    }
}

impl Drop for FineTimer {
    fn drop(&mut self) {
        self.want(false);
    }
}

#[cfg(windows)]
fn set(on: bool) {
    use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
    use windows::Win32::System::Threading::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetProcessInformation,
    };
    static HONOURED: std::sync::Once = std::sync::Once::new();
    HONOURED.call_once(|| {
        let state = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, StateMask: 0 };
        // SAFETY: the pointer and the size are of `state`, which outlives the call. Windows 10 does not know this
        // flag and refuses it; the finer clock works there without it.
        if let Err(e) = unsafe { SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, (&raw const state).cast(), size_of_val(&state) as u32) } {
            log::info!("finer clock in the background: {e}");
        }
    });
    // SAFETY: no pointers; each begin gets its end (`FineTimer`).
    unsafe {
        if on {
            timeBeginPeriod(1)
        } else {
            timeEndPeriod(1)
        };
    }
}

#[cfg(not(windows))]
fn set(_on: bool) {}

/// This thread goes a little before others when the whole processor is busy (Windows, macOS): the ones that draw and send the
/// deck's pictures, together under half of one core. With the PC at 100 % they woke up to 0.3 s late (2026-12-22).
pub fn ahead() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
        // SAFETY: a plain call for the calling thread.
        if let Err(e) = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) } {
            log::info!("thread priority: {e}");
        }
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
        }
        const QOS_CLASS_USER_INTERACTIVE: u32 = 0x21;
        // SAFETY: a plain call for the calling thread.
        let refused = unsafe { pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0) };
        if refused != 0 {
            log::info!("thread priority: {refused}");
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::time::{Duration, Instant};

    #[test]
    fn a_wait_ends_on_time_while_the_deck_moves() {
        let mut fine = super::FineTimer::default();
        fine.want(true);
        let (_keep, rx) = crossbeam_channel::unbounded::<()>();
        let mut took: Vec<Duration> = (0..21)
            .map(|_| {
                let at = Instant::now();
                let _ = rx.recv_timeout(Duration::from_millis(20));
                at.elapsed()
            })
            .collect();
        took.sort();
        // the coarse clock gives 31 ms here every time; a PC at 100 % makes some waits late, never all
        assert!(took[3] < Duration::from_millis(24), "{took:?}");
    }
}
