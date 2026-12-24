//! The renderer: SVG to pixels and JPEG, with the panels and tiles it keeps.

use super::*;

/// JPEG quality. USB is not the bottleneck (a 14 KB panel image takes ~11 ms), so keep icons crisp.
pub const KEY_QUALITY: u8 = 98;
pub const DIAL_QUALITY: u8 = 90;

pub struct Renderer {
    pub(super) options: usvg::Options<'static>,
    /// Key tiles drawn before, by the hash of their SVG (one per key look and GIF frame).
    tiles: std::sync::Mutex<TileCache>,
    /// All keys' backgrounds, or all their content, put together on one panel, by the hash of what is in it:
    /// while a scene moves behind keys that stand still both are the same in every picture.
    pub(super) panels: std::sync::Mutex<Vec<(u64, std::sync::Arc<tiny_skia::Pixmap>)>>,
    /// Panels' pixels nobody needs any more, for the next picture ([`Renderer::give_back`]).
    spare: std::sync::Mutex<Vec<Vec<u8>>>,
}

/// Whole panels kept: the backgrounds, the content and the icons of one keys module, and of what it showed before.
pub(super) const PANELS_KEPT: usize = 6;

/// Key tiles (and moving keys' layers) kept in each of the cache's two generations (a tile is
/// 25-40 KB): a page of GIFs or of moving keys keeps its whole cycle; the most it holds is two
/// generations, reached only by many moving keys.
pub(super) const TILES_KEPT: usize = 400;

/// Drawn tiles by the hash of their SVG, in two generations: a full new one becomes the old one and
/// the one before it goes, and a tile found in the old one moves back to the new one. What is
/// used stays; a page or look left behind goes (the cache emptied itself whole before: the text
/// of still keys was drawn again whenever many moving frames filled it, session 30).
#[derive(Default)]
pub(super) struct TileCache {
    new: std::collections::HashMap<u64, std::sync::Arc<tiny_skia::Pixmap>>,
    old: std::collections::HashMap<u64, std::sync::Arc<tiny_skia::Pixmap>>,
}

impl TileCache {
    fn get(&mut self, key: u64) -> Option<std::sync::Arc<tiny_skia::Pixmap>> {
        if let Some(p) = self.new.get(&key) {
            return Some(p.clone());
        }
        let p = self.old.remove(&key)?;
        self.insert(key, p.clone());
        Some(p)
    }

    fn insert(&mut self, key: u64, p: std::sync::Arc<tiny_skia::Pixmap>) {
        if self.new.len() >= TILES_KEPT {
            self.old = std::mem::take(&mut self.new);
        }
        self.new.insert(key, p);
    }
}

impl Default for Renderer {
    fn default() -> Self {
        // no file is ever opened by its name: what is not written into the SVG is a picture of the dial's steel face
        let image_href_resolver = usvg::ImageHrefResolver { resolve_string: Box::new(|href, _| super::super::steel::picture(href).map(usvg::ImageKind::PNG)), ..Default::default() };
        let options = usvg::Options { fontdb: FONTS.clone(), font_family: FONT_FAMILY.into(), image_href_resolver, ..Default::default() };
        Self { options, tiles: Default::default(), panels: Default::default(), spare: Default::default() }
    }
}

impl Renderer {
    pub fn jpeg(&self, svg: &str) -> Result<Vec<u8>, String> {
        self.jpeg_with(svg, None)
    }

    /// An SVG drawn on nothing.
    pub fn pixmap(&self, svg: &str) -> Result<tiny_skia::Pixmap, String> {
        let tree = usvg::Tree::from_str(svg, &self.options).map_err(|e| e.to_string())?;
        let size = tree.size().to_int_size();
        let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("empty image")?;
        resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
        Ok(pixmap)
    }

    /// `quality`: override the default for this image size (used by the rendering comparison).
    pub fn jpeg_with(&self, svg: &str, quality: Option<u8>) -> Result<Vec<u8>, String> {
        let started = std::time::Instant::now();
        let tree = usvg::Tree::from_str(svg, &self.options).map_err(|e| e.to_string())?;
        let size = tree.size().to_int_size();
        let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("empty image")?;
        resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
        let rendered = started.elapsed();
        let quality = quality.unwrap_or(if size.width() == DIAL_PX { DIAL_QUALITY } else { KEY_QUALITY });
        let out = encode_jpeg(&pixmap, quality)?;
        log::debug!("image {}x{}: render {:?}, jpeg {:?}", size.width(), size.height(), rendered, started.elapsed() - rendered);
        Ok(out)
    }

    /// The key panel from tiles ([`panel_tiles`]): a tile drawn before is taken from memory.
    /// The same picture as [`Renderer::jpeg_with`] of [`panel_svg`].
    #[cfg(test)]
    pub fn panel_jpeg(&self, tiles: &[Tile], quality: Option<u8>) -> Result<Vec<u8>, String> {
        encode_jpeg(&self.panel_pixmap_with(tiles, None)?, quality.unwrap_or(KEY_QUALITY))
    }

    /// The panel with the living deck's canvas, as pixels: every key's first layer (its
    /// background), the canvas's `under`, the keys' content, the canvas's `over`; the content is
    /// drawn as it always is.
    pub fn panel_pixmap_with<T: AsRef<Tile>>(&self, tiles: &[T], canvas: Option<&mut super::super::canvas::Canvas>) -> Result<tiny_skia::Pixmap, String> {
        let tiles: Vec<&Tile> = tiles.iter().map(AsRef::as_ref).collect();
        let mut panel;
        match canvas {
            Some(c) => {
                let base = self.together(true, tiles.iter().map(|t| (*t, if t.layers.is_empty() { &t.svg } else { &t.layers[0] })))?;
                panel = self.copy(&base)?;
                // the content (icons, labels, pictures) on its own first: its cover is the mask the
                // effects settle on and light through (and the halo behind it is made from, so
                // before `under`), then it goes on the panel as before
                let content = self.together(false, tiles.iter().filter_map(|t| t.layers.get(1).map(|l| (*t, l))))?;
                // the icons alone (the content without its text), for layers that make objects of them
                let icons = if c.wants_icons() { Some(self.together(false, tiles.iter().filter_map(|t| t.icons.as_ref().map(|l| (*t, l))))?) } else { None };
                c.content_of(&content, icons.as_ref());
                // a test build can keep the keys' content as raw RGBA, premultiplied, 480x272 (to try
                // other halos behind it offline: scripts/ui/halo-lab.py)
                if option_env!("HUBDECK_TEST_BUILD").is_some()
                    && let Some(path) = std::env::var_os("HUBDECK_DUMP_CONTENT")
                {
                    let _ = std::fs::write(path, content.data());
                }
                c.under_kept(panel.data_mut(), &base);
                blit(&mut panel, &content, 0, 0);
                self.draw_tiles(&mut panel, tiles.iter().flat_map(|t| t.layers.iter().skip(2).map(move |l| (*t, l))))?;
                c.over(panel.data_mut());
            }
            None => {
                panel = tiny_skia::Pixmap::new(PANEL_W, PANEL_H).ok_or("empty image")?;
                panel.fill(tiny_skia::Color::BLACK);
                let drawings = tiles.iter().flat_map(|t| if t.layers.is_empty() { vec![(*t, &t.svg)] } else { t.layers.iter().map(|l| (*t, l)).collect() });
                self.draw_tiles(&mut panel, drawings)?;
            }
        }
        Ok(panel)
    }

    /// A kept panel to draw on, in a buffer of a picture before where there is one: half a megabyte asked from the system for
    /// each picture comes as fresh pages, which cost more than the copy.
    fn copy(&self, of: &tiny_skia::Pixmap) -> Result<tiny_skia::Pixmap, String> {
        let mut px = self.spare.lock().unwrap_or_else(|e| e.into_inner()).pop().unwrap_or_default();
        px.clear();
        px.extend_from_slice(of.data());
        tiny_skia::IntSize::from_wh(of.width(), of.height()).and_then(|size| tiny_skia::Pixmap::from_vec(px, size)).ok_or_else(|| "empty image".to_string())
    }

    /// The pixels of a panel that is done with.
    pub fn give_back(&self, px: Vec<u8>) {
        let mut spare = self.spare.lock().unwrap_or_else(|e| e.into_inner());
        if spare.len() < 3 {
            spare.push(px);
        }
    }

    /// These drawings on an empty panel, or on a black one: kept, and only looked up while none of them changes.
    pub(super) fn together<'a>(&self, black: bool, drawings: impl Iterator<Item = (&'a Tile, &'a Drawing)>) -> Result<std::sync::Arc<tiny_skia::Pixmap>, String> {
        use std::hash::{Hash, Hasher};
        let drawings: Vec<_> = drawings.collect();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        black.hash(&mut h);
        for (tile, d) in &drawings {
            (tile.x, tile.y, d.mark).hash(&mut h);
        }
        let key = h.finish();
        let mut kept = self.panels.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = kept.iter().position(|(k, _)| *k == key) {
            // the last used is the last to go
            let used = kept.remove(i);
            let panel = used.1.clone();
            kept.push(used);
            return Ok(panel);
        }
        drop(kept);
        let mut panel = tiny_skia::Pixmap::new(PANEL_W, PANEL_H).ok_or("empty image")?;
        if black {
            panel.fill(tiny_skia::Color::BLACK);
        }
        self.draw_tiles(&mut panel, drawings.into_iter())?;
        let panel = std::sync::Arc::new(panel);
        let mut kept = self.panels.lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() >= PANELS_KEPT {
            kept.remove(0);
        }
        kept.push((key, panel.clone()));
        Ok(panel)
    }

    fn draw_tiles<'a>(&self, panel: &mut tiny_skia::Pixmap, drawings: impl Iterator<Item = (&'a Tile, &'a Drawing)>) -> Result<(), String> {
        for (tile, Drawing { svg, mark: key }) in drawings {
            let key = *key;
            let kept = self.tiles.lock().unwrap_or_else(|e| e.into_inner()).get(key);
            let pixmap = match kept {
                Some(p) => p,
                None => {
                    let tree = usvg::Tree::from_str(svg, &self.options).map_err(|e| e.to_string())?;
                    let size = tree.size().to_int_size();
                    let mut p = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("empty tile")?;
                    resvg::render(&tree, tiny_skia::Transform::default(), &mut p.as_mut());
                    let p = std::sync::Arc::new(p);
                    self.tiles.lock().unwrap_or_else(|e| e.into_inner()).insert(key, p.clone());
                    p
                }
            };
            blit(panel, &pixmap, tile.x, tile.y);
        }
        Ok(())
    }

    /// Draw an SVG at its own size, or scaled to fit `size` and centered on it (transparent
    /// around); for previews and animation frames.
    pub fn rgba(&self, svg: &str, size: Option<(u32, u32)>) -> Result<image::RgbaImage, String> {
        let tree = usvg::Tree::from_str(svg, &self.options).map_err(|e| e.to_string())?;
        let own = tree.size();
        let (w, h) = size.unwrap_or((own.width().ceil() as u32, own.height().ceil() as u32));
        let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or("empty image")?;
        let scale = (w as f32 / own.width()).min(h as f32 / own.height());
        let (dx, dy) = ((w as f32 - own.width() * scale) / 2.0, (h as f32 - own.height() * scale) / 2.0);
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy), &mut pixmap.as_mut());
        Ok(image::RgbaImage::from_fn(pixmap.width(), pixmap.height(), |x, y| {
            let p = pixmap.pixel(x, y).expect("in bounds").demultiply();
            image::Rgba([p.red(), p.green(), p.blue(), p.alpha()])
        }))
    }

    /// An SVG as a PNG at its own size.
    pub fn png(&self, svg: &str) -> Result<Vec<u8>, String> {
        let mut out = Cursor::new(Vec::new());
        self.rgba(svg, None)?.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }
}
