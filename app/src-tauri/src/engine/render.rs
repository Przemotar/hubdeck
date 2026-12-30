//! Key and dial images. Each image is an SVG built from the binding's look; the same SVG is the
//! live preview in the settings window, and resvg rasterises it for the hardware, so the preview
//! and the device always match.

use super::faces;
use super::solid::Material;
use std::io::Cursor;

use resvg::{tiny_skia, usvg};

use super::game_icons::GAME_ICONS;
use super::icons::ICONS;
use super::profile::Look;

mod decor;
mod dials;
mod draw;
#[cfg(test)]
mod look_editor;
mod panel;
mod skins;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod timing;
pub use decor::*;
pub use dials::*;
pub use draw::*;
pub use panel::*;
pub use skins::*;

/// HubDeck's own letters (Outfit, SIL Open Font License; the owner's pick, 2026-12-21), and IBM Plex Sans, its own
/// until 0.3.0: still there for who chose it, and for Greek and Cyrillic, which Outfit lacks.
const FONTS_OWN: [&[u8]; 3] =
    [include_bytes!("../../assets/fonts/Outfit-SemiBold.ttf"), include_bytes!("../../assets/fonts/Outfit-Medium.ttf"), include_bytes!("../../assets/fonts/IBMPlexSans-SemiBold.ttf")];
pub const FONT_FAMILY: &str = "Outfit";

/// The fonts images are drawn with: HubDeck's own and the computer's, loaded once (memory-mapped,
/// so the system's fonts cost address space, not memory). A letter HubDeck's font lacks (Japanese,
/// Chinese, Korean...) comes from a system font that has it (Discussions #3, 2026-10-18).
static FONTS: std::sync::LazyLock<std::sync::Arc<usvg::fontdb::Database>> = std::sync::LazyLock::new(|| {
    let started = std::time::Instant::now();
    let mut db = usvg::fontdb::Database::new();
    for own in FONTS_OWN {
        db.load_font_data(own.to_vec());
    }
    db.load_system_fonts();
    log::info!("fonts: {} faces in {:.0?}", db.len(), started.elapsed());
    std::sync::Arc::new(db)
});

/// Settings > Screens: the font for text on the deck (None = HubDeck's own).
#[cfg(not(test))]
static DECK_FONT: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);
// one per test thread: a test that picks a font must not change the text of tests drawing beside
// it (a test failed one run in two, 2026-10-18)
#[cfg(test)]
thread_local! {
    static DECK_FONT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Use `family` for text on the deck; one this computer does not have falls back to HubDeck's own.
pub fn set_deck_font(family: Option<&str>) {
    let family = known_font(family);
    #[cfg(not(test))]
    {
        *DECK_FONT.write().unwrap_or_else(|e| e.into_inner()) = family;
    }
    #[cfg(test)]
    DECK_FONT.with(|f| *f.borrow_mut() = family);
}

fn known_font(family: Option<&str>) -> Option<String> {
    family.map(str::trim).filter(|f| !f.is_empty() && *f != FONT_FAMILY && deck_fonts().iter().any(|x| x == f)).map(str::to_string)
}

/// How a hub with icons and letters of its own is drawn (`hubs::TextStyle`).
struct OwnText {
    of: super::hubs::TextStyle,
    material: Material,
    app_icons: &'static str,
    font: Option<String>,
}

thread_local! {
    /// The looks of the hubs that have their own, and the one being drawn now: over the settings above, and for the engine's thread
    /// alone, as the window draws its samples on others.
    static OWN_TEXT: std::cell::RefCell<(Vec<OwnText>, Option<usize>)> = const { std::cell::RefCell::new((Vec::new(), None)) };
}

/// What this thread draws from now on is for a hub with these icons and letters; None: as the settings say.
pub fn own_text(style: Option<&super::hubs::TextStyle>) {
    OWN_TEXT.with(|o| {
        let (made, now) = &mut *o.borrow_mut();
        *now = style.map(|s| {
            made.iter().position(|t| t.of == *s).unwrap_or_else(|| {
                // one for each hub, and what was tried before
                if made.len() >= 16 {
                    made.clear();
                }
                made.push(OwnText { of: s.clone(), material: Material::of(&s.icon_material), app_icons: icons_shown(&s.app_icons), font: known_font(s.deck_font.as_deref()) });
                made.len() - 1
            })
        });
    });
}

fn of_own<T>(get: impl FnOnce(&OwnText) -> T) -> Option<T> {
    OWN_TEXT.with(|o| {
        let (made, now) = &*o.borrow();
        now.and_then(|i| made.get(i)).map(get)
    })
}

thread_local! {
    /// The font of the key being drawn now (`Look::font`), over the deck's font.
    static KEY_FONT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Whether this computer has the font family `name`.
pub fn has_font(name: &str) -> bool {
    name == FONT_FAMILY || FONTS.faces().any(|f| f.families.iter().any(|(n, _)| n == name))
}

/// The key's own font while a key is drawn; back to the deck's when dropped.
struct KeyFont;

impl KeyFont {
    fn set(family: Option<&str>) -> Self {
        let family = family.map(str::trim).filter(|f| !f.is_empty() && has_font(f)).map(str::to_string);
        KEY_FONT.with(|k| *k.borrow_mut() = family);
        KeyFont
    }
}

impl Drop for KeyFont {
    fn drop(&mut self) {
        KEY_FONT.with(|k| *k.borrow_mut() = None);
    }
}

/// The font family text on the deck is drawn in, ready for an SVG attribute.
pub fn font_family() -> String {
    if let Some(f) = KEY_FONT.with(|k| k.borrow().clone()) {
        return escape(&f);
    }
    if let Some(own) = of_own(|t| t.font.clone()) {
        return own.map_or_else(|| FONT_FAMILY.to_string(), |f| escape(&f));
    }
    #[cfg(not(test))]
    let chosen = DECK_FONT.read().unwrap_or_else(|e| e.into_inner()).clone();
    #[cfg(test)]
    let chosen = DECK_FONT.with(|f| f.borrow().clone());
    match chosen.as_deref() {
        Some(f) => escape(f),
        None => FONT_FAMILY.to_string(),
    }
}

/// The font families on this computer, by name (for the list in Settings > Screens).
pub fn deck_fonts() -> Vec<String> {
    let mut names: Vec<String> = FONTS.faces().filter_map(|f| f.families.first().map(|(name, _)| name.clone())).filter(|n| !n.starts_with('@') && !n.trim().is_empty()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}
pub const DEFAULT_BG: &str = "#1f1d26";
pub const DEFAULT_FG: &str = "#f0eef6";
pub const KEY_PX: u32 = 72;
pub const DIAL_PX: u32 = 240;

/// Game icons are named `game:<name>` in looks.
pub const GAME_PREFIX: &str = "game:";

pub fn icon_svg(name: &str) -> Option<&'static str> {
    match name.strip_prefix(GAME_PREFIX) {
        Some(game) => GAME_ICONS.iter().find(|(n, _)| *n == game).map(|(_, svg)| *svg),
        None => ICONS.iter().find(|(n, _)| *n == name).map(|(_, svg)| *svg),
    }
}

/// The drawing inside an icon's `<svg>` element (paths, circles...).
pub(super) fn icon_body(name: &str) -> Option<&'static str> {
    let svg = icon_svg(name)?;
    let start = svg.find("<svg")?;
    let open_end = start + svg[start..].find('>')? + 1;
    let close = svg.rfind("</svg>")?;
    Some(&svg[open_end..close])
}

pub(super) fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Accept only `#rgb` / `#rrggbb` so user input cannot inject markup.
pub(super) fn color(value: Option<&String>, fallback: &str) -> String {
    match value {
        Some(v) if v.len() <= 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit()) && matches!(v.len(), 4 | 7) => v.clone(),
        _ => fallback.to_string(),
    }
}

/// `#rgb` / `#rrggbb` as (r, g, b); None for anything else.
pub(super) fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#')?;
    let v = |s: &str| u8::from_str_radix(s, 16).ok();
    match h.len() {
        3 => Some((v(&h[0..1].repeat(2))?, v(&h[1..2].repeat(2))?, v(&h[2..3].repeat(2))?)),
        6 => Some((v(&h[0..2])?, v(&h[2..4])?, v(&h[4..6])?)),
        _ => None,
    }
}

/// `a` moved `t` (0..=1) of the way toward `b`.
pub(super) fn mix(a: &str, b: &str, t: f32) -> String {
    let (Some(x), Some(y)) = (rgb(a), rgb(b)) else { return a.to_string() };
    let m = |p: u8, q: u8| (p as f32 + (q as f32 - p as f32) * t).round() as u8;
    format!("#{:02x}{:02x}{:02x}", m(x.0, y.0), m(x.1, y.1), m(x.2, y.2))
}

fn art(look: &Look, x: f32, y: f32, size: f32) -> String {
    look.art.as_ref().map(|a| format!(r#"<g transform="translate({x:.2} {y:.2}) scale({:.4})">{a}</g>"#, size / 48.0)).unwrap_or_default()
}

fn icon(name: &str, x: f32, y: f32, size: f32, fg: &str) -> String {
    // game icons are filled shapes on a 512 grid; the others are 24 px line drawings
    if name.starts_with(GAME_PREFIX) {
        return match icon_body(name) {
            Some(body) => format!(r#"<g transform="translate({x} {y}) scale({s})" fill="{fg}">{body}</g>"#, s = size / 512.0),
            None => String::new(),
        };
    }
    match icon_body(name) {
        Some(body) => format!(r#"<g transform="translate({x} {y}) scale({s})" fill="none" stroke="{fg}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</g>"#, s = size / 24.0),
        None => String::new(),
    }
}

/// A caption at the top of a dial image (the dial gallery), turned like the rest of the image.
pub fn with_caption(svg: &str, caption: &str, rotation: i32) -> String {
    let c = DIAL_PX as f32 / 2.0;
    let (rows, px) = fit(caption, 17.0, 12.0, 2.0 * dial_chord(40.0) - 30.0, false);
    let w = text_width(&rows[0], px) + 24.0;
    let pill = format!(
        r##"<g transform="rotate({rotation} {c} {c})"><rect x="{x}" y="22" width="{w}" height="{h}" rx="{r}" fill="#000" fill-opacity="0.6"/>{t}</g>"##,
        x = c - w / 2.0,
        h = px + 12.0,
        r = (px + 12.0) / 2.0,
        t = text(c, 22.0 + 6.0 + px * 0.82, px, "#e6e4ee", &rows[0])
    );
    match svg.rfind("</svg>") {
        Some(end) => format!("{}{pill}</svg>", &svg[..end]),
        None => svg.to_string(),
    }
}

/// A ring around the dial's edge on top of what it shows (the tour points at the dial with it).
pub fn with_ring(svg: &str, color: &str) -> String {
    let c = DIAL_PX as f32 / 2.0;
    let ring = format!(r##"<circle cx="{c}" cy="{c}" r="{r}" fill="none" stroke="{color}" stroke-width="12"/>"##, r = c - 6.0);
    match svg.rfind("</svg>") {
        Some(end) => format!("{}{ring}</svg>", &svg[..end]),
        None => svg.to_string(),
    }
}

/// Lights to the music on the dial (owner, 2026-10-19): a ring round its edge in `color`, as bright as the edge's flash (`level`
/// 0..1, in tenths so a steady glow draws nothing new).
pub fn with_music_ring(svg: &str, color: &str, level: f32) -> String {
    let level = (level.clamp(0.0, 1.0) * 10.0).round() / 10.0;
    if level <= 0.0 {
        return svg.to_string();
    }
    let c = DIAL_PX as f32 / 2.0;
    let ring = format!(r##"<circle cx="{c}" cy="{c}" r="{r}" fill="none" stroke="{color}" stroke-width="10" opacity="{level}"/>"##, r = c - 5.0);
    match svg.rfind("</svg>") {
        Some(end) => format!("{}{ring}</svg>", &svg[..end]),
        None => svg.to_string(),
    }
}

/// Deck look: what HubDeck's own icons are made of (`solid.rs`): `enamel`, `glass`, `clay`, `line`.
#[cfg(not(test))]
static MATERIAL: std::sync::RwLock<Material> = std::sync::RwLock::new(Material::Enamel);
// one per test thread, as the font is; the plain line unless a test asks for more
#[cfg(test)]
thread_local! {
    static MATERIAL: std::cell::Cell<Material> = const { std::cell::Cell::new(Material::Line) };
}

pub fn set_icon_material(name: &str) {
    #[cfg(not(test))]
    {
        *MATERIAL.write().unwrap_or_else(|e| e.into_inner()) = Material::of(name);
    }
    #[cfg(test)]
    MATERIAL.with(|m| m.set(Material::of(name)));
}

fn material() -> Material {
    if let Some(own) = of_own(|t| t.material) {
        return own;
    }
    #[cfg(not(test))]
    return *MATERIAL.read().unwrap_or_else(|e| e.into_inner());
    #[cfg(test)]
    MATERIAL.with(|m| m.get())
}

/// What a key's icons are made of: a key with a style of its own keeps the line it was drawn for.
fn key_material(look: &Look) -> Material {
    if look.skin.is_some() || look.style.as_deref() == Some("outline") || black_on_light(look) { Material::Line } else { material() }
}

/// A black icon on a light key: as a body it came out grey, 3.9 in contrast where the line has 20.9 (2026-12-23, against 0.2.9). On a
/// dark key the grey body is what makes it seen.
fn black_on_light(look: &Look) -> bool {
    let light = |hex: Option<&String>| {
        let h = hex?.strip_prefix('#').filter(|h| h.len() == 6)?;
        let c = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(f32::from);
        Some((0.2126 * c(0)? + 0.7152 * c(2)? + 0.0722 * c(4)?) / 255.0)
    };
    light(look.bg.as_ref()).is_some_and(|l| l > 0.6) && light(look.icon_color.as_ref().or(look.fg.as_ref())).is_some_and(|l| l < 0.12)
}

/// An icon as a solid object in the square an [`icon`] of the same size takes; the plain line where it cannot be one.
fn solid_icon(name: &str, x: f32, y: f32, size: f32, fg: &str, of: Material, lit: Option<bool>) -> String {
    let side = size * super::solid::ROOM;
    let made = (of != Material::Line)
        .then(|| icon_body(name))
        .flatten()
        .and_then(|body| super::solid::picture(name, body, name.starts_with(GAME_PREFIX), fg, of, ((side * 2.0).ceil() as u32).min(largest()), lit));
    match made {
        Some(uri) => format!(r#"<image href="{uri}" x="{}" y="{}" width="{side}" height="{side}"/>"#, x - (side - size) / 2.0, y - (side - size) / 2.0),
        None if lit == Some(false) => format!(r#"<g opacity="0.55">{}</g>"#, icon(name, x, y, size, fg)),
        None => icon(name, x, y, size, fg),
    }
}

/// Draws the icons of these looks once, in the background: a solid icon takes about 15 ms the first time and
/// nothing after it, so a page turned for the first time does not wait for fifteen of them.
pub fn warm_icons(looks: Vec<Look>) {
    if material() == Material::Line {
        return;
    }
    let _ = std::thread::Builder::new().name("icons".into()).spawn(move || {
        let started = std::time::Instant::now();
        let mut seen = std::collections::HashSet::new();
        for look in looks {
            // as many as are kept, with room for what changes
            if seen.len() >= 150 {
                break;
            }
            // one key for each icon in its colour, with and without a label: the two sizes it stands in
            if look.icon.is_some() && seen.insert((look.icon.clone(), look.icon_color.clone(), look.fg.clone(), look.label.is_some(), look.icon_size.clone())) {
                let _ = key_svg(&look, 0);
            }
        }
        log::info!("icons: {} drawn ahead in {:.0?}", seen.len(), started.elapsed());
    });
}

/// These icons as the deck draws them, for the icon picker: their pictures by name. Empty for the plain line, which
/// the window draws itself. Some milliseconds each: for a thread that may block.
pub fn icon_pictures(names: &[String]) -> Vec<(String, String)> {
    let of = material();
    let color = super::house::icon_color(258.0);
    let one = |name: &String| Some((name.clone(), super::solid::once(name, icon_body(name)?, name.starts_with(GAME_PREFIX), &color, of, 56)?));
    names.iter().filter(|_| of != Material::Line).filter_map(one).collect()
}

/// The largest picture of an icon, px a side; smaller ones for the window's demo, whose file goes to the site.
#[cfg(not(test))]
fn largest() -> u32 {
    168
}
#[cfg(test)]
thread_local! {
    static LARGEST: std::cell::Cell<u32> = const { std::cell::Cell::new(168) };
}
#[cfg(test)]
fn largest() -> u32 {
    LARGEST.with(|l| l.get())
}
#[cfg(test)]
pub fn set_largest_icon(px: u32) {
    LARGEST.with(|l| l.set(px));
}

/// Three icons in each material, as pictures for the window.
pub fn material_samples() -> Vec<(&'static str, Vec<String>)> {
    use super::house::{hue, icon_color};
    use base64::Engine as _;
    ["enamel", "glass", "clay", "line"]
        .into_iter()
        .map(|m| {
            let icons = [("heart", hue::MEDIA), ("camera", hue::SHOW), ("mic", hue::MIC)];
            let drawn = icons.map(|(name, h)| {
                let svg =
                    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="56" height="56" viewBox="0 0 56 56">{}</svg>"#, solid_icon(name, 4.0, 4.0, 48.0, &icon_color(h), Material::of(m), None));
                format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(svg))
            });
            (m, drawn.to_vec())
        })
        .collect()
}

/// An icon in the deck's material on the dial, `size` px a side.
pub(super) fn solid_mark(name: &str, x: f32, y: f32, size: f32, fg: &str) -> String {
    solid_icon(name, x, y, size, fg, material(), None)
}

/// Settings > Screens: how app icons on Auto show (`icon`, `fill`, `fillLabel`).
static APP_ICONS: std::sync::Mutex<&'static str> = std::sync::Mutex::new("fillLabel");

pub fn set_app_icons(mode: &str) {
    *APP_ICONS.lock().unwrap_or_else(|e| e.into_inner()) = icons_shown(mode);
}

fn icons_shown(mode: &str) -> &'static str {
    match mode {
        "fill" => "fill",
        "fillLabel" => "fillLabel",
        _ => "icon",
    }
}

fn app_icons() -> &'static str {
    if let Some(own) = of_own(|t| t.app_icons) {
        return own;
    }
    *APP_ICONS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the look's picture stands like an icon (chosen, or a logo on Auto while app icons show
/// as icons).
fn picture_as_icon(look: &Look) -> bool {
    match look.fit.as_deref() {
        Some("icon") => true,
        Some("fill") => false,
        _ => app_icons() == "icon" && look.image.as_deref().is_some_and(super::images::is_icon),
    }
}

/// The label drawn over a picture: none for a logo on Auto when app icons fill the key without
/// their name.
fn picture_label<'a>(look: &Look, label: &'a str) -> &'a str {
    if look.fit.is_none() && app_icons() == "fill" && look.image.as_deref().is_some_and(super::images::is_icon) { "" } else { label }
}

/// An app's icon or a logo in an icon's place.
fn logo_image(uri: &str, x: f32, y: f32, size: f32) -> String {
    format!(r#"<image href="{uri}" x="{x}" y="{y}" width="{size}" height="{size}" preserveAspectRatio="xMidYMid meet"/>"#)
}

pub(super) fn text(x: f32, y: f32, size: f32, fg: &str, content: &str) -> String {
    let family = font_family();
    format!(r#"<text x="{x}" y="{y}" font-family="{family}" font-weight="600" font-size="{size}" fill="{fg}" text-anchor="middle">{}</text>"#, escape(content))
}

/// Width of `content` in px at `size`, measured with the font the images are drawn in (the shaped
/// text's bounding box; cached per text).
pub(super) fn text_width(content: &str, size: f32) -> f32 {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static OPTIONS: OnceLock<usvg::Options<'static>> = OnceLock::new();
    static WIDTHS: OnceLock<Mutex<HashMap<String, f32>>> = OnceLock::new();
    if content.trim().is_empty() {
        return 0.0;
    }
    let widths = WIDTHS.get_or_init(Default::default);
    let family = font_family();
    // per font: another font has other widths
    let key = format!("{family}\u{0}{content}");
    if let Some(w) = widths.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return w * size / 100.0;
    }
    let options = OPTIONS.get_or_init(|| Renderer::default().options);
    let svg =
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="20000" height="200"><text x="10" y="150" font-family="{family}" font-weight="600" font-size="100">{}</text></svg>"#, escape(content));
    // if shaping fails, a fair guess for this font: about 0.58 em a character
    let w = usvg::Tree::from_str(&svg, options).map(|t| t.root().abs_bounding_box().width()).unwrap_or(content.chars().count() as f32 * 58.0);
    let mut cache = widths.lock().unwrap_or_else(|e| e.into_inner());
    if cache.len() > 2000 {
        cache.clear(); // live values change; keep the cache small
    }
    cache.insert(key, w);
    w * size / 100.0
}

/// `content` cut to fit `max_w` at `size`, ending in "…".
fn ellipsize(content: &str, size: f32, max_w: f32) -> String {
    if text_width(content, size) <= max_w {
        return content.to_string();
    }
    let chars: Vec<char> = content.chars().collect();
    for n in (1..chars.len()).rev() {
        let cut = format!("{}…", chars[..n].iter().collect::<String>().trim_end());
        if text_width(&cut, size) <= max_w {
            return cut;
        }
    }
    "…".into()
}

/// How a label fits a width: one line at `size` when it fits; else smaller, down to `min`; or (when
/// `two_lines` and it reads bigger) two lines split between words; else cut with "…" at `min`.
/// Returns the lines and their font size.
pub(super) fn fit(label: &str, size: f32, min: f32, max_w: f32, two_lines: bool) -> (Vec<String>, f32) {
    let w = text_width(label, size);
    if w <= max_w {
        return (vec![label.to_string()], size);
    }
    let one = size * max_w / w;
    let words: Vec<&str> = label.split_whitespace().collect();
    if two_lines && words.len() > 1 {
        // the split whose longer line is shortest
        let longer = |(a, b): &(String, String)| text_width(a, size).max(text_width(b, size));
        let split = (1..words.len()).map(|i| (words[..i].join(" "), words[i..].join(" "))).min_by(|x, y| longer(x).total_cmp(&longer(y))).expect("two words or more");
        let two = (size * max_w / longer(&split)).min(size);
        if two >= min && two > one * 1.15 {
            return (vec![split.0, split.1], two);
        }
        if one < min {
            let two = two.max(min);
            return (vec![ellipsize(&split.0, two, max_w), ellipsize(&split.1, two, max_w)], two);
        }
    }
    if one >= min { (vec![label.to_string()], one) } else { (vec![ellipsize(label, min, max_w)], min) }
}

/// Lines of text centred on `x`; the first baseline at `y`, the next ones `gap` em below.
fn lines(x: f32, y: f32, size: f32, gap: f32, fg: &str, rows: &[String]) -> String {
    rows.iter().enumerate().map(|(i, l)| text(x, y + i as f32 * size * gap, size, fg, l)).collect()
}

/// Half the width of the round dial screen at height `y` (text near its top or bottom has less room).
pub(super) fn dial_chord(y: f32) -> f32 {
    let r = DIAL_PX as f32 / 2.0;
    let dy = (y - r).abs().min(r);
    (r * r - dy * dy).sqrt()
}

/// A label on its own: bigger when short, smaller or over two lines when long, cut with "…" when
/// even that does not fit. `max_w`: the width it may take.
fn centered_label(label: &str, w: f32, h: f32, max_w: f32, fg: &str) -> String {
    let start = match label.chars().count() {
        0..=3 => w * 0.36,
        4..=6 => w * 0.25,
        _ => w * 0.2,
    };
    let (rows, size) = fit(label, start, w * 0.12, max_w, true);
    let gap = 1.1;
    // the block of lines centred on the middle (cap height about 0.7 em)
    let y = h / 2.0 + size * 0.35 - (rows.len() - 1) as f32 * size * gap / 2.0;
    lines(w / 2.0, y, size, gap, fg, &rows)
}

/// A picture filling a `size` square (cropped to fill, clipped to the square), with the label on a
/// dark strip at the bottom.
/// A picture filling the screen, with the label at the bottom on its own shadow; `round` (the dial):
/// the label sits higher, where the round screen is wide enough.
fn picture(uri: &str, size: f32, label: &str, fg: &str, label_px: f32, round: bool) -> String {
    let mut out = format!(r#"<svg width="{size}" height="{size}" viewBox="0 0 {size} {size}"><image href="{uri}" width="{size}" height="{size}" preserveAspectRatio="xMidYMid slice"/></svg>"#);
    if !label.is_empty() {
        let strip = label_px * 1.7;
        let top = if round { size * 0.8 - strip } else { size - strip };
        let baseline = top + strip * 0.7;
        let max_w = if round { 2.0 * dial_chord(baseline) - 16.0 } else { size - 6.0 };
        let (rows, px) = fit(label, label_px, label_px * 0.72, max_w, false);
        let label = text(size / 2.0, baseline - (label_px - px) * 0.35, px, fg, &rows[0]);
        // the label's own shadow, no strip across the picture (owner, 2026-10-30, "2 b": the grey
        // strip cut the logos; variant C)
        out += r##"<defs><filter id="ts" x="-30%" y="-80%" width="160%" height="260%"><feDropShadow dx="0" dy="0.8" stdDeviation="1.2" flood-color="#000" flood-opacity="0.95"/></filter></defs>"##;
        out += &format!(r#"<g filter="url(#ts)">{label}</g>"#);
    }
    out
}

/// The label of a key's picture alone, as [`picture`] sets it.
fn picture_name(size: f32, label: &str, fg: &str, px: f32) -> String {
    let whole = picture("", size, label, fg, px, false);
    whole.find("</svg>").map_or(String::new(), |i| whole[i + 6..].to_string())
}

/// The edge of a key whose state is on, lit in the state's colour. Over the key, so it stays whole on the living deck,
/// where a scene lets only a tint of the key's own ground through.
fn lamp_edge(look: &Look, s: f32) -> String {
    if look.lit != Some(true) || look.skin.is_some() || look.ring.is_some() {
        return String::new();
    }
    let c = color(look.icon_color.as_ref(), DEFAULT_FG);
    // soft inwards without a filter, which costs with every picture
    (0..8)
        .map(|i| (9.0 - 0.95 * i as f32, 0.04))
        .chain([(1.9, 1.0)])
        .map(|(w, o)| {
            format!(
                r#"<rect x="{x}" y="{x}" width="{side}" height="{side}" rx="{r}" fill="none" stroke="{c}" stroke-opacity="{o}" stroke-width="{w}"/>"#,
                x = w / 2.0,
                side = s - w,
                r = 11.0 - w / 2.0
            )
        })
        .collect()
}

/// What sits over a key's drawing: a light frame while a press is acknowledged, a red corner
/// with an "!" after a failed press. Inside the turned group, so the corner is top right as read.
fn key_marks(look: &Look, s: f32) -> String {
    let mut out = String::new();
    if look.failed {
        out += &format!(
            r##"<path d="M{a} 0H{s}V{b}Z" fill="#f0506e"/><rect x="{x}" y="4" width="2.6" height="8" rx="1.3" fill="#fff"/><circle cx="{cx}" cy="15" r="1.5" fill="#fff"/>"##,
            a = s - 24.0,
            b = 24.0,
            x = s - 8.3,
            cx = s - 7.0
        );
    }
    if look.pressed {
        // in the key's text color, so it shows on a light key too
        let fg = color(look.fg.as_ref(), DEFAULT_FG);
        out += &format!(r##"<rect x="1.5" y="1.5" width="{w}" height="{w}" rx="10" fill="none" stroke="{fg}" stroke-opacity="0.9" stroke-width="3"/>"##, w = s - 3.0);
    }
    out
}

/// One key's drawing in a 72x72 box, turned `rotation` degrees clockwise about its centre.
fn key_body(look: &Look, rotation: i32) -> String {
    key_layers(look, rotation).concat()
}

/// A key's drawing in three layers, each turned `rotation` degrees about the key's centre: what
/// is under its content (background, pattern, pulse), the content (icon, label, picture), and
/// what is over it (finish, shine, frame, badge, the press and failure marks). A key with motion
/// is drawn layer by layer, so a new frame draws only its moving layer and the label's text,
/// the costly part, once (`panel_tiles`).
fn key_layers(look: &Look, rotation: i32) -> [String; 3] {
    let s = KEY_PX as f32;
    let (under, body, over) = key_parts(look);
    let over = over + &key_marks(look, s);
    let turn = |x: String| if x.is_empty() { x } else { format!(r#"<g transform="rotate({rotation} {c} {c})">{x}</g>"#, c = s / 2.0) };
    [turn(under), turn(body), turn(over)]
}

fn key_parts(look: &Look) -> (String, String, String) {
    let Some(skin) = look.skin.as_deref().filter(|k| SKINS.contains(k)) else {
        let (under, icon, label, over) = key_parts_plain(look);
        return (under, icon + &label, over);
    };
    let accent = if matches!(skin, "neon" | "glitch") { key_tone(look) } else { color(look.icon_color.as_ref(), &color(look.fg.as_ref(), DEFAULT_FG)) };
    // a picture filling the key keeps its label light on its dark strip, and no tube glow
    let filled = look.image.is_some() && !picture_as_icon(look);
    let mut worn = skinned(look, skin, &accent);
    if filled {
        worn.fg = look.fg.clone();
    }
    let (under, icon, label, over) = key_parts_plain(&worn);
    let (lower, filter, upper) = skin_layers(skin, look, KEY_PX as f32, &accent);
    let filter = if filled && skin == "neon" { "{}".to_string() } else { filter };
    let through = |x: &str| if x.is_empty() { String::new() } else { filter.replace("{}", x) };
    // a sign's light and a torn picture are the icon's; its label stays clean to be read
    let body = if matches!(skin, "neon" | "glitch") && !icon.is_empty() {
        through(&icon) + &label
    } else if skin == "glitch" {
        label
    } else {
        through(&(icon + &label))
    };
    (under + &lower, body, upper + &over)
}

/// What is under a key's content, its icon or picture, its label, and what is over them.
fn key_parts_plain(look: &Look) -> (String, String, String, String) {
    let _font = KeyFont::set(look.font.as_deref());
    let s = KEY_PX as f32;
    // the width a label may take (less inside a skin's frame)
    let w = s - 2.0 * look.inset;
    let shift = (look.label_dx.clamp(-36, 36), look.label_dy.clamp(-36, 36));
    let bg = color(look.bg.as_ref(), DEFAULT_BG);
    let fg = color(look.fg.as_ref(), DEFAULT_FG);
    let label = look.label.as_deref().unwrap_or("").trim();
    let (under, over) = key_background(look, s, &bg);
    let under = match look.pattern.as_deref() {
        Some(p) => {
            let offset = if look.motion.as_deref() == Some("slide") && look.t > 0.0 { slide_offset(p, look.t) } else { 0.0 };
            under + &key_pattern(p, s, &fg, look.pattern_opacity.map_or(0.18, |o| o.clamp(5, 100) as f32 / 100.0), offset)
        }
        None => under,
    };
    let (pulse, shine) = key_motion(look, s, &key_tone(look));
    let under = under + &pulse;
    let over = lamp_edge(look, s) + &over + &shine + &key_extras(look, s);
    let effect = look.label_effect.as_deref();
    let ic = color(look.icon_color.as_ref(), &fg);
    let of = key_material(look);
    // an app's icon or a logo stands where an icon would; other pictures fill the key
    let logo = look.image.as_deref().filter(|_| picture_as_icon(look)).and_then(super::images::uri);
    if logo.is_none()
        && let Some(uri) = look.image.as_deref().and_then(super::images::filled_uri)
    {
        let label = picture_label(look, label);
        // a cover may be white where its title stands: it darkens softly there, a logo stays whole (his pick of 2026-10-30)
        let shade = if look.image.as_deref() == Some(super::images::COVER_REF) && !label.is_empty() {
            format!(
                r##"<defs><linearGradient id="cvs" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#05040a" stop-opacity="0"/><stop offset="0.55" stop-color="#05040a" stop-opacity="0.62"/><stop offset="1" stop-color="#05040a" stop-opacity="0.9"/></linearGradient></defs><rect y="{}" width="{s}" height="{}" fill="url(#cvs)"/>"##,
                s * 0.42,
                s * 0.58
            )
        } else {
            String::new()
        };
        let (cover, name) = (picture(&uri, s, "", &fg, 11.5, false), picture_name(s, label, &fg, 11.5));
        return (under, cover + &shade, name, over);
    }
    if look.face {
        let (main, second) = label.split_once('\n').map(|(a, b)| (a, Some(b))).unwrap_or((label, None));
        let start = match main.chars().count() {
            0..=4 => 26.0,
            5 => 23.0,
            6..=7 => 17.0,
            _ => 14.0,
        };
        let (main_rows, size) = fit(main, start, 9.0, w - 6.0, false);
        // a share of a whole has its bar between the number and the name
        // (a battery's is told by `share`: a full one is no alarm)
        let share = second.and(main.strip_suffix('%')).and_then(|v| v.trim().parse::<f32>().ok()).filter(|_| of != Material::Line && look.share.is_none());
        if let (Some(v), Some(second)) = (share, second) {
            let tone = if v > 85.0 {
                "#ff7a5c".to_string()
            } else if v > 60.0 {
                "#ffc061".to_string()
            } else {
                ic.clone()
            };
            let (rows, px) = fit(second, 11.5, 8.0, w - 6.0, false);
            let long = 48.0 * v.clamp(0.0, 100.0) / 100.0;
            let body = text(s / 2.0, 34.0, size, &fg, &main_rows[0])
                + &format!(
                    r##"<rect x="12" y="42" width="48" height="4.6" rx="2.3" fill="#fff" fill-opacity="0.13"/><rect x="12" y="42" width="{:.1}" height="4.6" rx="2.3" fill="{tone}"/>"##,
                    long.max(4.6)
                )
                + &text(s / 2.0, 62.0, px, &fg, &rows[0]);
            return (under, String::new(), body, over);
        }
        // a time that runs out has its bar, as a load has; a clock alone a line in its colour
        if let Some(left) = look.share.filter(|_| of != Material::Line) {
            let long = 48.0 * left.clamp(0.0, 1.0);
            let (rows, px) = fit(second.unwrap_or(""), 11.5, 8.0, w - 6.0, false);
            let body = text(s / 2.0, 34.0, size, &fg, &main_rows[0])
                + &format!(
                    r##"<rect x="12" y="42" width="48" height="4.6" rx="2.3" fill="#fff" fill-opacity="0.13"/><rect x="12" y="42" width="{:.1}" height="4.6" rx="2.3" fill="{ic}"/>"##,
                    long.max(4.6)
                )
                + &text(s / 2.0, 62.0, px, &fg, rows.first().map_or("", String::as_str));
            return (under, String::new(), body, over);
        }
        let alone = second.is_none() && of != Material::Line && ic != fg;
        let y = if second.is_some() { s / 2.0 + size * 0.1 } else { s / 2.0 + size * 0.35 - if alone { 4.0 } else { 0.0 } };
        let mut body = text(s / 2.0, y, size, &fg, &main_rows[0]);
        if alone {
            body += &format!(r##"<rect x="26" y="{:.1}" width="20" height="3" rx="1.5" fill="{ic}"/>"##, y + 9.0);
        }
        if let Some(second) = second {
            let (rows, px) = fit(second, 11.0, 8.0, w - 6.0, false);
            body += &text(s / 2.0, y + 19.0, px, &fg, &rows[0]);
        }
        return (under, String::new(), body, over);
    }
    if let Some((first, second, first_on)) = &look.pair {
        return (under, icon_pair(first, second, *first_on, PAIR_ON, &fg, PAIR_OFF_OPACITY, true), String::new(), over);
    }
    let emoji = look.icon.as_deref().and_then(|i| i.strip_prefix(EMOJI_PREFIX)).filter(|e| !e.trim().is_empty());
    let icon_name = look.icon.as_deref().filter(|n| icon_svg(n).is_some());
    let scale = match look.icon_size.as_deref() {
        Some("small") => 0.7,
        Some("large") => 1.3,
        _ => 1.0,
    };
    // the icon's square, made smaller or bigger around its own centre and kept on the key
    let mark = |x: f32, y: f32, size: f32| {
        let new = (size * scale).min(s - 4.0);
        let (x, y) = ((x + (size - new) / 2.0).clamp(2.0, s - 2.0 - new), (y + (size - new) / 2.0).clamp(2.0, s - 2.0 - new));
        // moved by hand in the full editor
        let (x, y) = (x + look.icon_dx.clamp(-36, 36) as f32, y + look.icon_dy.clamp(-36, 36) as f32);
        let drawn = match (&logo, emoji, icon_name) {
            _ if look.art.is_some() => art(look, x, y, new),
            (Some(uri), _, _) => logo_image(uri, x, y, new),
            (None, Some(e), _) => emoji_mark(e, x, y, new),
            (None, None, Some(i)) => solid_icon(i, x, y, new, &ic, of, look.lit),
            _ => String::new(),
        };
        // mirrored around its own centre, so it stays where it was placed
        let drawn = if look.icon_flip && !drawn.is_empty() { format!(r#"<g transform="matrix(-1 0 0 1 {} 0)">{drawn}</g>"#, 2.0 * x + new) } else { drawn };
        // it goes down with the finger and springs back (the same picture, so nothing is drawn anew)
        let (by, down) = if look.pressed {
            (0.84, 1.5)
        } else if look.sprung {
            (1.09, -0.5)
        } else {
            return drawn;
        };
        let (cx, cy) = (x + new / 2.0, y + new / 2.0);
        if drawn.is_empty() { drawn } else { format!(r#"<g transform="translate({} {}) scale({by})">{drawn}</g>"#, cx * (1.0 - by), cy * (1.0 - by) + down) }
    };
    // solid icons and an app's own stand bigger than a line did: they carry the key
    let grand = of != Material::Line;
    let has_mark = look.art.is_some() || logo.is_some() || emoji.is_some() || icon_name.is_some();
    let size = look.label_size.map(|px| (px as f32).clamp(6.0, 30.0));
    let (icon, name) = match (look.label_pos.as_deref(), has_mark, label.is_empty()) {
        // placed as on Stream Deck: the icon in the middle, the label over it at the top, middle
        // or bottom, with a dark edge so it reads on any icon
        (Some(pos), _, false) => {
            // a label at the top keeps clear of the badge at the top right (centred, so both sides)
            let room = match (pos, badge(look)) {
                ("top", Some((_, badge_w))) => s - 2.0 * (badge_w + 6.0),
                _ => w - 6.0,
            };
            let (rows, px) = fit(label, size.unwrap_or(11.5), size.map_or(7.5, |z| z.min(7.5)), room, true);
            let gap = 1.1;
            let block = (rows.len() - 1) as f32 * px * gap;
            // the same clear edge at the top and the bottom, from the letters' tops to their tails
            // (owner, 2026-10-25: Bottom sat too low and Top too high; measured 1-6 px, on the frame)
            let edge = if look.ring.is_some() { LABEL_EDGE + 2.0 } else { LABEL_EDGE };
            let y = match pos {
                "top" => edge + px * CAP,
                "middle" => s / 2.0 + px * 0.35 - block / 2.0,
                _ => s - edge - px * TAIL - block,
            };
            (if grand { mark(14.0, 14.0, 44.0) } else { mark(16.0, 16.0, 40.0) }, label_effect(shift, effect, has_mark, &fg, |c| lines(s / 2.0, y, px, gap, c, &rows)))
        }
        (_, true, true) => (if grand { mark(10.5, 10.5, 51.0) } else { mark(16.0, 16.0, 40.0) }, String::new()),
        (_, true, false) => match fit(label, size.unwrap_or(11.5), size.map_or(9.5, |z| z.min(9.5)), w - 6.0, true) {
            (rows, px) if rows.len() == 1 && grand => {
                let (mark, y) = if logo.is_some() { (mark(12.0, 2.5, 48.0), 65.0) } else { (mark(15.5, 5.5, 41.0), 63.5) };
                (mark, label_effect(shift, effect.or(Some("soft")), false, &fg, |c| text(s / 2.0, y, px, c, &rows[0])))
            }
            // as large as beside a short name: keys next to each other had icons of two sizes
            (rows, px) if grand => {
                (mark(17.0, 1.5, 38.0), label_effect(shift, effect.or(Some("soft")), false, &fg, |c| lines(s / 2.0, 52.5, if size.is_some() { px } else { px.min(10.5) }, 1.12, c, &rows)))
            }
            (rows, px) if rows.len() == 1 => (mark(21.0, 8.0, 30.0), label_effect(shift, effect, false, &fg, |c| text(s / 2.0, 61.0, px, c, &rows[0]))),
            // a long label: a smaller icon above two lines
            (rows, px) => (mark(25.0, 6.0, 22.0), label_effect(shift, effect, false, &fg, |c| lines(s / 2.0, 47.0, if size.is_some() { px } else { px.min(10.5) }, 1.12, c, &rows))),
        },
        (_, false, false) => match size {
            Some(z) => {
                let (rows, px) = fit(label, z, z.min(7.5), w - 8.0, true);
                (String::new(), label_effect(shift, effect, false, &fg, |c| lines(s / 2.0, s / 2.0 + px * 0.35 - (rows.len() - 1) as f32 * px * 1.1 / 2.0, px, 1.1, c, &rows)))
            }
            None => (String::new(), label_effect(shift, effect, false, &fg, |c| centered_label(label, s, s, w - 8.0, c))),
        },
        (_, false, true) => (String::new(), String::new()),
    };
    (under, icon, name, over)
}

/// The device in use on a two-icon key: green, as HubDeck's other "this is live" states (a live
/// OBS scene) and the Audio Switcher plugin, in the house look's soft tone
/// (`house::icon_color(130.0)`; owner's "1 a", 2026-11-02).
const PAIR_ON: &str = "#79ec8c";
/// How strongly the icon not in use shows on a two-icon key (the label's color, dimmed).
const PAIR_OFF_OPACITY: f32 = 0.45;

/// Two icons on a key (`Look::pair`), as the Audio Switcher plugin draws its key: the first at the
/// top left, the second at the bottom right; the one in use big in `on` with a soft light under
/// it, the other small in `off` at `off_opacity`, its line as thick as the big one's. No
/// background of its own: the key's shows through.
fn icon_pair(first: &str, second: &str, first_on: bool, on: &str, off: &str, off_opacity: f32, glow: bool) -> String {
    let solid = material() != Material::Line;
    let (big, small) = (42.0, 24.0);
    // a line of about 3 key pixels on both (a 24 px icon drawn with 2 would look thin beside the big one)
    let line = |size: f32| 3.0 * 24.0 / size;
    let lit = |name: &str, x: f32, y: f32| {
        let light = if glow {
            let id = format!("kpair{}", on.trim_start_matches('#'));
            format!(
                r#"<defs><radialGradient id="{id}"><stop offset="0" stop-color="{on}" stop-opacity="0.32"/><stop offset="0.55" stop-color="{on}" stop-opacity="0.1"/><stop offset="1" stop-color="{on}" stop-opacity="0"/></radialGradient></defs><circle cx="{}" cy="{}" r="{}" fill="url(#{id})"/>"#,
                x + big / 2.0,
                y + big / 2.0 + 1.0,
                big * 0.62
            )
        } else {
            String::new()
        };
        light + &if solid { solid_icon(name, x, y, big, on, material(), None) } else { stroked_icon(name, x, y, big, on, line(big)) }
    };
    let dim = |name: &str, x: f32, y: f32| {
        format!(r#"<g opacity="{off_opacity}">{}</g>"#, if solid { solid_icon(name, x, y, small, off, material(), None) } else { stroked_icon(name, x, y, small, off, line(small)) })
    };
    if first_on { lit(first, 4.0, 4.0) + &dim(second, 72.0 - 5.0 - small, 72.0 - 5.0 - small) } else { dim(first, 5.0, 5.0) + &lit(second, 72.0 - 4.0 - big, 72.0 - 4.0 - big) }
}

/// A line icon at `size` px with its line `stroke` wide on the icon's 24 px grid.
fn stroked_icon(name: &str, x: f32, y: f32, size: f32, color: &str, stroke: f32) -> String {
    match icon_body(name) {
        Some(body) if !name.starts_with(GAME_PREFIX) => {
            format!(r#"<g transform="translate({x} {y}) scale({s})" fill="none" stroke="{color}" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{body}</g>"#, s = size / 24.0)
        }
        _ => icon(name, x, y, size, color),
    }
}

/// `Look::icon` of an emoji: `emoji:🎵`.
pub const EMOJI_PREFIX: &str = "emoji:";

/// An emoji in the system's color emoji font, filling the icon's square.
fn emoji_mark(emoji: &str, x: f32, y: f32, size: f32) -> String {
    // one emoji (a flag or a family is several characters): at most 8 characters of it
    let one: String = emoji.trim().chars().take(8).collect();
    format!(
        r#"<text x="{}" y="{}" font-size="{}" text-anchor="middle" font-family="Segoe UI Emoji, Apple Color Emoji, Noto Color Emoji">{}</text>"#,
        x + size / 2.0,
        y + size * 0.86,
        size * 0.92,
        escape(&one)
    )
}

/// `rotation`: clockwise degrees applied to the content so it reads upright on the deck.
/// A key's drawing at `size` px square (drawn at 72 and scaled), upright: to save or share it.
pub fn key_svg_sized(look: &Look, size: u32) -> String {
    let s = KEY_PX as f32;
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {s} {s}">{}</svg>"#, key_body(look, 0))
}

pub fn key_svg(look: &Look, rotation: i32) -> String {
    let s = KEY_PX as f32;
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}" viewBox="0 0 {s} {s}">{}</svg>"#, key_body(look, rotation))
}
