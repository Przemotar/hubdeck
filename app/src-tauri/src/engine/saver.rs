//! The screensaver (roadmap phase 12 G; the assistant's advice the owner passed on, 2026-10-12):
//! after some idle minutes a calm scene across all 15 keys, gone at the first touch, which only
//! wakes the deck. Mood when you are away, nothing moving while you work.

/// The scenes: the living deck's layers across all 15 keys, made for a deck nobody touches
/// (owner, 2026-10-26). Each with the colour
/// the dial and the lights take while it runs. The drawn effects (code rain, night sky, waves) and
/// the big clock are gone (owner, 2026-10-30).
pub const SCENES: [(&str, &str); 8] =
    [("aurora", "#3ee6a8"), ("aquarium", "#2aa8e0"), ("lava", "#ff5a2a"), ("fire", "#ff8a1e"), ("snowfall", "#b8d4ff"), ("fireflies", "#d8e860"), ("neon", "#ff3aa8"), ("haunted", "#9a6ae0")];

/// (month, day)
type MonthDay = (u32, u32);

/// Scenes of a season, (from month, day), (to month, day), both ends in, over the new year when
/// from > to: out of it one is not in a key's "Next" (owner, 2026-11-27: out of season a scene folds,
/// it does not go; the window folds it the same way, `engine.ts` SEASONS). One chosen keeps running.
const SEASONAL: [(&str, MonthDay, MonthDay); 2] = [("snowfall", (12, 1), (2, 29)), ("haunted", (10, 1), (11, 5))];

/// A seasonal scene whose season is not on at `today` (month, day).
pub fn out_of_season(id: &str, today: (u32, u32)) -> bool {
    let Some((_, from, to)) = SEASONAL.iter().find(|(s, _, _)| *s == id) else { return false };
    !between(*from, *to, today)
}

/// Whether `today` lies in these days of the year, both ends in; they may run over the new year.
pub fn between(from: (u32, u32), to: (u32, u32), today: (u32, u32)) -> bool {
    let day = |(m, d): (u32, u32)| m * 100 + d;
    let (t, f, e) = (day(today), day(from), day(to));
    if f <= e { t >= f && t <= e } else { t >= f || t <= e }
}

/// Today as (month, day), local time.
pub fn today() -> (u32, u32) {
    use chrono::Datelike as _;
    let now = chrono::Local::now();
    (now.month(), now.day())
}

/// The screensavers taken out, and the scene a setting that still names one gets instead.
const GONE: [&str; 4] = ["rain", "stars", "waves", "clock"];
const INSTEAD: &str = "aurora";

/// A saved screensaver as it runs today: one taken out becomes the aurora.
pub fn current(id: &str) -> String {
    if GONE.contains(&id) { INSTEAD.to_string() } else { id.to_string() }
}

/// A preset as the screensaver (owner, 2026-10-30):
/// `FROM_LOOK` is the profile's own look from Deck look, `preset:<id>` a preset whose layers come
/// with it (the window knows the presets).
pub const FROM_LOOK: &str = "preset";

/// The preset `id` names: Some("") for the profile's own look, Some(<id>) for a preset.
pub fn preset(id: &str) -> Option<&str> {
    if id == FROM_LOOK { Some("") } else { id.strip_prefix("preset:").filter(|p| !p.is_empty()) }
}

/// The user's own picture or GIF across all 15 keys (a user on Discord, 2026-12-13): `picture:<name>`, a
/// name in the pictures' folder.
pub fn picture(id: &str) -> Option<&str> {
    id.strip_prefix("picture:").filter(|name| super::share::safe_name(name))
}

/// Whether `id` is a screensaver (a scene, a taken-out one that maps to a scene, a preset or a picture).
pub fn known(id: &str) -> bool {
    let id = current(id);
    preset(&id).is_some() || picture(&id).is_some() || SCENES.iter().any(|(s, _)| *s == id)
}

/// A preset's layers as a screensaver: the same picture without its answer to presses (the first
/// touch only wakes the deck).
pub fn still(fx: &super::profile::Effects) -> super::profile::Effects {
    let mut out = fx.clone();
    for l in &mut out.layers {
        l.react = Some(false);
    }
    out
}

/// The layers of scene `id`, drawn by the living deck's canvas on black keys; None for anything else.
pub fn scene(id: &str) -> Option<super::profile::Effects> {
    use super::profile::{Effects, Layer};
    let l = |kind: &str| Layer { kind: kind.into(), react: Some(false), ..Layer::default() };
    let layers = match id {
        // each is the preset of the same subject (the owner's word, 2026-12-22 and -23: presets only): a saved
        // one, a key's and "Next" show those
        "aurora" => vec![l("auroraspruce")],
        "neon" => vec![l("tokyorain")],
        "snowfall" => vec![l("frostpane")],
        "haunted" => vec![l("hollowhill")],
        "aquarium" => vec![l("reef")],
        "lava" => vec![l("lavalamp")],
        "fire" => vec![l("hearth")],
        "fireflies" => vec![l("summernight")],
        _ => return None,
    };
    Some(Effects { layers, ..Effects::default() })
}

/// The colour of `id` for the dial and the lights; None = the deck's light colour.
pub fn color(id: &str) -> Option<&'static str> {
    SCENES.iter().find(|(s, _)| *s == id).map(|(_, c)| *c).filter(|c| !c.is_empty())
}

/// The colour of a preset as the screensaver: the lights it brings, else its first layer's own.
pub fn tint_of(fx: &super::profile::Effects) -> Option<String> {
    let first = fx.stack().into_iter().next()?;
    fx.lights.as_ref().and_then(|l| l.first().cloned()).or_else(|| Some(first.tint.unwrap_or_else(|| super::canvas::default_tint(super::canvas::base_kind(&first.kind)).to_string())))
}

/// Seconds since the app's clock started (the weather dial and the nudges move with it), from nought again
/// each day: as a 32-bit number days on end it moved in jerks.
pub fn clock() -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64().rem_euclid(86_400.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seasonal_scenes_leave_next_out_of_their_season() {
        assert!(out_of_season("snowfall", (11, 27)));
        assert!(!out_of_season("snowfall", (12, 1)));
        assert!(!out_of_season("snowfall", (1, 15)));
        assert!(!out_of_season("snowfall", (2, 29)));
        assert!(out_of_season("snowfall", (3, 1)));
        assert!(!out_of_season("haunted", (10, 31)));
        assert!(out_of_season("haunted", (11, 6)));
        assert!(!out_of_season("aurora", (7, 1)));
    }

    #[test]
    fn every_scene_is_known_layers() {
        for (id, _) in SCENES {
            assert!(known(id));
            let fx = scene(id).expect("a scene has layers");
            assert!(fx.active(), "{id} has layers");
            for l in fx.stack() {
                assert!(super::super::canvas::KINDS.contains(&l.kind.as_str()), "{id}: {} is a layer", l.kind);
            }
        }
        assert!(!known("nope") && scene("nope").is_none());
    }

    #[test]
    fn the_ones_taken_out_become_the_aurora() {
        for id in ["rain", "stars", "waves", "clock"] {
            assert!(known(id));
            assert_eq!(current(id), "aurora");
        }
        assert_eq!(current("lava"), "lava");
    }

    #[test]
    fn presets_are_screensavers_that_do_not_answer_presses() {
        assert!(known(FROM_LOOK) && known("preset:japan-koi") && !known("preset:"));
        assert_eq!(preset("preset:japan-koi"), Some("japan-koi"));
        assert_eq!(preset(FROM_LOOK), Some(""));
        assert_eq!(preset("aurora"), None);
        let fx = super::super::profile::Effects { layers: vec![super::super::profile::Layer { kind: "koi".into(), ..Default::default() }], ..Default::default() };
        assert!(still(&fx).layers.iter().all(|l| l.react == Some(false)));
    }

    #[test]
    fn a_preset_lights_the_deck_in_its_own_colour() {
        use super::super::profile::{Effects, Layer};
        let fx = Effects { layers: vec![Layer { kind: "hearth".into(), ..Layer::default() }], ..Effects::default() };
        assert_eq!(tint_of(&fx).as_deref(), Some("#ff8a1e"));
        // a profile's own look brings the colours it was saved with
        assert_eq!(tint_of(&Effects { lights: Some(vec!["#123456".into()]), ..fx }).as_deref(), Some("#123456"));
        assert_eq!(tint_of(&Effects::default()), None);
    }

    #[test]
    fn a_picture_of_the_users_is_a_screensaver() {
        assert_eq!(picture("picture:3fa9.gif"), Some("3fa9.gif"));
        assert!(known("picture:3fa9.gif"));
        // never a path, never nothing
        for bad in ["picture:", "picture:../x.png", "picture:C:\\x.png", "3fa9.gif"] {
            assert!(picture(bad).is_none(), "{bad}");
        }
        assert!(scene("picture:3fa9.gif").is_none() && preset("picture:3fa9.gif").is_none());
    }
}
