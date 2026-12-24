//! The ready layouts a Stream Deck plugin brings (`Profiles` in its manifest, `.streamDeckProfile` files): the one for the
//! 15-key Stream Deck becomes a HubDeck profile, its pages as pages. Nothing of the plugin's is copied into HubDeck: the
//! file is read from the plugin the user installed (the first: Star Citizen's StarDeck, 2026-12-22).
//!
//! Such a plugin may turn the pages by itself (`switchToProfile`): it is told of a 15-key Stream Deck then, so the page
//! numbers it sends are the ones of this layout, and only the profile that was made of it, while it is on the deck, follows.

use std::collections::{BTreeMap, HashSet};
use std::io::Read as _;
use std::path::Path;
use std::sync::RwLock;

use serde_json::{Value, json};

use super::plugins;
use super::profile::{Binding, Look, Page, Profile, control_id};
use super::sdplugins;

/// Stream Deck's number for the 15-key model.
const FIFTEEN_KEYS: u64 = 0;
/// A layout has no more pages than one turns through.
const MOST_PAGES: usize = 20;

/// The plugins a profile was made of: they are told of the 15-key model.
static MADE: RwLock<Option<HashSet<String>>> = RwLock::new(None);

/// The profiles there are now, at the start and when one was made.
pub fn known<'a>(profiles: impl Iterator<Item = &'a Profile>) {
    let made = profiles.filter_map(|p| p.sd_layout.as_ref()?.split_once('|').map(|(plugin, _)| plugin.to_string())).collect();
    *MADE.write().unwrap_or_else(|e| e.into_inner()) = Some(made);
}

/// The model a plugin is told of: Stream Deck +, for its dials, or the one its layout is made for.
pub fn device_type(plugin: &str) -> u64 {
    if MADE.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|m| m.contains(plugin)) { FIFTEEN_KEYS } else { 7 }
}

/// The plugin's layout for 15 keys: its name without the folder (`StarDeck MK2`).
pub fn layout_of(manifest: &Value) -> Option<String> {
    let list = manifest.get("Profiles")?.as_array()?;
    list.iter().find(|p| p["DeviceType"].as_u64() == Some(FIFTEEN_KEYS)).and_then(|p| p["Name"].as_str()).map(str::to_string)
}

/// A page's folder in the file is named by its number in Elgato's letters: base 32 with 0-9 and A-W without U.
fn folder(uuid: &str) -> Option<String> {
    const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTVW";
    let mut n = uuid::Uuid::parse_str(uuid).ok()?.as_u128();
    // 128 bits and two noughts: 26 letters
    let last = LETTERS[((n & 7) << 2) as usize];
    n >>= 3;
    let mut out = vec![last];
    for _ in 0..25 {
        out.push(LETTERS[(n & 31) as usize]);
        n >>= 5;
    }
    out.reverse();
    Some(format!("{}Z", String::from_utf8(out).ok()?))
}

/// A `.streamDeckProfile`: its pages in order, each with its name and its manifest.
fn pages(bytes: &[u8]) -> Result<Vec<(String, Value)>, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("not a Stream Deck profile: {e}"))?;
    let mut read: BTreeMap<String, Value> = BTreeMap::new();
    let mut root = None;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().unwrap_or_default().replace('\\', "/");
        let parts: Vec<&str> = name.split('/').collect();
        if parts.last() != Some(&"manifest.json") || f.size() > 4_000_000 {
            continue;
        }
        let mut text = Vec::new();
        f.read_to_end(&mut text).map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_slice(sdplugins::without_bom(&text)).map_err(|e| format!("not a Stream Deck profile: {e}"))?;
        match parts.as_slice() {
            [_, "manifest.json"] => root = Some(v),
            [_, "Profiles", page, "manifest.json"] => drop(read.insert(page.to_uppercase(), v)),
            _ => {}
        }
    }
    let root = root.ok_or("not a Stream Deck profile: no manifest")?;
    let order = root["Pages"]["Pages"].as_array().ok_or("a Stream Deck profile of an older kind")?;
    Ok(order.iter().filter_map(|u| read.remove(&folder(u.as_str()?)?)).take(MOST_PAGES).map(|v| (v["Name"].as_str().unwrap_or("").trim().to_string(), v)).collect())
}

/// The profile of a layout: the plugin's own actions on their keys. What only Elgato's app does (a folder, its own hotkey) is left out.
fn profile(plugin: &str, name: &str, apps: Vec<String>, pages: &[(String, Value)], has: impl Fn(&str) -> bool) -> Option<Profile> {
    let mut p = Profile::new(name);
    for (i, (title, page)) in pages.iter().enumerate() {
        let id = (i > 0).then(|| format!("sd{i}"));
        if let Some(id) = &id {
            p.pages.push(Page { id: id.clone(), name: if title.is_empty() { format!("{}", i + 1) } else { title.clone() } });
        }
        let keys = page["Controllers"].as_array().into_iter().flatten().filter(|c| c["Type"] == "Keypad").filter_map(|c| c["Actions"].as_object()).flatten();
        for (at, a) in keys {
            let Some((x, y)) = at.split_once(',').and_then(|(x, y)| Some((x.parse::<usize>().ok()?, y.parse::<usize>().ok()?))).filter(|(x, y)| *x < 5 && *y < 3) else { continue };
            let Some(uuid) = a["UUID"].as_str().filter(|u| has(u)) else { continue };
            let title = a["States"][a["State"].as_u64().unwrap_or(0) as usize]["Title"].as_str().filter(|t| !t.trim().is_empty()).map(str::to_string);
            let params = if a["Settings"].is_object() { a["Settings"].clone() } else { json!({}) };
            let binding = Binding { action: format!("{plugin}/{uuid}"), params, look: Look { label: title, ..Look::default() }, accel: false, look_on: None, swap_turns: false };
            p.controls.insert(control_id(id.as_deref(), &format!("keys.{}", y * 5 + x)), binding);
        }
    }
    p.apps = apps;
    p.sd_layout = Some(format!("{plugin}|{name}"));
    (!p.controls.is_empty()).then_some(p)
}

/// A new profile of the layout a plugin brings; it comes up with the program the plugin is for.
pub fn make(plugin: &str) -> Result<Profile, String> {
    let (sd, dir) = plugins::sd_of(plugin).ok_or("no such plugin")?;
    let layout = sd.layout.as_deref().ok_or("this plugin brings no layout for 15 keys")?;
    let file = sdplugins::inside(&dir, &format!("{layout}.streamDeckProfile")).ok_or("the layout's file is not there")?;
    let bytes = std::fs::read(&file).map_err(|e| format!("the layout's file: {e}"))?;
    let name = Path::new(layout).file_name().and_then(|n| n.to_str()).unwrap_or(layout);
    profile(plugin, name, sd.monitors.clone(), &pages(&bytes)?, |uuid| sd.actions.iter().any(|a| a.uuid == uuid)).ok_or_else(|| "the layout has none of the plugin's own keys".into())
}

/// The page a plugin asks for (`switchToProfile`), when the profile on the deck is the one made of that layout.
pub fn page_asked(on: &Profile, plugin: &str, payload: &Value) -> Option<Option<String>> {
    let name = payload["profile"].as_str()?.rsplit('/').next()?;
    if on.sd_layout.as_deref() != Some(&format!("{plugin}|{name}")) {
        return None;
    }
    match payload["page"].as_u64().unwrap_or(0) as usize {
        0 => Some(None),
        n => on.pages.get(n - 1).map(|p| Some(p.id.clone())),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    const ONE: &str = "3c639036-75d0-31b4-e24f-9ff2fd45ac64";
    const TWO: &str = "fbcf72ed-653d-0f63-058a-43d7363411d3";

    fn file() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let page = |name: &str, actions: Value| json!({"Name": name, "Controllers": [{"Type": "Keypad", "Actions": actions}]});
        let own = |n: i32| json!({"UUID": "com.x.y.go", "Settings": {"n": n}, "State": 0, "States": [{"Title": "Go"}]});
        for (path, v) in [
            ("p.sdProfile/manifest.json".to_string(), json!({"Name": "X MK2", "Pages": {"Pages": [ONE, TWO, "00000000-0000-0000-0000-000000000001"]}})),
            // stored in another order than they are shown
            ("p.sdProfile/Profiles/WF7N5RB57K7M61CA8FBJCD0HQCZ/manifest.json".into(), page("Scan", json!({"4,2": own(2), "0,0": {"UUID": "com.elgato.streamdeck.profile.openchild"}}))),
            ("p.sdProfile/Profiles/7HHP0DJLQ0OR9OIFJWPFQHDCCGZ/manifest.json".into(), page("", json!({"1,0": own(1), "7,3": own(9)}))),
        ] {
            zip.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(v.to_string().as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_pages_folder_is_found_by_its_number() {
        assert_eq!(folder(ONE).as_deref(), Some("7HHP0DJLQ0OR9OIFJWPFQHDCCGZ"));
        assert_eq!(folder(TWO).as_deref(), Some("WF7N5RB57K7M61CA8FBJCD0HQCZ"));
        assert_eq!(folder("nonsense"), None);
    }

    #[test]
    fn a_layout_becomes_a_profile_with_its_pages() {
        let pages = pages(&file()).unwrap();
        let p = profile("com.x.y", "X MK2", vec!["Game.exe".into()], &pages, |u| u == "com.x.y.go").unwrap();
        assert_eq!((p.name.as_str(), p.apps.as_slice(), p.pages.len()), ("X MK2", &["Game.exe".to_string()][..], 1));
        assert_eq!((p.pages[0].id.as_str(), p.pages[0].name.as_str()), ("sd1", "Scan"));
        assert_eq!(p.controls.keys().collect::<Vec<_>>(), ["keys.1", "sd1/keys.14"], "a key off the board and Elgato's folder are left out");
        let b = &p.controls["keys.1"];
        assert_eq!((b.action.as_str(), b.params["n"].as_i64(), b.look.label.as_deref()), ("com.x.y/com.x.y.go", Some(1), Some("Go")));
        assert!(profile("com.x.y", "X", vec![], &pages, |_| false).is_none(), "nothing of the plugin's own");
        assert!(super::pages(b"no zip").is_err());
    }

    #[test]
    fn a_plugin_turns_the_pages_of_its_own_layout_only() {
        let p = profile("com.x.y", "X MK2", vec![], &pages(&file()).unwrap(), |_| true).unwrap();
        let ask = |plugin: &str, name: &str, page: u64| page_asked(&p, plugin, &json!({"profile": name, "page": page}));
        assert_eq!(ask("com.x.y", "profiles/X MK2", 1), Some(Some("sd1".into())));
        assert_eq!(ask("com.x.y", "profiles/X MK2", 0), Some(None));
        assert_eq!(ask("com.x.y", "profiles/X MK2", 7), None);
        assert_eq!(ask("com.x.y", "profiles/X Plus", 1), None, "another model's");
        assert_eq!(ask("com.other", "profiles/X MK2", 1), None);
        assert_eq!(page_asked(&Profile::new("mine"), "com.x.y", &json!({"profile": "mine"})), None);
        known([&p].into_iter());
        assert_eq!((device_type("com.x.y"), device_type("com.other")), (0, 7));
        assert_eq!(layout_of(&json!({"Profiles": [{"Name": "a/XL", "DeviceType": 2}, {"Name": "a/MK2", "DeviceType": 0}]})).as_deref(), Some("a/MK2"));
    }
}
