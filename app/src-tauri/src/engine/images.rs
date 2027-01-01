//! The user's own pictures for keys, the dial and the full panel. Imported files are copied into
//! `<app data>/images/` under a name made from their content, so a profile keeps working when the
//! original moves. The renderer embeds them as data URIs; animated GIFs are split into frames once.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use base64::Engine as _;
use image::AnimationDecoder;

const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];
const MAX_BYTES: u64 = 15 * 1024 * 1024;
/// Animation frames are scaled to fit this square; enough for the dial, small for the keys.
const FRAME_PX: u32 = 240;
const MAX_FRAMES: usize = 300;
/// GIF delays this short are played at 100 ms, as browsers do (so the window's preview and the
/// deck keep the same pace).
const BROWSER_MIN_DELAY_MS: u64 = 10;

static DIR: OnceLock<PathBuf> = OnceLock::new();
/// Cover art of what is playing now, as a data URI; the image reference `cover` draws it.
static COVER: Mutex<Option<String>> = Mutex::new(None);

/// Name under which the current cover art is drawn.
pub const COVER_REF: &str = "cover";

pub fn set_cover(cover: Option<(&str, &[u8])>) {
    let small = cover.and_then(|(_, bytes)| small_cover(bytes));
    *COVER.lock().unwrap_or_else(|e| e.into_inner()) = cover.filter(|_| small.is_some()).map(|(mime, bytes)| data_uri(mime, bytes));
    *SMALL_COVER.lock().unwrap_or_else(|e| e.into_inner()) = small;
    COVER_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub fn readable(bytes: &[u8]) -> Option<(String, Vec<u8>)> {
    use image::ImageFormat::{Gif, Jpeg, Png, WebP};
    let format = image::guess_format(bytes).ok()?;
    let picture = image::load_from_memory_with_format(bytes, format).ok()?;
    if matches!(format, Png | Jpeg | Gif | WebP) && svg_takes(format.to_mime_type(), bytes) {
        return Some((format.to_mime_type().to_string(), bytes.to_vec()));
    }
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, Png).ok()?;
    Some((Png.to_mime_type().to_string(), png.into_inner()))
}

// usvg leaves out, with a warning only, a JPEG with fill bytes between its segments, which decoders read.
fn svg_takes(mime: &str, bytes: &[u8]) -> bool {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><image href="{}" width="8" height="8"/></svg>"#, data_uri(mime, bytes));
    resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).is_ok_and(|t| t.root().has_children())
}

/// Changes with every new cover (the living deck redraws its cover layer and colours).
static COVER_VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// A cover at 64x64 and its three leading colours.
type SmallCover = (Arc<Vec<u32>>, [[f32; 3]; 3]);

/// The cover at 64x64 (RGBA packed in a u32 a pixel, little-endian) and its three leading
/// colours, made once a cover.
static SMALL_COVER: Mutex<Option<SmallCover>> = Mutex::new(None);

pub fn cover_version() -> u64 {
    COVER_VERSION.load(std::sync::atomic::Ordering::Relaxed)
}

/// The cover playing now at 64x64 and its three leading colours (0..1), for the living deck.
pub fn cover_small() -> Option<SmallCover> {
    SMALL_COVER.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn small_cover(bytes: &[u8]) -> Option<SmallCover> {
    let img = image::load_from_memory(bytes).ok()?.resize_exact(64, 64, image::imageops::FilterType::Triangle).to_rgba8();
    let packed: Vec<u32> = img.pixels().map(|p| u32::from_le_bytes([p[0], p[1], p[2], 255])).collect();
    Some((Arc::new(packed), leading_colours(&img)))
}

/// A picture's three leading colours as lights: its pixels in twelve hue buckets weighted by how
/// colourful and bright they are, the three heaviest buckets' averages, lifted to at least 60 %
/// brightness so they work as an effect's tint (a dark cover still gives a usable light).
fn leading_colours(img: &image::RgbaImage) -> [[f32; 3]; 3] {
    let mut buckets = [([0f32; 3], 0f32); 12];
    for p in img.pixels() {
        let [r, g, b] = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
        let weight = sat * max + 0.02;
        let hue = if max == min {
            0.0
        } else if max == r {
            ((g - b) / (max - min)).rem_euclid(6.0)
        } else if max == g {
            (b - r) / (max - min) + 2.0
        } else {
            (r - g) / (max - min) + 4.0
        };
        let i = ((hue / 6.0 * 12.0) as usize).min(11);
        buckets[i].0[0] += r * weight;
        buckets[i].0[1] += g * weight;
        buckets[i].0[2] += b * weight;
        buckets[i].1 += weight;
    }
    let mut order: Vec<usize> = (0..12).collect();
    order.sort_by(|a, b| buckets[*b].1.total_cmp(&buckets[*a].1));
    let mut out = [[0.6f32; 3]; 3];
    for (n, i) in order.iter().take(3).enumerate() {
        let (sum, w) = buckets[*i];
        if w <= 0.0 {
            out[n] = out[0];
            continue;
        }
        let c = [sum[0] / w, sum[1] / w, sum[2] / w];
        let max = c[0].max(c[1]).max(c[2]).max(0.001);
        let lift = (0.6 / max).max(1.0);
        out[n] = c.map(|v| (v * lift).min(1.0));
    }
    out
}
static CACHE: Mutex<Option<HashMap<String, Arc<Picture>>>> = Mutex::new(None);

struct Picture {
    /// The whole file (first frame of a GIF) as a data URI.
    still: String,
    /// Animated GIFs: each frame as a PNG data URI with its delay.
    frames: Vec<(String, Duration)>,
    /// A logo on a see-through background (an app's icon): drawn like an icon, not edge to edge.
    icon_like: bool,
    /// An icon without its see-through margin, for drawing it over the whole key (macOS app icons
    /// keep ~10% empty on each side: owner, 2026-10-14: a margin was left round the icons).
    trimmed: Option<String>,
}

/// A PNG or WebP whose corners are see-through: an icon or a logo rather than a picture.
fn looks_like_icon(name: &str, bytes: &[u8]) -> bool {
    if !(name.ends_with(".png") || name.ends_with(".webp")) {
        return false;
    }
    let Ok(img) = image::load_from_memory(bytes) else { return false };
    let img = img.to_rgba8();
    let (w, h) = img.dimensions();
    w > 0 && h > 0 && [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().all(|&(x, y)| img.get_pixel(x, y)[3] < 16)
}

/// The icon cropped to what is drawn on it (a square around the opaque pixels), as a PNG data URI;
/// None when there is no margin worth taking off.
fn trimmed_icon(bytes: &[u8]) -> Option<String> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] >= 16 {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x1 < x0 || y1 < y0 {
        return None;
    }
    // a square around the drawing, so filling the key crops nothing of it
    let side = (x1 - x0 + 1).max(y1 - y0 + 1).min(w.min(h));
    if side * 100 > w.min(h) * 96 {
        return None;
    }
    let cx = (x0 + x1).div_ceil(2);
    let cy = (y0 + y1).div_ceil(2);
    let left = cx.saturating_sub(side / 2).min(w - side);
    let top = cy.saturating_sub(side / 2).min(h - side);
    let crop = image::DynamicImage::ImageRgba8(img).crop_imm(left, top, side, side);
    let crop = if side > FRAME_PX { crop.thumbnail(FRAME_PX, FRAME_PX) } else { crop };
    let mut png = Cursor::new(Vec::new());
    crop.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(data_uri("image/png", png.get_ref()))
}

/// Is this stored picture an icon or a logo (drawn centred with the label under it)?
pub fn is_icon(reference: &str) -> bool {
    load(reference.split('#').next().unwrap_or(reference)).is_some_and(|p| p.icon_like)
}

pub fn init(data_dir: &Path) {
    let _ = DIR.set(data_dir.join("images"));
}

fn dir() -> Option<&'static PathBuf> {
    DIR.get()
}

/// Store picture bytes (e.g. an app icon) under a name made from their content.
pub fn import_bytes(bytes: &[u8], ext: &str) -> Result<String, String> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    let name = format!("{:016x}.{ext}", h.finish());
    let dir = dir().ok_or("images folder not set")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let dest = dir.join(&name);
    if !dest.exists()
        && let Err(e) = std::fs::write(&dest, bytes)
        // the same picture written at the same moment by another thread: it is there all the same
        && !dest.exists()
    {
        return Err(e.to_string());
    }
    Ok(name)
}

/// Copy a picture into the images folder; returns the name to store in a look.
pub fn import(src: &Path) -> Result<String, String> {
    let ext = src.extension().and_then(|e| e.to_str()).map(str::to_lowercase).unwrap_or_default();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!("{ext:?} is not a supported picture (PNG, JPG, GIF, WebP or SVG)"));
    }
    let size = std::fs::metadata(src).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err(format!("the picture is {} MB; the limit is 15 MB", size / 1_048_576));
    }
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    if ext != "svg" {
        image::load_from_memory(&bytes).map_err(|e| format!("cannot read this picture: {e}"))?;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    let name = format!("{:016x}.{ext}", h.finish());
    let dir = dir().ok_or("images folder not set")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let dest = dir.join(&name);
    if !dest.exists() {
        std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    }
    Ok(name)
}

/// Only names we created: no paths, no surprises.
fn valid(name: &str) -> bool {
    name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') && EXTENSIONS.iter().any(|e| name.ends_with(&format!(".{e}")))
}

/// Pictures that came from a launcher's cache on this PC (game covers): shared profiles must not
/// carry them. Listed in `<images>/local-only.txt`, one name per line.
pub fn mark_local_only(name: &str) {
    let Some(file) = dir().map(|d| d.join("local-only.txt")) else { return };
    let mut names = std::fs::read_to_string(&file).unwrap_or_default();
    if !names.lines().any(|l| l == name) {
        names.push_str(name);
        names.push('\n');
        let _ = std::fs::write(&file, names);
    }
}

/// Did this picture come from a launcher's cache on this PC (so it stays on this PC)?
pub fn is_local_only(name: &str) -> bool {
    let name = name.split('#').next().unwrap_or(name);
    dir().and_then(|d| std::fs::read_to_string(d.join("local-only.txt")).ok()).is_some_and(|t| t.lines().any(|l| l == name))
}

/// Is this picture in the images folder (a name a look stores; `name#3` frames count as the file)?
pub fn exists(reference: &str) -> bool {
    let name = reference.split('#').next().unwrap_or(reference);
    valid(name) && dir().is_some_and(|d| d.join(name).is_file())
}

fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        _ => "image/jpeg",
    }
}

fn data_uri(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

fn load(name: &str) -> Option<Arc<Picture>> {
    if !valid(name) {
        return None;
    }
    if let Some(p) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|c| c.get(name)) {
        return Some(p.clone());
    }
    let bytes = std::fs::read(dir()?.join(name)).ok()?;
    let frames = if name.ends_with(".gif") { gif_frames(&bytes) } else { Vec::new() };
    let icon_like = looks_like_icon(name, &bytes);
    let trimmed = if icon_like { trimmed_icon(&bytes) } else { None };
    let picture = Arc::new(Picture { still: data_uri(mime(name), &bytes), frames, icon_like, trimmed });
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(name.to_string(), picture.clone());
    Some(picture)
}

/// A picture for a drawing that shows it every frame (Mochi's body): made at most `px` wide and
/// high as a PNG data URI (a photo is decoded once here, not 25 times a second), with whether it
/// has see-through parts (a cut-out keeps its own outline); a GIF's first frame, an SVG as it is.
pub fn fitted(name: &str, px: u32) -> Option<(String, bool)> {
    if !valid(name) {
        return None;
    }
    let bytes = std::fs::read(dir()?.join(name)).ok()?;
    if name.to_lowercase().ends_with(".svg") {
        return Some((data_uri(mime(name), &bytes), true));
    }
    let img = image::load_from_memory(&bytes).ok()?;
    let cut_out = img.to_rgba8().pixels().any(|p| p.0[3] < 128);
    // a cut-out without its see-through margin, so it fills the body (owner's 2a, 2026-10-18)
    let img = if cut_out { trimmed(img) } else { img };
    let img = if img.width() > px || img.height() > px { img.resize(px, px, image::imageops::FilterType::Lanczos3) } else { img };
    let mut png = Vec::new();
    img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some((data_uri("image/png", &png), cut_out))
}

/// A picture cropped to what is drawn on it (its pixels that are not see-through).
fn trimmed(img: image::DynamicImage) -> image::DynamicImage {
    let rgba = img.to_rgba8();
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in rgba.enumerate_pixels() {
        if p[3] >= 16 {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x1 < x0 || y1 < y0 { img } else { img.crop_imm(x0, y0, x1 - x0 + 1, y1 - y0 + 1) }
}

/// Every frame of a GIF as a data URI (tests that draw what the engine draws).
#[cfg(test)]
pub fn gif_frame_uris(bytes: &[u8]) -> Vec<String> {
    gif_frames(bytes).into_iter().map(|(u, _)| u).collect()
}

fn gif_frames(bytes: &[u8]) -> Vec<(String, Duration)> {
    let Ok(decoder) = image::codecs::gif::GifDecoder::new(Cursor::new(bytes)) else { return Vec::new() };
    let mut out = Vec::new();
    for frame in decoder.into_frames().take(MAX_FRAMES) {
        let Ok(frame) = frame else { break };
        let (num, den) = frame.delay().numer_denom_ms();
        let ms = num.checked_div(den).unwrap_or(0) as u64;
        // the real delay: the engine skips frames it cannot draw in time instead of slowing down
        let delay = Duration::from_millis(if ms <= BROWSER_MIN_DELAY_MS { 100 } else { ms });
        let img = image::DynamicImage::ImageRgba8(frame.into_buffer());
        let img = if img.width() > FRAME_PX || img.height() > FRAME_PX { img.thumbnail(FRAME_PX, FRAME_PX) } else { img };
        let mut png = Cursor::new(Vec::new());
        if img.write_to(&mut png, image::ImageFormat::Png).is_ok() {
            out.push((data_uri("image/png", png.get_ref()), delay));
        }
    }
    if out.len() < 2 { Vec::new() } else { out }
}

/// The picture as a data URI for an SVG `<image>`. `name#3` is frame 3 of an animated GIF.
/// A picture a plugin sent: only base64 data URIs of image types, so nothing can break out of the
/// SVG attribute it is placed in.
pub fn safe_data_uri(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("data:image/") else { return false };
    let Some((kind, data)) = rest.split_once(";base64,") else { return false };
    matches!(kind, "png" | "jpeg" | "gif" | "webp" | "svg+xml") && s.len() < 4_000_000 && data.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}

/// An animated picture's own file as a data URI, for the window to play it itself as Stream Deck's
/// window does, instead of a stream of the deck's pictures (owner, 2026-10-16); None for anything
/// that is not a GIF in the pictures folder. In looks: `name#anim` (see [`uri`]).
fn image_animation(name: String) -> Option<String> {
    use base64::Engine as _;
    if name.contains(['/', '\\', '#']) || name.contains("..") || !name.to_lowercase().ends_with(".gif") {
        return None;
    }
    let bytes = std::fs::read(dir()?.join(&name)).ok()?;
    Some(format!("data:image/gif;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

pub fn uri(reference: &str) -> Option<String> {
    if reference.starts_with("data:") {
        return safe_data_uri(reference).then(|| reference.to_string());
    }
    if reference == COVER_REF {
        return COVER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }
    // `name#anim`: the GIF itself, for the window's drawings to play
    if let Some(name) = reference.strip_suffix("#anim") {
        return image_animation(name.to_string());
    }
    let (name, frame) = match reference.split_once('#') {
        Some((n, f)) => (n, f.parse::<usize>().ok()),
        None => (reference, None),
    };
    let p = load(name)?;
    match frame {
        Some(i) if !p.frames.is_empty() => Some(p.frames[i % p.frames.len()].0.clone()),
        _ => Some(p.still.clone()),
    }
}

/// The picture for drawing over a whole key or the dial: an icon without its see-through margin,
/// anything else as it is.
pub fn filled_uri(reference: &str) -> Option<String> {
    if !reference.contains('#')
        && let Some(t) = load(reference).and_then(|p| p.trimmed.clone())
    {
        return Some(t);
    }
    uri(reference)
}

/// Frame delays of an animated GIF; None for a still picture.
pub fn animation(name: &str) -> Option<Vec<Duration>> {
    let p = load(name)?;
    (!p.frames.is_empty()).then(|| p.frames.iter().map(|(_, d)| *d).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(img: image::RgbaImage) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn decode(uri: &str) -> image::RgbaImage {
        use base64::Engine as _;
        let data = base64::engine::general_purpose::STANDARD.decode(uri.split_once(";base64,").unwrap().1).unwrap();
        image::load_from_memory(&data).unwrap().to_rgba8()
    }

    #[test]
    fn an_icons_see_through_margin_is_trimmed_for_a_full_key() {
        // a macOS-like icon: 100 px with the drawing in the middle 80 (a wide one: 80 x 60)
        let img = image::RgbaImage::from_fn(100, 100, |x, y| if (10..90).contains(&x) && (20..80).contains(&y) { image::Rgba([200, 30, 30, 255]) } else { image::Rgba([0, 0, 0, 0]) });
        let t = decode(&trimmed_icon(&png(img)).expect("a margin to trim"));
        assert_eq!(t.dimensions(), (80, 80), "a square around the drawing");
        assert_eq!(t.get_pixel(0, 40)[3], 255, "the drawing reaches the left edge");
        assert_eq!(t.get_pixel(40, 5)[3], 0, "above the wide drawing stays see-through");
        // nothing to take off
        let full = image::RgbaImage::from_pixel(50, 50, image::Rgba([1, 2, 3, 255]));
        assert!(trimmed_icon(&png(full)).is_none());
        let empty = image::RgbaImage::from_pixel(50, 50, image::Rgba([0, 0, 0, 0]));
        assert!(trimmed_icon(&png(empty)).is_none());
    }

    #[test]
    fn plugin_pictures_are_checked() {
        assert!(safe_data_uri("data:image/png;base64,iVBORw0KGgo="));
        assert!(!safe_data_uri("data:image/png;base64,abc\"/><script>"));
        assert!(!safe_data_uri("data:text/html;base64,PGI+"));
        assert!(!safe_data_uri("https://example.com/a.png"));
    }

    #[test]
    fn a_players_cover_is_told_by_its_own_bytes() {
        let picture = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(20, 20, image::Rgb([200, 40, 90])));
        let made = |format| {
            let mut out = std::io::Cursor::new(Vec::new());
            picture.write_to(&mut out, format).unwrap();
            out.into_inner()
        };
        let jpeg = made(image::ImageFormat::Jpeg);
        assert_eq!(readable(&jpeg), Some(("image/jpeg".to_string(), jpeg.clone())));
        let filled = [&jpeg[..2], &[0xff; 3], &jpeg[2..]].concat();
        assert!(image::load_from_memory(&filled).is_ok() && !svg_takes("image/jpeg", &filled));
        let (mime, bytes) = readable(&filled).unwrap();
        assert!(mime == "image/png" && svg_takes(&mime, &bytes));
        let (mime, bytes) = readable(&made(image::ImageFormat::Bmp)).unwrap();
        assert_eq!(mime, "image/png");
        assert_eq!(image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap().to_rgb8().get_pixel(5, 5).0, [200, 40, 90]);
        assert_eq!(readable(&[0; 4096]), None);
        assert_eq!(readable(&[]), None);
        assert_eq!(readable(&made(image::ImageFormat::Png)[..40]), None);
    }

    #[test]
    fn names_are_checked() {
        assert!(valid("00ff00ff00ff00ff.png"));
        assert!(!valid("../secret.png"));
        assert!(!valid("C:\\x.png"));
        assert!(!valid("a.exe"));
    }

    #[test]
    fn import_and_animate() {
        let dir = std::env::temp_dir().join(format!("hubdeck-images-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = DIR.set(dir.join("images"));
        // a two-frame GIF built in memory
        let gif_path = dir.join("two.gif");
        {
            let mut file = std::fs::File::create(&gif_path).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new(&mut file);
            for c in [[255u8, 0, 0, 255], [0, 0, 255, 255]] {
                let buf = image::RgbaImage::from_pixel(8, 8, image::Rgba(c));
                enc.encode_frame(image::Frame::from_parts(buf, 0, 0, image::Delay::from_numer_denom_ms(20, 1))).unwrap();
            }
        }
        let name = import(&gif_path).unwrap();
        assert!(name.ends_with(".gif"));
        assert_eq!(import(&gif_path).unwrap(), name, "same content, same name");
        let delays = animation(&name).unwrap();
        assert_eq!(delays, vec![Duration::from_millis(20); 2], "the GIF's own pace, as in the window");
        assert!(uri(&format!("{name}#1")).unwrap().starts_with("data:image/png;base64,"));
        assert!(uri(&name).unwrap().starts_with("data:image/gif;base64,"));
        assert!(import(&dir.join("missing.txt")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
