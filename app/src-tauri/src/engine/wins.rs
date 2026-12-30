//! The open windows, for the deck's "Open windows" ([`super::sheet`]; owner, 2026-12-21): which there are, a small
//! live picture of each, and one brought to the front.
//!
//! Where the pictures come from (Windows): the system's own window thumbnails (`DwmRegisterThumbnail`, what the taskbar
//! and Alt+Tab show), laid out by the graphics card on one small window of ours far off every screen, and that one
//! window read back with Windows.Graphics.Capture. A picture asked of every window (`PrintWindow`) took 30-76 ms each
//! on the owner's PC and froze with a program that hangs; here no other program is asked for anything, one small
//! picture is read for all fifteen, and the capture's yellow border is round a window nobody sees. A window the system
//! has no picture of keeps the last one seen this session, else its program's icon stands for it.
//!
//! It works only while a sheet is open or a key shows a cut-out ([`super::cutout`]); [`Shots`] is dropped with it. The
//! pictures are in memory alone: never in a file, a log or a report.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// A picture's size: the part of a key above its name.
pub const SHOT_W: usize = 79;
pub const SHOT_H: usize = 56;
/// As many as there are keys.
pub const SHOTS: usize = 15;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Win {
    /// The system's handle; 0 where there is none (macOS: the program's path stands for it).
    pub id: isize,
    /// `chrome.exe`
    pub exe: String,
    pub path: String,
    pub title: String,
    pub minimised: bool,
}

/// A part of a window, in 65535ths of its width and height: it holds when the window gets another size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cut {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

/// A picture wanted of a window, `w` x `h` large (at most [`CELL`] each way): its beginning, filling the picture, or a cut-out,
/// whole within it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct View {
    pub id: isize,
    pub cut: Option<Cut>,
    pub w: u16,
    pub h: u16,
}

impl View {
    /// A window as "Open windows" shows it.
    pub fn whole(id: isize) -> Self {
        Self { id, cut: None, w: SHOT_W as u16, h: SHOT_H as u16 }
    }
}

/// The largest picture: a key as it lies, or turned by a quarter.
#[cfg_attr(not(windows), allow(dead_code))]
pub const CELL: usize = 79;

/// RGBA, as large as its [`View`] says.
pub type Shot = Arc<Vec<u8>>;

/// The live pictures of the windows shown now.
pub struct Shots {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    want: Mutex<Vec<View>>,
    seen: Mutex<std::collections::HashMap<View, Shot>>,
    version: AtomicU64,
    stop: AtomicBool,
}

/// Pictures kept from this session's sheets, for windows that have none now.
static KEPT: Mutex<Option<std::collections::HashMap<View, Shot>>> = Mutex::new(None);
const KEEP: usize = 60;

impl Shots {
    /// Starts reading; nothing is read before [`Shots::show`] names windows.
    pub fn start() -> Self {
        let shared = Arc::new(Shared::default());
        if let Some(kept) = &*KEPT.lock().unwrap_or_else(|e| e.into_inner()) {
            shared.seen.lock().unwrap_or_else(|e| e.into_inner()).clone_from(kept);
        }
        let mine = shared.clone();
        if let Err(e) = std::thread::Builder::new().name("window pictures".into()).spawn(move || {
            if let Err(e) = platform::read(&mine) {
                log::info!("no live pictures of windows: {e}");
            }
        }) {
            log::warn!("window pictures: {e}");
        }
        Self { shared }
    }

    /// These from now on, in the order of their places; [`SHOTS`] at most.
    pub fn show(&self, views: Vec<View>) {
        *self.shared.want.lock().unwrap_or_else(|e| e.into_inner()) = views;
    }

    pub fn of(&self, view: &View) -> Option<Shot> {
        self.shared.seen.lock().unwrap_or_else(|e| e.into_inner()).get(view).cloned()
    }

    /// Another number when a picture changed.
    pub fn version(&self) -> u64 {
        self.shared.version.load(Ordering::Relaxed)
    }
}

impl Drop for Shots {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        let mut seen = std::mem::take(&mut *self.shared.seen.lock().unwrap_or_else(|e| e.into_inner()));
        if seen.len() > KEEP {
            let open: std::collections::HashSet<isize> = list().iter().map(|w| w.id).collect();
            seen.retain(|v, _| open.contains(&v.id));
        }
        *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some(seen);
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Shared {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// A new picture: kept when it shows something and is another than before.
    fn put(&self, id: View, shot: Vec<u8>) -> bool {
        // all of one colour: the system had nothing to give (a protected window is black). A cut-out may be a lamp, which
        // is one colour, too, but not black
        let points = shot.as_chunks::<4>().0;
        if points.windows(2).all(|p| p[0] == p[1]) && (id.cut.is_none() || points.first().is_none_or(|p| p[..3] == [0; 3])) {
            return false;
        }
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        // the hair's change that keeps the system reading (`stir`) is no news
        if seen.get(&id).is_some_and(|old| old.iter().zip(&shot).all(|(a, b)| a.abs_diff(*b) <= 2)) {
            return false;
        }
        seen.insert(id, Arc::new(shot));
        true
    }
}

/// For a test: how a window of ours is drawn.
#[cfg(all(test, windows))]
pub use platform::corner;

/// The windows open now, the one used last first.
pub fn list() -> Vec<Win> {
    platform::list(false)
}

/// The windows a cut-out may be of; in a test copy its own alone, the only ones a walk may look at (another program's
/// lay in the same place far off the screens and was picked, 2026-12-22).
pub fn list_for_cuts() -> Vec<Win> {
    let test = crate::automation::get().is_some();
    platform::list(test).into_iter().filter(|w| !test || own(w)).collect()
}

fn own(w: &Win) -> bool {
    std::env::current_exe().is_ok_and(|e| e.to_string_lossy().eq_ignore_ascii_case(&w.path))
}

/// The window in front, out of `all` ([`everything`]).
pub fn in_front(all: &[Win]) -> Option<Win> {
    #[cfg(windows)]
    {
        let front = platform::front();
        all.iter().find(|w| w.id == front).cloned()
    }
    #[cfg(not(windows))]
    {
        let win = active_win_pos_rs::get_active_window().ok()?;
        let path = win.process_path.to_string_lossy().to_string();
        let exe = path.rsplit('/').next().unwrap_or(&path).to_string();
        // the list says which program it is, this which window
        let known = all.iter().any(|w| path.starts_with(&w.path) && !w.path.is_empty());
        (known || !path.is_empty()).then_some(Win { id: 0, exe, path, title: win.title, minimised: false })
    }
}

/// What the live pictures need, made ready beside the engine.
pub fn warm() {
    platform::warm();
}

/// Whether a window found before is still there.
pub fn alive(id: isize) -> bool {
    platform::alive(id)
}

/// The windows on the screen, the front one first, and where each lies (left, top, width, height): what its picture is of,
/// without the unseen rim the system counts to it (`what_a_thumbnail_covers`).
/// `test`: a test copy's own, and no others.
pub fn frames(test: bool) -> Vec<(Win, (i32, i32, i32, i32))> {
    platform::frames(test).into_iter().filter(|(w, _)| !test || own(w)).collect()
}

/// Brings a window to the front: the one documented call, and a look whether the system did it. It may take a third of a
/// second, so never on the engine's thread. False: the system kept the window he works in (it refuses a program in the
/// background while its lock lasts, and the owner's word of 2026-10-16 is not to go round that: no key made up, no
/// borrowed input queue, no changed lock); the wanted window's button in the taskbar blinks then. After a press on
/// the deck alone it is asked for once more through UI Automation (his word of 2026-12-22). What else the system documents for this: `docs/KNOWLEDGE.md` > "A window brought to the front".
pub fn to_front(hwnd: isize) -> bool {
    platform::to_front(hwnd)
}

/// All open windows with HubDeck's own, the one used last first: what "Someone's here" puts away and back.
pub fn everything() -> Vec<Win> {
    platform::list(true)
}

/// Down to the taskbar, or back as it was, large or small. The window's own program does it when it can: one that hangs is
/// not waited for, and one that runs as administrator does not let us (Windows' rule), so it stays.
pub fn set_minimised(id: isize, down: bool) {
    platform::set_minimised(id, down);
}

/// Left, top, width, height, in the screen's own points.
pub type Rect = (i32, i32, i32, i32);

/// A screen: its whole and what the taskbar leaves of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub whole: Rect,
    pub free: Rect,
}

/// The screens, the main one first.
pub fn monitors() -> Vec<Monitor> {
    platform::monitors()
}

/// The windows on the screens with where each lies, HubDeck's own too, the front one first. A test copy knows its own alone.
pub fn laid_out() -> Vec<(Win, Rect)> {
    let test = crate::automation::get().is_some() && !crate::automation::real_deck();
    platform::frames(true).into_iter().filter(|(w, _)| !test || own(w)).collect()
}

/// Where a window lies on the screens now, without its unseen rim.
#[cfg_attr(not(test), allow(dead_code))]
pub fn frame(id: isize) -> Option<Rect> {
    platform::frame(id)
}

/// Lays a window so that what is seen of it fills `to` to the point. A window that has a size of its own, or will not be as
/// small, keeps it and stands at the side of `to` that `sides` names (-1 left or top, 0 the middle, 1 right or bottom).
/// `behind`: just under that window, else where it was among them. It asks the window's own program and looks what came of
/// it, half a second at most: never on the engine's thread. False: the window did not follow (it runs as administrator, or
/// hangs).
pub fn place(id: isize, to: Rect, sides: (i8, i8), behind: Option<isize>) -> bool {
    platform::place(id, to, sides, behind)
}

/// Over the whole free part of the screen `on`, as the system does it: the window's own button puts it back.
pub fn maximise(id: isize, on: Monitor) -> bool {
    platform::maximise(id, on)
}

/// Where something `size` large stands in `to`, by [`place`]'s sides.
#[cfg_attr(not(windows), allow(dead_code))]
fn stand((left, top, w, h): Rect, size: (i32, i32), sides: (i8, i8)) -> (i32, i32) {
    let at = |from: i32, room: i32, of: i32, side: i8| match side {
        -1 => from,
        1 => from + room - of,
        // the title bar stays to be reached
        _ => from + ((room - of) / 2).max(0),
    };
    (at(left, w, size.0, sides.0), at(top, h, size.1, sides.1).max(top))
}

/// One screen with its windows, alive, `w` x `h` large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    pub monitor: Monitor,
    pub w: usize,
    pub h: usize,
    /// This one lies on top of the others in the picture.
    pub front: isize,
}

/// The live picture of a screen ([`super::arrange`]). Put together from the windows' thumbnails, as the windows' own small
/// pictures are: the screen itself is not recorded.
pub struct Scene {
    shared: Arc<SceneShared>,
}

#[derive(Default)]
struct SceneShared {
    aim: Mutex<Option<Aim>>,
    /// RGBA, and what it is of.
    picture: Mutex<Option<(Aim, Arc<Vec<u8>>)>>,
    version: AtomicU64,
    stop: AtomicBool,
}

impl Scene {
    pub fn start() -> Self {
        let shared = Arc::new(SceneShared::default());
        let mine = shared.clone();
        if let Err(e) = std::thread::Builder::new().name("screen picture".into()).spawn(move || {
            if let Err(e) = platform::read_scene(&mine) {
                log::info!("no live picture of the screen: {e}");
            }
        }) {
            log::warn!("screen picture: {e}");
        }
        Self { shared }
    }

    pub fn aim(&self, at: Aim) {
        *self.shared.aim.lock().unwrap_or_else(|e| e.into_inner()) = Some(at);
    }

    /// The newest picture that is as large as `w` x `h`.
    pub fn picture(&self, w: usize, h: usize) -> Option<(Aim, Arc<Vec<u8>>)> {
        self.shared.picture.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|(a, _)| (a.w, a.h) == (w, h))
    }

    pub fn version(&self) -> u64 {
        self.shared.version.load(Ordering::Relaxed)
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

/// Where the screen `whole` lies in a picture `w` x `h`: as large as it fits, in the middle (left, top, width, height).
pub fn fitted((_, _, sw, sh): Rect, w: usize, h: usize) -> (f32, f32, f32, f32) {
    let k = (w as f32 / sw.max(1) as f32).min(h as f32 / sh.max(1) as f32);
    let (pw, ph) = (sw as f32 * k, sh as f32 * k);
    ((w as f32 - pw) / 2.0, (h as f32 - ph) / 2.0, pw, ph)
}

/// The part of a window at `lies` that is on the screen, in the window's own points, and where that comes in the picture.
#[cfg_attr(not(windows), allow(dead_code))]
fn on_screen(lies: Rect, whole: Rect, (w, h): (usize, usize)) -> Option<(Edges, Edges)> {
    let (l, t) = (lies.0.max(whole.0), lies.1.max(whole.1));
    let (r, b) = ((lies.0 + lies.2).min(whole.0 + whole.2), (lies.1 + lies.3).min(whole.1 + whole.3));
    if r <= l || b <= t {
        return None;
    }
    let (px, py, pw, _) = fitted(whole, w, h);
    let k = pw / whole.2.max(1) as f32;
    let at = |v: i32, from: i32, p: f32| (p + (v - from) as f32 * k).round() as i32;
    let to = (at(l, whole.0, px), at(t, whole.1, py), at(r, whole.0, px), at(b, whole.1, py));
    (to.2 > to.0 && to.3 > to.1).then_some(((l - lies.0, t - lies.1, r - lies.0, b - lies.1), to))
}

/// A press on a window's place. Elsewhere than on Windows a program is opened again, which brings it forward.
pub fn choose(win: &Win) -> bool {
    if cfg!(windows) { to_front(win.id) } else { crate::system::shell_open_beside(&win.path).is_ok() }
}

/// Left, top, right, bottom.
type Edges = (i32, i32, i32, i32);

/// Which part of a window `w` x `h` a view takes, and where that lies in its picture. A whole window fills the picture
/// without being bent, rather with its left, where text begins, and its top, where a page does; a cut-out is there whole, in
/// the middle.
#[cfg_attr(not(windows), allow(dead_code))]
fn part(view: &View, w: i32, h: i32) -> (Edges, Edges) {
    let (w, h, vw, vh) = (w.max(1), h.max(1), i32::from(view.w), i32::from(view.h));
    let Some(cut) = view.cut else {
        let shape = vw as f32 / vh as f32;
        let (pw, ph) = if w as f32 / h as f32 > shape { ((h as f32 * shape) as i32, h) } else { (w, (w as f32 / shape) as i32) };
        let left = (w - pw) * 3 / 10;
        return ((left, 0, left + pw.max(1), ph.max(1)), (0, 0, vw, vh));
    };
    let at = |share: u16, of: i32| (f32::from(share) / 65535.0 * of as f32).round() as i32;
    let (left, top) = (at(cut.x, w).clamp(0, w - 1), at(cut.y, h).clamp(0, h - 1));
    let (cw, ch) = (at(cut.w, w).clamp(1, w - left), at(cut.h, h).clamp(1, h - top));
    let fits = |cw: i32, ch: i32| (vw as f32 / cw as f32).min(vh as f32 / ch as f32);
    // shrunk, a point of the picture is mixed of the window's points round it, at the edge of some outside the part too: two
    // points of the picture wide at a quarter of the size (measured 2026-12-22). The source is taken in by as much
    let hair = if fits(cw, ch) < 1.0 { (2.25 / fits(cw, ch)).ceil() as i32 } else { 0 };
    let (inx, iny) = (hair.min(cw / 10), hair.min(ch / 10));
    let (left, top, cw, ch) = (left + inx, top + iny, cw - 2 * inx, ch - 2 * iny);
    let k = fits(cw, ch);
    let (dw, dh) = (((cw as f32 * k).round() as i32).clamp(1, vw), ((ch as f32 * k).round() as i32).clamp(1, vh));
    let (x, y) = ((vw - dw) / 2, (vh - dh) / 2);
    ((left, top, left + cw, top + ch), (x, y, x + dw, y + dh))
}

#[cfg(windows)]
mod platform {
    use std::time::{Duration, Instant};

    use windows::Foundation::TimeSpan;
    use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
    use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice,
        ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
    };
    use windows::Win32::Graphics::Dwm::{
        DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
        DwmGetWindowAttribute, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    };
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, EnumDisplayMonitors, GetMonitorInfoW, GetStockObject, HBRUSH, HDC, HMONITOR, MONITORINFO};
    use windows::Win32::System::Com::CoIncrementMTAUsage;
    use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
    use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumChildWindows, EnumWindows, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindow,
        GetWindowLongW, GetWindowPlacement, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed, MSG, PM_REMOVE, PeekMessageW, RegisterClassW,
        SW_MAXIMIZE, SW_RESTORE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowPlacement,
        SetWindowPos, ShowWindow, ShowWindowAsync, WINDOWPLACEMENT, WNDCLASSW, WPF_ASYNCWINDOWPLACEMENT, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_POPUP, WS_THICKFRAME,
    };
    use windows::core::{BOOL, Interface, factory, w};

    use super::{CELL, SHOTS, Shared, View, Win, part};

    /// Our own window's cells: five beside each other, three rows.
    const ACROSS: usize = 5;
    const STAGE_W: usize = CELL * ACROSS;
    const STAGE_H: usize = CELL * SHOTS.div_ceil(ACROSS);
    /// Far off every screen.
    const FAR: i32 = -30000;
    /// How often it is read: the keys take some sixteen pictures a second, and a small one says enough at eight.
    const EVERY: Duration = Duration::from_millis(125);

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam is the Vec passed by `list` below, alive for the whole enumeration.
        let found = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
        found.push(hwnd);
        BOOL(1)
    }

    /// Whether Alt+Tab would show it: on the screen or in the taskbar, not a helper of another one, on this desktop.
    fn counts(hwnd: HWND) -> bool {
        // SAFETY: plain queries on a handle EnumWindows gave us; a stale one only fails.
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
            IsWindowVisible(hwnd).as_bool() && cloaked == 0 && style & WS_EX_TOOLWINDOW.0 == 0 && (!owned || style & WS_EX_APPWINDOW.0 != 0)
        }
    }

    fn pid_of(hwnd: HWND) -> u32 {
        let mut pid = 0;
        // SAFETY: a plain query.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        pid
    }

    /// The program behind a window. A Store app's window belongs to Windows' frame program: its own is one inside it.
    fn program(hwnd: HWND) -> Option<(u32, String)> {
        let pid = pid_of(hwnd);
        let path = super::super::apps::path_of_pid(pid)?;
        if !path.to_lowercase().ends_with("\\applicationframehost.exe") {
            return Some((pid, path));
        }
        let mut inside: Vec<HWND> = Vec::new();
        // SAFETY: the callback only uses the Vec while EnumChildWindows runs.
        let _ = unsafe { EnumChildWindows(Some(hwnd), Some(collect), LPARAM(&raw mut inside as isize)) };
        let own = inside.into_iter().map(pid_of).find(|p| *p != pid)?;
        Some((own, super::super::apps::path_of_pid(own)?))
    }

    pub fn list(ours: bool) -> Vec<Win> {
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: the callback only uses the Vec while EnumWindows runs.
        let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut all as isize)) };
        let own = std::process::id();
        all.into_iter()
            .filter(|h| counts(*h))
            .filter_map(|hwnd| {
                let mut buf = [0u16; 256];
                // SAFETY: the buffer's length goes with it.
                let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
                if n <= 0 {
                    return None;
                }
                let (pid, path) = program(hwnd)?;
                let exe = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
                // the desktop itself, and HubDeck's own window: it is not what one looks for from the deck
                if pid == own && !ours || exe.eq_ignore_ascii_case("explorer.exe") && class(hwnd) == "Progman" {
                    return None;
                }
                // SAFETY: a plain query.
                let minimised = unsafe { IsIconic(hwnd) }.as_bool();
                Some(Win { id: hwnd.0 as isize, exe, path, title: String::from_utf16_lossy(&buf[..n as usize]), minimised })
            })
            .collect()
    }

    #[cfg(test)]
    pub fn sizes() -> Vec<(String, String)> {
        // SAFETY: for this test's thread; plain queries.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let stage = Stage::new(STAGE_W, STAGE_H).unwrap();
        list(true)
            .into_iter()
            .filter_map(|w| {
                let hwnd = HWND(w.id as *mut _);
                let (mut whole, mut seen) = (RECT::default(), RECT::default());
                // SAFETY: as above.
                unsafe {
                    GetWindowRect(hwnd, &mut whole).ok()?;
                    DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut seen).cast(), size_of::<RECT>() as u32).ok()?;
                    let t = DwmRegisterThumbnail(stage.0, hwnd).ok()?;
                    let size = DwmQueryThumbnailSourceSize(t);
                    let _ = DwmUnregisterThumbnail(t);
                    let (a, b, s) = ((whole.right - whole.left, whole.bottom - whole.top), (seen.right - seen.left, seen.bottom - seen.top), size.ok()?);
                    Some((w.exe, format!("window {a:?} frame {b:?} thumbnail {:?} offset {:?} minimised {}", (s.cx, s.cy), (seen.left - whole.left, seen.top - whole.top), w.minimised)))
                }
            })
            .collect()
    }

    pub fn front() -> isize {
        // SAFETY: a plain query.
        unsafe { GetForegroundWindow() }.0 as isize
    }

    pub fn alive(id: isize) -> bool {
        // SAFETY: a plain query; a stale handle is the question.
        unsafe { IsWindow(Some(HWND(id as *mut _))) }.as_bool()
    }

    pub fn frames(ours: bool) -> Vec<(Win, (i32, i32, i32, i32))> {
        // the screen's own points, whatever scale each monitor has
        // SAFETY: for this thread; put back below.
        let before = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let all = list(ours)
            .into_iter()
            .filter(|w| !w.minimised)
            .filter_map(|w| {
                let mut r = RECT::default();
                // SAFETY: the rectangle's size goes with it.
                unsafe { DwmGetWindowAttribute(HWND(w.id as *mut _), DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32) }.ok()?;
                (r.right > r.left && r.bottom > r.top).then_some((w, (r.left, r.top, r.right - r.left, r.bottom - r.top)))
            })
            .collect();
        // SAFETY: what this thread had.
        unsafe { SetThreadDpiAwarenessContext(before) };
        all
    }

    fn class(hwnd: HWND) -> String {
        let mut buf = [0u16; 64];
        // SAFETY: the buffer's length goes with it.
        let n = unsafe { GetClassNameW(hwnd, &mut buf) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    pub fn set_minimised(hwnd: isize, down: bool) {
        // SAFETY: a plain call that does not wait; a stale handle only fails.
        let _ = unsafe { ShowWindowAsync(HWND(hwnd as *mut _), if down { SW_SHOWMINNOACTIVE } else { SW_RESTORE }) };
    }

    unsafe extern "system" fn collect_monitor(m: HMONITOR, _: HDC, _: *mut RECT, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam is the Vec passed by `monitors` below, alive for the whole enumeration.
        let found = unsafe { &mut *(lparam.0 as *mut Vec<HMONITOR>) };
        found.push(m);
        BOOL(1)
    }

    fn rect(r: RECT) -> super::Rect {
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    }

    /// Runs `f` with the screen's own points, whatever scale each screen is set to.
    fn in_points<T>(f: impl FnOnce() -> T) -> T {
        // SAFETY: for this thread, put back after.
        let before = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let out = f();
        // SAFETY: what this thread had.
        unsafe { SetThreadDpiAwarenessContext(before) };
        out
    }

    pub fn monitors() -> Vec<super::Monitor> {
        in_points(|| {
            let mut all: Vec<HMONITOR> = Vec::new();
            // SAFETY: the callback only uses the Vec while EnumDisplayMonitors runs.
            let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect_monitor), LPARAM(&raw mut all as isize)) };
            let mut found: Vec<(bool, super::Monitor)> = all
                .into_iter()
                .filter_map(|m| {
                    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                    // SAFETY: the struct says its own size.
                    unsafe { GetMonitorInfoW(m, &mut info) }.as_bool().then(|| (info.dwFlags & 1 == 0, super::Monitor { whole: rect(info.rcMonitor), free: rect(info.rcWork) }))
                })
                .collect();
            // the main one first, the others from the left
            found.sort_by_key(|(other, m)| (*other, m.whole.0, m.whole.1));
            found.into_iter().map(|(_, m)| m).collect()
        })
    }

    pub fn frame(id: isize) -> Option<super::Rect> {
        in_points(|| seen(HWND(id as *mut _)))
    }

    fn seen(hwnd: HWND) -> Option<super::Rect> {
        let mut r = RECT::default();
        // SAFETY: the rectangle's size goes with it.
        unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32) }.ok()?;
        Some(rect(r))
    }

    fn outer(hwnd: HWND) -> Option<super::Rect> {
        let mut r = RECT::default();
        // SAFETY: a plain query.
        unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
        Some(rect(r))
    }

    /// Until `f` says so, a fifth of a second at most.
    fn soon(f: impl Fn() -> bool) -> bool {
        for _ in 0..20 {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// From the taskbar or from its largest straight to a plain window that lies at `to`: no stop at the size it had before.
    fn unfold(hwnd: HWND, to: super::Rect) {
        let mut at = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        // SAFETY: plain calls; the struct says its own size. The second does not wait for the window's program.
        unsafe {
            if !(IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool()) || GetWindowPlacement(hwnd, &mut at).is_err() {
                return;
            }
            // its numbers count from the free part of the main screen
            let (dx, dy) = monitors().first().map_or((0, 0), |m| (m.free.0 - m.whole.0, m.free.1 - m.whole.1));
            at.rcNormalPosition = RECT { left: to.0 - dx, top: to.1 - dy, right: to.0 - dx + to.2, bottom: to.1 - dy + to.3 };
            at.showCmd = SW_SHOWNOACTIVATE.0 as u32;
            at.flags = WPF_ASYNCWINDOWPLACEMENT;
            let _ = SetWindowPlacement(hwnd, &at);
        }
        // SAFETY: plain queries.
        soon(|| unsafe { !IsIconic(hwnd).as_bool() && !IsZoomed(hwnd).as_bool() });
    }

    pub fn place(id: isize, to: super::Rect, sides: (i8, i8), behind: Option<isize>) -> bool {
        let hwnd = HWND(id as *mut _);
        in_points(|| {
            // SAFETY: plain queries on a handle that may be stale.
            let (there, style) = unsafe { (IsWindow(Some(hwnd)).as_bool(), GetWindowLongW(hwnd, GWL_STYLE) as u32) };
            if !there {
                return false;
            }
            unfold(hwnd, to);
            let sizes = style & WS_THICKFRAME.0 != 0;
            let close = |a: super::Rect, b: super::Rect| (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1 && (a.2 - b.2).abs() <= 1 && (a.3 - b.3).abs() <= 1;
            let mut want = to;
            // again when it came to lie on a screen of another scale, whose rim and size differ, or when it has a least size
            for _ in 0..4 {
                let (Some(s), Some(o)) = (seen(hwnd), outer(hwnd)) else { return false };
                if !sizes {
                    let (x, y) = super::stand(to, (s.2, s.3), sides);
                    want = (x, y, s.2, s.3);
                }
                // the rim the system counts to the window and nobody sees
                let (l, t, r, b) = (s.0 - o.0, s.1 - o.1, o.0 + o.2 - s.0 - s.2, o.1 + o.3 - s.1 - s.3);
                let flags =
                    SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER | if behind.is_none() { SWP_NOZORDER } else { Default::default() } | if sizes { Default::default() } else { SWP_NOSIZE };
                // SAFETY: a plain call that does not wait for the window's program.
                let _ = unsafe { SetWindowPos(hwnd, behind.map(|b| HWND(b as *mut _)), want.0 - l, want.1 - t, want.2 + l + r, want.3 + t + b, flags) };
                if soon(|| seen(hwnd).is_some_and(|now| close(now, want))) {
                    return true;
                }
                let Some(now) = seen(hwnd) else { return false };
                if (now.2, now.3) != (want.2, want.3) {
                    // it is as small, or as large, as it will be
                    let (x, y) = super::stand(to, (now.2, now.3), sides);
                    want = (x, y, now.2, now.3);
                    if close(now, want) {
                        return true;
                    }
                }
            }
            false
        })
    }

    pub fn maximise(id: isize, on: super::Monitor) -> bool {
        let hwnd = HWND(id as *mut _);
        in_points(|| {
            // it grows on the screen it lies on
            let there = seen(hwnd).is_some_and(|s| {
                let (x, y) = (s.0 + s.2 / 2, s.1 + s.3 / 2);
                x >= on.whole.0 && x < on.whole.0 + on.whole.2 && y >= on.whole.1 && y < on.whole.1 + on.whole.3
            });
            if !there {
                let (l, t, w, h) = on.free;
                place(id, (l + w / 8, t + h / 8, w * 3 / 4, h * 3 / 4), (0, 0), None);
            }
            // SAFETY: plain calls; the first does not wait. A window that has no largest size keeps its own.
            unsafe {
                if GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_MAXIMIZEBOX.0 == 0 {
                    return place(id, on.free, (0, 0), None);
                }
                let _ = ShowWindowAsync(hwnd, SW_MAXIMIZE);
                soon(|| IsZoomed(hwnd).as_bool())
            }
        })
    }

    pub fn to_front(hwnd: isize) -> bool {
        let hwnd = HWND(hwnd as *mut _);
        // SAFETY: plain calls on a handle that may be stale (then they fail). `ShowWindowAsync` does not wait for the
        // window's own program, which may hang.
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return false;
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        if came(hwnd) {
            return true;
        }
        // Windows kept the one he works in: asked for as assistive programs do (owner, 2026-12-22, his "opcja A"), and only here,
        // after his own press
        let asked = ask_for_it(hwnd);
        let done = came(hwnd);
        log::info!("a window to the front: Windows held it back, {} {}", asked.unwrap_or_else(|e| e.message().to_string()), if done { "brought it" } else { "did not either" });
        done
    }

    /// Whether the window is in front; the change is not there at once: its own program answers it first.
    fn came(hwnd: HWND) -> bool {
        for _ in 0..15 {
            // SAFETY: a plain query.
            if unsafe { GetForegroundWindow() } == hwnd {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// UI Automation, the system's interface for programs that work a window for someone: the focus for the window, then its
    /// own button in the taskbar, which carries the window's number. What was tried last.
    fn ask_for_it(hwnd: HWND) -> windows::core::Result<String> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, IUIAutomationLegacyIAccessiblePattern, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_InvokePatternId,
            UIA_LegacyIAccessiblePatternId,
        };
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
        // SAFETY: COM calls on this thread, which ends with the matter; every object is reference counted, every result checked.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            if ui.ElementFromHandle(hwnd).and_then(|e| e.SetFocus()).is_ok() && came(hwnd) {
                return Ok("the focus".into());
            }
            let bar = ui.ElementFromHandle(FindWindowW(w!("Shell_TrayWnd"), None)?)?;
            let id = VARIANT::from(windows::core::BSTR::from(format!("Window: {:#x}", hwnd.0 as usize)));
            let button = bar.FindFirst(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &id)?)?;
            if let Ok(p) = button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                p.Invoke()?;
                return Ok("the taskbar's button".into());
            }
            button.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)?.DoDefaultAction()?;
            Ok("the taskbar's button (its default action)".into())
        }
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // SAFETY: the window's own message, passed on as it came.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// Our window far off the screens, on which the system lays the thumbnails.
    struct Stage(HWND);

    impl Stage {
        fn new(w: usize, h: usize) -> windows::core::Result<Self> {
            // SAFETY: a class registered twice only fails; the strings are static; the window is destroyed in `drop` on
            // this same thread.
            unsafe {
                let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("HubDeckWindowPictures"), hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() };
                RegisterClassW(&class);
                let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.lpszClassName, w!("HubDeck window pictures"), WS_POPUP, FAR, FAR, w as i32, h as i32, None, None, None, None)?;
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                Ok(Self(hwnd))
            }
        }

        fn pump(&self) {
            let mut msg = MSG::default();
            // SAFETY: only this thread's own messages.
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
        }
    }

    impl Drop for Stage {
        fn drop(&mut self) {
            // SAFETY: made on this thread.
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    /// The system puts a window together again only when something of its own changed, and a thumbnail that lives far off
    /// the screens is not that: our window is asked for by a hair's change of one thumbnail, seen by nobody (254 and 255
    /// of 255), before each reading.
    fn stir(thumb: isize, odd: bool) {
        let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_OPACITY, opacity: 254 + u8::from(odd), ..Default::default() };
        // SAFETY: the struct outlives the call; our own thumbnail.
        let _ = unsafe { DwmUpdateThumbnailProperties(thumb, &p) };
    }

    /// One window's thumbnail in its cell.
    struct Thumb {
        view: View,
        handle: isize,
        size: SIZE,
    }

    impl Thumb {
        fn new(stage: &Stage, view: View, cell: usize) -> Option<Self> {
            // SAFETY: two window handles; a closed source only fails.
            let handle = unsafe { DwmRegisterThumbnail(stage.0, HWND(view.id as *mut _)) }.ok()?;
            let mut t = Self { view, handle, size: SIZE::default() };
            t.fit(cell);
            Some(t)
        }

        /// Its part of the window, when the window's size changed.
        fn fit(&mut self, cell: usize) {
            // SAFETY: our own thumbnail's handle.
            let Ok(size) = (unsafe { DwmQueryThumbnailSourceSize(self.handle) }) else { return };
            if size == self.size {
                return;
            }
            self.size = size;
            let ((left, top, right, bottom), to) = part(&self.view, size.cx, size.cy);
            let (x, y) = ((cell % ACROSS * CELL) as i32, (cell / ACROSS * CELL) as i32);
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: x + to.0, top: y + to.1, right: x + to.2, bottom: y + to.3 },
                rcSource: RECT { left, top, right, bottom },
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            // SAFETY: the struct outlives the call.
            let _ = unsafe { DwmUpdateThumbnailProperties(self.handle, &p) };
        }
    }

    impl Drop for Thumb {
        fn drop(&mut self) {
            // SAFETY: our own thumbnail's handle, let go once.
            let _ = unsafe { DwmUnregisterThumbnail(self.handle) };
        }
    }

    /// Reads our window back from the graphics card.
    struct Camera {
        context: ID3D11DeviceContext,
        copy: ID3D11Texture2D,
        pool: Direct3D11CaptureFramePool,
        session: GraphicsCaptureSession,
        size: (usize, usize),
    }

    /// The graphics card's door, opened once: that takes half a second on the owner's PC (2026-12-22), which every opening of
    /// the windows waited for. It costs nothing while nothing is read through it.
    static CARD: std::sync::Mutex<Option<(ID3D11Device, ID3D11DeviceContext)>> = std::sync::Mutex::new(None);

    fn card() -> windows::core::Result<(ID3D11Device, ID3D11DeviceContext)> {
        let mut kept = CARD.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: a plain query. A driver that was reset, or a card that is gone, needs a new one.
        if let Some((device, context)) = kept.as_ref().filter(|(d, _)| unsafe { d.GetDeviceRemovedReason() }.is_ok()) {
            return Ok((device.clone(), context.clone()));
        }
        let (mut device, mut context): (Option<ID3D11Device>, Option<ID3D11DeviceContext>) = (None, None);
        // SAFETY: the out pointers outlive the calls; every object is reference counted.
        unsafe {
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
        }
        let (Some(device), Some(context)) = (device, context) else { return Err(windows::core::Error::empty()) };
        // a sheet and a cut-out may read at once, each on its own thread
        // SAFETY: a plain call on the context just made.
        let _ = unsafe { context.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true) };
        *kept = Some((device.clone(), context.clone()));
        Ok((device, context))
    }

    /// Opened before it is asked for, so the first picture is as quick as the next.
    pub fn warm() {
        stay_loaded();
        if let Err(e) = card() {
            log::info!("no live pictures of windows: {}", e.message());
        }
    }

    impl Camera {
        fn new(stage: &Stage, (w, h): (usize, usize)) -> windows::core::Result<Self> {
            let (device, context) = card()?;
            // SAFETY: the out pointers outlive the calls; every object is reference counted.
            unsafe {
                let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
                let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(stage.0)?;
                let size = item.Size()?;
                let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
                let session = pool.CreateCaptureSession(&item)?;
                let _ = session.SetIsCursorCaptureEnabled(false);
                // where the system knows them (Windows 11): no frame round our window, no more pictures than are read
                let _ = session.SetIsBorderRequired(false);
                let _ = session.SetMinUpdateInterval(TimeSpan { Duration: EVERY.as_nanos() as i64 / 100 });
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: size.Width as u32,
                    Height: size.Height as u32,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    ..Default::default()
                };
                let mut copy = None;
                device.CreateTexture2D(&desc, None, Some(&mut copy))?;
                let Some(copy) = copy else { return Err(windows::core::Error::empty()) };
                session.StartCapture()?;
                Ok(Self { context, copy, pool, session, size: (w.min(size.Width as usize), h.min(size.Height as usize)) })
            }
        }

        /// The newest picture of the stage, RGBA, or None when nothing moved since.
        fn take(&self, out: &mut Vec<u8>) -> bool {
            let mut newest = None;
            while let Ok(frame) = self.pool.TryGetNextFrame() {
                newest = Some(frame);
            }
            let Some(frame) = newest else { return false };
            let (w, h) = self.size;
            // SAFETY: the mapped memory is read only between Map and Unmap, row by row within its pitch.
            let read = unsafe {
                (|| -> windows::core::Result<()> {
                    let texture: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                    self.context.CopyResource(&self.copy, &texture);
                    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
                    self.context.Map(&self.copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
                    out.resize(w * h * 4, 0);
                    for y in 0..h {
                        let row = std::slice::from_raw_parts(map.pData.cast::<u8>().add(y * map.RowPitch as usize), w * 4);
                        for (o, p) in out[y * w * 4..].as_chunks_mut::<4>().0.iter_mut().zip(row.as_chunks::<4>().0) {
                            *o = [p[2], p[1], p[0], 255];
                        }
                    }
                    self.context.Unmap(&self.copy, 0);
                    Ok(())
                })()
            };
            let _ = frame.Close();
            read.is_ok()
        }
    }

    impl Drop for Camera {
        fn drop(&mut self) {
            let _ = self.session.Close();
            let _ = self.pool.Close();
        }
    }

    /// The upper left corner of one window as it is drawn, [`STAGE_W`] x [`STAGE_H`] RGBA.
    #[cfg(test)]
    pub fn corner(class: windows::core::PCWSTR) -> Option<(u32, u32, Vec<u8>)> {
        // SAFETY: plain queries; for this test's thread. The window is not ours to destroy.
        let hwnd = unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            windows::Win32::UI::WindowsAndMessaging::FindWindowW(class, None).ok()?
        };
        let of = std::mem::ManuallyDrop::new(Stage(hwnd));
        let camera = Camera::new(&of, (STAGE_W, STAGE_H)).ok()?;
        let mut out = Vec::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            if camera.take(&mut out) {
                return Some((STAGE_W as u32, STAGE_H as u32, out));
            }
        }
        None
    }

    /// The system's objects stay loaded for as long as HubDeck runs: let go with each sheet, the ones kept between two of them
    /// (the `windows` crate keeps each factory it asked for) pointed at a library that was gone, and the process fell
    /// (2026-12-22, `live_pictures_cost`).
    fn stay_loaded() {
        static LOADED: std::sync::Once = std::sync::Once::new();
        // SAFETY: a plain call; its count is never given back, on purpose.
        LOADED.call_once(|| drop(unsafe { CoIncrementMTAUsage() }));
    }

    /// One window's place in the picture of a screen.
    struct Piece {
        id: isize,
        handle: isize,
        lies: (super::Edges, super::Edges),
    }

    impl Drop for Piece {
        fn drop(&mut self) {
            // SAFETY: our own thumbnail's handle, let go once.
            let _ = unsafe { DwmUnregisterThumbnail(self.handle) };
        }
    }

    impl Piece {
        fn new(stage: &Stage, id: isize) -> Option<Self> {
            // SAFETY: two window handles; a closed source only fails.
            let handle = unsafe { DwmRegisterThumbnail(stage.0, HWND(id as *mut _)) }.ok()?;
            Some(Self { id, handle, lies: Default::default() })
        }

        fn lay(&mut self, lies: (super::Edges, super::Edges)) {
            if self.lies == lies {
                return;
            }
            self.lies = lies;
            let (from, to) = lies;
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: to.0, top: to.1, right: to.2, bottom: to.3 },
                rcSource: RECT { left: from.0, top: from.1, right: from.2, bottom: from.3 },
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            // SAFETY: the struct outlives the call; our own thumbnail.
            let _ = unsafe { DwmUpdateThumbnailProperties(self.handle, &p) };
        }
    }

    /// The desktop's own window, for the picture behind the others.
    fn desktop() -> Option<(isize, super::Rect)> {
        let mut r = RECT::default();
        // SAFETY: plain queries; the string is static.
        let hwnd = unsafe {
            let hwnd = windows::Win32::UI::WindowsAndMessaging::FindWindowW(w!("Progman"), None).ok()?;
            GetWindowRect(hwnd, &mut r).ok()?;
            hwnd
        };
        Some((hwnd.0 as isize, (r.left, r.top, r.right - r.left, r.bottom - r.top)))
    }

    /// The thread's work: the picture of a screen until it is let go.
    pub fn read_scene(shared: &super::SceneShared) -> Result<(), String> {
        let say = |e: windows::core::Error| e.message();
        stay_loaded();
        // SAFETY: for this thread alone, which ends here.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        // let go in this order: the camera before the window it looks at
        type Made = ((usize, usize), Vec<Piece>, Camera, Stage);
        let mut made: Option<Made> = None;
        let (mut picture, mut odd) = (Vec::new(), false);
        let (mut aimed, mut from) = (None, Instant::now());
        while !shared.stop.load(std::sync::atomic::Ordering::Relaxed) {
            let Some(aim) = *shared.aim.lock().unwrap_or_else(|e| e.into_inner()) else {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            };
            let size = (aim.w, aim.h);
            if made.as_ref().is_none_or(|(was, ..)| *was != size) {
                drop(made.take());
                let stage = Stage::new(aim.w, aim.h).map_err(say)?;
                made = Some((size, Vec::new(), Camera::new(&stage, size).map_err(say)?, stage));
            }
            let Some((_, pieces, camera, stage)) = &mut made else { continue };
            stage.pump();
            // from the back; the chosen one last
            let mut all: Vec<(isize, super::Rect)> = desktop().into_iter().collect();
            let windows = super::laid_out();
            all.extend(windows.iter().rev().filter(|(w, _)| w.id != aim.front).chain(windows.iter().filter(|(w, _)| w.id == aim.front)).map(|(w, r)| (w.id, *r)));
            let all: Vec<_> = all.into_iter().filter_map(|(id, r)| Some((id, super::on_screen(r, aim.monitor.whole, size)?))).collect();
            // the later one lies over the earlier: another order is a new laying out
            if !pieces.iter().map(|p| p.id).eq(all.iter().map(|(id, _)| *id)) {
                pieces.clear();
                pieces.extend(all.iter().filter_map(|(id, _)| Piece::new(stage, *id)));
                from = Instant::now() + Duration::from_millis(40);
            }
            for p in pieces.iter_mut() {
                if let Some((_, lies)) = all.iter().find(|(id, _)| *id == p.id) {
                    p.lay(*lies);
                }
            }
            if aimed != Some(aim) {
                aimed = Some(aim);
                from = Instant::now() + Duration::from_millis(40);
            }
            if camera.take(&mut picture) && Instant::now() >= from {
                let mut last = shared.picture.lock().unwrap_or_else(|e| e.into_inner());
                if last.as_ref().is_none_or(|(a, old)| *a != aim || old.iter().zip(&picture).any(|(a, b)| a.abs_diff(*b) > 2)) {
                    *last = Some((aim, std::sync::Arc::new(picture.clone())));
                    shared.version.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
            odd = !odd;
            if let Some(p) = pieces.first() {
                stir(p.handle, odd);
            }
            std::thread::sleep(if Instant::now() < from { Duration::from_millis(15) } else { Duration::from_millis(100) });
        }
        Ok(())
    }

    /// The thread's work: until the sheet closes.
    pub fn read(shared: &Shared) -> Result<(), String> {
        let say = |e: windows::core::Error| e.message();
        stay_loaded();
        // one of our points is one point of the picture, whatever scale the screens are set to
        // SAFETY: for this thread alone, which ends here.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        (|| {
            let stage = Stage::new(STAGE_W, STAGE_H).map_err(say)?;
            let camera = Camera::new(&stage, (STAGE_W, STAGE_H)).map_err(say)?;
            let mut thumbs: Vec<Option<Thumb>> = Vec::new();
            let mut shown: Vec<View> = Vec::new();
            let mut picture = Vec::new();
            // a picture taken before the thumbnails lay as asked for is of the ones before
            let mut from = Instant::now();
            let mut odd = false;
            while !shared.stopped() {
                stage.pump();
                let want = shared.want.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if want != shown {
                    thumbs.clear();
                    thumbs = want.iter().take(SHOTS).enumerate().map(|(i, v)| Thumb::new(&stage, *v, i)).collect();
                    shown = want;
                    from = Instant::now() + Duration::from_millis(60);
                }
                for (i, t) in thumbs.iter_mut().enumerate() {
                    if let Some(t) = t {
                        t.fit(i);
                    }
                }
                if camera.take(&mut picture) && Instant::now() >= from {
                    let mut new = false;
                    for (i, t) in thumbs.iter().enumerate() {
                        let Some(t) = t else { continue };
                        let (w, h) = (usize::from(t.view.w).min(CELL), usize::from(t.view.h).min(CELL));
                        let mut shot = Vec::with_capacity(w * h * 4);
                        for y in 0..h {
                            let at = ((i / ACROSS * CELL + y) * STAGE_W + i % ACROSS * CELL) * 4;
                            shot.extend_from_slice(&picture[at..at + w * 4]);
                        }
                        new |= shared.put(t.view, shot);
                    }
                    if new {
                        shared.version.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                odd = !odd;
                if let Some(t) = thumbs.iter().flatten().next() {
                    stir(t.handle, odd);
                }
                std::thread::sleep(if Instant::now() < from { Duration::from_millis(20) } else { EVERY });
            }
            Ok(())
        })()
    }
}

/// Elsewhere the programs with a window, one place each: their icon and name; opening one brings it to the front.
#[cfg(not(windows))]
mod platform {
    use super::{Shared, Win};

    /// `all` on a Mac: the running programs by their process, "minimised" when nothing of them is on the screen, the one
    /// in front first ("Someone's here"). In the other list there is no window behind a place (its id is 0).
    #[cfg(target_os = "macos")]
    pub fn list(all: bool) -> Vec<Win> {
        use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
        if !all {
            return places();
        }
        unsafe extern "C" {
            fn mh_on_screen(pids: *mut i32, max: i32) -> i32;
        }
        let mut pids = [0i32; 128];
        // SAFETY: room for the number given; it says how many it wrote.
        let count = unsafe { mh_on_screen(pids.as_mut_ptr(), pids.len() as i32) }.max(0) as usize;
        let shown = &pids[..count];
        objc2::rc::autoreleasepool(|_| {
            let mut open: Vec<(usize, Win)> = NSWorkspace::sharedWorkspace()
                .runningApplications()
                .iter()
                .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular && a.processIdentifier() > 0)
                .filter_map(|a| {
                    let (path, pid) = (a.bundleURL()?.path()?.to_string(), a.processIdentifier());
                    let exe = path.rsplit('/').next().unwrap_or(&path).to_string();
                    let place = shown.iter().position(|p| *p == pid);
                    Some((place.unwrap_or(usize::MAX), Win { id: pid as isize, exe, path, title: a.localizedName().map(|n| n.to_string()).unwrap_or_default(), minimised: place.is_none() }))
                })
                .collect();
            open.sort_by_key(|(place, _)| *place);
            open.into_iter().map(|(_, w)| w).collect()
        })
    }

    /// Hidden as Cmd+H does, or shown again; no permission is asked for it.
    #[cfg(target_os = "macos")]
    pub fn set_minimised(id: isize, down: bool) {
        use objc2_app_kit::NSRunningApplication;
        objc2::rc::autoreleasepool(|_| {
            if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(id as i32) {
                if down {
                    app.hide()
                } else {
                    app.unhide()
                };
            }
        });
    }

    #[cfg(not(target_os = "macos"))]
    pub fn list(_: bool) -> Vec<Win> {
        places()
    }

    #[cfg(not(target_os = "macos"))]
    pub fn set_minimised(_: isize, _: bool) {}

    fn places() -> Vec<Win> {
        super::super::apps::running_now().into_iter().map(|a| Win { id: 0, exe: a.exe, path: a.path, title: a.title, minimised: false }).collect()
    }

    pub fn to_front(_: isize) -> bool {
        false
    }

    pub fn alive(_: isize) -> bool {
        true
    }

    pub fn frames(_: bool) -> Vec<(Win, (i32, i32, i32, i32))> {
        Vec::new()
    }

    pub fn monitors() -> Vec<super::Monitor> {
        Vec::new()
    }

    pub fn frame(_: isize) -> Option<super::Rect> {
        None
    }

    pub fn place(_: isize, _: super::Rect, _: (i8, i8), _: Option<isize>) -> bool {
        false
    }

    pub fn maximise(_: isize, _: super::Monitor) -> bool {
        false
    }

    pub fn read_scene(_: &super::SceneShared) -> Result<(), String> {
        Ok(())
    }

    pub fn warm() {}

    pub fn read(_: &Shared) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_fills_its_key_without_being_bent() {
        for (w, h) in [(2578, 1398), (1499, 770), (600, 1200), (1, 1), (0, 0)] {
            let ((l, t, r, b), to) = part(&View::whole(1), w, h);
            assert_eq!(to, (0, 0, SHOT_W as i32, SHOT_H as i32));
            assert!(l >= 0 && t == 0 && r <= w.max(1) && b <= h.max(1) && r > l && b > t, "{w}x{h}: {l} {t} {r} {b}");
            if w > 100 {
                let shape = (r - l) as f32 / (b - t) as f32;
                assert!((shape - SHOT_W as f32 / SHOT_H as f32).abs() < 0.02, "{w}x{h}: {shape}");
            }
        }
    }

    #[test]
    fn a_cut_out_is_on_its_key_whole_whatever_the_windows_size() {
        let cut = |x: f32, y: f32, w: f32, h: f32| Some(Cut { x: (x * 65535.0) as u16, y: (y * 65535.0) as u16, w: (w * 65535.0) as u16, h: (h * 65535.0) as u16 });
        // a wide bar: across the whole key, above and below it nothing
        let bar = View { id: 1, cut: cut(0.5, 0.9, 0.4, 0.05), w: 79, h: 75 };
        let ((l, t, r, b), to) = part(&bar, 1000, 800);
        // taken in on each side, never by more than a tenth: shrunk to a fifth, the edge would show what lies beside it
        assert_eq!((l, t, r, b), (512, 724, 888, 756));
        assert_eq!((to.0, to.2, to.3 - to.1), (0, 79, 7));
        assert!((to.1 - (75 - to.3)).abs() <= 1, "in the middle: {to:?}");
        // the same share of a larger window
        assert_eq!(part(&bar, 2000, 1600).0, (1023, 1448, 1777, 1512));
        // on a turned deck a tall one
        let tall = View { id: 1, cut: cut(0.0, 0.0, 0.1, 0.5), w: 75, h: 79 };
        assert_eq!((part(&tall, 1000, 1000).1.1, part(&tall, 1000, 1000).1.3), (0, 79));
        // never outside the window, however it was kept
        for (w, h) in [(1000, 800), (3, 3), (0, 0)] {
            let ((l, t, r, b), to) = part(&View { id: 1, cut: cut(0.95, 0.95, 1.0, 1.0), w: 79, h: 75 }, w, h);
            assert!(l >= 0 && t >= 0 && r <= w.max(1) && b <= h.max(1) && r > l && b > t && to.2 <= 79 && to.3 <= 75, "{w}x{h}");
        }
    }

    #[test]
    fn a_blank_picture_never_replaces_one_that_shows_something() {
        let s = Shared::default();
        let mut some = vec![10u8; SHOT_W * SHOT_H * 4];
        some[0] = 200;
        let (one, two) = (View::whole(1), View::whole(2));
        assert!(s.put(one, some.clone()));
        assert!(!s.put(one, some.iter().map(|v| v + 1).collect()), "nor is a hair's change");
        assert!(!s.put(one, some), "the same again is no news");
        assert!(!s.put(one, vec![0; SHOT_W * SHOT_H * 4]));
        assert!(!s.put(two, vec![0; SHOT_W * SHOT_H * 4]));
        assert_eq!(s.seen.lock().unwrap().len(), 1);
        // a lamp cut out of a window: one colour is what it shows, black is what the system gives when it has nothing
        let lamp = View { cut: Some(Cut { x: 0, y: 0, w: 99, h: 99 }), ..one };
        assert!(s.put(lamp, vec![120; 64]) && !s.put(lamp, [0, 0, 0, 255].repeat(16)));
    }

    #[test]
    fn a_window_that_will_not_be_as_small_stands_at_its_side() {
        let half = (1280, 0, 1280, 1390);
        assert_eq!(stand(half, (1500, 1390), (1, 0)), (1060, 0), "its right side stays on the screen");
        assert_eq!(stand((0, 0, 1280, 1390), (1500, 1390), (-1, 0)), (0, 0));
        assert_eq!(stand((0, 0, 2560, 1390), (800, 600), (0, 0)), (880, 395), "in the middle");
        assert_eq!(stand((0, 0, 1280, 700), (1300, 900), (0, 1)).1, 0, "the title bar is never above the screen");
    }

    #[test]
    fn what_hangs_over_the_screens_edge_is_cut_off_in_its_picture() {
        let whole = (0, 0, 2560, 1440);
        let (from, to) = on_screen((-640, 0, 1280, 720), whole, (480, 272)).unwrap();
        assert_eq!(from, (640, 0, 1280, 720));
        // 16:9 on 480 x 272: a point above and below is left
        assert_eq!((to.0, to.2, to.3 - to.1), (0, 120, 135));
        assert!(on_screen((2560, 0, 800, 600), whole, (480, 272)).is_none(), "on the other screen");
        let (x, _, w, h) = fitted((0, 0, 1080, 1920), 480, 272);
        assert!((w - 153.0).abs() < 0.1 && h == 272.0 && (x - 163.5).abs() < 0.1, "an upright screen in the middle");
    }

    /// `cargo test -p hubdeck --lib placed_to_the_point -- --ignored --nocapture`: a window of our own, far off every screen, is
    /// laid where it was asked, from plain, from its largest and one that has a least size.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn placed_to_the_point() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::w;
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            // SAFETY: the message's own struct, while it lasts; the title says which window has a least size.
            unsafe {
                if msg == WM_GETMINMAXINFO && GetWindowTextLengthW(hwnd) == 4 {
                    (*(lparam.0 as *mut MINMAXINFO)).ptMinTrackSize.x = 900;
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        for (title, fixed) in [("plain", false), ("wide", false), ("fixed one", true)] {
            let (tx, rx) = std::sync::mpsc::channel();
            let own = std::thread::spawn(move || {
                // SAFETY: a window of this thread, with its own messages, destroyed here.
                unsafe {
                    let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("HubDeckTestPlace"), ..Default::default() };
                    RegisterClassW(&class);
                    let style = if fixed { WS_CAPTION | WS_SYSMENU } else { WS_OVERLAPPEDWINDOW };
                    let hwnd = CreateWindowExW(WS_EX_NOACTIVATE, class.lpszClassName, &windows::core::HSTRING::from(title), style, -30000, -30000, 500, 400, None, None, None, None).unwrap();
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    tx.send(hwnd.0 as isize).unwrap();
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(4);
                    let mut msg = MSG::default();
                    while std::time::Instant::now() < until {
                        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                            DispatchMessageW(&msg);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    let _ = DestroyWindow(hwnd);
                }
            });
            let id = rx.recv().unwrap();
            let to = (-29000, -30000, 640, 700);
            let at = std::time::Instant::now();
            let done = place(id, to, (1, 0), None);
            eprintln!("asked {to:?}, is {:?}, {done}, {} ms", frame(id), at.elapsed().as_millis());
            let is = frame(id).unwrap();
            assert!(done);
            assert_eq!(is.0 + is.2, to.0 + to.2, "its right side");
            assert_eq!(is.1, if fixed { to.1 + (to.3 - is.3) / 2 } else { to.1 });
            assert_eq!(is.2 == to.2, !fixed && is.2 < 800, "{is:?}");
            own.join().unwrap();
        }
    }

    /// `cargo test -p hubdeck --lib screen_picture -- --ignored --nocapture`: the picture of each screen and what it costs.
    /// Says numbers only, keeps no picture.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn screen_picture() {
        for m in monitors().into_iter().cycle().take(2 * monitors().len()) {
            let scene = Scene::start();
            let at = std::time::Instant::now();
            scene.aim(Aim { monitor: m, w: 480, h: 272, front: 0 });
            while scene.picture(480, 272).is_none() && at.elapsed().as_secs() < 5 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let first = at.elapsed().as_millis();
            std::thread::sleep(std::time::Duration::from_secs(3));
            let (_, p) = scene.picture(480, 272).expect("a picture");
            let black = p.as_chunks::<4>().0.iter().filter(|c| c[..3] == [0; 3]).count() * 100 / (480 * 272);
            eprintln!("{m:?}: first after {first} ms, {} in 3 s, {black} % black, {} windows", scene.version(), laid_out().len());
        }
    }

    /// `cargo test -p hubdeck --lib what_a_thumbnail_covers -- --ignored --nocapture`: which rectangle on the screen the
    /// system's thumbnail of a window is a picture of. Sizes only.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn what_a_thumbnail_covers() {
        for (exe, rows) in platform::sizes() {
            eprintln!("{exe}: {rows}");
        }
    }

    /// `cargo test -p hubdeck --lib live_pictures_cost -- --ignored --nocapture`: how many of the windows open now give
    /// a picture and what reading them costs. Says numbers only, keeps no picture.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn live_pictures_cost() {
        let wins = list();
        let used = || {
            use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
            let (mut a, mut b, mut k, mut u) = Default::default();
            // SAFETY: plain query into locals.
            unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u).unwrap() };
            (u64::from(k.dwLowDateTime) + u64::from(u.dwLowDateTime)) as f64 / 1e4
        };
        let shots = Shots::start();
        let ids: Vec<View> = wins.iter().take(SHOTS).map(|w| View::whole(w.id)).collect();
        shots.show(ids.clone());
        let start = std::time::Instant::now();
        while shots.version() == 0 && start.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        eprintln!("first pictures after {} ms", start.elapsed().as_millis());
        std::thread::sleep(std::time::Duration::from_secs(2));
        let (cpu, at, v) = (used(), std::time::Instant::now(), shots.version());
        std::thread::sleep(std::time::Duration::from_secs(8));
        let s = at.elapsed().as_secs_f64();
        eprintln!(
            "{} windows ({} minimised): pictures of {}; {:.1} new ones a second, {:.2} % of a core",
            wins.len(),
            wins.iter().filter(|w| w.minimised).count(),
            ids.iter().filter(|i| shots.of(i).is_some()).count(),
            (shots.version() - v) as f64 / s,
            (used() - cpu) / s / 10.0
        );
        for w in wins.iter().take(SHOTS) {
            let colours = shots.of(&View::whole(w.id)).map(|p| p.as_chunks::<4>().0.iter().collect::<std::collections::HashSet<_>>().len());
            eprintln!("  {} minimised {}: {colours:?} colours", w.exe, w.minimised);
        }
        drop(shots);
        std::thread::sleep(std::time::Duration::from_millis(400));
        let (cpu, at) = (used(), std::time::Instant::now());
        std::thread::sleep(std::time::Duration::from_secs(4));
        eprintln!("closed: {:.3} % of a core", (used() - cpu) / at.elapsed().as_secs_f64() / 10.0);
        // opened and closed again and again, some before the first picture came
        for i in 0..14u64 {
            let shots = Shots::start();
            shots.show(ids.clone());
            std::thread::sleep(std::time::Duration::from_millis(i * 60));
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        // without the pictures kept: they would be the same and no news
        *KEPT.lock().unwrap() = None;
        let last = Shots::start();
        last.show(ids);
        let wait = std::time::Instant::now();
        while last.version() == 0 {
            assert!(wait.elapsed().as_secs() < 10, "no pictures after many openings");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        eprintln!("fifteen times opened and closed");
    }
}
