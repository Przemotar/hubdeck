//! "Save a clip" with proof (2026-12-29): the key starts the save in the recorder the person already has, by that program's
//! own shortcut or OBS's own API, and says "saved" only when a new video file is there. Recorders switch themselves off
//! without a word, and the clip is missed after the game. HubDeck records nothing itself.
//!
//! The folder is looked at only after a press: once before the shortcut is sent, then until a file comes or the time is up.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::actions::{ActionDef, InputKind, ParamDef, ParamKind, options, p, param_str};
use super::profile::Look;
use super::sheet::Words;

pub const ACTION: &str = "core.clip";

/// No file after this long: the recorder is off, or has nothing to save.
const PATIENCE: Duration = Duration::from_secs(15);
/// A file that is there but still grows is waited for this long.
const WRITING: Duration = Duration::from_secs(60);
const LOOK_EVERY: Duration = Duration::from_millis(400);
/// How long the key says how it went.
const SAID: Duration = Duration::from_secs(8);
/// Recorders sort by game, a folder or two down (`Videos\NVIDIA\<game>`).
const DEPTH: usize = 3;

pub fn def() -> ActionDef {
    let by = || Some(("with", vec!["nvidia", "medal", "gamebar", "other"]));
    // the three save by a shortcut on Windows only
    let with: &[(&str, &str)] = if cfg!(windows) {
        &[("nvidia", "NVIDIA (Instant Replay)"), ("medal", "Medal"), ("gamebar", "Xbox Game Bar"), ("obs", "OBS (replay buffer)"), ("other", "Another recorder")]
    } else {
        &[("obs", "OBS (replay buffer)"), ("other", "Another recorder")]
    };
    ActionDef {
        id: ACTION,
        name: "Save a clip",
        group: "Media",
        description: "Saves the last moments of a game in the recorder you have, and says Saved only when the file is really there. If the recorder has switched itself off, the key says Not saved a few seconds later, not after the game.",
        inputs: vec![InputKind::Press],
        params: vec![
            p("with", "Recorder", ParamKind::Select { options: options(with) }, json!(with[0].0)),
            ParamDef {
                when: by(),
                help: Some("Empty: the recorder's usual one (NVIDIA Alt+F10, Medal F8, Game Bar Win+Alt+G). Set it here if you changed it there."),
                ..p("keys", "Its shortcut", ParamKind::Hotkey, json!(""))
            },
            ParamDef {
                when: by(),
                help: Some("Where its files come. Empty: its usual one (NVIDIA: Videos, Medal: C:\\Medal, Game Bar: Videos\\Captures)."),
                ..p("folder", "Folder of the clips", ParamKind::Text { multiline: false }, json!(""))
            },
        ],
        icon: "film",
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Saving,
    Saved,
    NotSaved,
}

/// The last press, by what it saves with: every key for the same recorder says the same.
static LAST: Mutex<Option<(String, State, Instant)>> = Mutex::new(None);

fn key(params: &Value) -> String {
    format!("{}|{}", param_str(params, "with"), param_str(params, "folder").trim())
}

fn note(params: &Value, state: State) {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((key(params), state, Instant::now()));
}

fn state(params: &Value) -> Option<State> {
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    last.as_ref().filter(|(k, s, at)| *k == key(params) && at.elapsed() < if *s == State::Saving { PATIENCE + WRITING } else { SAID }).map(|(_, s, _)| *s)
}

/// What the key shows now, for telling whether it has to be drawn again ("" at rest).
pub fn sign(params: &Value) -> &'static str {
    match state(params) {
        None => "",
        Some(State::Saving) => "…",
        Some(State::Saved) => "+",
        Some(State::NotSaved) => "-",
    }
}

/// The key as it is at rest, or with how the last press went for a moment.
pub fn key_look(params: &Value, look: Look) -> Look {
    let words = Words::now();
    let (says, bg) = match state(params) {
        None => return look,
        Some(State::Saving) => (words.pick("saving", "zapisuję", "保存中"), None),
        Some(State::Saved) => (words.pick("saved", "zapisany", "保存した"), Some("#1f6b4d")),
        Some(State::NotSaved) => (words.pick("not saved", "nie zapisany", "保存なし"), Some("#7a1f24")),
    };
    let name = look.label.as_deref().and_then(|l| l.lines().next()).filter(|l| !l.trim().is_empty()).unwrap_or(words.pick("Clip", "Klip", "クリップ"));
    Look { label: Some(format!("{name}\n{says}")), bg: bg.map(String::from).or(look.bg.clone()), ..look }
}

/// Whether this control needs the connection to OBS.
pub fn wants_obs(b: &super::profile::Binding) -> bool {
    b.action == ACTION && param_str(&b.params, "with") == "obs"
}

/// A recorder's usual shortcut and the folder its clips come to.
fn usual(with: &str) -> (&'static str, Option<PathBuf>) {
    match with {
        "nvidia" => ("Alt+F10", videos()),
        "medal" => ("F8", Some(PathBuf::from(r"C:\Medal"))),
        "gamebar" => ("Win+Alt+G", captures()),
        _ => ("", None),
    }
}

#[cfg(windows)]
fn known(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: the system's own string is read and given back.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

#[cfg(windows)]
fn videos() -> Option<PathBuf> {
    known(&windows::Win32::UI::Shell::FOLDERID_Videos)
}

#[cfg(windows)]
fn captures() -> Option<PathBuf> {
    known(&windows::Win32::UI::Shell::FOLDERID_AppCaptures).or_else(|| Some(videos()?.join("Captures")))
}

#[cfg(not(windows))]
fn videos() -> Option<PathBuf> {
    None
}

#[cfg(not(windows))]
fn captures() -> Option<PathBuf> {
    None
}

/// Presses the recorder's shortcut, saves with OBS, and waits for the file; run on a thread of its own ([`super::exec::slow`]).
pub fn run(params: &Value) -> Result<Option<String>, String> {
    if state(params) == Some(State::Saving) {
        return Ok(None);
    }
    note(params, State::Saving);
    let done = match param_str(params, "with") {
        "obs" => super::obs::save_replay(PATIENCE).and_then(|path| written(&path).then_some(()).ok_or_else(|| "OBS said the replay is saved, but its file is not there".into())),
        with => {
            let (keys, folder) = usual(with);
            let keys = Some(param_str(params, "keys").trim()).filter(|k| !k.is_empty()).unwrap_or(keys).to_string();
            let folder = Some(param_str(params, "folder").trim()).filter(|f| !f.is_empty()).map(PathBuf::from).or(folder);
            match (keys.is_empty(), folder) {
                (true, _) => Err("set the recorder's shortcut on this key first".into()),
                (_, None) => Err("set the folder the clips come to on this key first".into()),
                (_, Some(folder)) => proven(&folder, || if rehearsed(params) { Ok(()) } else { super::exec::press_held(&keys) }, PATIENCE).map_err(|e| why(with, e)),
            }
        }
    };
    note(params, if done.is_ok() { State::Saved } else { State::NotSaved });
    let words = Words::now();
    done.map(|()| Some(words.pick("Clip saved", "Klip zapisany", "クリップを保存した").to_string()))
}

/// A test copy presses nothing: it only waits for a file in its own folder, which the walk puts there, or asks an OBS of its own.
pub fn rehearsed(params: &Value) -> bool {
    let own_obs = param_str(params, "with") == "obs" && std::env::var_os("HUBDECK_OWN_OBS").is_some();
    own_obs || crate::automation::get().is_some_and(|a| param_str(params, "with") == "other" && Path::new(param_str(params, "folder")).starts_with(&a.data_dir))
}

/// What no file means, for this recorder.
fn why(with: &str, e: Missing) -> String {
    let folder = match e {
        Missing::Other(e) => return e,
        Missing::File(folder) => folder,
    };
    if let Some(e) = super::elevated::blocked_reason() {
        return e;
    }
    let hint = match with {
        "nvidia" => "Instant Replay may be off (Alt+Shift+F10 switches it)",
        "medal" => "Medal may not be running, or its folder is another one",
        "gamebar" => "Recording in the background may be off (Windows Settings > Gaming > Captures)",
        _ => "The recorder may be off, or its folder is another one",
    };
    format!("not saved: no new video in {folder}. {hint}.")
}

enum Missing {
    /// Nothing came to this folder (its last name).
    File(String),
    Other(String),
}

/// `press` and a new video in `folder` after it: the proof.
fn proven(folder: &Path, press: impl FnOnce() -> Result<(), String>, patience: Duration) -> Result<(), Missing> {
    let name = || folder.file_name().map_or_else(|| folder.to_string_lossy().to_string(), |n| n.to_string_lossy().to_string());
    if !folder.is_dir() {
        return Err(Missing::Other(format!("there is no folder {}: set where the clips come on this key", folder.display())));
    }
    let before: HashSet<PathBuf> = clips(folder, DEPTH).into_iter().collect();
    press().map_err(Missing::Other)?;
    let began = Instant::now();
    loop {
        std::thread::sleep(LOOK_EVERY);
        let new: Vec<PathBuf> = clips(folder, DEPTH).into_iter().filter(|f| !before.contains(f)).collect();
        if new.iter().any(|f| written(f)) {
            return Ok(());
        }
        if began.elapsed() > if new.is_empty() { patience } else { WRITING } {
            return Err(Missing::File(name()));
        }
    }
}

/// The videos in a folder and the ones below it; a recorder's own working folders are not looked into.
fn clips(folder: &Path, depth: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().to_lowercase());
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            let working = name.starts_with('.') || ["temp", "tmp", "cache"].iter().any(|w| name.contains(w));
            if depth > 1 && !working {
                out.extend(clips(&path, depth - 1));
            }
        } else if [".mp4", ".mkv", ".mov", ".webm", ".flv", ".ts"].iter().any(|x| name.ends_with(x)) {
            out.push(path);
        }
    }
    out
}

/// There, not empty, and no longer growing.
fn written(file: &Path) -> bool {
    let size = || std::fs::metadata(file).map_or(0, |m| m.len());
    let first = size();
    if first == 0 {
        return false;
    }
    std::thread::sleep(Duration::from_millis(700));
    size() == first
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("hubdeck-clips-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("Some Game")).unwrap();
            std::fs::write(dir.join("Some Game/old.mp4"), "old").unwrap();
            Self(dir)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn saved_is_said_only_for_a_new_file_that_is_whole() {
        let f = Folder::new("saved");
        // a recorder that writes for a second, into a game's folder
        let file = f.0.join("Some Game/new.mp4");
        let press = || {
            let file = file.clone();
            std::thread::spawn(move || {
                use std::io::Write;
                let mut out = std::fs::File::create(file).unwrap();
                for _ in 0..10 {
                    out.write_all(&[1; 1000]).unwrap();
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
            Ok(())
        };
        assert!(proven(&f.0, press, Duration::from_secs(5)).is_ok());
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 10_000, "not before it was whole");
    }

    #[test]
    fn not_saved_when_nothing_new_came() {
        let f = Folder::new("none");
        let said = |r: Result<(), Missing>| match r {
            Ok(()) => "saved".to_string(),
            Err(e) => why("nvidia", e),
        };
        let short = Duration::from_millis(900);
        assert!(said(proven(&f.0, || Ok(()), short)).starts_with("not saved: no new video in"));
        // what a recorder keeps for itself, a picture and an older clip changed are no clip
        let dir = f.0.clone();
        let other = || {
            std::fs::create_dir_all(dir.join(".temp")).unwrap();
            std::fs::write(dir.join(".temp/buffer.mp4"), "part").unwrap();
            std::fs::write(dir.join("shot.png"), "picture").unwrap();
            std::fs::write(dir.join("Some Game/old.mp4"), "old and longer").unwrap();
            Ok(())
        };
        assert!(said(proven(&f.0, other, short)).starts_with("not saved"));
        assert_eq!(said(proven(&f.0, || Err("no keyboard".into()), short)), "no keyboard");
        assert!(said(proven(&f.0.join("gone"), || Ok(()), short)).contains("there is no folder"));
    }

    #[test]
    #[cfg(windows)]
    fn each_recorder_has_a_shortcut_that_can_be_sent_and_a_folder() {
        for with in ["nvidia", "medal", "gamebar"] {
            let (keys, folder) = usual(with);
            assert!(super::super::hotkey::parse(keys).is_some() && folder.is_some_and(|f| f.is_absolute()), "{with}: {keys}");
        }
        assert!(run(&json!({"with": "other", "folder": "C:\\"})).unwrap_err().contains("shortcut"), "nothing is pressed that nobody set");
        assert!(run(&json!({"with": "other", "keys": "F13"})).unwrap_err().contains("folder"));
    }

    #[test]
    fn the_key_says_how_it_went() {
        let p = json!({"with": "other", "folder": "the key says"});
        let look = || key_look(&p, Look { label: Some("Clip".into()), ..Look::default() });
        assert_eq!((look().label.as_deref(), sign(&p)), (Some("Clip"), ""));
        note(&p, State::Saving);
        assert_eq!(look().label.as_deref(), Some("Clip\nsaving"));
        note(&p, State::NotSaved);
        assert_eq!((look().label.as_deref(), sign(&p)), (Some("Clip\nnot saved"), "-"));
        assert_eq!(sign(&json!({"with": "nvidia"})), "", "another recorder's key says nothing");
    }
}
