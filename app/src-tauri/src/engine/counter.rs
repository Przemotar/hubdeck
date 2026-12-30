//! A counter on a key, a knob or the dial (deaths in a game, takes, reps): a press or a turn counts up or down, a hold sets
//! it back, and its number can stand in a text file that OBS or another program reads. Counters with the same name count the
//! same thing wherever they are. The counts are kept in `counters.json`; the file is read at the first look at a counter.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};

use super::actions::{ActionDef, InputKind, ParamDef, ParamKind, options, p, param_f64, param_str};
use super::exec::{Feedback, InputEvent};
use super::profile::{Binding, Profile};

pub const ACTION: &str = "core.counter";

static COUNTS: Mutex<Option<BTreeMap<String, i64>>> = Mutex::new(None);

pub fn def() -> ActionDef {
    use InputKind::*;
    let counts = || Some(("press", vec!["up", "down"]));
    ActionDef {
        id: ACTION,
        name: "Counter",
        group: "HubDeck",
        description: "Counts deaths, takes, reps: a press or a turn counts, a hold sets it back. The number is on the key or the dial, and in a text file for OBS if you like.",
        inputs: vec![Press, Turn],
        params: vec![
            ParamDef {
                help: Some("Controls with the same name count together: a key for up, one for down. Empty: this control counts for itself."),
                ..p("name", "What it counts", ParamKind::Text { multiline: false }, json!(""))
            },
            p("press", "A press", ParamKind::Select { options: options(&[("up", "Counts up"), ("down", "Counts down"), ("reset", "Sets it back")]) }, json!("up")),
            ParamDef { when: counts(), ..p("hold", "A hold", ParamKind::Select { options: options(&[("reset", "Sets it back"), ("none", "Does nothing")]) }, json!("reset")) },
            p("step", "Step", ParamKind::Number { min: 1.0, max: 1000.0, step: 1.0 }, json!(1)),
            p("start", "Starts at", ParamKind::Number { min: -1_000_000.0, max: 1_000_000.0, step: 1.0 }, json!(0)),
            ParamDef {
                help: Some("Like C:\\Users\\me\\deaths.txt; in OBS add a Text source and tick Read from file. HubDeck writes only the number, and never over a file with other text."),
                ..p("file", "Text file for OBS", ParamKind::Text { multiline: false }, json!(""))
            },
        ],
        icon: "plus",
    }
}

/// What this counter is kept under: its name, else the control it is on (`<profile>|<control>`).
fn key(params: &Value, place: &str) -> String {
    match param_str(params, "name").trim() {
        "" => format!("on {}", place.split(':').next().unwrap_or(place)),
        name => format!("named {}", name.to_lowercase()),
    }
}

fn start(params: &Value) -> i64 {
    param_f64(params, "start", 0.0) as i64
}

#[cfg(not(test))]
fn store() -> Option<PathBuf> {
    super::agents::data_dir().map(|d| d.join("counters.json"))
}

/// Tests keep theirs: the folder above is the one of the program that is installed here.
#[cfg(test)]
fn store() -> Option<PathBuf> {
    Some(std::env::temp_dir().join(format!("hubdeck-counters-{}.json", std::process::id())))
}

fn with<T>(f: impl FnOnce(&mut BTreeMap<String, i64>) -> T) -> T {
    let mut counts = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    f(counts.get_or_insert_with(|| store().and_then(|file| std::fs::read(file).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()))
}

pub fn value(params: &Value, place: &str) -> i64 {
    with(|c| c.get(&key(params, place)).copied()).unwrap_or_else(|| start(params))
}

/// The number and what it counts, for the key and the dial.
pub fn face(b: &Binding, place: &str) -> (String, Option<String>) {
    let own = b.look.label.as_deref().map(|l| l.replace('\n', " ").trim().to_string()).filter(|l| !l.is_empty());
    let name = own.or_else(|| Some(param_str(&b.params, "name").trim().to_string()).filter(|n| !n.is_empty()));
    (value(&b.params, place).to_string(), name)
}

/// A hold on a counter that has nothing else on its hold: the same counter, set back.
pub fn on_hold(b: &Binding) -> Option<Binding> {
    let resets = b.action == ACTION && param_str(&b.params, "press") != "reset" && param_str(&b.params, "hold") != "none";
    resets.then(|| {
        let mut back = b.clone();
        back.params["press"] = json!("reset");
        back
    })
}

pub fn run(b: &Binding, place: &str, input: InputEvent) -> Result<Option<Feedback>, String> {
    let p = &b.params;
    let step = param_f64(p, "step", 1.0).max(1.0) as i64;
    let by = match (input, param_str(p, "press")) {
        (InputEvent::Turn(d), _) => Some(step * i64::from(d)),
        (InputEvent::Press(true), "reset") => None,
        (InputEvent::Press(true), "down") => Some(-step),
        (InputEvent::Press(true), _) => Some(step),
        _ => return Ok(None),
    };
    let (key, start) = (key(p, place), start(p));
    // saved before another count begins
    with(|c| {
        let n = c.entry(key).or_insert(start);
        *n = by.map_or(start, |by| n.saturating_add(by));
        let kept = serde_json::to_vec_pretty(c).unwrap_or_default();
        store().map_or(Ok(()), |file| super::profile::write_atomic(&file, &kept)).map_err(|e| format!("the count is not saved: {e}"))
    })?;
    // on the dial itself the face says it already
    let on_dial = place.rsplit(['|', '/']).next().is_some_and(|c| c.starts_with("dial"));
    Ok((!on_dial).then(|| {
        let (n, name) = face(b, place);
        Feedback { value: None, caption: name.map_or(n.clone(), |name| format!("{name}: {n}")) }
    }))
}

/// The files the number of this counter stands in: the control's own and those of the controls that count together with it.
pub fn files<'a>(b: &'a Binding, place: &str, profiles: impl Iterator<Item = &'a Profile>) -> Vec<PathBuf> {
    let own = key(&b.params, place);
    let others = profiles.flat_map(|p| p.controls.iter().map(move |(id, c)| (format!("{}|{id}", p.id), c)));
    let same = others.filter(|(at, c)| c.action == ACTION && key(&c.params, at) == own).map(|(_, c)| c);
    let mut files: Vec<PathBuf> = std::iter::once(b).chain(same).map(|c| param_str(&c.params, "file").trim()).filter(|f| !f.is_empty()).map(PathBuf::from).filter(|f| !elsewhere(f)).collect();
    files.sort();
    files.dedup();
    files
}

/// Puts the number of this counter into them.
pub fn write(b: &Binding, place: &str, files: &[PathBuf]) -> Result<(), String> {
    let n = value(&b.params, place);
    files.iter().try_for_each(|f| write_number(f, n))
}

/// A test copy counts in its own folder only: the profile it was given may name a file of the user's.
fn elsewhere(file: &Path) -> bool {
    crate::automation::get().is_some_and(|a| !file.starts_with(&a.data_dir))
}

/// The number alone, in a text file that is new, empty or holds only a number: a counter that came with somebody's profile
/// cannot wipe a file of the user's.
fn write_number(file: &Path, n: i64) -> Result<(), String> {
    let name = file.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    if !file.is_absolute() || !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
        return Err("the counter's file needs its whole path and a name that ends in .txt".into());
    }
    if let Ok(about) = std::fs::metadata(file) {
        let number = |text: String| text.trim().is_empty() || text.trim().parse::<i64>().is_ok();
        if about.len() > 40 || !std::fs::read_to_string(file).is_ok_and(number) {
            return Err(format!("{name} has other text in it: pick a new or an empty file for the counter"));
        }
    }
    std::fs::write(file, n.to_string()).map_err(|e| format!("cannot write {name}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::super::profile::Look;
    use super::*;

    fn counter(params: Value) -> Binding {
        Binding { action: ACTION.into(), params, look: Look::default(), accel: false, look_on: None, swap_turns: false }
    }

    #[test]
    fn a_key_counts_up_another_down_a_knob_both_ways_and_a_hold_sets_it_back() {
        let (up, down) = (counter(json!({"name": "Test deaths", "start": 3})), counter(json!({"name": "test DEATHS", "press": "down", "start": 3})));
        let says = |b: &Binding, place: &str, i| run(b, place, i).unwrap().map(|f| f.caption);
        assert_eq!(value(&up.params, "p|keys.0"), 3, "its start, before anything counted");
        assert_eq!(says(&up, "p|keys.0", InputEvent::Press(true)), Some("Test deaths: 4".into()));
        assert_eq!(says(&down, "p|keys.1", InputEvent::Press(true)), Some("test DEATHS: 3".into()), "one name, one count");
        assert_eq!(says(&up, "p|knobs.1", InputEvent::Turn(-5)), Some("Test deaths: -2".into()));
        assert_eq!(says(&up, "p|dial", InputEvent::Turn(1)), None, "the dial shows it already");
        let back = on_hold(&up).unwrap();
        run(&back, "p|keys.0", InputEvent::Press(true)).unwrap();
        assert_eq!(value(&up.params, "p|keys.0"), 3);
        assert!(on_hold(&back).is_none() && on_hold(&counter(json!({"hold": "none"}))).is_none());
        assert!(run(&up, "p|keys.0", InputEvent::Press(false)).unwrap().is_none(), "a key coming up counts nothing");
    }

    #[test]
    fn without_a_name_each_control_counts_for_itself() {
        let c = counter(json!({}));
        run(&c, "none|keys.3", InputEvent::Press(true)).unwrap();
        run(&c, "none|keys.3:double", InputEvent::Press(true)).unwrap();
        assert_eq!((value(&c.params, "none|keys.3"), value(&c.params, "none|keys.4"), value(&c.params, "other|keys.3")), (2, 0, 0));
    }

    #[test]
    fn a_key_without_the_file_keeps_it_true_too() {
        let mut p = Profile::new("Board");
        p.controls.insert("keys.0".into(), counter(json!({"name": "Both", "file": "C:/obs/both.txt"})));
        p.controls.insert("keys.1".into(), counter(json!({"name": "both", "press": "down"})));
        p.controls.insert("keys.2".into(), counter(json!({"file": "C:/obs/own.txt"})));
        let of = |id: &str| files(&p.controls[id], &format!("{}|{id}", p.id), [&p].into_iter());
        assert_eq!((of("keys.0"), of("keys.1")), (vec![PathBuf::from("C:/obs/both.txt")], vec![PathBuf::from("C:/obs/both.txt")]));
        assert_eq!(of("keys.2"), [PathBuf::from("C:/obs/own.txt")], "one without a name writes its own alone");
    }

    #[test]
    fn the_file_holds_the_number_and_no_other_file_is_written_over() {
        let dir = std::env::temp_dir().join(format!("hubdeck-counter-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mine, notes) = (dir.join("deaths.txt"), dir.join("notes.txt"));
        write_number(&mine, 17).unwrap();
        write_number(&mine, -1).unwrap();
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "-1");
        std::fs::write(&notes, "call Anna").unwrap();
        assert!(write_number(&notes, 1).unwrap_err().contains("other text"));
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "call Anna");
        assert!(write_number(&dir.join("start.ps1"), 1).is_err() && write_number(Path::new("deaths.txt"), 1).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
