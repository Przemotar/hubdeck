//! The key panel: where each key's window lies, its tiles, JPEG, what changed.

use super::*;

/// The 480x272 panel behind the 15 keys: key `i` shows the 72x72 square at
/// (`(i % 5) * 102`, `(i / 5) * 100`). Measured on 2026-10-09 by putting a labelled grid on the
/// panel and photographing the keys; the gaps between keys are hidden by the key frames.
pub const PANEL_W: u32 = 480;
pub const PANEL_H: u32 = 272;
/// Where each key's window sits on the panel. Defaults: calibrated on the owner's hardware on
/// 2026-10-09 with the double-border mode (a photo of a labelled grid gave 102/100/72x72 first).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelGeometry {
    /// Left and top edge of the first key's window.
    pub x0: f32,
    pub y0: f32,
    /// Distance from one key's left (top) edge to the next one's.
    pub dx: f32,
    pub dy: f32,
    /// Size of a key's visible window.
    pub w: f32,
    pub h: f32,
}

impl Default for PanelGeometry {
    fn default() -> Self {
        Self { x0: 0.0, y0: 0.0, dx: 100.0, dy: 99.0, w: 79.0, h: 75.0 }
    }
}

/// Calibration parameters in the order the dial steps through them: (field, name).
pub const GEOMETRY_PARAMS: [(&str, &str); 6] = [("x0", "Left edge"), ("y0", "Top edge"), ("dx", "Column spacing"), ("dy", "Row spacing"), ("w", "Key width"), ("h", "Key height")];

impl PanelGeometry {
    pub fn get(&self, i: usize) -> f32 {
        [self.x0, self.y0, self.dx, self.dy, self.w, self.h][i % 6]
    }

    pub fn adjust(&mut self, i: usize, by: f32) {
        let f = match i % 6 {
            0 => &mut self.x0,
            1 => &mut self.y0,
            2 => &mut self.dx,
            3 => &mut self.dy,
            4 => &mut self.w,
            _ => &mut self.h,
        };
        *f = (*f + by).clamp(-40.0, 200.0);
    }

    /// The visible window of key `index` (row by row, 5 per row): x, y, width, height.
    pub fn key_rect(&self, index: usize) -> (f32, f32, f32, f32) {
        (self.x0 + (index % 5) as f32 * self.dx, self.y0 + (index / 5) as f32 * self.dy, self.w, self.h)
    }
}

#[cfg(test)]
pub fn key_origin(index: usize) -> (f32, f32) {
    let (x, y, _, _) = PanelGeometry::default().key_rect(index);
    (x, y)
}

pub(super) fn panel_open() -> String {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{PANEL_W}" height="{PANEL_H}" viewBox="0 0 {PANEL_W} {PANEL_H}"><rect width="{PANEL_W}" height="{PANEL_H}" fill="#000"/>"##)
}

/// The colour round a key's drawing, out to the middle of the hidden gap.
pub(super) fn key_ground(look: &Look) -> String {
    if look.style.as_deref() == Some("outline") && look.skin.is_none() {
        return OUTLINE_FILL.into();
    }
    match look.skin.as_deref().filter(|k| SKINS.contains(k)) {
        // film's corners and glass's foot are dark: no light strip beside them
        Some(skin) => {
            let bg = color(skinned(look, skin, DEFAULT_FG).bg.as_ref(), DEFAULT_BG);
            if skin == "film" { mix(&bg, "#000000", 0.35) } else { bg }
        }
        None => color(look.bg.as_ref(), DEFAULT_BG),
    }
}

/// Where a key's drawing goes on the panel: its content as large as fits with its proportions kept, its ground and what lies over
/// it (light, edge) over the whole window, which is wider than high (two strips of the plain ground were left beside them).
pub(super) fn key_places((x, y, w, h): (f32, f32, f32, f32)) -> (String, String) {
    let scale = (w.min(h) / KEY_PX as f32).max(0.1);
    let side = KEY_PX as f32 * scale;
    let (wide, high) = ((w / KEY_PX as f32).max(0.1), (h / KEY_PX as f32).max(0.1));
    (format!("translate({} {}) scale({scale})", x + (w - side) / 2.0, y + (h - side) / 2.0), format!("translate({x} {y}) scale({wide} {high})"))
}

/// All 15 keys as one panel image: one transfer, and every key changes at the same moment. The
/// engine draws it from tiles now ([`panel_tiles`]); this whole-panel SVG is their reference.
#[cfg(test)]
pub fn panel_svg(looks: &[Look], rotation: i32, geometry: &PanelGeometry) -> String {
    let mut out = panel_open();
    // the background bleeds half-way into the hidden gaps, so a pixel of misalignment between
    // the panel and a key's window never shows a black edge
    let bleed_x = ((geometry.dx - geometry.w) / 2.0).max(0.0);
    let bleed_y = ((geometry.dy - geometry.h) / 2.0).max(0.0);
    for (i, look) in looks.iter().enumerate().take(15) {
        let (x, y, w, h) = geometry.key_rect(i);
        let bg = key_ground(look);
        out += &format!(r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{bg}"/>"#, x - bleed_x, y - bleed_y, w + 2.0 * bleed_x, h + 2.0 * bleed_y);
        let (inner, whole) = key_places((x, y, w, h));
        let [under, body, over] = key_layers(look, rotation);
        out += &format!(r#"<g transform="{whole}">{under}</g><g transform="{inner}">{body}</g><g transform="{whole}">{over}</g>"#);
    }
    out + "</svg>"
}

/// A screen's pixels as JPEG. The pixmap is opaque (every screen has a background), so its
/// premultiplied RGBA is the plain colour and the alpha byte is simply left out by the encoder.
pub fn encode_jpeg(pixmap: &tiny_skia::Pixmap, quality: u8) -> Result<Vec<u8>, String> {
    let (w, h) = (u16::try_from(pixmap.width()).map_err(|e| e.to_string())?, u16::try_from(pixmap.height()).map_err(|e| e.to_string())?);
    super::super::jpeg::encode(pixmap.data(), w, h, quality)
}

/// The panel picture as JPEG, with the parts the key frames hide made plain first: no visible pixel
/// changes, and a detailed scene goes over USB 12-20 % lighter ([`calm_hidden`]).
pub fn encode_panel(pixmap: &tiny_skia::Pixmap, geometry: &PanelGeometry, quality: u8) -> Result<Vec<u8>, String> {
    thread_local! {
        static CALM: std::cell::RefCell<Option<tiny_skia::Pixmap>> = const { std::cell::RefCell::new(None) };
    }
    CALM.with_borrow_mut(|kept| {
        let calm = match kept {
            Some(calm) if (calm.width(), calm.height()) == (pixmap.width(), pixmap.height()) => {
                calm.data_mut().copy_from_slice(pixmap.data());
                calm
            }
            _ => kept.insert(pixmap.clone()),
        };
        calm_hidden(calm.data_mut(), geometry);
        encode_jpeg(calm, quality)
    })
}

/// JPEG codes the picture in 8x8 blocks, each by itself. A block that lies whole behind the key
/// frames takes one colour from the pixels beside it, so it costs next to nothing; one that still has
/// [`HIDDEN_MARGIN`] pixels past a key's window keeps those and is filled out with them. A block with
/// any pixel of a window or of a key's square stays bit for bit as it was.
pub(super) fn calm_hidden(px: &mut [u8], geometry: &PanelGeometry) {
    let (w, h) = (PANEL_W as usize, PANEL_H as usize);
    let mut shown: Vec<[f32; 4]> = Vec::with_capacity(30);
    for i in 0..15 {
        let (x, y, kw, kh) = geometry.key_rect(i);
        let (sx, sy) = key_slot(i);
        shown.push([x, y, x + kw, y + kh]);
        shown.push([sx as f32, sy as f32, (sx + SLOT) as f32, (sy + SLOT) as f32]);
    }
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            let (x, y) = (bx as f32, by as f32);
            // the block's part within `m` of what the keys show: first and last column and row
            let part = |m: f32| {
                let near = shown.iter().filter(|r| x < r[2] + m && x + 8.0 > r[0] - m && y < r[3] + m && y + 8.0 > r[1] - m);
                near.map(|r| {
                    let (from, to) = (|edge: f32, at: f32| (edge - m - at).floor().clamp(0.0, 7.0) as usize, |edge: f32, at: f32| (edge + m - at).ceil().clamp(1.0, 8.0) as usize - 1);
                    (from(r[0], x), to(r[2], x), from(r[1], y), to(r[3], y))
                })
                .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1), a.2.min(b.2), a.3.max(b.3)))
            };
            if part(0.0).is_some() {
                continue;
            }
            if let Some((x0, x1, y0, y1)) = part(HIDDEN_MARGIN) {
                let mut block = [[0u8; 4]; 64];
                for (n, p) in block.iter_mut().enumerate() {
                    let at = ((by + (n / 8).clamp(y0, y1)) * w + bx + (n % 8).clamp(x0, x1)) * 4;
                    p.copy_from_slice(&px[at..at + 4]);
                }
                for (n, p) in block.iter().enumerate() {
                    let at = ((by + n / 8) * w + bx + n % 8) * 4;
                    px[at..at + 4].copy_from_slice(p);
                }
                continue;
            }
            let beside = |n: usize| match (bx, by) {
                (0, 0) => None,
                (0, _) => Some(((by - 1) * w + n) * 4),
                _ => Some(((by + n) * w + bx - 1) * 4),
            };
            let mut sum = [0u32; 3];
            for n in 0..8 {
                let Some(at) = beside(n) else { continue };
                for (s, v) in sum.iter_mut().zip(&px[at..at + 3]) {
                    *s += u32::from(*v);
                }
            }
            let plain = [((sum[0] + 4) / 8) as u8, ((sum[1] + 4) / 8) as u8, ((sum[2] + 4) / 8) as u8, 255];
            for row in by..by + 8 {
                for p in px[(row * w + bx) * 4..(row * w + bx + 8) * 4].as_chunks_mut::<4>().0 {
                    p.copy_from_slice(&plain);
                }
            }
        }
    }
}
/// How far from a key's window the picture is still kept (a deck looked at from an angle, a
/// calibration a pixel off).
pub(super) const HIDDEN_MARGIN: f32 = 2.0;

/// Where the deck shows key `i`'s own image on the key panel: a 72x72 square, to the pixel
/// (camera, 2026-10-26, `PROTOCOL.md`: the first fit `4 + 99.5 x column, 1 + 99.1 x row` put the
/// left column and the middle row a pixel off, and keys jumped whenever the panel went out whole
/// between their squares).
pub fn key_slot(i: usize) -> (usize, usize) {
    ([5, 104, 203, 303, 402][i % 5], [1, 101, 199][(i / 5) % 3])
}

pub(super) const SLOT: usize = 72;

/// `src` laid over `dst` at whole pixels (premultiplied RGBA, source-over), the way tiny-skia's
/// `draw_pixmap` does it but ten times quicker: an opaque pixel is copied, a clear one skipped, a
/// partly clear one blended two channels at a time with exact rounding. Session 33: laying the
/// cached tiles took 2.0 ms a frame on the owner's deck (45 tiles and layers), 5 % of a core at
/// 24 pictures a second.
pub fn blit(dst: &mut tiny_skia::Pixmap, src: &tiny_skia::Pixmap, x: i32, y: i32) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + sw).min(dw), (y + sh).min(dh));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let width = (x1 - x0) as usize;
    let sdata = src.data();
    let ddata = dst.data_mut();
    for row in y0..y1 {
        let s_at = (((row - y) * sw + (x0 - x)) * 4) as usize;
        let d_at = ((row * dw + x0) * 4) as usize;
        let s_row = &sdata[s_at..s_at + width * 4];
        let d_row = &mut ddata[d_at..d_at + width * 4];
        for (s, d) in s_row.as_chunks::<4>().0.iter().zip(d_row.as_chunks_mut::<4>().0) {
            let sa = s[3];
            if sa == 255 {
                d.copy_from_slice(s);
            } else if sa != 0 {
                let keep = 255 - sa as u32;
                let dp = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
                let sp = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                // channels 0 and 2, then 1 and 3, each times `keep` and divided by 255 rounded
                let div = |v: u32| {
                    let v = v + 0x0080_0080;
                    ((v + ((v >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff
                };
                let even = div((dp & 0x00ff_00ff) * keep);
                let odd = div(((dp >> 8) & 0x00ff_00ff) * keep) << 8;
                d.copy_from_slice(&(sp + (even | odd)).to_le_bytes());
            }
        }
    }
}

/// The keys whose square changed between two panel pictures (RGBA), or None when something
/// visible changed outside the squares too (in a key's window around its square: then the whole
/// panel goes out). A change of a few levels at the window's edge counts as none.
pub fn changed_keys(old: &[u8], new: &[u8], geometry: &PanelGeometry) -> Option<Vec<usize>> {
    let w = PANEL_W as usize;
    if old.len() != new.len() {
        return None;
    }
    let differs = |x: usize, y: usize, by: u8| {
        let i = (y * w + x) * 4;
        (0..3).any(|k| old[i + k].abs_diff(new[i + k]) > by)
    };
    let mut keys = Vec::new();
    for i in 0..15 {
        let (sx, sy) = key_slot(i);
        if (sy..sy + SLOT).any(|y| (sx..sx + SLOT).any(|x| differs(x, y, 0))) {
            keys.push(i);
        }
        // the rest of the key's window
        let (wx, wy, ww, wh) = geometry.key_rect(i);
        let (x0, y0) = (wx.max(0.0) as usize, wy.max(0.0) as usize);
        let (x1, y1) = (((wx + ww) as usize).min(w), ((wy + wh) as usize).min(PANEL_H as usize));
        for y in y0..y1 {
            for x in x0..x1 {
                let inside = x >= sx && x < sx + SLOT && y >= sy && y < sy + SLOT;
                if !inside && differs(x, y, 6) {
                    return None;
                }
            }
        }
    }
    Some(keys)
}

/// Key `i`'s square cut from the panel picture, as the JPEG the deck takes for one key.
pub fn key_slot_jpeg(panel: &tiny_skia::Pixmap, i: usize) -> Result<Vec<u8>, String> {
    let (sx, sy) = key_slot(i);
    let w = PANEL_W as usize;
    let mut cut = tiny_skia::Pixmap::new(SLOT as u32, SLOT as u32).ok_or("empty key")?;
    for y in 0..SLOT {
        let from = ((sy + y) * w + sx) * 4;
        cut.data_mut()[y * SLOT * 4..(y + 1) * SLOT * 4].copy_from_slice(&panel.data()[from..from + SLOT * 4]);
    }
    encode_jpeg(&cut, KEY_QUALITY)
}

/// The deck now has these keys' squares from `new`.
pub fn copy_key_slots(old: &mut [u8], new: &[u8], keys: &[usize]) {
    let w = PANEL_W as usize;
    for &i in keys {
        let (sx, sy) = key_slot(i);
        for y in sy..sy + SLOT {
            let a = (y * w + sx) * 4;
            old[a..a + SLOT * 4].copy_from_slice(&new[a..a + SLOT * 4]);
        }
    }
}

/// The key panel as 15 tiles instead of one SVG: each tile is the same drawing as in
/// [`panel_svg`] (its background with the bleed and the key), cut out by its viewBox at whole
/// pixels. Tiles that did not change are not drawn again ([`Renderer::panel_jpeg`]), so a page
/// of GIFs draws only the keys whose frame moved (2026-10-14: every frame drew all 15 pictures,
/// 20.7 % of a core on the busiest deck).
pub struct Tile {
    pub x: i32,
    pub y: i32,
    /// A still key's drawing; of a moving one only the mark counts, that of all its layers together.
    pub svg: Drawing,
    /// A moving key's layers (under, content, over), each its own SVG of the tile's size, drawn
    /// and kept apart; empty for a still key (one drawing, `svg`).
    pub layers: Vec<Drawing>,
    /// A moving key's content without its text (labels, values): the icon or the picture alone,
    /// for the living deck's layers that make objects of icons and must leave labels as they are.
    pub icons: Option<Drawing>,
}

impl AsRef<Tile> for Tile {
    fn as_ref(&self) -> &Tile {
        self
    }
}

/// An SVG with its hash, worked out once: with its picture inside a key's is up to hundreds of KB, and it was hashed three times
/// for every picture of a scene behind it.
pub struct Drawing {
    pub svg: String,
    pub mark: u64,
}

impl From<String> for Drawing {
    fn from(svg: String) -> Self {
        Self { mark: marked(&svg), svg }
    }
}

pub(super) fn marked(of: &(impl std::hash::Hash + ?Sized)) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// The tiles of one keys module, kept while their looks stay the same: a scene behind fifteen still keys had all of them put
/// together anew 24 times a second (2026-12-23).
#[derive(Default)]
pub struct Tiles {
    kept: Vec<(Look, std::sync::Arc<Tile>)>,
    /// What else a key is drawn from: the turn, where the windows are, the cover that plays, how app icons are shown.
    from: Option<(i32, PanelGeometry, u64, &'static str)>,
    since: Option<std::time::Instant>,
}

/// How long a tile is trusted: a picture file may change under its name.
const TILES_TRUSTED: std::time::Duration = std::time::Duration::from_secs(1);

impl Tiles {
    pub fn of(&mut self, looks: &[Look], rotation: i32, geometry: &PanelGeometry) -> Vec<std::sync::Arc<Tile>> {
        let from = Some((rotation, *geometry, super::super::images::cover_version(), app_icons()));
        if self.from != from || self.since.is_none_or(|at| at.elapsed() > TILES_TRUSTED) {
            self.kept.clear();
            self.from = from;
            self.since = Some(std::time::Instant::now());
        }
        for (i, look) in looks.iter().enumerate().take(15) {
            match self.kept.get_mut(i) {
                Some((was, _)) if was == look => {}
                Some(kept) => *kept = (look.clone(), std::sync::Arc::new(tile(i, look, rotation, geometry))),
                None => self.kept.push((look.clone(), std::sync::Arc::new(tile(i, look, rotation, geometry)))),
            }
        }
        self.kept.truncate(looks.len());
        self.kept.iter().map(|(_, t)| t.clone()).collect()
    }
}

/// An SVG with its `<text>` elements and the dark strips under labels (`class="plate"`) taken out.
pub(super) fn without_text(svg: &str) -> String {
    let mut plain = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(at) = rest.find("<rect class=\"plate\"") {
        plain.push_str(&rest[..at]);
        match rest[at..].find("/>") {
            Some(end) => rest = &rest[at + end + 2..],
            None => {
                rest = "";
                break;
            }
        }
    }
    plain.push_str(rest);
    let svg = plain.as_str();
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(at) = rest.find("<text") {
        out.push_str(&rest[..at]);
        match rest[at..].find("</text>") {
            Some(end) => rest = &rest[at + end + "</text>".len()..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
pub fn panel_tiles(looks: &[Look], rotation: i32, geometry: &PanelGeometry) -> Vec<Tile> {
    looks.iter().enumerate().take(15).map(|(i, look)| tile(i, look, rotation, geometry)).collect()
}

/// Key `i`'s tile.
fn tile(i: usize, look: &Look, rotation: i32, geometry: &PanelGeometry) -> Tile {
    let bleed_x = ((geometry.dx - geometry.w) / 2.0).max(0.0);
    let bleed_y = ((geometry.dy - geometry.h) / 2.0).max(0.0);
    let (x, y, w, h) = geometry.key_rect(i);
    let (left, top) = ((x - bleed_x).floor(), (y - bleed_y).floor());
    let (tw, th) = (((x + w + bleed_x).ceil() - left).max(1.0), ((y + h + bleed_y).ceil() - top).max(1.0));
    let bg = key_ground(look);
    let (inner, whole) = key_places((x, y, w, h));
    let open = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{tw}" height="{th}" viewBox="{left} {top} {tw} {th}">"#);
    let back = format!(r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{bg}"/>"#, x - bleed_x, y - bleed_y, w + 2.0 * bleed_x, h + 2.0 * bleed_y);
    let place = |x: &str| format!(r#"<g transform="{inner}">{x}</g>"#);
    let spread = |x: &str| if x.is_empty() { String::new() } else { format!(r#"<g transform="{whole}">{x}</g>"#) };
    let [under, body, over] = key_layers(look, rotation);
    let (x, y) = (left as i32, top as i32);
    if look.t > 0.0 {
        // the first layer (it holds the tile's background) and the content always, so the
        // content is the second (the living deck's mask), what is over it when it draws something
        let mut layers = vec![Drawing::from(format!("{open}{back}{}</svg>", spread(&under))), format!("{open}{}</svg>", place(&body)).into()];
        if !over.is_empty() {
            layers.push(format!("{open}{}</svg>", spread(&over)).into());
        }
        let icons = Some(format!("{open}{}</svg>", place(&without_text(&body))).into());
        let mark = marked(&layers.iter().map(|l| l.mark).collect::<Vec<_>>());
        return Tile { x, y, svg: Drawing { svg: String::new(), mark }, layers, icons };
    }
    let svg = format!("{open}{back}{}{}{}</svg>", spread(&under), place(&body), spread(&over)).into();
    Tile { x, y, svg, layers: Vec::new(), icons: None }
}

/// One picture or a clock across the whole key panel, upright for the user: for a module turned
/// 90 or 270 degrees the content is laid out portrait and turned onto the landscape panel.
pub fn panel_content_svg(content: &super::super::profile::PanelContent, rotation: i32, time: &str, history: &[f32]) -> String {
    let (w, h) = if rotation % 180 == 0 { (PANEL_W as f32, PANEL_H as f32) } else { (PANEL_H as f32, PANEL_W as f32) };
    let (x, y) = ((PANEL_W as f32 - w) / 2.0, (PANEL_H as f32 - h) / 2.0);
    let (cx, cy) = (PANEL_W as f32 / 2.0, PANEL_H as f32 / 2.0);
    let inner = match content {
        super::super::profile::PanelContent::Picture { image } => match super::super::images::uri(image) {
            Some(uri) => format!(r#"<svg x="{x}" y="{y}" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><image href="{uri}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid slice"/></svg>"#),
            None => String::new(),
        },
        super::super::profile::PanelContent::Clock => text(cx, cy + w.min(h) * 0.2, w.min(h) * 0.55, DEFAULT_FG, time),
        super::super::profile::PanelContent::Graph { metric } => graph(*metric, history, x, y, w, h),
    };
    format!(r#"{}<g transform="rotate({rotation} {cx} {cy})">{inner}</g></svg>"#, panel_open())
}

/// A filled line graph of `history` (oldest first, 0..=100) with the metric's name and latest value.
pub(super) fn graph(metric: super::super::monitor::Metric, history: &[f32], x: f32, y: f32, w: f32, h: f32) -> String {
    let n = super::super::monitor::HISTORY.max(2);
    let (top, bottom) = (y + h * 0.28, y + h - 6.0);
    let point = |i: usize, v: f32| (x + w * (n - history.len() + i) as f32 / (n - 1) as f32, bottom - (bottom - top) * v.clamp(0.0, 100.0) / 100.0);
    let mut out = String::new();
    for frac in [0.25f32, 0.5, 0.75] {
        let gy = bottom - (bottom - top) * frac;
        out += &format!(r##"<line x1="{x}" y1="{gy}" x2="{}" y2="{gy}" stroke="#2f2c3a" stroke-width="1"/>"##, x + w);
    }
    if history.len() >= 2 {
        let pts: Vec<String> = history
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let (px, py) = point(i, *v);
                format!("{px:.1},{py:.1}")
            })
            .collect();
        let (first_x, _) = point(0, 0.0);
        out += &format!(r##"<polygon points="{first_x:.1},{bottom} {} {:.1},{bottom}" fill="#8b7cf6" fill-opacity="0.35"/>"##, pts.join(" "), x + w);
        out += &format!(r##"<polyline points="{}" fill="none" stroke="#c4b5fd" stroke-width="3" stroke-linejoin="round"/>"##, pts.join(" "));
    }
    let latest = history.last().map(|v| metric.format(*v)).unwrap_or_else(|| "–".into());
    out += &format!(r#"<text x="{}" y="{}" font-family="{}" font-weight="600" font-size="{}" fill="{DEFAULT_FG}">{} {}</text>"#, x + 14.0, y + h * 0.2, font_family(), h * 0.14, metric.name(), latest);
    out
}

/// Calibration image: every key gets a green line just inside the assumed window edge and a red
/// line just outside it. Right when, on all four sides of every key, red is hidden and green shows.
pub fn calibration_svg(geometry: &PanelGeometry) -> String {
    let mut out = panel_open();
    for i in 0..15 {
        let (x, y, w, h) = geometry.key_rect(i);
        out += &format!(
            r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#26232f"/><rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="#ff2d2d" stroke-width="2"/><rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="#2dff6a" stroke-width="2"/>{}"##,
            x - 1.0,
            y - 1.0,
            w + 2.0,
            h + 2.0,
            x + 1.0,
            y + 1.0,
            w - 2.0,
            h - 2.0,
            text(x + w / 2.0, y + h / 2.0 + 7.0, 20.0, "#f0eef6", &(i + 1).to_string())
        );
    }
    out + "</svg>"
}
