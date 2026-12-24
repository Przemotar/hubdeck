//! What is installed on this PC, for the "Open app" picker, "Open game" and the games presets:
//! apps from the Start menu (shortcuts of the user and of all users) and Microsoft Store apps (on
//! macOS the Applications folders), and
//! games from Steam, Epic and GOG Galaxy with their launch links. Scanned on demand on a blocking
//! thread and cached in `<app data>/installed.json` (Refresh scans again). Game covers are read
//! from the launcher's own local cache on this PC: never bundled, never put into shared profiles.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    /// What to open: a program path, a `shell:AppsFolder\...` id or a launcher link
    /// (`steam://rungameid/...`).
    pub target: String,
    /// The program whose icon to show (empty when unknown).
    #[serde(default)]
    pub exe: String,
    /// `startMenu`, `store`, `steam`, `epic`, `gog`.
    pub source: String,
    /// A cover picture in the launcher's cache on this PC (games).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// A PNG logo of a Microsoft Store app (they have no .exe icon).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub logo: String,
    /// Small icon as a data URI (filled when listing, not stored).
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The game's install folder (Steam, Epic): the program that runs is often not `exe` (a
    /// launcher starts it), so a running game is matched by the folder it runs from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dir: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub apps: Vec<Item>,
    pub games: Vec<Item>,
    /// [`CACHE_VERSION`] when written; an older cache is scanned again.
    #[serde(default)]
    pub version: u32,
}

/// 2: games carry their install folder (`Item::dir`). 3: macOS lists its Applications folders.
const CACHE_VERSION: u32 = 3;

static FILE: OnceLock<PathBuf> = OnceLock::new();

fn cached() -> Option<Installed> {
    FILE.get().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<Installed>(&b).ok()).filter(|c| c.version >= CACHE_VERSION)
}

pub fn init(data_dir: &Path) {
    let _ = FILE.set(data_dir.join("installed.json"));
}

/// The cached list with each item's icon, for the window's lists. Blocking: call it from a
/// blocking thread. Reading icons is slow and, on a Mac, heavy (every size up to 1024 px), so
/// nothing else asks for them (2026-10-14: icons of every app at start took gigabytes).
pub fn list_with_icons(refresh: bool) -> Installed {
    let mut found = list(refresh);
    for item in found.apps.iter_mut().chain(found.games.iter_mut()) {
        item.icon = super::apps::icon(&item.exe).or_else(|| png_icon(&item.logo));
    }
    found
}

/// The cached list, or a fresh scan when there is none or `refresh` is set; no icons. Blocking:
/// call it from a blocking thread. One scan at a time: at the first start four askers scanned side
/// by side and the first deck took 15 s (2026-12-21); who comes during a scan takes its result.
pub fn list(refresh: bool) -> Installed {
    static SCANNING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if !refresh && let Some(c) = cached() {
        return c;
    }
    let _one = SCANNING.lock().unwrap_or_else(|e| e.into_inner());
    if !refresh && let Some(c) = cached() {
        return c;
    }
    let fresh = scan();
    if let Some(f) = FILE.get()
        && let Ok(json) = serde_json::to_vec_pretty(&fresh)
        && let Err(e) = super::profile::write_atomic(f, &json)
    {
        log::warn!("installed.json: {e}");
    }
    fresh
}

/// The first start: scan while the person reads the first screen, so the tour's deck has the list
/// ready. Nothing when there is a list already.
pub fn scan_ahead() {
    if cached().is_none() {
        std::thread::spawn(|| list(false));
    }
}

/// Just the games: from the cache when there is one, else a quick scan of the launchers (no apps).
pub fn games() -> Vec<Item> {
    cached().map(|c| c.games).unwrap_or_else(|| {
        let mut games = steam_games();
        games.extend(epic_games());
        games.extend(gog_games());
        games.sort_by_key(|g| g.name.to_lowercase());
        games
    })
}

/// The installed app or game called `name` (its name, "Visual Studio Code", or its program,
/// "Code.exe" / "code"); else one whose name holds it as a word ("Terminal" -> "Windows Terminal").
/// Keys the assistant sketched name apps and games so (session 6).
pub fn item_named(name: &str) -> Option<Item> {
    let n = name.trim().to_lowercase();
    if n.is_empty() {
        return None;
    }
    let stem = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_lowercase().trim_end_matches(".exe").to_string();
    let items = cached_items();
    let exact = items.iter().find(|i| i.name.to_lowercase() == n || (!i.exe.is_empty() && stem(&i.exe) == n.trim_end_matches(".exe")));
    exact.or_else(|| items.iter().find(|i| i.name.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == n))).cloned()
}

/// What to open for an installed app or game called `name`.
pub fn target_named(name: &str) -> Option<String> {
    item_named(name).map(|i| i.target)
}

/// Installed apps and games from the cache (no icons filled, so it is quick); empty before a scan.
pub fn cached_items() -> Vec<Item> {
    cached().map(|c| c.apps.into_iter().chain(c.games).collect()).unwrap_or_default()
}

/// A small data URI of a picture (a Store logo, a game cover), like `apps::icon` gives for programs.
pub(crate) fn png_icon(path: &str) -> Option<String> {
    use base64::Engine as _;
    if path.is_empty() {
        return None;
    }
    let img = image::open(path).ok()?.resize(32, 32, image::imageops::FilterType::Triangle);
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(out.into_inner())))
}

/// The best file of a Store app's logo: `Assets\X.png` exists as `X.targetsize-48.png`,
/// `X.scale-200.png`... (high-contrast and light-theme variants are skipped).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn store_logo(dir: &Path, logo: &str) -> Option<String> {
    let logo = Path::new(logo);
    let folder = dir.join(logo.parent().unwrap_or(Path::new("")));
    let stem = logo.file_stem()?.to_string_lossy().to_lowercase();
    let exact = dir.join(logo);
    let score = |name: &str| -> Option<u32> {
        let n = name.to_lowercase();
        let rest = n.strip_prefix(&format!("{stem}."))?.strip_suffix(".png")?;
        if rest.contains("contrast") || rest.contains("light") {
            return None;
        }
        let num = |key: &str| rest.split(key).nth(1).and_then(|t| t.split(|c: char| !c.is_ascii_digit()).next()).and_then(|d| d.parse::<u32>().ok());
        Some(match (num("targetsize-"), num("scale-")) {
            (Some(t), _) => t.min(256) * 2 + u32::from(rest.contains("unplated")),
            (None, Some(sc)) => sc * 44 / 100,
            _ => 1,
        })
    };
    let best = std::fs::read_dir(&folder).ok()?.flatten().filter_map(|e| Some((score(&e.file_name().to_string_lossy())?, e.path()))).max_by_key(|(sc, _)| *sc).map(|(_, p)| p);
    best.or_else(|| exact.is_file().then_some(exact)).map(|p| p.to_string_lossy().to_string())
}

/// The key picture for an item: its local cover (marked so shared profiles leave it out), else
/// the program's icon.
pub fn picture(item: &Item) -> Result<String, String> {
    // the same app's picture is made once per run: the tour rebuilds its deck at every click and
    // reading an app's icon from its bundle is slow (owner: the looks switched very slowly)
    static MADE: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> = std::sync::Mutex::new(None);
    let key = format!("{}|{}|{}|{}", item.target, item.exe, item.logo, item.cover.as_deref().unwrap_or_default());
    if let Some(name) = MADE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&key)).cloned() {
        return Ok(name);
    }
    let made = picture_uncached(item)?;
    MADE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(key, made.clone());
    Ok(made)
}

fn picture_uncached(item: &Item) -> Result<String, String> {
    if let Some(cover) = item.cover.as_deref().filter(|c| Path::new(c).is_file()) {
        let name = super::images::import(Path::new(cover))?;
        super::images::mark_local_only(&name);
        return Ok(name);
    }
    if !item.logo.is_empty() && Path::new(&item.logo).is_file() {
        return super::images::import(Path::new(&item.logo));
    }
    // a Store app's logo sits in its version's folder, gone after it updates (Spotify 1.304 ->
    // 1.305, 2026-10-19: its key had a plain window icon); the program seen in front has the icon
    if item.exe.is_empty()
        && let Some(path) = super::apps::seen_named(&item.name)
    {
        return super::appicon::png(&path).and_then(|png| super::images::import_bytes(&png, "png"));
    }
    if item.exe.is_empty() {
        return Err("no picture for this one".into());
    }
    super::appicon::png(&item.exe).and_then(|png| super::images::import_bytes(&png, "png"))
}

fn scan() -> Installed {
    let started = std::time::Instant::now();
    // side by side: each waits for the disk most of its time
    let (mut apps, store) = std::thread::scope(|s| {
        let store = s.spawn(platform::store_apps);
        (platform::start_menu_apps(), store.join().unwrap_or_default())
    });
    apps.extend(store);
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    let mut games = steam_games();
    games.extend(epic_games());
    games.extend(gog_games());
    games.sort_by_key(|g| g.name.to_lowercase());
    log::info!("installed: {} apps, {} games in {} ms", apps.len(), games.len(), started.elapsed().as_millis());
    Installed { apps, games, version: CACHE_VERSION }
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

// ---- Steam ----

/// `"key"  "value"` pairs of a Valve KeyValues text file (nesting ignored: enough for the keys we read).
pub fn vdf_values(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('"').collect();
            // `\t"key"\t\t"value"` splits into ["\t", key, "\t\t", value, ""]
            (parts.len() >= 5).then(|| (parts[1].to_string(), parts[3].replace("\\\\", "\\")))
        })
        .collect()
}

/// Steam's own tools that are not games.
fn steam_tool(name: &str, appid: &str) -> bool {
    let n = name.to_lowercase();
    appid == "228980" || ["steamworks", "redistributable", "proton", "steam linux runtime", "dedicated server", "sdk"].iter().any(|w| n.contains(w))
}

fn steam_root() -> Option<PathBuf> {
    [env_path("ProgramFiles(x86)").map(|p| p.join("Steam")), env_path("ProgramFiles").map(|p| p.join("Steam")), env_path("HOME").map(|h| h.join("Library/Application Support/Steam"))]
        .into_iter()
        .flatten()
        .find(|p| p.join("steamapps").is_dir())
}

/// A cover from Steam's local library cache (newer and older layouts).
fn steam_cover(root: &Path, appid: &str) -> Option<String> {
    let cache = root.join("appcache").join("librarycache");
    let dir = cache.join(appid);
    // newer Steam keeps the pictures in hashed subfolders of the game's folder
    let mut folders = vec![dir.clone()];
    folders.extend(std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    let names = ["library_600x900.jpg", "library_capsule.jpg", "header.jpg", "library_header.jpg"];
    names
        .iter()
        .flat_map(|n| folders.iter().map(move |f| f.join(n)))
        .chain([cache.join(format!("{appid}_library_600x900.jpg")), cache.join(format!("{appid}_header.jpg"))])
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
}

fn steam_games() -> Vec<Item> {
    let Some(root) = steam_root() else { return Vec::new() };
    let folders = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let mut libraries: Vec<PathBuf> = vdf_values(&folders).into_iter().filter(|(k, _)| k == "path").map(|(_, v)| PathBuf::from(v)).collect();
    if libraries.is_empty() {
        libraries.push(root.clone());
    }
    let mut out = Vec::new();
    for lib in libraries {
        let Ok(entries) = std::fs::read_dir(lib.join("steamapps")) else { continue };
        for e in entries.flatten() {
            let file = e.file_name().to_string_lossy().to_string();
            if !(file.starts_with("appmanifest_") && file.ends_with(".acf")) {
                continue;
            }
            let values = vdf_values(&std::fs::read_to_string(e.path()).unwrap_or_default());
            let get = |k: &str| values.iter().find(|(key, _)| key.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()).unwrap_or_default();
            let (appid, name) = (get("appid"), get("name"));
            if appid.is_empty() || name.is_empty() || steam_tool(&name, &appid) {
                continue;
            }
            let dir = match get("installdir") {
                d if d.is_empty() => String::new(),
                d => lib.join("steamapps").join("common").join(d).to_string_lossy().to_string(),
            };
            out.push(Item { name, target: format!("steam://rungameid/{appid}"), exe: String::new(), source: "steam".into(), cover: steam_cover(&root, &appid), logo: String::new(), icon: None, dir });
        }
    }
    out
}

// ---- Epic ----

fn epic_games() -> Vec<Item> {
    let Some(dir) = env_path("ProgramData").map(|p| p.join(r"Epic\EpicGamesLauncher\Data\Manifests")) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| serde_json::from_slice::<serde_json::Value>(&std::fs::read(e.path()).ok()?).ok())
        .filter(|m| m["bIsApplication"] != false && !m["AppCategories"].as_array().is_some_and(|c| c.iter().any(|x| x == "plugins" || x == "engines")))
        .filter_map(|m| {
            let s = |k: &str| m[k].as_str().unwrap_or("").to_string();
            let (ns, item, app) = (s("CatalogNamespace"), s("CatalogItemId"), s("AppName"));
            (!s("DisplayName").is_empty() && !app.is_empty()).then(|| Item {
                name: s("DisplayName"),
                target: format!("com.epicgames.launcher://apps/{ns}%3A{item}%3A{app}?action=launch&silent=true"),
                exe: Path::new(&s("InstallLocation")).join(s("LaunchExecutable")).to_string_lossy().to_string(),
                source: "epic".into(),
                cover: None,
                logo: String::new(),
                icon: None,
                dir: s("InstallLocation"),
            })
        })
        .collect()
}

// ---- GOG Galaxy ----

fn gog_games() -> Vec<Item> {
    let Some(dir) = env_path("ProgramFiles(x86)").map(|p| p.join(r"GOG Galaxy\Games")) else { return Vec::new() };
    let Ok(games) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for g in games.flatten() {
        let Ok(files) = std::fs::read_dir(g.path()) else { continue };
        for f in files.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            if !(name.starts_with("goggame-") && name.ends_with(".info")) {
                continue;
            }
            let Some(info) = std::fs::read(f.path()).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { continue };
            let task = info["playTasks"].as_array().and_then(|t| t.iter().find(|x| x["isPrimary"] == true).or(t.first())).cloned().unwrap_or_default();
            let exe = g.path().join(task["path"].as_str().unwrap_or("")).to_string_lossy().to_string();
            if let Some(title) = info["name"].as_str()
                && Path::new(&exe).is_file()
            {
                out.push(Item { name: title.into(), target: exe.clone(), exe, source: "gog".into(), cover: None, logo: String::new(), icon: None, dir: String::new() });
            }
        }
    }
    out
}

#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    use windows::Management::Deployment::PackageManager;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, STGM_READ};
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, ShellLink,
    };
    use windows::core::{HSTRING, Interface};

    use super::Item;

    /// Program a `.lnk` points at.
    fn link_target(link: &Path) -> Option<String> {
        // SAFETY: COM on this thread; the buffer outlives GetPath.
        unsafe {
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            let file: IPersistFile = shell.cast().ok()?;
            file.Load(&HSTRING::from(link.as_os_str()), STGM_READ).ok()?;
            let mut buf = [0u16; 520];
            shell.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
            let n = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            Some(String::from_utf16_lossy(&buf[..n]))
        }
    }

    fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>, depth: u8) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() && depth < 4 {
                walk(&p, out, depth + 1);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                out.push(p);
            }
        }
    }

    /// Programs in the Start menu (this user's and everyone's), not uninstallers or help files.
    pub fn start_menu_apps() -> Vec<Item> {
        // SAFETY: COM for the shell link objects on this (blocking) thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let mut links = Vec::new();
        for root in [
            std::env::var_os("ProgramData").map(|p| Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs")),
            std::env::var_os("APPDATA").map(|p| Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs")),
        ]
        .into_iter()
        .flatten()
        {
            walk(&root, &mut links, 0);
        }
        links
            .into_iter()
            .filter_map(|link| {
                let name = link.file_stem()?.to_string_lossy().to_string();
                let target = link_target(&link)?;
                let lower = format!("{} {}", name.to_lowercase(), target.to_lowercase());
                // tools nobody puts on a key: uninstallers, readmes, "About Java", system tools
                let skip = [
                    "uninstall",
                    "unins0",
                    "readme",
                    "help",
                    "documentation",
                    "website",
                    "release notes",
                    "license",
                    "about ",
                    "check for updates",
                    "administrative tools",
                    "character map",
                    "odbc",
                    "recovery drive",
                    "debug",
                    "crash report",
                ]
                .iter()
                .any(|w| lower.contains(w));
                (target.to_lowercase().ends_with(".exe") && Path::new(&target).is_file() && !skip).then(|| Item {
                    name,
                    target: target.clone(),
                    exe: target,
                    source: "startMenu".into(),
                    cover: None,
                    logo: String::new(),
                    icon: None,
                    dir: String::new(),
                })
            })
            .collect()
    }

    /// Microsoft Store apps (they have no .exe to start): what the Start menu lists with an id that
    /// has a `!`, and the folder of each one's package. Read in this process: `Get-AppxPackage` and
    /// `Get-StartApps` in a PowerShell of their own took 9 s on a busy PC (2026-12-21).
    pub fn store_apps() -> Vec<Item> {
        let dirs = package_dirs().inspect_err(|e| log::warn!("installed: store packages: {e}")).unwrap_or_default();
        let list = start_entries().inspect_err(|e| log::warn!("installed: start menu ids: {e}")).unwrap_or_default();
        list.into_iter()
            .filter_map(|(id, name)| {
                let dir = dirs.get(&id.split_once('!')?.0.to_lowercase())?;
                let manifest = std::fs::read_to_string(dir.join("AppxManifest.xml")).unwrap_or_default();
                let logo = manifest
                    .split("Square44x44Logo=\"")
                    .nth(1)
                    .and_then(|t| t.split('"').next())
                    .or_else(|| manifest.split("<Logo>").nth(1).and_then(|t| t.split('<').next()))
                    .and_then(|l| super::store_logo(dir, l))
                    .unwrap_or_default();
                Some(Item { name, target: format!(r"shell:AppsFolder\{id}"), exe: String::new(), source: "store".into(), cover: None, logo, icon: None, dir: String::new() })
            })
            .collect()
    }

    /// Everything in the shell's Applications folder: (application id, name).
    fn start_entries() -> windows::core::Result<Vec<(String, String)>> {
        let mut out = Vec::new();
        // SAFETY: COM on this (blocking) thread; each name the shell allocates is freed after it is read.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let text = |item: &IShellItem, form: SIGDN| -> Option<String> {
                let p = item.GetDisplayName(form).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            };
            loop {
                let mut one = [None];
                let mut got = 0u32;
                if items.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                    break;
                }
                let Some(item) = one[0].take() else { break };
                if let (Some(id), Some(name)) = (text(&item, SIGDN_PARENTRELATIVEPARSING), text(&item, SIGDN_NORMALDISPLAY))
                    && id.contains('!')
                {
                    out.push((id, name));
                }
            }
        }
        Ok(out)
    }

    /// This user's packages: family name (lower case) -> the folder it is installed in.
    fn package_dirs() -> windows::core::Result<HashMap<String, PathBuf>> {
        let mut out = HashMap::new();
        for p in PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())? {
            let dir = p.InstalledPath().or_else(|_| p.InstalledLocation().and_then(|f| f.Path()));
            if let (Ok(family), Ok(dir)) = (p.Id().and_then(|i| i.FamilyName()), dir) {
                out.insert(family.to_string().to_lowercase(), PathBuf::from(dir.to_string()));
            }
        }
        Ok(out)
    }
}

/// macOS: the apps in the Applications folders (the system's, the user's, one folder deep for
/// suites like Adobe's), named as Finder names them; `target` and `exe` are the `.app` bundle.
#[cfg(target_os = "macos")]
mod platform {
    use std::path::{Path, PathBuf};

    use super::Item;

    fn add(dir: &Path, depth: u8, out: &mut Vec<Item>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            if name.starts_with('.') {
                continue;
            }
            match name.strip_suffix(".app") {
                Some(stem) => {
                    let path = p.to_string_lossy().into_owned();
                    out.push(Item { name: stem.to_string(), target: path.clone(), exe: path, source: "applications".into(), cover: None, logo: String::new(), icon: None, dir: String::new() });
                }
                None if p.is_dir() && depth > 0 => add(&p, depth - 1, out),
                None => {}
            }
        }
    }

    pub fn start_menu_apps() -> Vec<Item> {
        let mut dirs: Vec<PathBuf> = ["/Applications", "/System/Applications", "/System/Applications/Utilities", "/Applications/Utilities"].map(PathBuf::from).to_vec();
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join("Applications"));
        }
        let mut out = Vec::new();
        for d in dirs {
            add(&d, 1, &mut out);
        }
        out
    }

    pub fn store_apps() -> Vec<Item> {
        Vec::new()
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::path::PathBuf;

    use super::Item;

    /// The `applications` folders of this account, the system and Flatpak.
    fn dirs() -> Vec<PathBuf> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut dirs = Vec::new();
        if let Some(data) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(".local/share"))) {
            dirs.push(data.join("applications"));
        }
        let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        for dir in data_dirs.split(':').filter(|d| !d.is_empty()) {
            dirs.push(PathBuf::from(dir).join("applications"));
        }
        if let Some(home) = &home {
            dirs.push(home.join(".local/share/flatpak/exports/share/applications"));
        }
        dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
        dirs
    }

    pub fn start_menu_apps() -> Vec<Item> {
        let mut items = Vec::new();
        for dir in dirs() {
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                if let Some(item) = parse(&text) {
                    items.push(item);
                }
            }
        }
        items
    }

    /// Flatpak and the store are the same `.desktop` folders on Linux.
    pub fn store_apps() -> Vec<Item> {
        Vec::new()
    }

    fn parse(text: &str) -> Option<Item> {
        let mut name = None;
        let mut exec = None;
        let mut icon = None;
        let mut application = false;
        let mut hidden = false;
        let mut in_entry = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            if !in_entry {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "Name" if name.is_none() => name = Some(value.to_string()),
                "Exec" if exec.is_none() => exec = Some(value.to_string()),
                "Icon" if icon.is_none() => icon = Some(value.to_string()),
                "Type" => application = value == "Application",
                "NoDisplay" | "Hidden" | "Terminal" if value.eq_ignore_ascii_case("true") => hidden = true,
                _ => {}
            }
        }
        let (name, exec) = (name?, exec?);
        if !application || hidden || name.trim().is_empty() {
            return None;
        }
        let mut words = exec.split_whitespace();
        let program = words.next()?.to_string();
        // %U, %f and the like are placeholders the launcher fills in; they are not arguments
        let args: Vec<&str> = words.filter(|w| !w.starts_with('%')).collect();
        let target = if args.is_empty() { program.clone() } else { format!("{program} {}", args.join(" ")) };
        let exe = program.rsplit('/').next().unwrap_or(&program).to_string();
        Some(Item { name, target, exe, source: "startMenu".into(), cover: None, logo: icon.and_then(|i| super::super::appicon::path(&i)).unwrap_or_default(), icon: None, dir: String::new() })
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    pub fn start_menu_apps() -> Vec<super::Item> {
        Vec::new()
    }
    pub fn store_apps() -> Vec<super::Item> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's lists read every installed app's icon (on a Mac each comes in every size up to
    /// 1024 px). Run under `/usr/bin/time -l` and read the maximum resident set size:
    /// `cargo test -p hubdeck --release -- --ignored icons_of_every_app --nocapture`.
    #[test]
    #[ignore]
    fn icons_of_every_app() {
        let started = std::time::Instant::now();
        let found = list_with_icons(true);
        let with = found.apps.iter().chain(&found.games).filter(|i| i.icon.is_some()).count();
        println!("{} apps, {} games, {with} icons in {:.1} s", found.apps.len(), found.games.len(), started.elapsed().as_secs_f32());
        // HUBDECK_ICON_DIR=<dir>: also write the 128 px key icons of the first apps, to look at
        if let Ok(dir) = std::env::var("HUBDECK_ICON_DIR") {
            for item in found.apps.iter().filter(|i| !i.exe.is_empty()).take(12) {
                if let Ok(png) = super::super::appicon::png(&item.exe) {
                    let _ = std::fs::write(Path::new(&dir).join(format!("{}.png", item.name)), png);
                }
            }
        }
    }

    #[test]
    fn steam_files_are_read() {
        let folders = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n}\n";
        let v = vdf_values(folders);
        assert!(v.contains(&("path".into(), r"C:\Program Files (x86)\Steam".into())));
        let manifest = "\"AppState\"\n{\n\t\"appid\"\t\t\"1016920\"\n\t\"name\"\t\t\"Unrailed!\"\n}\n";
        let v = vdf_values(manifest);
        assert_eq!(v, [("appid".to_string(), "1016920".to_string()), ("name".to_string(), "Unrailed!".to_string())]);
        assert!(steam_tool("Steamworks Common Redistributables", "228980"));
        assert!(steam_tool("Proton Experimental", "1493710"));
        assert!(!steam_tool("Unrailed!", "1016920"));
    }

    // Microsoft Store apps: Windows only (their manifests use `\` paths)
    #[cfg(windows)]
    #[test]
    fn store_logo_picks_the_best_variant() {
        let dir = std::env::temp_dir().join(format!("hubdeck-logo-{}", std::process::id()));
        let assets = dir.join("Assets");
        std::fs::create_dir_all(&assets).unwrap();
        for f in ["AppList.scale-100.png", "AppList.targetsize-48.png", "AppList.targetsize-48_altform-unplated.png", "AppList.targetsize-256_contrast-black.png", "Other.png"] {
            std::fs::write(assets.join(f), b"png").unwrap();
        }
        let best = store_logo(&dir, r"Assets\AppList.png").unwrap();
        assert!(best.ends_with("AppList.targetsize-48_altform-unplated.png"), "{best}");
        assert_eq!(store_logo(&dir, r"Assets\Missing.png"), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// On a PC: `cargo test -p hubdeck installed_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn installed_live() {
        let found = scan();
        println!("{} apps, {} games", found.apps.len(), found.games.len());
        let store: Vec<&Item> = found.apps.iter().filter(|a| a.source == "store").collect();
        println!("store apps {}, with a logo {}", store.len(), store.iter().filter(|a| !a.logo.is_empty()).count());
        for g in found.games.iter().take(5) {
            println!("game {} -> {} cover {:?}", g.name, g.target, g.cover.is_some());
        }
        for a in found.apps.iter().take(5) {
            println!("app {} -> {}", a.name, a.target);
        }
    }
}
