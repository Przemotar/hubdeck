//! The ground of icons and words on a scene: round them, and only there, a bright scene is dimmed softly to a light on which
//! they read, whatever the scene (owner, 2026-12-22: every scene did this for itself, a dark patch in the middle of each key, seen as a
//! patch on a key without an icon; it should be there by default). A dark scene is hardly touched and keeps its detail:
//! what is dimmed is the light of a neighbourhood, not each pixel for itself.

/// The light (linear, 0..1) that stays round the content: white on it stands at about 9 to 1, an icon's grey at 6.
const LIGHT: f32 = 0.07;
/// How far round a shape its ground is whole, px, and how softly it ends (two box blurs of this radius).
const WIDE: usize = 13;
const SOFT: usize = 6;
/// The light is read in squares of this side, px.
const CELL: usize = 4;

/// The same work built twice: for a processor with AVX2 (a PC of the last ten years) and for any other. The numbers are the same.
macro_rules! faster {
    ($(#[$note:meta])* $v:vis fn $name:ident($($a:ident: $t:ty),* $(,)?) $(-> $r:ty)? $body:block) => {
        $(#[$note])*
        $v fn $name($($a: $t),*) $(-> $r)? {
            #[inline(always)]
            fn plain($($a: $t),*) $(-> $r)? $body
            #[cfg(target_arch = "x86_64")]
            {
                #[target_feature(enable = "avx2")]
                fn wide($($a: $t),*) $(-> $r)? {
                    plain($($a),*)
                }
                if std::arch::is_x86_feature_detected!("avx2") {
                    // SAFETY: the processor has AVX2, asked just now.
                    return unsafe { wide($($a),*) };
                }
            }
            plain($($a),*)
        }
    };
}
pub(super) use faster;

/// Some pixels of a picture with a number each (1..=255), kept as stretches of its rows: where one starts and how long it is.
/// The next pixel is the next number, so a stretch is worked on many pixels at a time.
#[derive(Default)]
pub struct Spots {
    runs: Vec<(u32, u32)>,
    much: Vec<u8>,
}

impl Spots {
    /// The numbers of a row that starts at `from`; a nought is no spot.
    fn row(&mut self, from: usize, row: &[u8]) {
        let mut x = 0;
        while x < row.len() {
            let Some(start) = row[x..].iter().position(|v| *v > 0).map(|n| x + n) else { return };
            let end = row[start..].iter().position(|v| *v == 0).map_or(row.len(), |n| start + n);
            self.runs.push(((from + start) as u32, (end - start) as u32));
            self.much.extend_from_slice(&row[start..end]);
            x = end;
        }
    }

    /// A picture's part (its corner and its width) of numbers a row after another, as spots of the whole `w` wide.
    pub fn of(part: &[u8], pw: usize, (x0, y0): (usize, usize), w: usize) -> Self {
        let mut spots = Self::default();
        for (y, row) in part.chunks(pw).enumerate() {
            spots.row((y0 + y) * w + x0, row);
        }
        spots
    }

    /// The same spots in a picture `w` wide, of which theirs (`pw` wide) is the part at `x0`, `y0`.
    fn moved(mut self, pw: usize, (x0, y0): (usize, usize), w: usize) -> Self {
        for (from, _) in &mut self.runs {
            let i = *from as usize;
            *from = ((y0 + i / pw) * w + x0 + i % pw) as u32;
        }
        self
    }

    /// Each stretch: its first pixel and its numbers.
    fn runs(&self) -> impl Iterator<Item = (usize, &[u8])> {
        let mut at = 0;
        self.runs.iter().map(move |&(from, len)| {
            let much = &self.much[at..at + len as usize];
            at += len as usize;
            (from as usize, much)
        })
    }
}

/// The ground of one content on a picture of `w` x `h`.
pub struct Calm {
    w: usize,
    h: usize,
    at: Spots,
}

/// The shadow and the ground of the content of the fifteen keys. A key's are worked out again only when its own content changed:
/// one key with a moving frame had both made anew for the whole deck at every picture, 3 ms of it (2026-12-23).
#[derive(Default)]
pub struct Keys {
    of: [Key; 15],
    /// The mask it was all made for ([`super::canvas::Inputs::mask_id`]).
    made_for: u64,
}

#[derive(Default)]
struct Key {
    print: Option<u64>,
    shade: Spots,
    at: Spots,
}

/// A key's part of the panel: its window (79 x 75) and half of the space round it.
fn part(k: usize, w: usize, h: usize) -> (usize, usize, usize, usize) {
    let (x, y) = (k % 5 * 100, k / 5 * 99);
    let (x0, y0) = (x.saturating_sub(10), y.saturating_sub(12));
    (x0, y0, (x + 90).min(w) - x0, (y + 87).min(h) - y0)
}

/// The keys whose own ground is light, on the panel before a scene is drawn over it. The dark ground was laid on them, too: the
/// black words of a white key fell from 8.4 to 2.3 in contrast (2026-12-23, against 0.2.9).
pub fn light_keys(panel: &[u8], w: usize, h: usize) -> [bool; 15] {
    std::array::from_fn(|k| {
        let (x0, y0) = (k % 5 * 100, k / 5 * 99);
        let spots = [(6, 6), (72, 6), (6, 68), (72, 68), (39, 4), (39, 70)];
        let sum: f32 = spots
            .iter()
            .map(|(x, y)| {
                let (x, y) = (x0 + x, y0 + y);
                let Some(p) = (x < w && y < h).then(|| (y * w + x) * 4).and_then(|i| panel.get(i..i + 4)) else { return 0.0 };
                (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])) / 255.0 * f32::from(p[3]) / 255.0
            })
            .sum();
        sum / spots.len() as f32 > 0.6
    })
}

impl Keys {
    /// Dims the picture (RGBA, the panel's `w` x `h`) round what `mask` shows, and casts its shadow. `id`: which mask it is.
    /// `light`: the keys with a light ground of their own ([`light_keys`]): what stands on them is dark and reads by itself.
    pub fn lay(&mut self, mask: &[u8], id: u64, w: usize, h: usize, picture: &mut [u8], light: &[bool; 15]) {
        let same = std::mem::replace(&mut self.made_for, id) == id;
        for (k, key) in self.of.iter_mut().enumerate().filter(|_| !same) {
            let (x0, y0, pw, ph) = part(k, w, h);
            let rows = || (y0..y0 + ph).map(|y| &mask[y * w + x0..y * w + x0 + pw]);
            let print = rows().fold(0xcbf2_9ce4_8422_2325u64, |f, row| {
                let (eights, rest) = row.as_chunks::<8>();
                let f = eights.iter().fold(f, |f, e| (f ^ u64::from_le_bytes(*e)).wrapping_mul(0x100_0000_01b3).rotate_left(29));
                rest.iter().fold(f, |f, b| (f ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
            });
            if key.print == Some(print) {
                continue;
            }
            key.print = Some(print);
            let mut own = Vec::with_capacity(pw * ph);
            rows().for_each(|row| own.extend_from_slice(row));
            key.shade = super::canvas::shade(&own, pw, ph).moved(pw, (x0, y0), w);
            key.at = touched(&own, pw, ph).moved(pw, (x0, y0), w);
        }
        let none = Spots::default();
        let ground: [&Spots; 15] = std::array::from_fn(|k| if light[k] { &none } else { &self.of[k].at });
        dim(picture, w, h, &ground);
        for (key, _) in self.of.iter().zip(light).filter(|(_, light)| !**light) {
            cast(picture, &key.shade);
        }
    }
}

/// The part of a cover that holds anything, with `margin` round it: its corner, its size and the cover in it. None: nothing there.
pub fn cut(mask: &[u8], w: usize, h: usize, margin: usize) -> Option<(usize, usize, usize, usize, Vec<u8>)> {
    let row = |y: usize| &mask[y * w..(y + 1) * w];
    let some = |y: &usize| row(*y).iter().any(|m| *m > 0);
    let (top, bottom) = ((0..h).find(some)?, (0..h).rev().find(some)?);
    let left = (top..=bottom).filter_map(|y| row(y).iter().position(|m| *m > 0)).min()?;
    let right = (top..=bottom).filter_map(|y| row(y).iter().rposition(|m| *m > 0)).max()?;
    let (x0, y0, x1, y1) = (left.saturating_sub(margin), top.saturating_sub(margin), (right + 1 + margin).min(w), (bottom + 1 + margin).min(h));
    let mut part = Vec::with_capacity((x1 - x0) * (y1 - y0));
    (y0..y1).for_each(|y| part.extend_from_slice(&row(y)[x0..x1]));
    Some((x0, y0, x1 - x0, y1 - y0, part))
}

/// The pixels the ground of this content touches. It is wide and soft, so it is worked out at half the size, where a quarter
/// of the pixels say the same.
fn touched(mask: &[u8], w: usize, h: usize) -> Spots {
    let Some((x0, y0, cw, ch, mask)) = cut(mask, w, h, WIDE + 2 * SOFT) else { return Spots::default() };
    let (hw, hh) = (cw.div_ceil(2), ch.div_ceil(2));
    let mut half = vec![0u16; hw * hh];
    for (y, row) in mask.chunks(cw).enumerate() {
        for (x, m) in row.iter().enumerate() {
            half[y / 2 * hw + x / 2] += u16::from(*m);
        }
    }
    half.iter_mut().for_each(|v| *v /= 4);
    // a thin line counts as a full shape: seven times what a blur leaves of it
    let wide: Vec<u16> = super::canvas::box_blur(half, hw, hh, WIDE / 2).into_iter().map(|v| (v * 7).min(255)).collect();
    let soft = super::canvas::box_blur(super::canvas::box_blur(wide, hw, hh, SOFT / 2), hw, hh, SOFT / 2);
    let mut at = vec![0u8; mask.len()];
    for (y, (row, at)) in mask.chunks(cw).zip(at.chunks_mut(cw)).enumerate() {
        // between the four pixels round it: three parts of the nearer, one of the farther
        let (near, far) = (y / 2, if y % 2 == 0 { (y / 2).saturating_sub(1) } else { (y / 2 + 1).min(hh - 1) });
        for (x, (m, at)) in row.iter().zip(at).enumerate() {
            let (n, f) = (x / 2, if x % 2 == 0 { (x / 2).saturating_sub(1) } else { (x / 2 + 1).min(hw - 1) });
            let much = (9 * soft[near * hw + n] + 3 * (soft[near * hw + f] + soft[far * hw + n]) + soft[far * hw + f]) / 16;
            // under an opaque picture nothing of the scene is seen
            if *m < 255 {
                *at = much.min(255) as u8;
            }
        }
    }
    Spots::of(&at, cw, (x0, y0), w)
}

impl Calm {
    /// `mask`: how much of each pixel the content covers.
    pub fn of(mask: &[u8], w: usize, h: usize) -> Self {
        Self { w, h, at: touched(mask, w, h) }
    }

    /// Dims the picture (RGBA) where it is too light for the content.
    pub fn lay(&self, picture: &mut [u8]) {
        dim(picture, self.w, self.h, &[&self.at]);
    }
}

faster! {
/// Dims these pixels of the picture (RGBA) where the light round them is too much for content.
fn dim(picture: &mut [u8], w: usize, h: usize, at: &[&Spots]) {
    if picture.len() < w * h * 4 {
        return;
    }
    let t = table();
    let (cw, ch) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let mut light = vec![0u16; cw * ch];
    for (cy, row) in light.chunks_mut(cw).enumerate() {
        for (cx, cell) in row.iter_mut().enumerate() {
            let (mut sum, mut n) = (0u32, 0u32);
            // four of its sixteen pixels say enough
            for (dx, dy) in [(0, 1), (2, 0), (1, 3), (3, 2)] {
                let (x, y) = (cx * CELL + dx, cy * CELL + dy);
                if x < w && y < h {
                    let p = &picture[(y * w + x) * 4..][..3];
                    sum += t.red[p[0] as usize] + t.green[p[1] as usize] + t.blue[p[2] as usize];
                    n += 1;
                }
            }
            *cell = (sum / n.max(1)) as u16;
        }
    }
    // the light of some 20 px round, so that a line or a star stays what it is
    for _ in 0..2 {
        light = super::canvas::box_blur(light, cw, ch, 2);
    }
    let keep: Vec<u32> = light.iter().map(|l| t.keep[(*l >> 2).min(1023) as usize]).collect();
    // between the middles of the squares: the square before, the one after and how far to it, in 256ths
    let between = |i: usize, n: usize| {
        let at = ((i as f32 + 0.5) / CELL as f32 - 0.5).max(0.0);
        (at as usize, (at as usize + 1).min(n - 1), (at.fract() * 256.0) as u32)
    };
    let columns: Vec<(usize, usize, u32)> = (0..w).map(|x| between(x, cw)).collect();
    let mut line = vec![0u32; cw];
    for (from, much) in at.iter().flat_map(|s| s.runs()) {
        let (x, (y0, y1, ty)) = (from % w, between(from / w, ch));
        let columns = &columns[x..x + much.len()];
        // the squares of this stretch, between their two rows
        let cells = columns[0].0..columns[much.len() - 1].1 + 1;
        let mut whole = true;
        for ((o, a), b) in line[cells.clone()].iter_mut().zip(&keep[y0 * cw..][cells.clone()]).zip(&keep[y1 * cw..][cells]) {
            *o = a * (256 - ty) + b * ty;
            whole &= *o == WHOLE * 256;
        }
        if whole {
            continue;
        }
        let of = |m: u8, (a, b, tx): (usize, usize, u32)| {
            let stays = (line[a] * (256 - tx) + line[b] * tx) >> 16;
            (WHOLE - u32::from(m) * (WHOLE - stays) / 255) as u16
        };
        let picture = &mut picture[from * 4..(from + much.len()) * 4];
        let (eights, rest) = picture.as_chunks_mut::<32>();
        let (much, much_rest) = much.as_chunks::<8>();
        let (places, places_rest) = columns.as_chunks::<8>();
        for ((px, m), c) in eights.iter_mut().zip(much).zip(places) {
            let k: [u16; 8] = std::array::from_fn(|i| of(m[i], c[i]));
            // the fourth is the alpha: it stays
            let k: [u16; 32] = std::array::from_fn(|i| if i % 4 == 3 { WHOLE as u16 } else { k[i / 4] });
            for (c, k) in px.iter_mut().zip(k) {
                *c = ((u32::from(u16::from(*c) << 4) * u32::from(k)) >> 16) as u8;
            }
        }
        for ((px, m), c) in rest.as_chunks_mut::<4>().0.iter_mut().zip(much_rest).zip(places_rest) {
            let k = u32::from(of(*m, *c));
            for c in &mut px[..3] {
                *c = (u32::from(*c) * k / WHOLE) as u8;
            }
        }
    }
}
}

faster! {
/// Darkens a picture (RGBA): of each spot's light its number stays, in 255ths.
pub fn cast(picture: &mut [u8], shade: &Spots) {
    for (from, keep) in shade.runs() {
        let (eights, rest) = picture[from * 4..(from + keep.len()) * 4].as_chunks_mut::<32>();
        let (keep, keep_rest) = keep.as_chunks::<8>();
        for (px, k) in eights.iter_mut().zip(keep) {
            let k: [u16; 32] = std::array::from_fn(|i| if i % 4 == 3 { 255 } else { u16::from(k[i / 4]) });
            for (c, k) in px.iter_mut().zip(k) {
                *c = (u16::from(*c) * k / 255) as u8;
            }
        }
        for (px, k) in rest.as_chunks_mut::<4>().0.iter_mut().zip(keep_rest) {
            for c in &mut px[..3] {
                *c = (u16::from(*c) * u16::from(*k) / 255) as u8;
            }
        }
    }
}
}

/// A pixel that stays as it is, in the numbers of [`Tables::keep`].
const WHOLE: u32 = 4096;

/// Worked out once: a byte of each colour as its share of the light (0..4095), and how much of a pixel stays by the light round it.
struct Tables {
    red: [u32; 256],
    green: [u32; 256],
    blue: [u32; 256],
    keep: [u32; 1024],
}

fn table() -> &'static Tables {
    static T: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
    let share = |of: f32| std::array::from_fn(|i| ((i as f32 / 255.0).powf(2.2) * of * 4095.0 + 0.5) as u32);
    T.get_or_init(|| Tables {
        red: share(0.2126),
        green: share(0.7152),
        blue: share(0.0722),
        keep: std::array::from_fn(|i| ((LIGHT / ((i as f32 + 0.5) / 1024.0).max(LIGHT)).powf(1.0 / 2.2) * WHOLE as f32) as u32),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 120;
    const H: usize = 90;

    /// A square of content in the middle of a picture of one grey; the grey beside the square and at the picture's corner after.
    fn beside_and_far(grey: u8) -> (u8, u8) {
        let mask: Vec<u8> = (0..W * H).map(|i| if (45..75).contains(&(i % W)) && (30..60).contains(&(i / W)) { 255 } else { 0 }).collect();
        let mut p = [grey, grey, grey, 255].repeat(W * H);
        Calm::of(&mask, W, H).lay(&mut p);
        (p[(45 * W + 42) * 4], p[(2 * W + 2) * 4])
    }

    #[test]
    fn a_light_scene_is_dimmed_round_the_content_alone() {
        let (beside, far) = beside_and_far(220);
        let light = (f32::from(beside) / 255.0).powf(2.2);
        assert!(1.05 / (light + 0.05) > 7.0, "white reads beside it: {beside}");
        assert_eq!(far, 220, "the rest of the scene is as it was");
    }

    /// Many pixels at a time give the numbers one at a time gives, over any stretch and any light.
    #[test]
    fn many_pixels_at_a_time_are_dimmed_as_one_is() {
        let noise = |i: usize| (i.wrapping_mul(2_654_435_761) >> 13) as u8;
        let picture: Vec<u8> = (0..W * H * 4).map(|i| if i % 4 == 3 { 255 } else { noise(i).saturating_add((i / 200) as u8) }).collect();
        let mask: Vec<u8> = (0..W * H).map(|i| if (i % W + i / W * 3) % 37 < 9 && i % W > 20 && i % W < 71 { noise(i) | 1 } else { 0 }).collect();
        let at = touched(&mask, W, H);
        assert!(at.runs().map(|(_, m)| m.len()).any(|n| n % 8 != 0), "a stretch with a rest");
        let mut quick = picture.clone();
        dim(&mut quick, W, H, &[&at]);
        // each pixel by the formula: the light of the squares round it, between their middles
        let t = table();
        let (cw, ch) = (W.div_ceil(CELL), H.div_ceil(CELL));
        let mut light: Vec<u32> = (0..cw * ch)
            .map(|c| {
                let all: Vec<u32> = [(0, 1), (2, 0), (1, 3), (3, 2)]
                    .iter()
                    .map(|(dx, dy)| (c % cw * CELL + dx, c / cw * CELL + dy))
                    .filter(|(x, y)| *x < W && *y < H)
                    .map(|(x, y)| (y * W + x) * 4)
                    .map(|i| t.red[picture[i] as usize] + t.green[picture[i + 1] as usize] + t.blue[picture[i + 2] as usize])
                    .collect();
                all.iter().sum::<u32>() / all.len() as u32
            })
            .collect();
        for _ in 0..2 {
            light = super::super::canvas::plain_blur(&light, cw, ch, 2);
        }
        let mut slow = picture.clone();
        for (from, much) in at.runs() {
            for (n, m) in much.iter().enumerate() {
                let (x, y) = ((from + n) % W, (from + n) / W);
                let near = |i: usize| ((i as f32 + 0.5) / CELL as f32 - 0.5).max(0.0);
                let (ax, ay) = (near(x), near(y));
                let keep = |cx: usize, cy: usize| t.keep[(light[cy.min(ch - 1) * cw + cx.min(cw - 1)] >> 2).min(1023) as usize];
                let (tx, ty) = ((ax.fract() * 256.0) as u32, (ay.fract() * 256.0) as u32);
                let across = |cy: usize| keep(ax as usize, cy) * (256 - tx) + keep(ax as usize + 1, cy) * tx;
                let stays = (across(ay as usize) * (256 - ty) + across(ay as usize + 1) * ty) >> 16;
                let k = WHOLE - u32::from(*m) * (WHOLE - stays) / 255;
                for c in &mut slow[(from + n) * 4..(from + n) * 4 + 3] {
                    *c = (u32::from(*c) * k / WHOLE) as u8;
                }
            }
        }
        assert!(quick == slow);
        let mut shaded = picture.clone();
        cast(&mut shaded, &at);
        for (from, keep) in at.runs() {
            for (n, k) in keep.iter().enumerate() {
                let i = (from + n) * 4;
                assert_eq!(shaded[i..i + 4], picture[i..i + 4].iter().enumerate().map(|(c, v)| if c == 3 { *v } else { (u32::from(*v) * u32::from(*k) / 255) as u8 }).collect::<Vec<_>>()[..]);
            }
        }
        assert_eq!(
            shaded.iter().zip(&picture).filter(|(a, b)| a != b).count(),
            shaded.iter().zip(&picture).enumerate().filter(|(i, (a, b))| a != b && at.runs().any(|(f, m)| (f..f + m.len()).contains(&(i / 4)))).count(),
            "nothing else changes"
        );
    }

    #[test]
    fn a_dark_scene_stays_as_it_is() {
        assert_eq!(beside_and_far(50), (50, 50));
    }

    #[test]
    fn a_key_without_content_shows_the_whole_scene() {
        let mut p = [230, 200, 90, 255].repeat(W * H);
        let was = p.clone();
        Calm::of(&vec![0; W * H], W, H).lay(&mut p);
        assert!(p == was);
    }

    /// A white key of the user's own keeps its white round the black words, a dark one beside it gets its ground (2026-12-23).
    #[test]
    fn a_light_key_gets_no_dark_ground() {
        let (w, h) = (479, 273);
        let mut panel = [30u8, 30, 40, 255].repeat(w * h);
        for y in 0..75 {
            for x in 0..79 {
                panel[(y * w + x) * 4..][..3].copy_from_slice(&[240, 240, 240]);
            }
        }
        let light = light_keys(&panel, w, h);
        assert_eq!(light.iter().filter(|l| **l).count(), 1);
        assert!(light[0]);
        // the same content on both, a bright scene behind it
        let mask: Vec<u8> = (0..w * h).map(|i| if (25..55).contains(&(i % w % 100)) && i % w < 200 && (25..50).contains(&(i / w)) { 255 } else { 0 }).collect();
        let mut picture = [240u8, 240, 240, 255].repeat(w * h);
        Keys::default().lay(&mask, 1, w, h, &mut picture, &light);
        let at = |x: usize| picture[(37 * w + x) * 4];
        assert_eq!(at(58), 240, "beside the content of the white key");
        assert!(at(158) < 160, "beside the content of the dark one: {}", at(158));
    }
}
