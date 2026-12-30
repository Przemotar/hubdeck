//! One key, one window, one place: the window in front (or a chosen program's) goes to a half, a third, a quarter or a part
//! of the user's own, on the screen it is on or another. The same places and the same move as "Arrange windows"
//! ([`super::arrange::settle`]), without the picture and without a second press.

use serde_json::{Value, json};

use super::actions::{ActionDef, InputKind, ParamDef, ParamKind, options, p, param_str};
use super::arrange::Zone;
use super::sheet::Words;
use super::wins::{self, Monitor, Rect, Win};
use super::{arrange, exec};

pub const ACTION: &str = "core.windowTo";

/// The places by name: id, what the deck says in three languages, and the part of the screen.
const PLACES: [(&str, [&str; 3], Zone); 14] = {
    const fn z(x: f32, y: f32, w: f32, h: f32) -> Zone {
        Zone { x, y, w, h }
    }
    const T: f32 = 1.0 / 3.0;
    [
        ("left", ["left half", "lewa połowa", "左半分"], z(0.0, 0.0, 0.5, 1.0)),
        ("right", ["right half", "prawa połowa", "右半分"], z(0.5, 0.0, 0.5, 1.0)),
        ("top", ["top half", "górna połowa", "上半分"], z(0.0, 0.0, 1.0, 0.5)),
        ("bottom", ["bottom half", "dolna połowa", "下半分"], z(0.0, 0.5, 1.0, 0.5)),
        ("leftThird", ["left third", "lewa 1/3", "左1/3"], z(0.0, 0.0, T, 1.0)),
        ("middleThird", ["middle third", "środkowa 1/3", "中央1/3"], z(T, 0.0, T, 1.0)),
        ("rightThird", ["right third", "prawa 1/3", "右1/3"], z(2.0 * T, 0.0, T, 1.0)),
        ("leftWide", ["left two thirds", "lewe 2/3", "左2/3"], z(0.0, 0.0, 2.0 * T, 1.0)),
        ("rightWide", ["right two thirds", "prawe 2/3", "右2/3"], z(T, 0.0, 2.0 * T, 1.0)),
        ("topLeft", ["top left", "lewy górny róg", "左上"], z(0.0, 0.0, 0.5, 0.5)),
        ("topRight", ["top right", "prawy górny róg", "右上"], z(0.5, 0.0, 0.5, 0.5)),
        ("bottomLeft", ["bottom left", "lewy dolny róg", "左下"], z(0.0, 0.5, 0.5, 0.5)),
        ("bottomRight", ["bottom right", "prawy dolny róg", "右下"], z(0.5, 0.5, 0.5, 0.5)),
        ("whole", ["whole screen", "cały ekran", "全画面"], Zone::ALL),
    ]
};

// offered on Windows alone (`actions.rs`)
#[cfg_attr(not(windows), allow(dead_code))]
pub fn def() -> ActionDef {
    let label = |s: &str| s[..1].to_uppercase() + &s[1..];
    let places = PLACES.iter().map(|(id, [en, ..], _)| (id.to_string(), label(en))).chain([("own".to_string(), "A part of my own".to_string())]).collect();
    ActionDef {
        id: ACTION,
        name: "Window to a place",
        group: "System",
        description: "Puts a window in the same place with one press: a half, a third, a corner or a part of your own, on this screen or another. The window in front, or a program's.",
        inputs: vec![InputKind::Press],
        params: vec![
            p("where", "Place", ParamKind::Select { options: places }, json!("left")),
            ParamDef {
                when: Some(("where", vec!["own"])),
                help: Some("Left, top, width and height in percent of the screen, like 10, 0, 60, 100."),
                ..p("part", "Part of the screen", ParamKind::Text { multiline: false }, json!("10, 0, 60, 100"))
            },
            p("screen", "Screen", ParamKind::Select { options: options(&[("", "The one it is on"), ("next", "The next one"), ("1", "Screen 1"), ("2", "Screen 2"), ("3", "Screen 3")]) }, json!("")),
            ParamDef { help: Some("Empty: the window in front."), ..p("app", "Window of", ParamKind::App, json!("")) },
        ],
        icon: "layout-grid",
    }
}

/// `10, 0, 60, 100` in percent; None when it is no part of a screen.
fn own_part(text: &str) -> Option<Zone> {
    let n: Vec<f32> = text.split([',', ';', ' ']).map(|s| s.trim().trim_end_matches('%')).filter(|s| !s.is_empty()).map(|s| s.parse::<f32>().ok()).collect::<Option<_>>()?;
    let [x, y, w, h] = n[..] else { return None };
    let fits = |at: f32, len: f32| (0.0..100.0).contains(&at) && len >= 5.0 && at + len <= 100.5;
    (fits(x, w) && fits(y, h)).then(|| Zone { x: x / 100.0, y: y / 100.0, w: w.min(100.0 - x) / 100.0, h: h.min(100.0 - y) / 100.0 })
}

/// The part of the screen the params ask for, with its name on the deck.
fn wanted(params: &Value, words: Words) -> Result<(Zone, &'static str), String> {
    match param_str(params, "where") {
        "own" => own_part(param_str(params, "part"))
            .map(|z| (z, words.pick("its own place", "swoje miejsce", "決めた場所")))
            .ok_or_else(|| "the part of the screen needs four numbers in percent, like 10, 0, 60, 100".into()),
        id => PLACES.iter().find(|(i, ..)| *i == id).or(PLACES.first()).map(|(_, [en, pl, ja], z)| (*z, words.pick(en, pl, ja))).ok_or_else(String::new),
    }
}

/// The screen for a window that lies at `lies`.
fn screen(all: &[Monitor], lies: Option<Rect>, which: &str) -> Result<Monitor, String> {
    let here = lies.map_or(0, |r| arrange::screen_of(all, r));
    let at = match which {
        "" => here,
        "next" => (here + 1) % all.len().max(1),
        n => n.parse::<usize>().unwrap_or(1).max(1) - 1,
    };
    all.get(at).copied().ok_or_else(|| if all.is_empty() { "no screen answers".into() } else { format!("there is no screen {}", at + 1) })
}

fn find(all: &[Win], app: &str) -> Result<Win, String> {
    let app = app.trim();
    let bare = |s: &str| s.to_lowercase().trim_end_matches(".exe").to_string();
    match app {
        "" => wins::in_front(all).ok_or_else(|| "no window in front can be moved".into()),
        _ => all.iter().find(|w| bare(&w.exe) == bare(app)).cloned().ok_or_else(|| format!("{} has no open window", bare(app))),
    }
}

/// Does it, on a thread of its own ([`exec::slow`]): a window may take a moment, and one that hangs longer.
pub fn run(params: &Value) -> Result<Option<String>, String> {
    let words = Words::now();
    let (zone, name) = wanted(params, words)?;
    // a test copy moves its own windows alone, far off the screens
    let windows = if exec::test_copy_holds(ACTION) { wins::list_for_cuts() } else { wins::list() };
    let win = find(&windows, param_str(params, "app"))?;
    let on = screen(&wins::monitors(), wins::frame(win.id), param_str(params, "screen"))?;
    let whole = (zone == Zone::ALL).then_some(on);
    if arrange::settle(&win, zone.on(on.free), zone.sides(), whole, None) { Ok(Some(name.to_string())) } else { Err("this window does not let itself be moved".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [Monitor; 2] = [Monitor { whole: (0, 0, 2560, 1440), free: (0, 0, 2560, 1392) }, Monitor { whole: (2560, 0, 1920, 1080), free: (2560, 0, 1920, 1032) }];

    #[test]
    fn a_place_is_the_same_part_of_any_screen() {
        let at = |params: Value| wanted(&params, Words::English).map(|(z, _)| z.on(SCREENS[0].free));
        assert_eq!(at(json!({"where": "left"})), Ok((0, 0, 1280, 1392)));
        assert_eq!(at(json!({})), Ok((0, 0, 1280, 1392)), "a key with nothing chosen: the first place");
        let thirds: Vec<Rect> = ["leftThird", "middleThird", "rightThird"].map(|w| at(json!({ "where": w })).unwrap()).to_vec();
        assert!(thirds.windows(2).all(|p| p[0].0 + p[0].2 == p[1].0) && thirds[2].0 + thirds[2].2 == 2560, "thirds meet to the point: {thirds:?}");
        assert_eq!(at(json!({"where": "own", "part": "10, 0, 60, 100"})), Ok((256, 0, 1536, 1392)));
        assert_eq!(at(json!({"where": "own", "part": "10% 0% 60% 50%"})), Ok((256, 0, 1536, 696)));
        for bad in ["", "10, 0, 60", "50, 0, 80, 100", "a, b, c, d", "0, 0, 1, 1", "-5, 0, 50, 50", "NaN 0 50 50"] {
            assert!(at(json!({"where": "own", "part": bad})).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_screen_is_the_windows_own_the_next_or_a_numbered_one() {
        let on = |lies: Rect, which: &str| screen(&SCREENS, Some(lies), which).map(|m| m.whole.0);
        assert_eq!((on((100, 100, 800, 600), ""), on((2700, 100, 800, 600), "")), (Ok(0), Ok(2560)));
        assert_eq!((on((100, 100, 800, 600), "next"), on((2700, 100, 800, 600), "next")), (Ok(2560), Ok(0)));
        assert_eq!(on((100, 100, 800, 600), "2"), Ok(2560));
        assert_eq!(on((100, 100, 800, 600), "3"), Err("there is no screen 3".into()));
        assert!(screen(&[], None, "").is_err());
    }

    #[test]
    fn a_program_is_found_by_its_name() {
        let win = |id: isize, exe: &str| Win { id, exe: exe.into(), path: String::new(), title: String::new(), minimised: false };
        let all = [win(1, "Spotify.exe"), win(2, "chrome.exe")];
        assert_eq!(find(&all, "spotify").unwrap().id, 1);
        assert_eq!(find(&all, "Chrome.exe").unwrap().id, 2);
        assert_eq!(find(&all, "obs64.exe").unwrap_err(), "obs64 has no open window");
    }
}
