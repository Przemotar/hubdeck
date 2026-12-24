//! What was copied last, for the deck's "Clipboard" ([`super::sheet`]; owner, 2026-12-21): the last fifteen things, a
//! press puts one back and pastes it.
//!
//! They are in memory alone and gone when HubDeck quits: never in a file, a log, a report or the weekly numbers.
//! HubDeck listens only while some profile has the action ([`listen`]); without it nothing is read. What a password
//! manager marks as not to be kept is not kept ([`private`]).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// As many as there are keys.
pub const KEEP: usize = 15;
/// A thing larger than this (bytes) is left out: it stays on the system's own clipboard.
#[cfg_attr(not(windows), allow(dead_code))]
const TOO_BIG: usize = 120 << 20;
const TEXT_TOO_BIG: usize = 4 << 20;
/// A text's formatting is kept up to this, each of its forms; a text and its forms together stay within
/// [`TEXT_TOO_BIG`], so the list is no heavier than it could be with plain texts alone.
const RICH_TOO_BIG: usize = 1 << 20;
/// The picture on a key.
pub const THUMB_W: usize = 79;
pub const THUMB_H: usize = 75;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Text,
    Code,
    /// What to say of it: `docs.rs/wgpu`.
    Link(String),
    /// `#e0662a`
    Colour(String),
    /// RGBA, [`THUMB_W`] x [`THUMB_H`].
    Picture(Arc<Vec<u8>>),
    /// The first file's name, and how many more.
    Files(String, usize),
}

/// What goes back to the clipboard.
#[derive(Clone, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Content {
    Text(String, Rich),
    /// A PNG.
    Picture(Arc<Vec<u8>>),
    /// The system's own list of files, as it came.
    Files(Arc<Vec<u8>>),
}

/// A text's formatting as Word or a browser gave it beside the plain text: without it a pasted table or heading
/// comes out bare. The bytes go back as they came.
#[derive(Clone, PartialEq, Default)]
struct Rich {
    /// "HTML Format".
    html: Option<Arc<Vec<u8>>>,
    /// "Rich Text Format".
    rtf: Option<Arc<Vec<u8>>>,
}

impl Rich {
    /// What of it is kept beside a text of `text` bytes: a form too large is left out, and all of it when the text
    /// leaves no room.
    fn within(mut self, text: usize) -> Self {
        for form in [&mut self.html, &mut self.rtf] {
            form.take_if(|f| f.len() > RICH_TOO_BIG);
        }
        if text + self.size() > TEXT_TOO_BIG { Self::default() } else { self }
    }

    fn size(&self) -> usize {
        [&self.html, &self.rtf].into_iter().flatten().map(|f| f.len()).sum()
    }
}

/// Why a kept thing did not get back on the clipboard.
#[derive(Debug, Clone, PartialEq)]
pub enum PutError {
    /// Another program holds the clipboard: the same press a moment later may work.
    #[cfg_attr(not(windows), allow(dead_code))]
    Held,
    Other(String),
}

impl std::fmt::Display for PutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PutError::Held => "another program holds the clipboard",
            PutError::Other(why) => why,
        })
    }
}

impl From<String> for PutError {
    fn from(why: String) -> Self {
        PutError::Other(why)
    }
}

#[derive(Clone)]
pub struct Clip {
    pub id: u64,
    pub kind: Kind,
    /// The beginning of a text.
    pub start: String,
    content: Content,
}

static CLIPS: Mutex<VecDeque<Clip>> = Mutex::new(VecDeque::new());
static NEXT: AtomicU64 = AtomicU64::new(1);

fn clips() -> MutexGuard<'static, VecDeque<Clip>> {
    CLIPS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The newest first.
pub fn all() -> Vec<Clip> {
    clips().iter().cloned().collect()
}

/// The newest one's number and kind.
pub fn newest() -> Option<(u64, Kind)> {
    clips().front().map(|c| (c.id, c.kind.clone()))
}

pub fn forget() {
    clips().clear();
}

/// Listen while some profile has the action. When the last one goes, what was kept goes with it.
pub fn listen(yes: bool) {
    if WANTED.swap(yes, Ordering::Relaxed) && !yes {
        forget();
    }
    platform::listen(yes || SHOTS.load(Ordering::Relaxed));
}

/// The "Clipboard" action is on some profile; the moment of a screenshot is wanted (`moments.rs`).
static WANTED: AtomicBool = AtomicBool::new(false);
static SHOTS: AtomicBool = AtomicBool::new(false);
type OnShot = Box<dyn Fn(Option<Arc<Vec<u8>>>) + Send + Sync>;
static ON_SHOT: std::sync::OnceLock<OnShot> = std::sync::OnceLock::new();

/// Who hears of a screenshot (a PNG), and of whatever is copied after it (None).
pub fn on_shot(tell: OnShot) {
    let _ = ON_SHOT.set(tell);
}

/// Listen for screenshots. Without the "Clipboard" action only what a screenshot program copied is read, nothing else.
pub fn watch_shots(yes: bool) {
    SHOTS.store(yes, Ordering::Relaxed);
    platform::listen(yes || WANTED.load(Ordering::Relaxed));
}

/// Programs that copy a picture of the screen (lowercase, without `.exe`).
#[cfg_attr(not(windows), allow(dead_code))]
fn takes_shots(exe: &str) -> bool {
    ["snippingtool", "screenclippinghost", "screensketch", "lightshot", "sharex", "greenshot", "flameshot", "snagit32", "snagiteditor", "picpick"]
        .contains(&exe.to_lowercase().trim_end_matches(".exe"))
}

/// Puts a kept thing on the clipboard again; it becomes the newest.
pub fn put_back(id: u64) -> Result<(), PutError> {
    let clip = clips().iter().find(|c| c.id == id).cloned().ok_or_else(|| PutError::Other("that is no longer kept".into()))?;
    platform::put(&clip.content)?;
    let mut all = clips();
    if let Some(i) = all.iter().position(|c| c.id == id)
        && let Some(c) = all.remove(i)
    {
        all.push_front(c);
    }
    Ok(())
}

/// Whether whoever copied it asked that it is not kept: the marks password managers set, by the formats' names, and
/// the one that says so with a number (`history`, 0 = no).
#[cfg_attr(not(windows), allow(dead_code))]
fn private(formats: &[String], history: Option<u32>) -> bool {
    history == Some(0) || formats.iter().any(|f| ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"].iter().any(|p| f.eq_ignore_ascii_case(p)))
}

#[cfg_attr(not(windows), allow(dead_code))]
fn keep(mut content: Content) {
    if let Content::Text(t, rich) = &mut content {
        *rich = std::mem::take(rich).within(t.len());
    }
    let made = match &content {
        Content::Text(t, _) => {
            if t.trim().is_empty() || t.len() > TEXT_TOO_BIG {
                return;
            }
            Some((kind_of(t), start_of(t)))
        }
        Content::Picture(png) => thumb(png).map(|t| (Kind::Picture(Arc::new(t)), String::new())),
        Content::Files(list) => names(list).split_first().map(|(first, more)| (Kind::Files(first.clone(), more.len()), String::new())),
    };
    let Some((kind, start)) = made else { return };
    let mut all = clips();
    // copied again: it only moves to the front. A text is the same one by its words, and takes the newest formatting
    let same = |c: &Clip| match (&c.content, &content) {
        (Content::Text(a, _), Content::Text(b, _)) => a == b,
        (a, b) => a == b,
    };
    let id = match all.iter().position(same) {
        Some(0) if all[0].content == content => return,
        Some(i) => all.remove(i).map(|c| c.id),
        None => None,
    };
    all.push_front(Clip { id: id.unwrap_or_else(|| NEXT.fetch_add(1, Ordering::Relaxed)), kind, start, content });
    all.truncate(KEEP);
}

/// The first words of a text, its lines kept: a key has room for four short ones.
fn start_of(text: &str) -> String {
    text.trim().lines().map(|l| l.trim_end().chars().take(60).collect::<String>()).filter(|l| !l.trim().is_empty()).take(5).collect::<Vec<_>>().join("\n")
}

fn kind_of(text: &str) -> Kind {
    let t = text.trim();
    if let Some(hex) = t.strip_prefix('#')
        && matches!(hex.len(), 3 | 6)
        && hex.chars().all(|c| c.is_ascii_hexdigit())
    {
        let full = if hex.len() == 3 { hex.chars().flat_map(|c| [c, c]).collect() } else { hex.to_string() };
        return Kind::Colour(format!("#{}", full.to_lowercase()));
    }
    let one = !t.contains(char::is_whitespace);
    if one && let Some(rest) = ["https://", "http://"].iter().find_map(|p| t.get(..p.len()).filter(|s| s.eq_ignore_ascii_case(p)).map(|_| &t[p.len()..])) {
        let rest = rest.strip_prefix("www.").unwrap_or(rest);
        return Kind::Link(rest.split(['?', '#']).next().unwrap_or(rest).trim_end_matches('/').to_string());
    }
    if looks_like_code(t) { Kind::Code } else { Kind::Text }
}

/// Code or a command line: by its signs, or by the word it begins with.
fn looks_like_code(t: &str) -> bool {
    let first = t.split_whitespace().next().unwrap_or("");
    if ["npm", "npx", "pnpm", "yarn", "git", "gh", "cargo", "cd", "sudo", "pip", "docker", "kubectl", "ssh", "curl", "$", "PS>"].contains(&first) && t.contains(' ') {
        return true;
    }
    let signs = t.chars().filter(|c| "{}[]();=<>|\\&`_$".contains(*c)).count();
    let length = t.chars().count();
    signs >= 3 && signs * 14 >= length || t.lines().filter(|l| l.starts_with("    ") || l.starts_with('\t')).count() >= 2 && signs * 30 >= length
}

/// A PNG cropped to fill a key.
fn thumb(png: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(png).ok()?;
    let img = img.resize_to_fill(THUMB_W as u32, THUMB_H as u32, image::imageops::FilterType::Triangle).to_rgba8();
    // what is see-through stands on white, as in most programs
    Some(
        img.pixels()
            .flat_map(|p| {
                let a = u32::from(p.0[3]);
                let on = |c: u8| ((u32::from(c) * a + 255 * (255 - a)) / 255) as u8;
                [on(p.0[0]), on(p.0[1]), on(p.0[2]), 255]
            })
            .collect(),
    )
}

/// The file names in the system's list (`DROPFILES`): where the names begin, then a double zero after the last.
fn names(list: &[u8]) -> Vec<String> {
    let at = list.first_chunk::<4>().map_or(20, |b| u32::from_le_bytes(*b) as usize);
    let wide = list.get(16..20).is_none_or(|b| b != [0, 0, 0, 0]);
    let Some(rest) = list.get(at..).filter(|_| wide) else { return Vec::new() };
    let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    units.split(|u| *u == 0).take_while(|n| !n.is_empty()).map(String::from_utf16_lossy).map(|p| p.rsplit(['\\', '/']).next().unwrap_or(&p).to_string()).collect()
}

/// A picture as Windows' clipboard has it (`CF_DIB`: a header, maybe colour masks, the rows from the bottom) as RGBA.
#[cfg_attr(not(windows), allow(dead_code))]
fn from_dib(d: &[u8]) -> Option<image::RgbaImage> {
    let u32_at = |i: usize| d.get(i..i + 4).and_then(|b| b.first_chunk::<4>()).map(|b| u32::from_le_bytes(*b));
    let (head, w, h) = (u32_at(0)? as usize, u32_at(4)? as i32, u32_at(8)? as i32);
    let bits = u32_at(12)? >> 16;
    let how = u32_at(16)?;
    // 24 and 32 bits as they are, or 32 with masks: what screens and programs copy
    if head < 40 || w <= 0 || h == 0 || !matches!((bits, how), (24 | 32, 0) | (32, 3)) {
        return None;
    }
    let (w, rows) = (w as usize, h.unsigned_abs() as usize);
    let masks = if how == 3 && head == 40 { 12 } else { 0 };
    let bytes = bits as usize / 8;
    let pitch = (w * bytes).next_multiple_of(4);
    let pixels = d.get(head + masks..)?;
    if pixels.len() < pitch.checked_mul(rows)? {
        return None;
    }
    let shift = |i: usize, usual: u32| if how == 3 { u32_at(40 + i * 4).map_or(usual, |m| m.trailing_zeros().min(24)) } else { usual };
    let (r, g, b) = (shift(0, 16), shift(1, 8), shift(2, 0));
    // the fourth byte is see-through-ness only when some of it is set
    let alpha = bytes == 4 && pixels.as_chunks::<4>().0.iter().take(w * rows).any(|p| p[3] != 0);
    let mut out = image::RgbaImage::new(w as u32, rows as u32);
    for (y, row) in out.rows_mut().enumerate() {
        let from = if h > 0 { rows - 1 - y } else { y } * pitch;
        for (x, px) in row.enumerate() {
            let p = &pixels[from + x * bytes..from + (x + 1) * bytes];
            px.0 = if bytes == 3 {
                [p[2], p[1], p[0], 255]
            } else {
                let v = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
                [(v >> r) as u8, (v >> g) as u8, (v >> b) as u8, if alpha { p[3] } else { 255 }]
            };
        }
    }
    Some(out)
}

/// The other way: 32 bits, from the bottom.
#[cfg_attr(not(windows), allow(dead_code))]
fn to_dib(img: &image::RgbaImage) -> Vec<u8> {
    let (w, h) = img.dimensions();
    let mut out = Vec::with_capacity(40 + (w * h * 4) as usize);
    for v in [40, w, h, 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for row in img.rows().rev() {
        out.extend(row.flat_map(|p| [p.0[2], p.0[1], p.0[0], p.0[3]]));
    }
    out
}

#[cfg_attr(not(windows), allow(dead_code))]
fn to_png(img: &image::RgbaImage) -> Option<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    let quick = image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub);
    img.write_with_encoder(quick).ok()?;
    Some(out.into_inner())
}

#[cfg(windows)]
mod platform {
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardFormatNameW, GetClipboardOwner, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW, RemoveClipboardFormatListener, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetWindowThreadProcessId, HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage, RegisterClassW, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_APP, WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY, WNDCLASSW,
    };
    use windows::core::w;

    use super::{Content, PutError, RICH_TOO_BIG, Rich, TOO_BIG, from_dib, keep, private, to_dib, to_png};

    /// The listening window (a handle as a number), while there is one.
    static WINDOW: Mutex<Option<isize>> = Mutex::new(None);
    /// What the window's thread is to put on the clipboard, and where it says how that went.
    type Put = (Content, mpsc::Sender<Result<(), PutError>>);
    static PUT: Mutex<Option<Put>> = Mutex::new(None);
    const WM_PUT: u32 = WM_APP + 1;

    fn window() -> std::sync::MutexGuard<'static, Option<isize>> {
        WINDOW.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn listen(yes: bool) {
        let mut open = window();
        match (*open, yes) {
            (None, true) => {
                let (tx, rx) = mpsc::channel();
                if let Err(e) = std::thread::Builder::new().name("clipboard".into()).spawn(move || run(&tx)) {
                    log::warn!("clipboard thread: {e}");
                    return;
                }
                *open = rx.recv_timeout(Duration::from_secs(3)).ok().flatten();
            }
            (Some(hwnd), false) => {
                // SAFETY: our own window; its thread closes it and ends.
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                *open = None;
            }
            _ => {}
        }
    }

    pub fn put(content: &Content) -> Result<(), PutError> {
        let Some(hwnd) = *window() else { return Err(PutError::Other("the clipboard is not listened to".into())) };
        let (tx, rx) = mpsc::channel();
        *PUT.lock().unwrap_or_else(|e| e.into_inner()) = Some((content.clone(), tx));
        // SAFETY: our own window.
        unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_PUT, WPARAM(0), LPARAM(0)) }.map_err(|e| e.message())?;
        rx.recv_timeout(Duration::from_secs(3)).map_err(|_| "the clipboard did not answer in time".to_string())?
    }

    fn run(ready: &mpsc::Sender<Option<isize>>) {
        // SAFETY: a window for messages only, made, used and destroyed on this thread.
        unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("HubDeckClipboard"), ..Default::default() };
            RegisterClassW(&class);
            let made = CreateWindowExW(WINDOW_EX_STYLE(0), class.lpszClassName, w!("HubDeck clipboard"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None);
            let hwnd = match made {
                Ok(hwnd) if AddClipboardFormatListener(hwnd).is_ok() => hwnd,
                _ => {
                    let _ = ready.send(None);
                    return;
                }
            };
            let _ = ready.send(Some(hwnd.0 as isize));
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        // what was copied just before the end came after `listen` had forgotten all
        super::forget();
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_CLIPBOARDUPDATE => {
                let shot = super::SHOTS.load(super::Ordering::Relaxed) && by_a_shot_program();
                let kept = super::WANTED.load(super::Ordering::Relaxed);
                let content = if shot || kept { read(hwnd) } else { None };
                if super::SHOTS.load(super::Ordering::Relaxed)
                    && let Some(tell) = super::ON_SHOT.get()
                {
                    tell(content.as_ref().filter(|_| shot).and_then(|c| if let Content::Picture(p) = c { Some(p.clone()) } else { None }));
                }
                if let Some(content) = content.filter(|_| kept) {
                    keep(content);
                }
            }
            WM_PUT => {
                let asked = PUT.lock().unwrap_or_else(|e| e.into_inner()).take();
                if let Some((content, tx)) = asked {
                    let _ = tx.send(write(hwnd, &content));
                }
            }
            // SAFETY: our own window, on its own thread.
            WM_CLOSE => unsafe {
                let _ = RemoveClipboardFormatListener(hwnd);
                let _ = DestroyWindow(hwnd);
            },
            // SAFETY: ends this thread's loop.
            WM_DESTROY => unsafe { PostQuitMessage(0) },
            // SAFETY: the window's own message, passed on as it came.
            _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
        LRESULT(0)
    }

    /// The clipboard open; closed when dropped.
    struct Open;

    impl Open {
        /// Another program may hold it for a moment: tried for 300 ms.
        fn wait(hwnd: HWND) -> Option<Self> {
            for _ in 0..20 {
                // SAFETY: our own window as the owner; closed in `drop`.
                if unsafe { OpenClipboard(Some(hwnd)) }.is_ok() {
                    return Some(Self);
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            None
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: pairs with OpenClipboard.
            let _ = unsafe { CloseClipboard() };
        }
    }

    fn bytes_of(format: u32) -> Option<Vec<u8>> {
        bytes_up_to(format, TOO_BIG)
    }

    /// Nothing is copied of a block larger than `most`.
    fn bytes_up_to(format: u32, most: usize) -> Option<Vec<u8>> {
        // SAFETY: the clipboard is open (its callers hold `Open`); the block is locked while it is copied and its size
        // is the system's.
        unsafe {
            let block = HGLOBAL(GetClipboardData(format).ok()?.0);
            let size = GlobalSize(block);
            if size == 0 || size > most {
                return None;
            }
            let at = GlobalLock(block);
            if at.is_null() {
                return None;
            }
            let out = std::slice::from_raw_parts(at.cast::<u8>(), size).to_vec();
            let _ = GlobalUnlock(block);
            Some(out)
        }
    }

    /// The number the system gives a format known by its name; 0 when it gives none.
    fn registered(name: windows::core::PCWSTR) -> u32 {
        // SAFETY: a static string.
        unsafe { RegisterClipboardFormatW(name) }
    }

    /// Whether a screenshot program copied it. Asked before anything of it is read.
    fn by_a_shot_program() -> bool {
        // SAFETY: plain queries; the window may be gone by now, then there is no program.
        let pid = unsafe {
            let mut pid = 0u32;
            if let Ok(owner) = GetClipboardOwner() {
                GetWindowThreadProcessId(owner, Some(&mut pid));
            }
            pid
        };
        pid != 0 && super::super::apps::path_of_pid(pid).is_some_and(|p| super::takes_shots(p.rsplit(['\\', '/']).next().unwrap_or("")))
    }

    fn read(hwnd: HWND) -> Option<Content> {
        let _open = Open::wait(hwnd)?;
        let (mut names, mut history, mut format) = (Vec::new(), None, 0);
        loop {
            // SAFETY: the clipboard is open.
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                break;
            }
            let mut buf = [0u16; 96];
            // SAFETY: the buffer's length goes with it.
            let n = unsafe { GetClipboardFormatNameW(format, &mut buf) };
            if n > 0 {
                let name = String::from_utf16_lossy(&buf[..n as usize]);
                if name.eq_ignore_ascii_case("CanIncludeInClipboardHistory") {
                    history = bytes_of(format).and_then(|b| b.first_chunk::<4>().map(|b| u32::from_le_bytes(*b)));
                }
                names.push(name);
            }
        }
        // asked before anything of it is read
        if private(&names, history) {
            return None;
        }
        // SAFETY: a plain query.
        let has = |f: u16| unsafe { IsClipboardFormatAvailable(f.into()) }.is_ok();
        if has(CF_UNICODETEXT.0) {
            let units: Vec<u16> = bytes_of(CF_UNICODETEXT.0.into())?.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).take_while(|u| *u != 0).collect();
            let form = |name| bytes_up_to(registered(name), RICH_TOO_BIG).map(Arc::new);
            let rich = Rich { html: form(w!("HTML Format")), rtf: form(w!("Rich Text Format")) };
            return Some(Content::Text(String::from_utf16_lossy(&units), rich));
        }
        if has(CF_HDROP.0) {
            return bytes_of(CF_HDROP.0.into()).map(|b| Content::Files(Arc::new(b)));
        }
        if has(CF_DIB.0) {
            let dib = bytes_of(CF_DIB.0.into())?;
            drop(_open);
            return to_png(&from_dib(&dib)?).map(|p| Content::Picture(Arc::new(p)));
        }
        None
    }

    fn write(hwnd: HWND, content: &Content) -> Result<(), PutError> {
        let parts: Vec<(u32, Vec<u8>)> = match content {
            Content::Text(t, rich) => {
                let mut parts = vec![(CF_UNICODETEXT.0.into(), t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect())];
                for (name, form) in [(w!("HTML Format"), &rich.html), (w!("Rich Text Format"), &rich.rtf)] {
                    parts.extend(form.as_ref().map(|f| (registered(name), f.to_vec())));
                }
                parts
            }
            Content::Files(list) => vec![(CF_HDROP.0.into(), list.to_vec())],
            Content::Picture(p) => {
                let img = image::load_from_memory(p).map_err(|e| e.to_string())?.to_rgba8();
                vec![(CF_DIB.0.into(), to_dib(&img)), (registered(w!("PNG")), p.to_vec())]
            }
        };
        let _open = Open::wait(hwnd).ok_or(PutError::Held)?;
        // SAFETY: the clipboard is open with our window as its owner; each block is the system's once it took it, freed
        // here when it did not.
        unsafe {
            EmptyClipboard().map_err(|e| e.message())?;
            for (format, bytes) in parts.into_iter().filter(|(f, _)| *f != 0) {
                let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|e| e.message())?;
                let at = GlobalLock(block);
                if at.is_null() {
                    let _ = GlobalFree(Some(block));
                    return Err(PutError::Other("no memory for the clipboard".into()));
                }
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast::<u8>(), bytes.len());
                let _ = GlobalUnlock(block);
                if let Err(e) = SetClipboardData(format, Some(HANDLE(block.0))) {
                    let _ = GlobalFree(Some(block));
                    return Err(PutError::Other(e.message()));
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub mod testing {
        use super::*;

        /// Puts formats on the clipboard as another program would (its window is none of ours). Only in a window station
        /// of the test's own: `super::super::tests::own_station`.
        pub fn copy(parts: &[(&str, Vec<u8>)]) {
            // SAFETY: a throwaway window as the clipboard's owner; the blocks are given to the system.
            unsafe {
                let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
                {
                    let _open = Open::wait(hwnd).unwrap();
                    EmptyClipboard().unwrap();
                    for (name, bytes) in parts {
                        let format = match *name {
                            "text" => CF_UNICODETEXT.0.into(),
                            "dib" => CF_DIB.0.into(),
                            "files" => CF_HDROP.0.into(),
                            other => RegisterClipboardFormatW(&windows::core::HSTRING::from(other)),
                        };
                        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).unwrap();
                        std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(block).cast::<u8>(), bytes.len());
                        let _ = GlobalUnlock(block);
                        SetClipboardData(format, Some(HANDLE(block.0))).unwrap();
                    }
                }
                let _ = DestroyWindow(hwnd);
            }
        }

        /// Does `then` while another window holds the clipboard open.
        pub fn held<T>(then: impl FnOnce() -> T) -> T {
            // SAFETY: a throwaway window that opens the clipboard and lets it go.
            unsafe {
                let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
                let got = {
                    let _open = Open::wait(hwnd).unwrap();
                    then()
                };
                let _ = DestroyWindow(hwnd);
                got
            }
        }

        /// The bytes of a format known by its name.
        pub fn named(name: &str) -> Option<Vec<u8>> {
            // SAFETY: as above.
            unsafe {
                let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
                let got = {
                    let _open = Open::wait(hwnd).unwrap();
                    bytes_of(RegisterClipboardFormatW(&windows::core::HSTRING::from(name)))
                };
                let _ = DestroyWindow(hwnd);
                got
            }
        }

        /// The text on the clipboard now, and whether a picture is.
        pub fn now() -> (Option<String>, bool) {
            // SAFETY: as above.
            unsafe {
                let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
                let got = {
                    let _open = Open::wait(hwnd).unwrap();
                    let text =
                        bytes_of(CF_UNICODETEXT.0.into()).map(|b| String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).take_while(|u| *u != 0).collect::<Vec<_>>()));
                    (text, IsClipboardFormatAvailable(CF_DIB.0.into()).is_ok())
                };
                let _ = DestroyWindow(hwnd);
                got
            }
        }
    }
}

/// Not there yet (`docs/ROADMAP.md`): the action is not offered on these systems.
#[cfg(not(windows))]
mod platform {
    use super::{Content, PutError};

    pub fn listen(_: bool) {}

    pub fn put(_: &Content) -> Result<(), PutError> {
        Err(PutError::Other("HubDeck does not keep the clipboard on this system yet".into()))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The list is one for the whole program: its tests go one after another.
    pub static ONE: Mutex<()> = Mutex::new(());

    #[test]
    fn only_a_screenshot_program_makes_a_screenshot() {
        assert!(takes_shots("SnippingTool.exe") && takes_shots("ShareX.exe"));
        assert!(!takes_shots("chrome.exe") && !takes_shots("KeePass.exe") && !takes_shots(""));
    }

    /// Fills the list as if these had been copied, the last one last.
    pub fn copied(texts: &[&str]) {
        for t in texts {
            keep(Content::Text((*t).to_string(), Rich::default()));
        }
    }

    pub fn copied_picture(img: &image::RgbaImage) {
        keep(Content::Picture(Arc::new(to_png(img).unwrap())));
    }

    #[test]
    fn what_a_password_manager_marks_is_not_kept() {
        let f = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(private(&f(&["HTML Format", "ExcludeClipboardContentFromMonitorProcessing"]), None));
        assert!(private(&f(&["Clipboard Viewer Ignore"]), None));
        assert!(private(&f(&["CanIncludeInClipboardHistory"]), Some(0)));
        assert!(!private(&f(&["CanIncludeInClipboardHistory"]), Some(1)));
        assert!(!private(&f(&["HTML Format", "Rich Text Format"]), None));
    }

    #[test]
    fn the_last_fifteen_the_newest_first_and_nothing_twice() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        forget();
        let many: Vec<String> = (0..20).map(|i| format!("thing {i}")).collect();
        copied(&many.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(all().len(), KEEP);
        assert_eq!(all()[0].start, "thing 19");
        let id = all()[3].id;
        copied(&["thing 16", "  \n "]);
        assert_eq!((all()[0].id, all().len()), (id, KEEP), "copied again: to the front, as the same one");
        forget();
        assert!(all().is_empty());
    }

    #[test]
    fn a_text_keeps_its_formatting_up_to_the_limit() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        forget();
        let form = |n: usize| Some(Arc::new(vec![b'x'; n]));
        let kept = || match &all()[0].content {
            Content::Text(_, r) => (r.html.as_ref().map(|f| f.len()), r.rtf.as_ref().map(|f| f.len())),
            _ => panic!("a text"),
        };
        keep(Content::Text("table".into(), Rich { html: form(10), rtf: form(RICH_TOO_BIG) }));
        assert_eq!(kept(), (Some(10), Some(RICH_TOO_BIG)));
        let id = all()[0].id;
        // the same words with another formatting: one thing, as last copied
        keep(Content::Text("table".into(), Rich { html: form(RICH_TOO_BIG + 1), rtf: form(7) }));
        assert_eq!((all().len(), all()[0].id, kept()), (1, id, (None, Some(7))));
        // the formatting counts into what one thing may weigh
        keep(Content::Text("y".repeat(TEXT_TOO_BIG - 5), Rich { html: form(6), rtf: None }));
        assert_eq!((all().len(), kept()), (2, (None, None)));
        forget();
    }

    #[test]
    fn a_held_clipboard_is_told_from_other_failures() {
        let gone = put_back(u64::MAX).unwrap_err();
        assert_eq!(gone, PutError::Other("that is no longer kept".into()));
        assert_eq!(PutError::Held.to_string(), "another program holds the clipboard");
    }

    #[test]
    fn each_thing_is_told_for_what_it_is() {
        assert_eq!(kind_of("#E0662A"), Kind::Colour("#e0662a".into()));
        assert_eq!(kind_of("#fa0"), Kind::Colour("#ffaa00".into()));
        assert_eq!(kind_of("https://www.docs.rs/wgpu/?x=1#top"), Kind::Link("docs.rs/wgpu".into()));
        assert_eq!(kind_of("https://a.b and more"), Kind::Text);
        for code in ["npm run build", "fn main() { run(); }", "if (a[i] == b) {\n    go();\n}"] {
            assert_eq!(kind_of(code), Kind::Code, "{code}");
        }
        for text in
            ["Dzięki, widzimy się o 15:30!", "ul. Kwiatowa 14, 30-001 Kraków", "4 812,50 zł", "git", "#hashtag", "żółć; a; b — zwykłe zdanie, dość długie, żeby nie było kodem", "日本語のテキスト"]
        {
            assert_eq!(kind_of(text), Kind::Text, "{text}");
        }
        assert_eq!(start_of("\n\n  a  \n\nb\n"), "a\nb");
    }

    #[test]
    fn a_picture_comes_back_as_it_was() {
        let img = image::RgbaImage::from_fn(7, 5, |x, y| image::Rgba([x as u8 * 30, y as u8 * 40, 99, 255]));
        assert_eq!(from_dib(&to_dib(&img)).unwrap(), img);
        // 24 bits, rows filled up to four bytes, from the top
        let mut d: Vec<u8> = [40u32, 3, (-2i32) as u32, 1 | 24 << 16, 0, 0, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        for row in 0..2u8 {
            d.extend([1, 2, 3 + row, 4, 5, 6, 7, 8, 9, 0, 0, 0]);
        }
        let got = from_dib(&d).unwrap();
        assert_eq!((got.dimensions(), got.get_pixel(0, 0).0, got.get_pixel(0, 1).0, got.get_pixel(2, 0).0), ((3, 2), [3, 2, 1, 255], [4, 2, 1, 255], [9, 8, 7, 255]));
        for bad in [&d[..30], &d[..50], &[][..]] {
            assert!(from_dib(bad).is_none(), "a picture cut short is left out");
        }
        assert_eq!(thumb(&to_png(&img).unwrap()).unwrap().len(), THUMB_W * THUMB_H * 4);
    }

    #[test]
    fn copied_files_go_by_their_names() {
        let mut list = vec![20u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0];
        list.extend("C:\\a\\raport.pdf\0C:\\b\\zdjęcie.png\0\0".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(names(&list), ["raport.pdf", "zdjęcie.png"]);
        assert!(names(&list[..10]).is_empty());
    }

    /// The real clipboard's calls, in a window station of this test's own: it has a clipboard apart from the user's, which
    /// is neither read nor changed. Alone in its process, as the station is the process's:
    /// `cargo test -p hubdeck --lib a_clipboard_of_its_own -- --ignored --nocapture`
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn a_clipboard_of_its_own() {
        use std::time::Duration;
        use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, CreateWindowStationW, DESKTOP_CONTROL_FLAGS, GetProcessWindowStation, SetProcessWindowStation, SetThreadDesktop};
        use windows::core::w;
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        std::thread::spawn(|| {
            // SAFETY: handles of this test's own, let go with the process.
            unsafe {
                let before = GetProcessWindowStation().unwrap();
                let station = CreateWindowStationW(None, 0, 0x37f, None).unwrap();
                SetProcessWindowStation(station).unwrap();
                assert_ne!(before.0, station.0);
                let desk = CreateDesktopW(w!("test"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1ff, None).unwrap();
                SetThreadDesktop(desk).unwrap();
            }
            let wide = |t: &str| t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
            let settle = || std::thread::sleep(Duration::from_millis(250));
            platform::testing::copy(&[("text", wide("before it listens"))]);
            forget();
            listen(true);
            settle();
            assert!(all().is_empty(), "what was there before is not taken");
            platform::testing::copy(&[("text", wide("first"))]);
            settle();
            platform::testing::copy(&[("text", wide("a password")), ("ExcludeClipboardContentFromMonitorProcessing", vec![1, 0, 0, 0])]);
            settle();
            platform::testing::copy(&[("text", wide("another")), ("CanIncludeInClipboardHistory", vec![0, 0, 0, 0])]);
            settle();
            platform::testing::copy(&[("text", wide("a third")), ("Clipboard Viewer Ignore", vec![0])]);
            settle();
            let img = image::RgbaImage::from_fn(200, 100, |x, _| image::Rgba([x as u8, 40, 90, 255]));
            platform::testing::copy(&[("dib", to_dib(&img))]);
            settle();
            let kept = all();
            assert_eq!(kept.iter().map(|c| c.start.as_str()).collect::<Vec<_>>(), ["", "first"], "the marked ones are not kept");
            assert!(matches!(kept[0].kind, Kind::Picture(_)));
            put_back(kept[1].id).unwrap();
            assert_eq!(platform::testing::now().0.as_deref(), Some("first"));
            settle();
            assert_eq!(all().len(), 2, "putting it back adds nothing");
            assert_eq!(all()[0].start, "first");
            put_back(kept[0].id).unwrap();
            assert!(platform::testing::now().1);
            platform::testing::copy(&[("text", wide("bold")), ("HTML Format", b"<b>bold</b>".to_vec()), ("Rich Text Format", b"{\\rtf1 bold}".to_vec())]);
            settle();
            let bold = all()[0].id;
            platform::testing::copy(&[("text", wide("plain"))]);
            settle();
            assert_eq!(platform::testing::held(|| put_back(bold)), Err(PutError::Held));
            put_back(bold).unwrap();
            assert!(platform::testing::named("HTML Format").is_some_and(|b| b.starts_with(b"<b>bold</b>")));
            assert!(platform::testing::named("Rich Text Format").is_some_and(|b| b.starts_with(b"{\\rtf1 bold}")));
            listen(false);
            settle();
            assert!(all().is_empty(), "the last profile with the action gone: forgotten");
            platform::testing::copy(&[("text", wide("nobody listens"))]);
            settle();
            assert!(all().is_empty());
        })
        .join()
        .unwrap();
    }
}
