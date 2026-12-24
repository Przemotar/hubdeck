//! The styles a key wears whole (`Look::skin`): film, glitch, neon, glass, pumpkin.

use super::*;

/// The colour a key lights up in: its icon's, or its ground's where the icon has none (white neon on a blue key said nothing of the key).
pub(super) fn key_tone(look: &Look) -> String {
    let ink = color(look.icon_color.as_ref(), &color(look.fg.as_ref(), DEFAULT_FG));
    let bg = color(look.bg.as_ref(), DEFAULT_BG);
    if super::super::house::hue_of(&ink).is_none() && super::super::house::hue_of(&bg).is_some() { mix(&bg, "#ffffff", 0.18) } else { ink }
}

/// The styles a key can wear whole (`Look::skin`).
pub const SKINS: &[&str] = &["film", "glitch", "neon", "glass", "pumpkin"];

/// The look a skin draws its key from: its own colors in place of the key's, with the key's
/// color kept as a tint (film's paper, glitch's and neon's dark) and its accent for the light.
pub(super) fn skinned(look: &Look, skin: &str, accent: &str) -> Look {
    let bg = color(look.bg.as_ref(), DEFAULT_BG);
    let plain = Look { style: None, gloss: None, pattern: None, bg2: None, ..look.clone() };
    match skin {
        "film" => Look { bg: Some(mix(&bg, "#ece4d2", 0.84)), fg: Some(FILM_INK.into()), icon_color: Some(FILM_INK.into()), label_effect: None, ..plain },
        "glitch" => Look { bg: Some(mix(&bg, "#07080f", 0.86)), fg: Some("#f4f6ff".into()), icon_color: Some(mix(accent, "#ffffff", 0.55)), label_effect: None, ..plain },
        // Halloween: the icon and the label lit from inside like a carved pumpkin, on a dark key
        "pumpkin" => Look { bg: Some(mix(&bg, "#0b0710", 0.9)), fg: Some("#ffd27a".into()), icon_color: Some("#ffe3a3".into()), label_effect: None, ..plain },
        "neon" => Look {
            bg: Some(mix(&bg, "#050509", 0.95)),
            fg: Some(mix(accent, "#ffffff", 0.8)),
            icon_color: Some(mix(accent, "#ffffff", 0.78)),
            label_effect: None,
            // labels stay inside the tube
            inset: 3.0,
            ..plain
        },
        // glass keeps the key's own color: it is the glass's tint
        _ => Look { label_effect: None, ..plain },
    }
}

pub(super) const FILM_INK: &str = "#16130f";

/// A skin's layers round the key's content: what goes under it (light, texture), a filter its
/// icon and label are drawn through (`{}` stands for them), and what goes over it.
pub(super) fn skin_layers(skin: &str, look: &Look, s: f32, accent: &str) -> (String, String, String) {
    let tag = &accent[1..];
    let grain = |id: &str, freq: f32, alpha: f32, seed: u32| {
        format!(
            r#"<filter id="{id}" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="{freq}" numOctaves="2" seed="{seed}" stitchTiles="stitch"/><feColorMatrix type="saturate" values="0"/><feComponentTransfer><feFuncA type="table" tableValues="0 {alpha}"/></feComponentTransfer></filter>"#
        )
    };
    match skin {
        // an old film frame (as Matinee's pack): a spotlight on paper, black corners, grain,
        // scratches and dust; the icon and the label in worn ink
        "film" => (
            format!(
                r##"<defs><radialGradient id="kfilml" cx="0.5" cy="0.44" r="0.74"><stop offset="0" stop-color="#fffaf0" stop-opacity="0.6"/><stop offset="0.5" stop-color="#fffaf0" stop-opacity="0"/><stop offset="0.78" stop-color="#000" stop-opacity="0.32"/><stop offset="1" stop-color="#000" stop-opacity="0.85"/></radialGradient>{g}</defs><rect width="{s}" height="{s}" fill="url(#kfilml)"/><rect width="{s}" height="{s}" filter="url(#kfilmg)" opacity="0.55"/><path d="M9 21h1.2v1.2h-1.2zM62 48h1.4v1h-1.4zM47 9h1v1.6h-1zM20 63h1.6v1.2h-1.6z" fill="#000" fill-opacity="0.45"/>"##,
                g = grain("kfilmg", 1.15, 0.6, 7)
            ),
            r#"<defs><filter id="kfilmi" x="-10%" y="-10%" width="120%" height="120%"><feColorMatrix type="saturate" values="0" result="m"/><feTurbulence type="fractalNoise" baseFrequency="0.35" numOctaves="1" seed="3" result="n"/><feDisplacementMap in="m" in2="n" scale="0.7" xChannelSelector="R" yChannelSelector="G"/></filter></defs><g filter="url(#kfilmi)">{}</g>"#.into(),
            String::new(),
        ),
        // a screen gone wrong (as the Glitch pack): the icon split into red and cyan over scan lines, torn apart for a quarter of
        // a second now and then; the label white and whole
        "glitch" => {
            let burst = (look.motion.as_deref() == Some("glitch") && look.t > 0.0).then(|| (look.t * 16.0).round() as u32 % GLITCH).filter(|n| *n < GLITCH_BURST);
            let apart = burst.map_or(1.2, |n| 2.2 + 1.6 * rand(n, 31));
            let split = format!(
                r#"<filter id="kgli" x="-20%" y="-20%" width="140%" height="140%"><feColorMatrix in="SourceGraphic" type="matrix" values="1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0" result="r"/><feOffset in="r" dx="-{apart:.1}" result="r2"/><feColorMatrix in="SourceGraphic" type="matrix" values="0 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 1 0" result="c"/><feOffset in="c" dx="{apart:.1}" result="c2"/><feBlend in="r2" in2="c2" mode="screen" result="rc"/><feGaussianBlur in="SourceGraphic" stdDeviation="2.6" result="b"/><feComponentTransfer in="b" result="glow"><feFuncA type="linear" slope="0.5"/></feComponentTransfer><feMerge><feMergeNode in="glow"/><feMergeNode in="rc"/></feMerge></filter>"#
            );
            let icon = match burst {
                // three bands of the icon, each moved its own way
                Some(n) => (0..3u32)
                    .map(|k| {
                        let (y, h) = ([0.0, 17.0, 31.0][k as usize], [17.0, 14.0, 41.0][k as usize]);
                        let dx = (rand(n, 40 + k) - 0.5) * 15.0;
                        format!(r#"<defs><clipPath id="kglb{k}"><rect x="-20" y="{y}" width="112" height="{h}"/></clipPath></defs><g transform="translate({dx:.1} 0)"><g clip-path="url(#kglb{k})"><g filter="url(#kgli)">{{}}</g></g></g>"#)
                    })
                    .collect::<String>(),
                None => r#"<g filter="url(#kgli)">{}</g>"#.to_string(),
            };
            (
                format!(
                    r##"<defs><radialGradient id="kgl{tag}" cx="0.5" cy="0.4" r="0.62"><stop offset="0" stop-color="{accent}" stop-opacity="0.34"/><stop offset="1" stop-color="{accent}" stop-opacity="0"/></radialGradient><pattern id="kscan" width="4" height="3" patternUnits="userSpaceOnUse"><rect width="4" height="1" fill="#000" fill-opacity="0.42"/></pattern><radialGradient id="kcrt" cx="0.5" cy="0.5" r="0.74"><stop offset="0.6" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.6"/></radialGradient></defs><rect width="{s}" height="{s}" fill="url(#kgl{tag})"/><rect width="{s}" height="{s}" fill="url(#kscan)"/><rect width="{s}" height="{s}" fill="url(#kcrt)"/>"##
                ),
                format!("<defs>{split}</defs>{icon}"),
                String::new(),
            )
        }
        // a carved pumpkin: candle light rising from below, the dark of the shell at the edges,
        // and the icon and the label glowing orange from inside with a hot yellow core
        "pumpkin" => (
            r##"<defs><radialGradient id="kpumpl" cx="0.5" cy="0.95" r="0.85"><stop offset="0" stop-color="#ff7a1a" stop-opacity="0.38"/><stop offset="0.55" stop-color="#b8360a" stop-opacity="0.12"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient><radialGradient id="kpumpv" cx="0.5" cy="0.5" r="0.72"><stop offset="0.6" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.6"/></radialGradient></defs><rect width="72" height="72" fill="url(#kpumpl)"/><rect width="72" height="72" fill="url(#kpumpv)"/>"##.into(),
            r##"<defs><filter id="kpumpi" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur in="SourceAlpha" stdDeviation="3.2" result="b1"/><feFlood flood-color="#ff6a00" flood-opacity="0.95"/><feComposite in2="b1" operator="in" result="g1"/><feGaussianBlur in="SourceAlpha" stdDeviation="1.0" result="b2"/><feFlood flood-color="#ffae3b"/><feComposite in2="b2" operator="in" result="g2"/><feMerge><feMergeNode in="g1"/><feMergeNode in="g1"/><feMergeNode in="g2"/><feMergeNode in="SourceGraphic"/></feMerge></filter></defs><g filter="url(#kpumpi)">{}</g>"##.into(),
            String::new(),
        ),
        // a neon sign on a dark wall: a tube round the key, the icon and the label glowing in the
        // key's accent, the light falling on the wall behind them
        "neon" => (
            format!(
                r##"<defs><radialGradient id="kneonw{tag}" cx="0.5" cy="0.42" r="0.6"><stop offset="0" stop-color="{accent}" stop-opacity="0.26"/><stop offset="1" stop-color="{accent}" stop-opacity="0.03"/></radialGradient></defs><rect width="{s}" height="{s}" fill="url(#kneonw{tag})"/>{halo}<rect x="4" y="4" width="{w}" height="{w}" rx="10" fill="none" stroke="{accent}" stroke-width="2.6"/><rect x="4" y="4" width="{w}" height="{w}" rx="10" fill="none" stroke="{core}" stroke-opacity="0.9" stroke-width="0.9"/>"##,
                w = s - 8.0,
                core = mix(accent, "#ffffff", 0.75),
                // the tube's light on the wall, without a filter
                halo = [(11.0, 0.05), (8.5, 0.08), (6.2, 0.12), (4.4, 0.2)].iter().map(|(wide, o)| format!(r##"<rect x="4" y="4" width="{w}" height="{w}" rx="10" fill="none" stroke="{accent}" stroke-opacity="{o}" stroke-width="{wide}"/>"##, w = s - 8.0)).collect::<String>()
            ),
            format!(
                r#"<defs><filter id="kneoni{tag}" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur in="SourceAlpha" stdDeviation="3.8" result="b1"/><feFlood flood-color="{accent}" flood-opacity="0.85"/><feComposite in2="b1" operator="in" result="g1"/><feMorphology in="SourceAlpha" operator="dilate" radius="0.7" result="d"/><feGaussianBlur in="d" stdDeviation="0.55" result="b2"/><feFlood flood-color="{accent}"/><feComposite in2="b2" operator="in" result="g2"/><feMerge><feMergeNode in="g1"/><feMergeNode in="g2"/><feMergeNode in="SourceGraphic"/></feMerge></filter></defs><g filter="url(#kneoni{tag})">{{}}</g>"#
            ),
            String::new(),
        ),
        // a glass keycap: the key's color lit from below, a bevel catching the light at the top
        // and a curved reflection over the upper half; the icon and the label stand out by a shadow
        _ => {
            let bg = color(look.bg.as_ref(), DEFAULT_BG);
            let (top, bottom) = (mix(&bg, "#ffffff", 0.2), mix(&bg, "#000000", 0.45));
            let id = format!("kglass{}", &bg[1..]);
            (
                format!(
                    r##"<defs><linearGradient id="{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient><radialGradient id="{id}u" cx="0.5" cy="1.05" r="0.6"><stop offset="0" stop-color="{accent}" stop-opacity="0.45"/><stop offset="1" stop-color="{accent}" stop-opacity="0"/></radialGradient></defs><rect width="{s}" height="{s}" fill="url(#{id})"/><rect width="{s}" height="{s}" fill="url(#{id}u)"/>"##
                ),
                r##"<defs><filter id="kglassi" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="1.6" stdDeviation="1.4" flood-color="#000" flood-opacity="0.55"/></filter></defs><g filter="url(#kglassi)">{}</g>"##.into(),
                format!(
                    r##"<defs><linearGradient id="kglassr" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.3"/><stop offset="1" stop-color="#fff" stop-opacity="0.02"/></linearGradient><linearGradient id="kglassb" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.6"/><stop offset="0.35" stop-color="#fff" stop-opacity="0.08"/><stop offset="0.75" stop-color="#000" stop-opacity="0.05"/><stop offset="1" stop-color="#000" stop-opacity="0.45"/></linearGradient></defs><path d="M3 12Q3 3 12 3H60Q69 3 69 12V24Q36 33 3 24Z" fill="url(#kglassr)"/><rect x="1.5" y="1.5" width="{w}" height="{w}" rx="10" fill="none" stroke="url(#kglassb)" stroke-width="1.6"/>"##,
                    w = s - 3.0
                ),
            )
        }
    }
}
