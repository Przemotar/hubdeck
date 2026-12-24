//! A look at another window while its key is held (owner, 2026-12-22, his pick): the window's live picture lies over
//! the screen he works on, and is gone when the key comes up.
//!
//! The window itself is not touched: not moved, not brought forward, not woken from the taskbar. What is shown is the
//! system's own thumbnail of it (what the taskbar shows, [`super::wins`]) at full size, on a window of ours that takes no
//! focus and lets the mouse through, so the text cursor stays where it stood and the typing goes on.

use super::wins::Win;

/// Held this long it is a look, let go sooner a press.
pub const AFTER: std::time::Duration = std::time::Duration::from_millis(250);

/// A window, and where it lay when it is one of a desk.
type Part = (isize, Option<(i32, i32, i32, i32)>);

/// On the screen as long as it lives.
pub struct Peek {
    #[cfg(windows)]
    _alive: std::sync::mpsc::Sender<()>,
}

/// Whether a window can be shown so here.
pub fn possible() -> bool {
    cfg!(windows)
}

impl Peek {
    /// `unseen`: a test copy, whose windows never come on the owner's screen. `colour`: the frame's, `#rrggbb`.
    pub fn show(win: &Win, colour: &str, unseen: bool) -> Option<Self> {
        Self::of(vec![(win.id, None)], colour, unseen)
    }

    /// Several windows as they lay on the screen, the front one last ([`super::desks`]).
    pub fn desk(windows: Vec<(isize, (i32, i32, i32, i32))>, colour: &str, unseen: bool) -> Option<Self> {
        Self::of(windows.into_iter().map(|(id, r)| (id, Some(r))).collect(), colour, unseen)
    }

    #[cfg(windows)]
    fn of(windows: Vec<Part>, colour: &str, unseen: bool) -> Option<Self> {
        let (tx, rx) = std::sync::mpsc::channel();
        let colour = super::leds::parse_hex(colour).unwrap_or([255; 3]);
        std::thread::Builder::new()
            .name("window peek".into())
            .spawn(move || {
                if let Err(e) = platform::run(&windows, colour, unseen, &rx) {
                    log::info!("no look at a window: {e}");
                }
            })
            .map_err(|e| log::warn!("window peek: {e}"))
            .ok()?;
        Some(Self { _alive: tx })
    }

    #[cfg(not(windows))]
    fn of(_: Vec<Part>, _: &str, _: bool) -> Option<Self> {
        None
    }
}

/// A frame on the screen, over every window and touched by nothing: where a window will come ([`super::arrange`]).
pub struct Outline {
    #[cfg(windows)]
    tx: std::sync::mpsc::Sender<Framed>,
    #[cfg(windows)]
    last: Option<Framed>,
}

/// Where it lies, its colour, and whether it is filled.
#[cfg_attr(not(windows), allow(dead_code))]
type Framed = ((i32, i32, i32, i32), [u8; 3], bool);

impl Outline {
    #[cfg(windows)]
    pub fn start() -> Option<Self> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("frame on the screen".into())
            .spawn(move || {
                if let Err(e) = platform::frame(&rx) {
                    log::info!("no frame on the screen: {e}");
                }
            })
            .map_err(|e| log::warn!("frame on the screen: {e}"))
            .ok()?;
        Some(Self { tx, last: None })
    }

    #[cfg(not(windows))]
    pub fn start() -> Option<Self> {
        None
    }

    #[cfg(windows)]
    pub fn at(&mut self, rect: (i32, i32, i32, i32), colour: &str, filled: bool) {
        let to = (rect, super::leds::parse_hex(colour).unwrap_or([255; 3]), filled);
        if self.last != Some(to) {
            self.last = Some(to);
            let _ = self.tx.send(to);
        }
    }

    #[cfg(not(windows))]
    pub fn at(&mut self, _: (i32, i32, i32, i32), _: &str, _: bool) {}
}

/// One point of the frame `w` x `h`: blue, green, red and how much of it is there, each already lessened by that.
#[cfg_attr(not(windows), allow(dead_code))]
fn frame_point(x: i32, y: i32, (w, h): (i32, i32), colour: [u8; 3], filled: bool) -> [u8; 4] {
    const LINE: f32 = 5.0;
    const ROUND: f32 = 10.0;
    // how far inside the round-cornered shape's edge
    let (dx, dy) = ((x.min(w - 1 - x)) as f32 + 0.5, (y.min(h - 1 - y)) as f32 + 0.5);
    let deep = if dx < ROUND && dy < ROUND { ROUND - (ROUND - dx).hypot(ROUND - dy) } else { dx.min(dy) };
    let (edge, line) = ((deep + 0.5).clamp(0.0, 1.0), (LINE + 0.5 - deep).clamp(0.0, 1.0));
    let inside = if filled { 0.3 } else { 0.0 };
    let a = edge * (line * 0.95 + (1.0 - line) * inside);
    let [r, g, b] = colour.map(|c| (f32::from(c) * a).round() as u8);
    [b, g, r, (a * 255.0).round() as u8]
}

/// Where a picture `w` x `h` lies on a screen's free part (left, top, width, height): in its middle, never larger than the
/// window is, with some of what lies under it to be seen round it.
#[cfg_attr(not(windows), allow(dead_code))]
fn place(w: i32, h: i32, (left, top, sw, sh): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let k = (sw as f32 * 0.9 / w.max(1) as f32).min(sh as f32 * 0.9 / h.max(1) as f32).min(1.0);
    let (pw, ph) = (((w as f32 * k) as i32).max(1), ((h as f32 * k) as i32).max(1));
    (left + (sw - pw) / 2, top + (sh - ph) / 2, pw, ph)
}

/// Where a window that lay at `r` on a screen's free part comes in a picture `w` x `h` of that part.
#[cfg_attr(not(windows), allow(dead_code))]
fn within(r: (i32, i32, i32, i32), screen: (i32, i32, i32, i32), (w, h): (i32, i32)) -> (i32, i32, i32, i32) {
    let k = (w as f32 / screen.2.max(1) as f32).min(h as f32 / screen.3.max(1) as f32);
    let at = |v: i32| (v as f32 * k).round() as i32;
    (at(r.0 - screen.0), at(r.1 - screen.1), at(r.2).max(1), at(r.3).max(1))
}

#[cfg(windows)]
mod platform {
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmSetWindowAttribute, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    };
    use windows::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLACK_BRUSH, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetMonitorInfoW,
        GetStockObject, HBITMAP, HBRUSH, HDC, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow, SelectObject,
    };
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow, LWA_ALPHA, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_SHOWNOACTIVATE, SetLayeredWindowAttributes,
        ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };
    use windows::core::w;

    /// It comes and goes in this time.
    const FADE: Duration = Duration::from_millis(90);

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // SAFETY: the window's own message, passed on as it came.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// Our window with the other one's picture on it, both gone when dropped, on the thread that made them.
    struct Pane {
        hwnd: HWND,
        thumbs: Vec<isize>,
    }

    impl Drop for Pane {
        fn drop(&mut self) {
            // SAFETY: made on this thread, let go once.
            unsafe {
                for t in &self.thumbs {
                    let _ = DwmUnregisterThumbnail(*t);
                }
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }

    impl Pane {
        fn alpha(&self, share: f32) {
            // SAFETY: a plain call on our own window.
            let _ = unsafe { SetLayeredWindowAttributes(self.hwnd, COLORREF(0), (share.clamp(0.0, 1.0) * 255.0) as u8, LWA_ALPHA) };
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

    /// The free part of the screen he works on: the one with the window in front.
    fn screen() -> (i32, i32, i32, i32) {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: plain queries; the struct says its own size.
        let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY), &mut info) };
        let r = info.rcWork;
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    }

    pub fn run(windows: &[super::Part], colour: [u8; 3], unseen: bool, rx: &Receiver<()>) -> windows::core::Result<()> {
        // SAFETY: for this thread alone, which ends with the look.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let mut pane = open()?;
        let on = screen();
        // a desk is a small screen of its own: all of the screen it lay on, its windows where they were
        let desk = windows.first().and_then(|(_, r)| *r).map(|_| super::super::wins::monitors()).and_then(|m| {
            let (_, r) = windows.last()?;
            let (l, t, w, h) = (*r)?;
            m.iter().find(|m| l + w / 2 >= m.whole.0 && l + w / 2 < m.whole.0 + m.whole.2 && t + h / 2 >= m.whole.1 && t + h / 2 < m.whole.1 + m.whole.3).or(m.first()).map(|m| m.free)
        });
        let mut at = None;
        for (id, lay) in windows {
            // SAFETY: two window handles; a closed source only fails.
            let Ok(thumb) = (unsafe { DwmRegisterThumbnail(pane.hwnd, HWND(*id as *mut _)) }) else { continue };
            pane.thumbs.push(thumb);
            // SAFETY: our own thumbnail's handle.
            let size = unsafe { DwmQueryThumbnailSourceSize(thumb) }?;
            let (_, _, w, h) = *at.get_or_insert_with(|| desk.map_or_else(|| super::place(size.cx, size.cy, on), |d| super::place(d.2 * 4 / 5, d.3 * 4 / 5, on)));
            let to = match (lay, desk) {
                (Some(r), Some(d)) => super::within(*r, d, (w, h)),
                _ => (0, 0, w, h),
            };
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: to.0, top: to.1, right: to.0 + to.2, bottom: to.1 + to.3 },
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            // SAFETY: the struct outlives the call.
            unsafe { DwmUpdateThumbnailProperties(thumb, &p) }?;
        }
        let Some((x, y, w, h)) = at else { return Ok(()) };
        // a test copy's far off every screen
        let (x, y) = if unseen { (-30000, -30000) } else { (x, y) };
        // Windows 11 draws the round corners and the frame; Windows 10 knows neither and shows the bare picture
        let (round, frame) = (DWMWCP_ROUND, COLORREF(u32::from(colour[0]) | u32::from(colour[1]) << 8 | u32::from(colour[2]) << 16));
        // SAFETY: each value outlives its call and goes with its size.
        unsafe {
            let _ = DwmSetWindowAttribute(pane.hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), size_of_val(&round) as u32);
            let _ = DwmSetWindowAttribute(pane.hwnd, DWMWA_BORDER_COLOR, (&raw const frame).cast(), size_of_val(&frame) as u32);
            windows::Win32::UI::WindowsAndMessaging::MoveWindow(pane.hwnd, x, y, w, h, false)?;
            let _ = ShowWindow(pane.hwnd, SW_SHOWNOACTIVATE);
        }
        let (since, mut full) = (Instant::now(), false);
        loop {
            pane.pump();
            if !full {
                let share = since.elapsed().as_secs_f32() / FADE.as_secs_f32();
                pane.alpha(share);
                full = share >= 1.0;
            }
            match rx.recv_timeout(Duration::from_millis(if full { 40 } else { 8 })) {
                Err(RecvTimeoutError::Timeout) => {}
                _ => break,
            }
        }
        let (since, from) = (Instant::now(), if full { 1.0 } else { since.elapsed().as_secs_f32() / FADE.as_secs_f32() });
        while since.elapsed() < FADE {
            pane.alpha(from * (1.0 - since.elapsed().as_secs_f32() / FADE.as_secs_f32()));
            pane.pump();
            std::thread::sleep(Duration::from_millis(8));
        }
        Ok(())
    }

    /// The frame's picture, for Windows to lay over the screen.
    struct Sheet {
        dc: HDC,
        bitmap: HBITMAP,
        size: (i32, i32),
    }

    impl Drop for Sheet {
        fn drop(&mut self) {
            // SAFETY: made on this thread, let go once.
            unsafe {
                let _ = DeleteDC(self.dc);
                let _ = DeleteObject(self.bitmap.into());
            }
        }
    }

    impl Sheet {
        fn new(size: (i32, i32), colour: [u8; 3], filled: bool) -> windows::core::Result<Self> {
            let (w, h) = (size.0.max(1), size.1.max(1));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            // SAFETY: `bits` points at w x h points of four bytes that live as long as the bitmap; written before it is used.
            unsafe {
                let dc = CreateCompatibleDC(None);
                let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).inspect_err(|_| {
                    let _ = DeleteDC(dc);
                })?;
                SelectObject(dc, bitmap.into());
                let points = std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), w as usize * h as usize);
                // most of it is one colour: only the rim is worked out point by point
                points.fill(super::frame_point(w / 2, h / 2, (w, h), colour, filled));
                const RIM: i32 = 12;
                for y in 0..h {
                    let whole = y < RIM || y >= h - RIM || w <= 2 * RIM;
                    for x in if whole { 0..w } else { 0..RIM } {
                        points[(y * w + x) as usize] = super::frame_point(x, y, (w, h), colour, filled);
                    }
                    if !whole {
                        for x in w - RIM..w {
                            points[(y * w + x) as usize] = super::frame_point(x, y, (w, h), colour, filled);
                        }
                    }
                }
                Ok(Self { dc, bitmap, size: (w, h) })
            }
        }

        fn lay(&self, hwnd: HWND, (x, y): (i32, i32), share: f32) {
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (share.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let (at, size, from) = (POINT { x, y }, SIZE { cx: self.size.0, cy: self.size.1 }, POINT::default());
            // SAFETY: every struct outlives the call; our own window and bitmap.
            let _ = unsafe { UpdateLayeredWindow(hwnd, None, Some(&at), Some(&size), Some(self.dc), Some(&from), COLORREF(0), Some(&blend), ULW_ALPHA) };
        }
    }

    /// The frame's thread: it goes where it is sent and fades when it is let go.
    pub fn frame(rx: &Receiver<super::Framed>) -> windows::core::Result<()> {
        // SAFETY: for this thread alone, which ends with the frame.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        // SAFETY: a class registered twice only fails; the strings are static; `Pane` destroys the window on this thread.
        let pane = unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("HubDeckFrame"), ..Default::default() };
            RegisterClassW(&class);
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
            Pane { hwnd: CreateWindowExW(style, class.lpszClassName, w!("HubDeck frame"), WS_POPUP, -30000, -30000, 10, 10, None, None, None, None)?, thumbs: Vec::new() }
        };
        let mut on: Option<(Sheet, (i32, i32))> = None;
        let mut share = 0.0f32;
        let step = 0.012 / FADE.as_secs_f32();
        loop {
            pane.pump();
            match rx.recv_timeout(Duration::from_millis(if share < 1.0 && on.is_some() { 12 } else { 40 })) {
                Ok(mut to) => {
                    // only where it is wanted now
                    while let Ok(next) = rx.try_recv() {
                        to = next;
                    }
                    let ((x, y, w, h), colour, filled) = to;
                    on = Some((Sheet::new((w, h), colour, filled)?, (x, y)));
                }
                Err(RecvTimeoutError::Timeout) if share >= 1.0 || on.is_none() => continue,
                Err(RecvTimeoutError::Timeout) => share = (share + step).min(1.0),
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if let Some((sheet, at)) = &on {
                sheet.lay(pane.hwnd, *at, share);
                // SAFETY: a plain call on our own window; shown already, it does nothing.
                let _ = unsafe { ShowWindow(pane.hwnd, SW_SHOWNOACTIVATE) };
            }
        }
        if let Some((sheet, at)) = &on {
            while share > 0.0 {
                share -= step;
                sheet.lay(pane.hwnd, *at, share);
                pane.pump();
                std::thread::sleep(Duration::from_millis(12));
            }
        }
        Ok(())
    }

    fn open() -> windows::core::Result<Pane> {
        // SAFETY: a class registered twice only fails; the strings are static; `Pane` destroys the window on this thread.
        unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("HubDeckWindowPeek"), hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() };
            RegisterClassW(&class);
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
            let hwnd = CreateWindowExW(style, class.lpszClassName, w!("HubDeck window peek"), WS_POPUP, -30000, -30000, 10, 10, None, None, None, None)?;
            let pane = Pane { hwnd, thumbs: Vec::new() };
            pane.alpha(0.0);
            Ok(pane)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_has_a_line_a_light_ground_and_round_corners() {
        let at = |x, y, filled| frame_point(x, y, (400, 300), [255, 100, 0], filled);
        assert_eq!(at(0, 0, true)[3], 0, "the corner is round");
        assert!(at(200, 2, true)[3] > 230 && at(2, 150, false)[3] > 230 && at(397, 150, true)[3] > 230);
        assert_eq!(at(200, 150, false), [0; 4], "a window looked for is only framed");
        let [b, g, r, a] = at(200, 150, true);
        assert!((70..85).contains(&a) && r == a && b == 0 && g < r, "light, and never more colour than there is of it");
    }

    #[test]
    fn a_desks_windows_lie_in_its_picture_as_on_the_screen() {
        let screen = (1920, 0, 2560, 1400);
        assert_eq!(within((1920, 0, 1280, 1400), screen, (2048, 1120)), (0, 0, 1024, 1120));
        assert_eq!(within((3200, 700, 1280, 700), screen, (2048, 1120)), (1024, 560, 1024, 560));
    }

    #[test]
    fn it_lies_in_the_middle_and_is_never_larger_than_the_window() {
        let screen = (1920, 0, 2560, 1400);
        assert_eq!(place(800, 600, screen), (1920 + 880, 400, 800, 600), "as large as it is");
        let (x, y, w, h) = place(2560, 1400, screen);
        assert_eq!((w, h), (2304, 1260), "a full one leaves some of the work to be seen");
        assert_eq!((x, y), (1920 + 128, 70));
        let (_, y, w, h) = place(1080, 1900, screen);
        assert!(h <= 1260 && y >= 0 && (w as f32 / h as f32 - 1080.0 / 1900.0).abs() < 0.01, "a tall one keeps its shape");
        assert!(place(0, 0, screen).2 >= 1, "a window without a size");
    }
}
