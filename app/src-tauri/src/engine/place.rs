//! Where the user is: the page, the folder or the program in front, read once when he asks for it by holding an empty key
//! (`keep.rs`), and the way back there: the tab or the folder that is open
//! already comes to the front, a closed one opens again.
//!
//! Windows: a page's address and the browser's tabs come from UI Automation, the system's interface for assistive programs.
//! Measured on Firefox 162 and Edge (copies on a desktop of their own, 2026-12-25): the address in 13-50 ms (Firefox needs some
//! 400 ms the first time, it only then starts answering), another tab in 30-140 ms. A folder comes from the Explorer's own list
//! of its windows. Nothing is read unless a key is held or a kept one pressed, and nothing leaves this computer. Elsewhere a
//! place is its program (`docs/ROADMAP.md`).

use serde_json::json;

use super::house;
use super::profile::{Binding, Look};

#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// `browser`: the program it was open in.
    Page {
        url: String,
        title: String,
        browser: String,
    },
    Folder(String),
    /// What opens it (a path or `shell:AppsFolder\...`), its file for the icon, its name.
    Program {
        target: String,
        path: String,
        name: String,
    },
}

/// The browsers whose address can be read, by their program's name.
const GECKO: [&str; 5] = ["firefox", "zen", "librewolf", "waterfox", "floorp"];
const CHROMIUM: [&str; 6] = ["chrome", "msedge", "brave", "vivaldi", "opera", "chromium"];

/// The `back` param of a key that goes to what is open already.
pub const GO: &str = "go";

/// What a browser puts between a page's title and more words.
const BREAKS: [&str; 7] = [" - ", " – ", " — ", " | ", " · ", " • ", " :: "];

fn stem(path: &str) -> String {
    super::profile::app_stem(path.rsplit(['\\', '/']).next().unwrap_or(path)).to_lowercase()
}

/// A program that shows pages and says which.
pub fn is_browser(path: &str) -> bool {
    let s = stem(path);
    GECKO.contains(&s.as_str()) || CHROMIUM.contains(&s.as_str())
}

impl Place {
    /// A few words for the key and the dial.
    pub fn label(&self) -> String {
        match self {
            Place::Page { url, title, .. } => page_label(title, url),
            Place::Folder(path) => {
                let name = path.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(path);
                cut(name, 22)
            }
            Place::Program { name, .. } => super::apps::key_label(name),
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            Place::Page { url, .. } => {
                let host = host(url);
                let is = |names: &[&str]| names.iter().any(|n| host.split('.').any(|part| part == *n));
                if is(&["mail", "gmail", "outlook"]) {
                    "mail"
                } else if is(&["maps", "openstreetmap"]) || key(url).contains("/maps") {
                    "map"
                } else if is(&["calendar"]) {
                    "calendar"
                } else if is(&["youtube", "netflix", "vimeo", "twitch"]) {
                    "film"
                } else if is(&["spotify", "soundcloud", "music", "tidal"]) {
                    "music"
                } else if is(&["docs", "notion"]) {
                    "file-text"
                } else {
                    "globe"
                }
            }
            Place::Folder(_) => "folder",
            Place::Program { .. } => "app-window",
        }
    }

    /// The key that leads there. Slow with a program (its icon is read): not for the engine's thread.
    pub fn binding(&self) -> Binding {
        let params = match self {
            Place::Page { url, title, browser } => json!({"target": url, "back": GO, "title": title, "browser": browser}),
            Place::Folder(path) => json!({"target": path, "back": GO}),
            Place::Program { target, .. } => json!({"target": target, "back": GO}),
        };
        let image = match self {
            Place::Program { path, .. } => super::appicon::png(path).ok().and_then(|png| super::images::import_bytes(&png, "png").ok()),
            _ => None,
        };
        let icon = image.is_none().then(|| self.icon().to_string());
        let mut look = Look { label: Some(self.label()), icon, image, ..Look::default() };
        house::apply_look(&mut look, "core.launch", &params);
        Binding { action: "core.launch".into(), params, look, accel: false, look_on: None, swap_turns: false }
    }
}

/// At most `most` letters, cut at a word where there is one.
fn cut(text: &str, most: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= most {
        return text.into();
    }
    let short: String = text.chars().take(most + 1).collect();
    match short.rsplit_once(' ') {
        Some((whole, _)) if whole.chars().count() >= 4 => whole.trim_end_matches([' ', ',', ':']).into(),
        _ => text.chars().take(most).collect(),
    }
}

/// `(3) Inbox` -> `Inbox`: a count comes and goes, the page stays.
fn uncounted(title: &str) -> &str {
    let t = title.trim();
    t.strip_prefix('(').and_then(|r| r.split_once(')')).filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '+')).map_or(t, |(_, rest)| rest.trim_start())
}

/// The first words of a title say which page it is ("Invoices - Drive"), unless they say only that it is a beginning.
fn page_label(title: &str, url: &str) -> String {
    let title = uncounted(title);
    let first = BREAKS.iter().filter_map(|b| title.find(b)).min().map_or(title, |at| &title[..at]).trim();
    let begins = ["home", "homepage", "start", "strona główna", "dashboard", "login", "log in", "sign in", "zaloguj się", "ホーム"].contains(&first.to_lowercase().as_str());
    if first.is_empty() || begins || first.contains("://") {
        let host = host(url);
        let parts: Vec<&str> = host.split('.').collect();
        // `docs.python.org`, `bbc.co.uk`: the longest part but the last names the site
        let name = parts[..parts.len().saturating_sub(1).max(1)].iter().max_by_key(|p| p.len()).copied().unwrap_or("");
        let mut letters = name.chars();
        return letters.next().map_or_else(|| cut(&host, 22), |c| cut(&(c.to_uppercase().collect::<String>() + letters.as_str()), 22));
    }
    cut(first, 22)
}

fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.split(['/', '?', '#']).next().unwrap_or("");
    let rest = rest.rsplit('@').next().unwrap_or(rest).to_lowercase();
    rest.strip_prefix("www.").map(str::to_string).unwrap_or(rest)
}

/// An address as the browser's bar shows it, made whole: browsers leave `https://` out (Chromium `http://`, too: a computer of
/// the user's own network has no `https`). None: nothing to come back to (a new tab, the browser's own pages, words typed).
#[cfg_attr(not(windows), allow(dead_code))]
fn whole(shown: &str) -> Option<String> {
    let shown = shown.trim();
    if shown.contains(char::is_control) || shown.is_empty() {
        return None;
    }
    let lower = shown.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(shown.replace(' ', "%20"));
    }
    // `about:newtab`, `chrome://settings`, `file:///`: the browser's own; `localhost:8123` is a place
    let bare = host(shown);
    let (name, port) = bare.split_once(':').map_or((bare.as_str(), None), |(n, p)| (n, Some(p)));
    if shown.contains("://") || port.is_some_and(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) || name.contains(' ') {
        return None;
    }
    let address = !name.is_empty() && name.chars().all(|c| c.is_ascii_digit() || c == '.') && name.contains('.');
    let near = address || name == "localhost" || name.ends_with(".local") || name.ends_with(".lan");
    if !near && !name.contains('.') {
        return None;
    }
    Some(format!("{}://{}", if near { "http" } else { "https" }, shown.replace(' ', "%20")))
}

/// What is the same for one page however it is written: no scheme, no `www.`, no last `/`, no place within the page. A `#/` or
/// `#!` is a page of its own in many web programs.
fn key(url: &str) -> String {
    let rest = url.trim().split_once("://").map_or(url.trim(), |(_, r)| r);
    let (page, part) = rest.split_once('#').map_or((rest, ""), |(p, h)| (p, h));
    let page = page.strip_prefix("www.").unwrap_or(page);
    let (server, path) = page.find(['/', '?']).map_or((page, ""), |i| page.split_at(i));
    let mut out = server.to_lowercase() + path.trim_end_matches('/');
    if part.starts_with(['/', '!']) {
        out = out + "#" + part;
    }
    out
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn same_page(a: &str, b: &str) -> bool {
    key(a) == key(b)
}

/// Whether a tab that calls itself `tab` (browsers add the sound, the memory it takes) may be the page `title`.
#[cfg_attr(not(windows), allow(dead_code))]
fn names(tab: &str, title: &str) -> bool {
    let title = uncounted(title);
    !title.is_empty() && uncounted(tab).starts_with(title)
}

/// A page's title out of its window's: without the browser's name.
#[cfg_attr(not(windows), allow(dead_code))]
fn without_browser(window: &str) -> String {
    let last = [" - ", " — ", " – "].iter().filter_map(|b| window.rfind(b)).max();
    last.map_or(window, |at| &window[..at]).trim().to_string()
}

/// Why nothing can be kept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Not {
    /// Nothing in front, or the desktop.
    Nowhere,
    /// HubDeck's own window.
    Ourselves,
}

/// Where the user is now. Some 20 to 400 ms: never on the engine's thread.
pub fn here() -> Result<Place, Not> {
    if crate::automation::get().is_some() && !crate::automation::real_deck() {
        return TEST.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or(Not::Nowhere);
    }
    platform::here()
}

/// The place a walk says he is at: a test copy never looks at the person's own windows.
static TEST: std::sync::Mutex<Option<Place>> = std::sync::Mutex::new(None);

/// `POST /api/test/place`.
pub fn set_test(place: Option<Place>) {
    *TEST.lock().unwrap_or_else(|e| e.into_inner()) = place;
}

/// Goes to what a key keeps, when it is open already. False: it is not, so it has to be opened. Up to a second, never on the
/// engine's thread.
pub fn back(params: &serde_json::Value) -> bool {
    let target = super::actions::param_str(params, "target").trim();
    if target.is_empty() || crate::automation::get().is_some() && !crate::automation::real_deck() {
        return false;
    }
    platform::back(target, super::actions::param_str(params, "title"), super::actions::param_str(params, "browser"))
}

/// Opens a kept page in the browser it was kept from, where he is signed in; false: open it as any address is. Only a browser is
/// started so: a profile from somebody else could name any program there.
pub fn open_in(params: &serde_json::Value) -> bool {
    let (target, browser) = (super::actions::param_str(params, "target").trim(), super::actions::param_str(params, "browser"));
    if !(target.starts_with("https://") || target.starts_with("http://")) || !is_browser(browser) || !std::path::Path::new(browser).is_file() || crate::automation::blocks_opening(target) {
        return false;
    }
    std::process::Command::new(browser).arg(target).spawn().is_ok()
}

#[cfg(not(windows))]
mod platform {
    use super::{Not, Place};

    pub fn here() -> Result<Place, Not> {
        let win = active_win_pos_rs::get_active_window().map_err(|()| Not::Nowhere)?;
        if win.process_id == u64::from(std::process::id()) {
            return Err(Not::Ourselves);
        }
        let path = win.process_path.to_string_lossy().to_string();
        // a program on a Mac is its folder
        let target = path.find(".app/").map_or(path.clone(), |i| path[..i + 4].to_string());
        if target.is_empty() {
            return Err(Not::Nowhere);
        }
        let name = if win.app_name.is_empty() { super::super::profile::app_stem(target.rsplit('/').next().unwrap_or(&target)).to_string() } else { win.app_name };
        Ok(Place::Program { path: target.clone(), target, name })
    }

    /// The system brings a running program forward by itself when it is opened again.
    pub fn back(_: &str, _: &str, _: &str) -> bool {
        false
    }
}

#[cfg(windows)]
mod platform {
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{CloseHandle, HWND};
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    use windows::Win32::System::Com::{
        CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationSelectionItemPattern, IUIAutomationValuePattern, TreeScope_Descendants, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId,
        UIA_DocumentControlTypeId, UIA_SelectionItemPatternId, UIA_TabItemControlTypeId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::Shell::{IFolderView, IPersistFolder2, IShellBrowser, IShellWindows, SHGetPathFromIDListW, SID_STopLevelBrowser, ShellWindows};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GA_ROOT, GetAncestor, GetForegroundWindow, GetWindowThreadProcessId};
    use windows::core::{AgileReference, BSTR, Interface, PCWSTR, PWSTR, Result as Win, w};

    use super::super::wins;
    use super::{CHROMIUM, GECKO, Not, Place, is_browser, names, same_page, stem, whole, without_browser};

    /// Firefox starts answering at the first question: asked again this long.
    const ANSWERS_WITHIN: Duration = Duration::from_millis(900);
    /// Another tab shows its address after this long at most.
    const TURNS_WITHIN: Duration = Duration::from_millis(900);

    fn com() {
        // SAFETY: for this thread, which ends with the matter.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }

    fn automation() -> Win<IUIAutomation> {
        // SAFETY: COM is ready on this thread (`com`).
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
    }

    fn text(e: &IUIAutomationElement) -> Option<String> {
        // SAFETY: calls on a counted object; an element that is gone only fails.
        unsafe { e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok()?.CurrentValue().ok().map(|v| v.to_string()) }
    }

    fn all_of(ui: &IUIAutomation, window: &IUIAutomationElement, kind: i32) -> Win<Vec<IUIAutomationElement>> {
        // SAFETY: as above.
        unsafe {
            let found = window.FindAll(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind))?)?;
            (0..found.Length()?).map(|i| found.GetElement(i)).collect()
        }
    }

    fn of_class(ui: &IUIAutomation, window: &IUIAutomationElement, class: &str) -> Win<IUIAutomationElement> {
        // SAFETY: as above.
        unsafe { window.FindFirst(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from(BSTR::from(class)))?) }
    }

    /// The address and the title of the page a browser's window shows.
    fn page(ui: &IUIAutomation, id: isize, program: &str) -> Win<Option<(String, String)>> {
        // SAFETY: as above; a stale handle only fails.
        let window = unsafe { ui.ElementFromHandle(HWND(id as *mut _)) }?;
        if GECKO.contains(&stem(program).as_str()) {
            // the page itself says its whole address; those of other tabs are off the screen
            for d in all_of(ui, &window, UIA_DocumentControlTypeId.0)? {
                // SAFETY: as above.
                let away = unsafe { d.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool());
                if let Some(url) = text(&d).filter(|_| !away).filter(|v| v.starts_with("http")).and_then(|v| whole(&v)) {
                    // SAFETY: as above.
                    return Ok(Some((url, unsafe { d.CurrentName() }.unwrap_or_default().to_string())));
                }
            }
            return Ok(None);
        }
        let Some(url) = of_class(ui, &window, "OmniboxViewViews").ok().and_then(|bar| text(&bar)).and_then(|v| whole(&v)) else { return Ok(None) };
        // SAFETY: as above.
        let title = of_class(ui, &window, "BrowserRootView").and_then(|v| unsafe { v.CurrentName() }).map(|n| without_browser(&n.to_string())).unwrap_or_default();
        Ok(Some((url, title)))
    }

    /// The folders open in the Explorer: the window each is in, its tab's own window, its path. On a thread of its own: the
    /// Explorer's objects answer only a thread with an apartment, UI Automation wants one without (2026-12-25: none was found).
    fn folders() -> Win<Vec<(isize, isize, String)>> {
        std::thread::spawn(|| {
            // SAFETY: for this thread; let go below, after every object is.
            let ready = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            let found = read_folders();
            if ready {
                // SAFETY: pairs with the call above.
                unsafe { CoUninitialize() };
            }
            found
        })
        .join()
        .unwrap_or_else(|_| Ok(Vec::new()))
    }

    fn read_folders() -> Win<Vec<(isize, isize, String)>> {
        // SAFETY: COM is ready on this thread; every object is counted, every result checked, the list of the folder's parts is
        // given back.
        unsafe {
            let open: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let mut out = Vec::new();
            for i in 0..open.Count()? {
                let one = || -> Win<Option<(isize, isize, String)>> {
                    let browser: IShellBrowser = open.Item(&VARIANT::from(i))?.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
                    let tab = browser.GetWindow()?;
                    let list = browser.QueryActiveShellView()?.cast::<IFolderView>()?.GetFolder::<IPersistFolder2>()?.GetCurFolder()?;
                    let mut path = [0u16; 260];
                    let real = SHGetPathFromIDListW(list, &mut path).as_bool();
                    CoTaskMemFree(Some(list.cast()));
                    let n = path.iter().position(|c| *c == 0).unwrap_or(path.len());
                    let window = GetAncestor(tab, GA_ROOT);
                    Ok((real && n > 0).then(|| (window.0 as isize, tab.0 as isize, String::from_utf16_lossy(&path[..n]))))
                };
                // a window that shows no folder ("This PC", an old control panel) has no path
                match one() {
                    Ok(found) => out.extend(found),
                    Err(e) => {
                        #[cfg(test)]
                        println!("{e:?}");
                        log::debug!("a window of the Explorer: {e}");
                    }
                }
            }
            Ok(out)
        }
    }

    #[cfg(test)]
    pub fn seen_folders() -> Vec<(isize, isize, String)> {
        folders().unwrap()
    }

    #[cfg(test)]
    pub fn front_tab(window: isize) -> Option<isize> {
        tab_in_front(window)
    }

    /// The tab of an Explorer's window that is in front: the first of its kind inside it.
    fn tab_in_front(window: isize) -> Option<isize> {
        // SAFETY: a plain query.
        unsafe { FindWindowExW(Some(HWND(window as *mut _)), None, w!("ShellTabWindowClass"), PCWSTR::null()) }.ok().map(|h| h.0 as isize)
    }

    /// A program from the Store opens by its name in the system, not by its file.
    fn store_name(id: isize) -> Option<String> {
        let mut pid = 0;
        // SAFETY: plain queries; the handle is closed, the buffer's length goes with it.
        unsafe {
            GetWindowThreadProcessId(HWND(id as *mut _), Some(&mut pid));
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut name = [0u16; 256];
            let mut n = name.len() as u32;
            let done = GetApplicationUserModelId(process, &mut n, Some(PWSTR(name.as_mut_ptr())));
            let _ = CloseHandle(process);
            (done.0 == 0 && n > 1).then(|| String::from_utf16_lossy(&name[..n as usize - 1]))
        }
    }

    pub fn here() -> Result<Place, Not> {
        // SAFETY: a plain query.
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        of(&wins::everything().into_iter().find(|w| w.id == front).ok_or(Not::Nowhere)?)
    }

    /// The place a window shows.
    pub fn of(win: &wins::Win) -> Result<Place, Not> {
        if std::env::current_exe().is_ok_and(|e| e.to_string_lossy().eq_ignore_ascii_case(&win.path)) {
            return Err(Not::Ourselves);
        }
        com();
        if is_browser(&win.path) {
            let from = Instant::now();
            while let Ok(ui) = automation() {
                match page(&ui, win.id, &win.path) {
                    Ok(Some((url, title))) => return Ok(Place::Page { url, title, browser: win.path.clone() }),
                    // Chromium's bar is there at once: a page without an address is one of its own
                    _ if CHROMIUM.contains(&stem(&win.path).as_str()) && from.elapsed() > ANSWERS_WITHIN / 3 || from.elapsed() > ANSWERS_WITHIN => break,
                    _ => std::thread::sleep(Duration::from_millis(60)),
                }
            }
        }
        if stem(&win.path) == "explorer" {
            let front = tab_in_front(win.id);
            let open: Vec<_> = folders().unwrap_or_default().into_iter().filter(|(w, ..)| *w == win.id).collect();
            let one = open.iter().find(|(_, tab, _)| Some(*tab) == front).or(open.first().filter(|_| front.is_none()));
            if let Some((_, _, path)) = one {
                return Ok(Place::Folder(path.clone()));
            }
        }
        let name = super::super::apps::friendly_name(&win.path).unwrap_or_else(|| super::super::profile::app_stem(&win.exe).to_string());
        let store = win.path.to_lowercase().contains("\\windowsapps\\") || win.path.to_lowercase().contains("\\systemapps\\");
        let target = store.then(|| store_name(win.id)).flatten().map_or_else(|| win.path.clone(), |n| format!("shell:AppsFolder\\{n}"));
        Ok(Place::Program { target, path: win.path.clone(), name })
    }

    pub fn back(target: &str, title: &str, browser: &str) -> bool {
        com();
        let found = find(target, title, browser);
        found.is_some_and(wins::to_front)
    }

    /// The window that shows it, its tab turned to.
    pub fn find(target: &str, title: &str, browser: &str) -> Option<isize> {
        let open = wins::list();
        if target.starts_with("http://") || target.starts_with("https://") {
            let ui = automation().ok()?;
            let mut open: Vec<_> = open.into_iter().filter(|w| is_browser(&w.path)).collect();
            open.sort_by_key(|w| !w.path.eq_ignore_ascii_case(browser));
            let shown = |w: &wins::Win| page(&ui, w.id, &w.path).ok().flatten().is_some_and(|(url, _)| same_page(&url, target));
            return open.iter().find(|w| shown(w)).or_else(|| open.iter().find(|w| turn(&ui, w.id, title, || shown(w)).unwrap_or(false))).map(|w| w.id);
        }
        if let Some(app) = target.strip_prefix("shell:AppsFolder\\") {
            return open.iter().find(|w| store_name(w.id).is_some_and(|n| n.eq_ignore_ascii_case(app))).map(|w| w.id);
        }
        if std::path::Path::new(target).is_dir() {
            let same = |a: &str| a.trim_end_matches('\\').eq_ignore_ascii_case(target.trim_end_matches('\\'));
            let there: Vec<_> = folders().ok()?.into_iter().filter(|(.., path)| same(path)).collect();
            if let Some((window, ..)) = there.iter().find(|(window, tab, _)| tab_in_front(*window).is_none_or(|t| t == *tab)) {
                return Some(*window);
            }
            // in a tab behind another
            let name = target.trim_end_matches('\\').rsplit('\\').next().unwrap_or(target);
            let ui = automation().ok()?;
            return there.iter().find(|(window, tab, _)| turn(&ui, *window, name, || tab_in_front(*window) == Some(*tab)).unwrap_or(false)).map(|(window, ..)| *window);
        }
        open.iter().find(|w| w.path.eq_ignore_ascii_case(target.trim_matches('"'))).map(|w| w.id)
    }

    /// Turns to a tab on a thread of its own: the system may wait two seconds for the browser to confirm it, while the page is
    /// there in 30 to 140 ms (both measured on 2026-12-25).
    fn select(tab: &IUIAutomationElement) -> bool {
        let Ok(tab) = AgileReference::new(tab) else { return false };
        std::thread::Builder::new()
            .name("tab".into())
            .spawn(move || {
                com();
                // SAFETY: a call on a counted object; one that is gone only fails.
                let _ = tab.resolve().and_then(|t| unsafe { t.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)?.Select() });
            })
            .is_ok()
    }

    /// Goes through a window's tabs that may be `title` until `right` says so; when none is, the one he left is shown again.
    fn turn(ui: &IUIAutomation, id: isize, title: &str, right: impl Fn() -> bool) -> Win<bool> {
        // SAFETY: calls on counted objects; an element that is gone only fails.
        unsafe {
            let tabs = all_of(ui, &ui.ElementFromHandle(HWND(id as *mut _))?, UIA_TabItemControlTypeId.0)?;
            let of = |t: &IUIAutomationElement| t.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId);
            let on = tabs.iter().find(|t| of(t).and_then(|p| p.CurrentIsSelected()).is_ok_and(|b| b.as_bool()));
            let mut left = false;
            for t in tabs.iter().filter(|t| t.CurrentName().is_ok_and(|n| names(&n.to_string(), title))) {
                if !select(t) {
                    continue;
                }
                left = true;
                let from = Instant::now();
                while from.elapsed() < TURNS_WITHIN {
                    if right() {
                        return Ok(true);
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
            }
            if left && let Some(on) = on {
                select(on);
                // whoever asks next finds him where he was
                std::thread::sleep(Duration::from_millis(150));
            }
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bars_words_become_an_address() {
        for (shown, url) in [
            ("https://example.com/a", Some("https://example.com/a")),
            ("example.com/a b?q=1", Some("https://example.com/a%20b?q=1")),
            ("127.0.0.1:8123/map", Some("http://127.0.0.1:8123/map")),
            ("localhost:8123", Some("http://localhost:8123")),
            ("homeassistant.local:8123/lovelace", Some("http://homeassistant.local:8123/lovelace")),
            ("about:newtab", None),
            ("chrome://settings", None),
            ("file:///C:/a.html", None),
            ("weather tomorrow", None),
            ("weather", None),
            ("", None),
        ] {
            assert_eq!(whole(shown).as_deref(), url, "{shown}");
        }
    }

    #[test]
    fn one_page_is_the_same_however_it_is_written() {
        assert!(same_page("https://www.example.com/a/", "http://Example.com/a#part"));
        assert!(!same_page("https://example.com/A", "https://example.com/a"), "a server may tell them apart");
        assert!(!same_page("https://example.com/w?v=1", "https://example.com/w?v=2"));
        assert!(!same_page("https://app.example.com/#/bills", "https://app.example.com/#/map"), "pages of one web program");
        assert!(same_page("https://mail.example.com/u/0/#inbox", "https://mail.example.com/u/0/"));
    }

    #[test]
    fn a_tab_is_known_with_what_the_browser_adds() {
        assert!(names("Page map - Test — Użycie pamięci — 18,5 MB", "Page map - Test"));
        assert!(names("(4) Inbox", "(2) Inbox"));
        assert!(!names("Page film", "Page map") && !names("Anything", ""));
        assert_eq!(without_browser("Page film - Test — Microsoft Edge"), "Page film - Test");
        assert_eq!(without_browser("Invoices - Drive - Google Chrome"), "Invoices - Drive");
    }

    #[test]
    fn a_key_says_which_page_it_is() {
        let label = |title: &str, url: &str| Place::Page { url: url.into(), title: title.into(), browser: String::new() }.label();
        assert_eq!(label("Invoices 2026 - Google Drive", "https://drive.google.com/x"), "Invoices 2026");
        assert_eq!(label("(12) Inbox | Mail", "https://mail.example.com"), "Inbox");
        assert_eq!(label("Home / X", "https://x.com"), "Home / X");
        assert_eq!(label("Home - BBC", "https://www.bbc.co.uk/"), "Bbc");
        assert_eq!(label("", "https://docs.python.org/3/"), "Python");
        assert_eq!(label("A very long title of a page that never ends", "https://a.com"), "A very long title of a");
        assert_eq!(Place::Folder("C:\\Users\\A\\Zdjęcia z gór\\".into()).label(), "Zdjęcia z gór");
        assert_eq!(Place::Folder("D:\\".into()).label(), "D:");
    }

    #[test]
    fn only_a_browser_is_started_with_an_address() {
        let ask = |browser: &str, target: &str| open_in(&json!({"browser": browser, "target": target}));
        assert!(!ask(r"C:\Windows\System32\cmd.exe", "https://example.com"));
        assert!(!ask(r"C:\nowhere\firefox.exe", "https://example.com"));
        assert!(!ask("", "https://example.com") && !ask(r"C:\nowhere\firefox.exe", "calc"));
    }

    #[test]
    fn every_place_has_an_icon_there_is() {
        for url in [
            "https://mail.google.com",
            "https://www.google.com/maps/@1",
            "https://calendar.google.com",
            "https://www.youtube.com/watch",
            "https://open.spotify.com",
            "https://docs.google.com",
            "https://a.com",
        ] {
            let icon = Place::Page { url: url.into(), title: String::new(), browser: String::new() }.icon();
            assert!(super::super::render::icon_svg(icon).is_some(), "{icon}");
            assert_eq!(icon == "globe", url == "https://a.com", "{url}");
        }
        assert!(["folder", "app-window"].iter().all(|i| super::super::render::icon_svg(i).is_some()));
    }

    /// The real programs, copies with data of their own on a desktop nobody sees, so nothing comes up on the screen. Three pages
    /// are read, left, and come back to; a page nobody has open is not found and the tab he was on stays.
    /// `HUBDECK_BROWSER=<exe> HUBDECK_BROWSER_ARGS=<args> HUBDECK_PAGES=<http://127.0.0.1:port> cargo test -p hubdeck real_browser -- --ignored --nocapture`
    /// (three pages there: film, map and bills `.html`, titled "Page film - Test" and so on).
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn real_browser() {
        use std::time::{Duration, Instant};
        let var = |k: &str| std::env::var(k).unwrap();
        let (exe, pages) = (var("HUBDECK_BROWSER"), var("HUBDECK_PAGES"));
        let _hidden = unseen::Unseen::start(&format!("\"{exe}\" {} {pages}/film.html {pages}/map.html {pages}/bills.html", var("HUBDECK_BROWSER_ARGS")));
        let from = Instant::now();
        let win = loop {
            assert!(from.elapsed() < Duration::from_secs(25), "no window came");
            std::thread::sleep(Duration::from_millis(200));
            if let Some(w) = super::super::wins::list().into_iter().find(|w| w.title.contains("Test")) {
                break w;
            }
        };
        std::thread::sleep(Duration::from_secs(2));
        let read = || {
            let from = Instant::now();
            let p = platform::of(&win).unwrap();
            println!("read in {:?}: {p:?} -> {:?}", from.elapsed(), p.label());
            p
        };
        let Place::Page { url, title, browser } = read() else { panic!("not a page") };
        assert!(url.ends_with("/film.html") && title == "Page film - Test", "{url} {title}");
        let go = |page: &str, name: &str| {
            let from = Instant::now();
            let found = platform::find(&format!("{pages}/{page}.html"), name, &browser);
            println!("{page}: {found:?} in {:?}", from.elapsed());
            found == Some(win.id)
        };
        let on = |page: &str| matches!(read(), Place::Page { url, .. } if url.ends_with(&format!("/{page}.html")));
        assert!(go("film", "Page film - Test") && on("film"), "in front already");
        assert!(go("map", "Page map - Test") && on("map"));
        assert!(go("bills", "Page bills - Test") && on("bills"));
        assert!(go("film", "(2) Page film - Test") && on("film"));
        assert!(!go("nowhere", "Page map - Test") && on("film"), "a tab of the same name is another page: he stays where he was");
    }

    /// A folder in an Explorer's window that is never shown (made by the system's own object for it), read and found again.
    /// `cargo test -p hubdeck real_folder -- --ignored`
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn real_folder() {
        let dir = std::env::temp_dir().join("hubdeck place żółw");
        std::fs::create_dir_all(&dir).unwrap();
        let script = format!(
            "$w=[activator]::CreateInstance([type]::GetTypeFromCLSID('c08afd90-f2a1-11d1-8455-00a0c91f3880'));$w.Navigate2('{}');[Console]::Out.WriteLine('up');[void][Console]::In.ReadLine();$w.Quit()",
            dir.display()
        );
        let mut shell =
            std::process::Command::new("powershell.exe").args(["-NoProfile", "-Command", &script]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut said = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(shell.stdout.as_mut().unwrap()), &mut said).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let found = platform::seen_folders();
        use std::io::Write;
        let _ = shell.stdin.take().unwrap().write_all(b"\n");
        let _ = shell.wait();
        let _ = std::fs::remove_dir(&dir);
        let own = found.iter().find(|(.., p)| p.to_lowercase() == dir.to_string_lossy().to_lowercase());
        // the paths of the person's own windows are theirs: only how many
        let tabs = found.iter().filter_map(|(w, tab, _)| Some((platform::front_tab(*w)?, *tab, *w))).collect::<Vec<_>>();
        let whole = tabs.iter().filter(|(front, ..)| tabs.iter().any(|(_, tab, _)| tab == front)).count();
        println!("{} folders are open, {} in windows with tabs, the front tab known in {whole}", found.len(), tabs.len());
        assert!(own.is_some_and(|(window, tab, _)| *window != 0 && platform::front_tab(*window).is_none_or(|t| t == *tab)), "not among them");
    }
}

/// Real programs for the tests, on a desktop nobody sees: nothing comes up on the screen, and all of it ends with the test.
#[cfg(all(test, windows))]
pub mod unseen {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop};
    use windows::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateProcessW, PROCESS_INFORMATION, ResumeThread, STARTUPINFOW};
    use windows::core::{PCWSTR, PWSTR};

    pub struct Unseen {
        job: HANDLE,
        desk: Vec<u16>,
    }

    impl Unseen {
        /// This thread sees the windows of that desktop from now on, and no others.
        pub fn new() -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let desk: Vec<u16> = format!("hubdeck-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)).encode_utf16().chain([0]).collect();
            // SAFETY: every buffer outlives its call.
            unsafe {
                let desktop = CreateDesktopW(PCWSTR(desk.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), 0x01FF, None).unwrap();
                let job = CreateJobObjectW(None, None).unwrap();
                let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32).unwrap();
                SetThreadDesktop(desktop).unwrap();
                Self { job, desk }
            }
        }

        pub fn start(line: &str) -> Self {
            let mut here = Self::new();
            here.run(line);
            here
        }

        pub fn run(&mut self, line: &str) {
            let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
            // SAFETY: every buffer outlives its call; the handles are closed, the program lives on in the job.
            unsafe {
                let start = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(self.desk.as_mut_ptr()), ..Default::default() };
                let mut process = PROCESS_INFORMATION::default();
                CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, CREATE_SUSPENDED | CREATE_NO_WINDOW, None, None, &start, &mut process).unwrap();
                AssignProcessToJobObject(self.job, process.hProcess).unwrap();
                ResumeThread(process.hThread);
                let _ = (CloseHandle(process.hThread), CloseHandle(process.hProcess));
            }
        }
    }

    impl Drop for Unseen {
        fn drop(&mut self) {
            // SAFETY: its own handle; the programs in it end with it.
            let _ = unsafe { CloseHandle(self.job) };
        }
    }
}
