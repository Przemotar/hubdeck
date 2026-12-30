//! Operating system hooks: sleep and resume, restarting a wedged module's USB device, and opening
//! things the way the system's Run box does.

use crate::deck::Deck;

/// Release the deck before the computer sleeps and take it again after it wakes up (the official
/// app did the same on power events).
pub fn watch_power(deck: Deck) {
    platform::watch_power(deck);
}

/// Call `then` once when the session ends (shutdown, restart, sign-out), before Windows closes the app.
#[cfg(windows)]
pub fn at_session_end(then: impl FnOnce() + Send + 'static) {
    if platform::session_window(Box::new(then)).is_none() {
        log::warn!("the end of the session is not noticed; the deck keeps its lights at shutdown");
    }
}

/// Restart the USB device of every attached module of `kind` (Windows: `pnputil /restart-device`,
/// elevated, so the user sees a UAC prompt). Blocks until it is done; call from a blocking thread.
pub fn restart_module(kind: mh_protocol::ModuleKind) -> Result<(), String> {
    platform::restart_module(kind)
}

/// Open a program, file, folder or URL like the Run box (Win+R) does: a bare name such as `notepad`
/// or `calc` is found on the PATH and in the registered App Paths, `ms-settings:` and other
/// protocols work too.
pub fn shell_open(target: &str) -> Result<(), String> {
    // a test copy must not open windows on the screen of the person working here
    if crate::automation::blocks_opening(target) {
        return Ok(());
    }
    platform::shell_open(target).map_err(|e| format!("cannot open \"{target}\": {e}"))
}

/// What the system says of its error number `code`, in its own language: to tell which one a message is. None elsewhere than on
/// Windows, where the messages are HubDeck's own.
pub fn says(code: u32) -> Option<String> {
    #[cfg(windows)]
    return Some(windows::core::HRESULT::from_win32(code).message()).filter(|m| !m.is_empty());
    #[cfg(not(windows))]
    return (code == u32::MAX).then(String::new);
}

/// [`shell_open`] on a thread made for this one call: Windows wants COM there (some programs' own openers
/// use it) and to be done before the thread ends.
pub fn shell_open_beside(target: &str) -> Result<(), String> {
    if crate::automation::blocks_opening(target) {
        return Ok(());
    }
    #[cfg(windows)]
    let opened = platform::shell_open_beside(target);
    #[cfg(not(windows))]
    let opened = platform::shell_open(target);
    opened.map_err(|e| format!("cannot open \"{target}\": {e}"))
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;

    use base64::Engine as _;
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Power::{DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification};
    use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DEVICE_NOTIFY_CALLBACK, DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND,
        RegisterClassW, SW_HIDE, SW_SHOWNORMAL, SetWindowLongPtrW, WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    use crate::deck::Deck;

    unsafe extern "system" fn on_power(context: *const c_void, kind: u32, _setting: *const c_void) -> u32 {
        // SAFETY: `context` is the leaked `Deck` registered below; it lives for the whole process.
        let deck = unsafe { &*(context as *const Deck) };
        match kind {
            PBT_APMSUSPEND => deck.suspend(),
            PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => deck.resume(),
            _ => {}
        }
        0
    }

    pub fn watch_power(deck: Deck) {
        // both live until the process exits, like the registration itself
        let context = Box::into_raw(Box::new(deck)) as *mut c_void;
        let params = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(on_power), Context: context }));
        let mut handle = std::ptr::null_mut();
        // SAFETY: `params` stays valid forever; Windows calls `on_power` on its own thread.
        let err = unsafe { PowerRegisterSuspendResumeNotification(DEVICE_NOTIFY_CALLBACK, HANDLE(params as *mut _ as *mut c_void), &mut handle) };
        if err != ERROR_SUCCESS {
            log::warn!("sleep/resume notifications unavailable ({err:?}); the deck is not released before sleep");
        }
    }

    type AtEnd = std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>;

    unsafe extern "system" fn session_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_QUERYENDSESSION => LRESULT(1),
            WM_ENDSESSION => {
                // wparam 0: another app stopped the shutdown
                if wparam.0 != 0 {
                    // SAFETY: the pointer set right after the window was made; it is never freed.
                    let then = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AtEnd).as_ref() };
                    if let Some(then) = then.and_then(|t| t.lock().unwrap_or_else(|e| e.into_inner()).take()) {
                        then();
                    }
                }
                LRESULT(0)
            }
            // SAFETY: the window's own message, passed on as it came.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    /// A window nobody sees on a thread of its own: Windows tells only top-level windows that the session
    /// ends, and HubDeck's window is freed while it sits in the tray. Returns its handle.
    pub fn session_window(then: Box<dyn FnOnce() + Send>) -> Option<isize> {
        let (tx, rx) = std::sync::mpsc::channel();
        let run = move || {
            // SAFETY: plain Win32 calls; the class name and procedure live as long as the process, and
            // the callback is leaked for the window's life.
            unsafe {
                let class = w!("HubDeckSession");
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(session_proc), lpszClassName: class, ..Default::default() });
                let hwnd = match CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("HubDeck"), WS_OVERLAPPED, 0, 0, 0, 0, None, None, None, None) {
                    Ok(hwnd) => hwnd,
                    Err(e) => {
                        log::warn!("session window: {e}");
                        return;
                    }
                };
                let then: &'static AtEnd = Box::leak(Box::new(std::sync::Mutex::new(Some(then))));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, then as *const AtEnd as isize);
                let _ = tx.send(hwnd.0 as isize);
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    DispatchMessageW(&msg);
                }
            }
        };
        std::thread::Builder::new().name("session-end".into()).spawn(run).ok()?;
        rx.recv().ok()
    }

    pub fn shell_open(target: &str) -> Result<(), String> {
        execute(target, 0)
    }

    pub fn shell_open_beside(target: &str) -> Result<(), String> {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};
        // SAFETY: a plain call; let go below on the same thread, only when it was taken here.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
        let opened = execute(target, SEE_MASK_NOASYNC);
        if com {
            // SAFETY: pairs with the call above.
            unsafe { CoUninitialize() };
        }
        opened
    }

    fn execute(target: &str, how: u32) -> Result<(), String> {
        let file = HSTRING::from(target);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            // no error dialog from the shell: the error goes to the app's banner instead
            fMask: SEE_MASK_FLAG_NO_UI | how,
            lpFile: PCWSTR(file.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: every pointer in `info` outlives the call; no process handle is asked for.
        unsafe { ShellExecuteExW(&mut info) }.map_err(|e| e.message())
    }

    pub fn restart_module(kind: mh_protocol::ModuleKind) -> Result<(), String> {
        // the instance id carries the USB serial from when the module was attached; a wedged
        // module's serial reads as garbage now, so find it by vendor and product id instead
        let script = format!(
            "$ids = @(Get-PnpDevice -PresentOnly | Where-Object {{ $_.InstanceId -like 'USB\\VID_{:04X}&PID_{:04X}*' }} | ForEach-Object InstanceId)\n\
             if ($ids.Count -eq 0) {{ exit 2 }}\n\
             foreach ($id in $ids) {{ pnputil /restart-device $id | Out-Null }}\n\
             exit 0",
            mh_protocol::VENDOR_ID,
            kind.product_id()
        );
        let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let params = HSTRING::from(format!("-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {}", base64::engine::general_purpose::STANDARD.encode(utf16)));
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: w!("runas"),
            lpFile: w!("powershell.exe"),
            lpParameters: PCWSTR(params.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        // SAFETY: every pointer in `info` outlives the call; the process handle is closed below.
        unsafe {
            ShellExecuteExW(&mut info).map_err(|e| if e.code().0 as u32 == 0x800704C7 { "cancelled".to_string() } else { e.message() })?;
            if info.hProcess.is_invalid() {
                return Err("could not restart as administrator: try again and answer Yes when Windows asks".into());
            }
            WaitForSingleObject(info.hProcess, INFINITE);
            let mut code = 0u32;
            let _ = GetExitCodeProcess(info.hProcess, &mut code);
            let _ = CloseHandle(info.hProcess);
            match code {
                0 => Ok(()),
                2 => Err(format!("no {} module found", kind.name())),
                c => Err(format!("restart failed (exit code {c})")),
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use crate::deck::Deck;

    #[cfg(target_os = "linux")]
    pub fn watch_power(deck: Deck) {
        super::logind::watch(deck);
    }

    #[cfg(target_os = "macos")]
    pub fn watch_power(deck: Deck) {
        use std::ffi::c_void;

        unsafe extern "C" {
            fn mh_watch_power(ctx: *mut c_void, cb: Option<unsafe extern "C" fn(*mut c_void, i32)>) -> i32;
        }

        /// `kind`: 0 = system will sleep, 1 = system has powered on.
        unsafe extern "C" fn on_power(ctx: *mut c_void, kind: i32) {
            // SAFETY: `ctx` is the leaked `Deck` registered below; it lives for the process.
            let deck = unsafe { &*(ctx as *const Deck) };
            match kind {
                0 => deck.suspend(),
                1 => deck.resume(),
                _ => {}
            }
        }

        // lives until the process exits, like the IOKit registration itself
        let ctx = Box::into_raw(Box::new(deck)) as *mut c_void;
        // SAFETY: `ctx` stays valid forever; the helper calls `on_power` from its CFRunLoop thread.
        if unsafe { mh_watch_power(ctx, Some(on_power)) } != 0 {
            drop(unsafe { Box::from_raw(ctx as *mut Deck) });
            log::warn!("sleep/resume notifications unavailable; the deck is not released before sleep");
            return;
        }
        log::info!("sleep/resume notifications registered (IOKit)");
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub fn watch_power(_deck: Deck) {
        log::info!("sleep/resume notifications are not wired up on this platform yet");
    }

    pub fn restart_module(_kind: mh_protocol::ModuleKind) -> Result<(), String> {
        Err("not available on this system: pull the module off the base and put it back".into())
    }

    pub fn shell_open(target: &str) -> Result<(), String> {
        if target.contains(':') && !std::path::Path::new(target).exists() {
            return tauri_plugin_opener::open_url(target, None::<&str>).map_err(|e| e.to_string());
        }
        // Linux: an app from its .desktop file is a command line ("/usr/bin/firefox",
        // "flatpak run org.mozilla.firefox"); run it rather than opening it as a file
        #[cfg(target_os = "linux")]
        {
            let mut words = target.split_whitespace();
            if let Some(program) = words.next()
                && !program.contains(':')
                && (std::path::Path::new(program).is_file() || !program.contains('/'))
            {
                match std::process::Command::new(program).args(words).spawn() {
                    Ok(_) => return Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.to_string()),
                }
            }
        }
        // macOS: a bare name like "Safari" is an application
        #[cfg(target_os = "macos")]
        if !std::path::Path::new(target).exists() {
            let status = std::process::Command::new("open").arg("-a").arg(target).status().map_err(|e| e.to_string())?;
            return if status.success() { Ok(()) } else { Err(format!("{target} was not found: pick the app again (Pick an app) or check its name")) };
        }
        tauri_plugin_opener::open_path(target, None::<&str>).map_err(|e| e.to_string())
    }
}

/// Sleep and resume from logind, which every systemd desktop has. Both ends are command-line
/// tools that come with the desktop, like the lock state in `engine/idle.rs`: `gdbus monitor`
/// prints logind's `PrepareForSleep` signal, and a `systemd-inhibit` child holds a delay lock, so
/// that logind waits (up to `InhibitDelayMaxSec`, 5 s by default) until the deck is released.
#[cfg(target_os = "linux")]
mod logind {
    use std::io::{BufRead, BufReader};
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    use crate::deck::Deck;

    /// A line of `gdbus monitor`: `Some(true)` before sleep, `Some(false)` after waking up.
    /// `/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (true,)`
    pub(super) fn sleep_signal(line: &str) -> Option<bool> {
        let value = line.split_once("org.freedesktop.login1.Manager.PrepareForSleep")?.1.trim_start();
        if value.starts_with("(true") {
            Some(true)
        } else if value.starts_with("(false") {
            Some(false)
        } else {
            None
        }
    }

    /// Ask logind to wait for us before sleeping. The lock lives as long as the child, and the
    /// child (`cat`) as long as its input is open: it also ends when HubDeck does.
    fn delay_sleep() -> Option<Child> {
        Command::new("systemd-inhibit")
            .args(["--what=sleep", "--mode=delay", "--who=HubDeck", "--why=Releasing the deck before sleep", "cat"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .inspect_err(|e| log::warn!("systemd-inhibit: {e}; sleep does not wait for the deck to be released"))
            .ok()
    }

    /// Give the delay lock back: the computer may sleep now.
    fn allow_sleep(lock: Option<Child>) {
        if let Some(mut child) = lock {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }

    pub fn watch(deck: Deck) {
        let spawned = std::thread::Builder::new().name("power".into()).spawn(move || {
            loop {
                let mut monitor = Command::new("gdbus");
                monitor.args(["monitor", "--system", "--dest", "org.freedesktop.login1", "--object-path", "/org/freedesktop/login1"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
                // SAFETY: prctl is async-signal-safe; it only asks the kernel to end the child
                // with this thread, which lives as long as HubDeck.
                unsafe {
                    monitor.pre_exec(|| {
                        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                        Ok(())
                    });
                }
                let mut monitor = match monitor.spawn() {
                    Ok(child) => child,
                    Err(e) => {
                        log::warn!("sleep/resume notifications unavailable (gdbus: {e}); the deck is not released before sleep");
                        return;
                    }
                };
                let mut lock = delay_sleep();
                if let Some(out) = monitor.stdout.take() {
                    for line in BufReader::new(out).lines().map_while(Result::ok) {
                        match sleep_signal(&line) {
                            Some(true) => {
                                deck.suspend();
                                allow_sleep(lock.take());
                            }
                            Some(false) => {
                                deck.resume();
                                if lock.is_none() {
                                    lock = delay_sleep();
                                }
                            }
                            None => {}
                        }
                    }
                }
                allow_sleep(lock.take());
                let _ = monitor.wait();
                log::warn!("the watch for sleep and resume ended; starting it again in 5 s");
                std::thread::sleep(Duration::from_secs(5));
            }
        });
        if let Err(e) = spawned {
            log::warn!("sleep/resume notifications unavailable ({e}); the deck is not released before sleep");
        }
    }
}

#[cfg(test)]
mod tests {
    /// The messages Windows sends at a shutdown, sent to our window alone: the work runs once, and only
    /// when the session really ends.
    #[cfg(windows)]
    #[test]
    fn the_end_of_the_session_is_noticed_once() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU32, Ordering};
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SendMessageW, WM_ENDSESSION, WM_QUERYENDSESSION};
        let ran = Arc::new(AtomicU32::new(0));
        let count = ran.clone();
        let window = super::platform::session_window(Box::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }))
        .expect("a window");
        let hwnd = HWND(window as *mut _);
        let send = |msg, ending: usize| unsafe { SendMessageW(hwnd, msg, Some(WPARAM(ending)), Some(LPARAM(0))).0 };
        assert!(!unsafe { IsWindowVisible(hwnd) }.as_bool());
        assert_eq!(send(WM_QUERYENDSESSION, 0), 1, "never holds a shutdown up");
        send(WM_ENDSESSION, 0);
        assert_eq!(ran.load(Ordering::SeqCst), 0, "the shutdown was cancelled");
        send(WM_ENDSESSION, 1);
        send(WM_ENDSESSION, 1);
        assert_eq!(ran.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn unknown_program_says_what_was_not_found() {
        let e = super::shell_open("hubdeck-no-such-program-42").unwrap_err();
        assert!(e.contains("hubdeck-no-such-program-42"), "{e}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn logind_says_sleep_and_resume() {
        use super::logind::sleep_signal;
        // what `gdbus monitor` prints (glib gio/gdbus-tool.c, `monitor_signal_cb`)
        assert_eq!(sleep_signal("/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (true,)"), Some(true));
        assert_eq!(sleep_signal("/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (false,)"), Some(false));
        assert_eq!(sleep_signal("/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForShutdown (true,)"), None);
        assert_eq!(sleep_signal("Monitoring signals on object /org/freedesktop/login1 owned by org.freedesktop.login1"), None);
        assert_eq!(sleep_signal("The name org.freedesktop.login1 is owned by :1.5"), None);
    }
}
