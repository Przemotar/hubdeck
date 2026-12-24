//! JPEG for the deck's screens, the same bytes as the `jpeg-encoder` crate makes (full colour, the standard Huffman tables) in a
//! fraction of its time. Packing 24 key panels and 24 dials a second took a quarter of the engine's processor time (2026-12-23): the
//! crate fetches a block's pixels one by one and walks all 64 numbers of every block, most of them noughts. The header and the
//! tables are the crate's own; the tests hold the two against each other byte by byte. (With its `simd` feature the crate itself rounds two rows
//! of every other column down, `PW_DESCALE_P2X` in 0.6.1: a coefficient here and there one off. Without it, as here, it is exact.)

use std::sync::{Arc, Mutex};

/// Where the numbers of a block stand on the way through it, from the flat to the fine.
const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52,
    45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// For each byte of a block's 64 "is it a nought" bits, the same bits on the zigzag's way.
static ON_THE_WAY: std::sync::LazyLock<Box<[[u64; 256]; 8]>> = std::sync::LazyLock::new(|| {
    let mut to = [0u8; 64];
    ZIGZAG.iter().enumerate().for_each(|(k, n)| to[*n as usize] = k as u8);
    let mut all = Box::new([[0u64; 256]; 8]);
    for (row, bytes) in all.iter_mut().enumerate() {
        for (byte, way) in bytes.iter_mut().enumerate() {
            *way = (0..8).filter(|b| byte >> b & 1 == 1).fold(0, |m, b| m | 1 << to[row * 8 + b]);
        }
    }
    all
});

/// Everything of a picture's file that does not depend on its pixels.
struct Head {
    bytes: Vec<u8>,
    /// For luma and for colour: what each number of a block is divided by, as a multiplication and what is added before it.
    divide: [([i32; 64], [i32; 64]); 2],
    /// Huffman codes and their lengths, by symbol.
    dc: [[(u32, u8); 256]; 2],
    ac: [[(u32, u8); 256]; 2],
}

/// A division by `d` as the crate does it.
fn divided(d: u32) -> (i32, i32) {
    let (by, rest, half) = ((1 << 15) / d, (1 << 15) % d, d / 2);
    match rest {
        0 => (by as i32, half as i32),
        r if r <= half => (by as i32, half as i32 + 1),
        _ => (by as i32 + 1, half as i32),
    }
}

impl Head {
    /// Read from a picture of 8 x 8 px the crate makes.
    fn new(w: u16, h: u16, quality: u8) -> Option<Self> {
        let mut bytes = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut bytes, quality);
        // every pixel's own colour (below quality 90 the crate halves the colour, which smears red and orange edges: the
        // owner saw it on Firefox's icon, 2026-10-26); the standard Huffman tables only: with tables made for the picture the
        // deck drew the first rows and then black (camera, 2026-10-26 00:36), its decoder takes the standard tables
        encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
        encoder.encode(&[0; 256], 8, 8, jpeg_encoder::ColorType::Rgba).ok()?;
        let mut head = Self { bytes: Vec::new(), divide: [([0; 64], [0; 64]); 2], dc: [[(0, 0); 256]; 2], ac: [[(0, 0); 256]; 2] };
        let mut at = 2;
        loop {
            let (kind, len) = (*bytes.get(at + 1)?, usize::from(u16::from_be_bytes([*bytes.get(at + 2)?, *bytes.get(at + 3)?])));
            let part = at + 4..at + 2 + len;
            match kind {
                0xDB => {
                    let (table, values) = bytes.get(part)?.split_first()?;
                    let (by, add) = head.divide.get_mut(usize::from(*table))?;
                    for (n, v) in ZIGZAG.iter().zip(values) {
                        // the transform's numbers are eight times too big
                        (by[*n as usize], add[*n as usize]) = divided(u32::from(*v) * 8);
                    }
                }
                0xC4 => {
                    let part = bytes.get(part)?;
                    let codes = if part[0] >> 4 == 0 { &mut head.dc } else { &mut head.ac }.get_mut(usize::from(part[0] & 15))?;
                    let (mut code, mut values) = (0u32, part[17..].iter());
                    for (i, n) in part[1..17].iter().enumerate() {
                        for _ in 0..*n {
                            codes[usize::from(*values.next()?)] = (code, i as u8 + 1);
                            code += 1;
                        }
                        code <<= 1;
                    }
                }
                0xC0 => {
                    bytes[at + 5..at + 7].copy_from_slice(&h.to_be_bytes());
                    bytes[at + 7..at + 9].copy_from_slice(&w.to_be_bytes());
                }
                0xDA => {
                    bytes.truncate(at + 2 + len);
                    head.bytes = bytes;
                    return Some(head);
                }
                _ => {}
            }
            at += 2 + len;
        }
    }

    /// The one for this size and quality, made once.
    fn of(w: u16, h: u16, quality: u8) -> Option<Arc<Self>> {
        type Made = Vec<((u16, u16, u8), Arc<Head>)>;
        static MADE: Mutex<Made> = Mutex::new(Vec::new());
        let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, head)) = made.iter().find(|(k, _)| *k == (w, h, quality)) {
            return Some(head.clone());
        }
        let head = Arc::new(Self::new(w, h, quality)?);
        if made.len() >= 24 {
            made.remove(0);
        }
        made.push(((w, h, quality), head.clone()));
        Some(head)
    }
}

/// The bits of the file, 64 at a time.
struct Bits {
    out: Vec<u8>,
    held: u64,
    free: i32,
}

impl Bits {
    #[inline(always)]
    fn put(&mut self, value: u32, size: u8) {
        let free = self.free - i32::from(size);
        if free < 0 {
            self.held = (self.held << (i32::from(size) + free)) | (u64::from(value) >> -free);
            self.full();
            self.held = u64::from(value);
            self.free = free + 64;
        } else {
            self.held = (self.held << size) | u64::from(value);
            self.free = free;
        }
    }

    #[inline(always)]
    fn full(&mut self) {
        let bytes = self.held.to_be_bytes();
        // a byte of ones has a nought byte after it
        if self.held & 0x8080_8080_8080_8080 & !self.held.wrapping_add(0x0101_0101_0101_0101) == 0 {
            self.out.extend_from_slice(&bytes);
        } else {
            bytes.iter().for_each(|b| self.byte(*b));
        }
    }

    fn byte(&mut self, b: u8) {
        self.out.push(b);
        if b == 0xFF {
            self.out.push(0);
        }
    }

    /// Ones up to the end of the last byte.
    fn end(mut self) -> Vec<u8> {
        self.put(0x7F, 7);
        let (held, used) = (self.held, 64 - self.free);
        (0..used / 8).for_each(|i| self.byte((held >> (used - 8 * (i + 1))) as u8));
        self.out
    }
}

/// Eight numbers worked on at once, eight of them a block.
trait Lanes: Copy {
    fn of(v: &[i16; 8]) -> Self;
    fn plus(self, o: Self) -> Self;
    fn less(self, o: Self) -> Self;
    fn times(self, by: i32) -> Self;
    /// `(self + add) >> N`
    fn down<const N: i32>(self, add: i32) -> Self;
    /// Rows for columns.
    fn turned(a: [Self; 8]) -> [Self; 8];
    /// Divided ([`divided`]), nought in the middle.
    fn share(self, by: &[i32; 8], add: &[i32; 8]) -> Self;
    fn pair(a: Self, b: Self, to: &mut [i16; 16]);
}

impl Lanes for [i32; 8] {
    #[inline(always)]
    fn of(v: &[i16; 8]) -> Self {
        v.map(i32::from)
    }
    #[inline(always)]
    fn plus(self, o: Self) -> Self {
        std::array::from_fn(|i| self[i] + o[i])
    }
    #[inline(always)]
    fn less(self, o: Self) -> Self {
        std::array::from_fn(|i| self[i] - o[i])
    }
    #[inline(always)]
    fn times(self, by: i32) -> Self {
        self.map(|v| v * by)
    }
    #[inline(always)]
    fn down<const N: i32>(self, add: i32) -> Self {
        self.map(|v| (v + add) >> N)
    }
    #[inline(always)]
    fn turned(a: [Self; 8]) -> [Self; 8] {
        std::array::from_fn(|y| std::array::from_fn(|x| a[x][y]))
    }
    #[inline(always)]
    fn share(self, by: &[i32; 8], add: &[i32; 8]) -> Self {
        std::array::from_fn(|i| {
            let much = ((self[i].abs() + add[i]) * by[i]) >> 15;
            if self[i] < 0 { -much } else { much }
        })
    }
    #[inline(always)]
    fn pair(a: Self, b: Self, to: &mut [i16; 16]) {
        to.iter_mut().zip(a.iter().chain(&b)).for_each(|(t, v)| *t = *v as i16);
    }
}

#[cfg(target_arch = "x86_64")]
mod wide {
    use std::arch::x86_64::*;

    /// The same with AVX2. Made and used only in `body_wide`, which runs where the processor has it.
    #[derive(Clone, Copy)]
    pub struct Avx(__m256i);

    // SAFETY, for all of it: only `body_wide` works with this type, so the processor has AVX2; each load and store is of an array of
    // just that size.
    impl super::Lanes for Avx {
        #[inline(always)]
        fn of(v: &[i16; 8]) -> Self {
            Self(unsafe { _mm256_cvtepi16_epi32(_mm_loadu_si128(v.as_ptr().cast())) })
        }
        #[inline(always)]
        fn plus(self, o: Self) -> Self {
            Self(unsafe { _mm256_add_epi32(self.0, o.0) })
        }
        #[inline(always)]
        fn less(self, o: Self) -> Self {
            Self(unsafe { _mm256_sub_epi32(self.0, o.0) })
        }
        #[inline(always)]
        fn times(self, by: i32) -> Self {
            Self(unsafe { _mm256_mullo_epi32(self.0, _mm256_set1_epi32(by)) })
        }
        #[inline(always)]
        fn down<const N: i32>(self, add: i32) -> Self {
            Self(unsafe { _mm256_srai_epi32::<N>(_mm256_add_epi32(self.0, _mm256_set1_epi32(add))) })
        }
        #[inline(always)]
        fn turned(a: [Self; 8]) -> [Self; 8] {
            unsafe {
                let two = |a: Self, b: Self| (_mm256_unpacklo_epi32(a.0, b.0), _mm256_unpackhi_epi32(a.0, b.0));
                let four = |a: __m256i, b: __m256i| (_mm256_unpacklo_epi64(a, b), _mm256_unpackhi_epi64(a, b));
                let ((a0, a1), (b0, b1), (c0, c1), (d0, d1)) = (two(a[0], a[1]), two(a[2], a[3]), two(a[4], a[5]), two(a[6], a[7]));
                let ((r0, r1), (r2, r3), (s0, s1), (s2, s3)) = (four(a0, b0), four(a1, b1), four(c0, d0), four(c1, d1));
                let low = |a, b| Self(_mm256_permute2x128_si256::<0x20>(a, b));
                let high = |a, b| Self(_mm256_permute2x128_si256::<0x31>(a, b));
                [low(r0, s0), low(r1, s1), low(r2, s2), low(r3, s3), high(r0, s0), high(r1, s1), high(r2, s2), high(r3, s3)]
            }
        }
        #[inline(always)]
        fn share(self, by: &[i32; 8], add: &[i32; 8]) -> Self {
            unsafe {
                let (by, add) = (_mm256_loadu_si256(by.as_ptr().cast()), _mm256_loadu_si256(add.as_ptr().cast()));
                let much = _mm256_srai_epi32::<15>(_mm256_mullo_epi32(_mm256_add_epi32(_mm256_abs_epi32(self.0), add), by));
                Self(_mm256_sign_epi32(much, self.0))
            }
        }
        #[inline(always)]
        fn pair(a: Self, b: Self, to: &mut [i16; 16]) {
            unsafe { _mm256_storeu_si256(to.as_mut_ptr().cast(), _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi32(a.0, b.0))) }
        }
    }
}

/// One pass of the integer transform (Loeffler, Ligtenberg and Moschytz, as the IJG's `jfdctint` does it) over eight lines at once.
/// The first keeps two bits more, the second takes them away.
#[inline(always)]
fn pass<L: Lanes, const FIRST: bool>(d: [L; 8]) -> [L; 8] {
    let down = |v: L| if FIRST { v.down::<11>(1 << 10) } else { v.down::<15>(1 << 14) };
    let flat = |v: L| if FIRST { v.times(4) } else { v.down::<2>(2) };
    let (s0, s1, s2, s3) = (d[0].plus(d[7]), d[1].plus(d[6]), d[2].plus(d[5]), d[3].plus(d[4]));
    let (t7, t6, t5, t4) = (d[0].less(d[7]), d[1].less(d[6]), d[2].less(d[5]), d[3].less(d[4]));
    let (e0, e3, e1, e2) = (s0.plus(s3), s0.less(s3), s1.plus(s2), s1.less(s2));
    let z = e2.plus(e3).times(4433);
    let (z3, z4) = (t4.plus(t6), t5.plus(t7));
    let z5 = z3.plus(z4).times(9633);
    let (z1, z2) = (t4.plus(t7).times(-7373), t5.plus(t6).times(-20995));
    let (z3, z4) = (z3.times(-16069).plus(z5), z4.times(-3196).plus(z5));
    [
        flat(e0.plus(e1)),
        down(t7.times(12299).plus(z1).plus(z4)),
        down(z.plus(e3.times(6270))),
        down(t6.times(25172).plus(z2).plus(z3)),
        flat(e0.less(e1)),
        down(t5.times(16819).plus(z2).plus(z4)),
        down(z.less(e2.times(15137))),
        down(t4.times(2446).plus(z1).plus(z3)),
    ]
}

/// A block's pixels, transformed and divided, by rows.
#[inline(always)]
fn block<L: Lanes>(px: [&[i16; 8]; 8], (by, add): &([i32; 64], [i32; 64])) -> [i16; 64] {
    let done = pass::<L, false>(L::turned(pass::<L, true>(L::turned(px.map(L::of)))));
    let mut q = [0i16; 64];
    for (r, to) in q.as_chunks_mut::<16>().0.iter_mut().enumerate() {
        let row = |r: usize| done[r].share(&by.as_chunks().0[r], &add.as_chunks().0[r]);
        L::pair(row(r * 2), row(r * 2 + 1), to);
    }
    q
}

/// Which of a block's numbers are not nought, a bit each.
#[inline(always)]
fn some(q: &[i16; 64]) -> u64 {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_packs_epi16, _mm_setzero_si128};
        let mut bits = 0u64;
        for (i, part) in q.as_chunks::<16>().0.iter().enumerate() {
            // SAFETY: SSE2 is part of every x86-64 processor; the sixteen numbers are 32 bytes, read as two halves.
            let none = unsafe {
                let p = part.as_ptr().cast();
                let bytes = _mm_packs_epi16(_mm_loadu_si128(p), _mm_loadu_si128(p.add(1)));
                _mm_movemask_epi8(_mm_cmpeq_epi8(bytes, _mm_setzero_si128()))
            };
            bits |= u64::from(!none as u16) << (i * 16);
        }
        bits
    }
    #[cfg(not(target_arch = "x86_64"))]
    q.iter().enumerate().fold(0, |m, (i, v)| m | u64::from(*v != 0) << i)
}

/// How many bits a number takes, and those bits.
#[inline(always)]
fn code(v: i16) -> (u8, u32) {
    let size = 16 - v.unsigned_abs().leading_zeros() as u8;
    (size, (i32::from(v) - i32::from(v < 0)) as u32 & ((1 << size) - 1))
}

fn body(rgba: &[u8], w: usize, h: usize, head: &Head, bits: &mut Bits) {
    #[cfg(target_arch = "x86_64")]
    {
        #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt")]
        fn body_wide(rgba: &[u8], w: usize, h: usize, head: &Head, bits: &mut Bits) {
            packed::<wide::Avx>(rgba, w, h, head, bits);
        }
        // every processor with AVX2 has the others
        if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("bmi1") && std::arch::is_x86_feature_detected!("bmi2") && std::arch::is_x86_feature_detected!("lzcnt") {
            // SAFETY: the processor has all four, asked just now.
            return unsafe { body_wide(rgba, w, h, head, bits) };
        }
    }
    packed::<[i32; 8]>(rgba, w, h, head, bits);
}

#[inline(always)]
fn packed<L: Lanes>(rgba: &[u8], w: usize, h: usize, head: &Head, bits: &mut Bits) {
    let wide = w.next_multiple_of(8);
    let way = &**ON_THE_WAY;
    let mut planes = [vec![0i16; wide * 8], vec![0i16; wide * 8], vec![0i16; wide * 8]];
    let mut before = [0i16; 3];
    for top in (0..h).step_by(8) {
        // the colours of eight rows, round nought; past the edge the last pixel goes on
        let [ys, bs, rs] = &mut planes;
        for (n, ((ys, bs), rs)) in ys.chunks_exact_mut(wide).zip(bs.chunks_exact_mut(wide)).zip(rs.chunks_exact_mut(wide)).enumerate() {
            let row = &rgba[(top + n).min(h - 1) * w * 4..][..w * 4];
            for (((p, y), cb), cr) in row.as_chunks::<4>().0.iter().zip(&mut *ys).zip(&mut *bs).zip(&mut *rs) {
                let p = u32::from_le_bytes(*p) as i32;
                let (r, g, b) = (p & 255, p >> 8 & 255, p >> 16 & 255);
                *y = (((19595 * r + 38470 * g + 7471 * b + 0x7FFF) >> 16) - 128) as i16;
                *cb = (((-11059 * r - 21709 * g + 32768 * b + (128 << 16) + 0x7FFF) >> 16) - 128) as i16;
                *cr = (((32768 * r - 27439 * g - 5329 * b + (128 << 16) + 0x7FFF) >> 16) - 128) as i16;
            }
            for of in [ys, bs, rs] {
                let last = of[w - 1];
                of[w..].fill(last);
            }
        }
        for left in (0..wide).step_by(8) {
            // room for the worst three blocks at once
            bits.out.reserve(2048);
            for (c, plane) in planes.iter().enumerate() {
                let table = c.min(1);
                let px: [&[i16; 8]; 8] = std::array::from_fn(|y| plane[y * wide + left..].first_chunk().expect("a whole block"));
                let q = block::<L>(px, &head.divide[table]);
                let (dc, ac) = (&head.dc[table], &head.ac[table]);
                let (size, value) = code(q[0] - before[c]);
                before[c] = q[0];
                let (huff, len) = dc[usize::from(size)];
                bits.put(huff << size | value, len + size);
                let mut left = some(&q).to_le_bytes().iter().zip(way).fold(0, |m, (b, way)| m | way[usize::from(*b)]) & !1;
                let mut last = 0;
                while left != 0 {
                    let at = left.trailing_zeros();
                    left &= left - 1;
                    let mut noughts = at - last - 1;
                    last = at;
                    while noughts > 15 {
                        bits.put(ac[0xF0].0, ac[0xF0].1);
                        noughts -= 16;
                    }
                    let (size, value) = code(q[usize::from(ZIGZAG[at as usize])]);
                    let (huff, len) = ac[(noughts as usize) << 4 | usize::from(size)];
                    bits.put(huff << size | value, len + size);
                }
                if last < 63 {
                    bits.put(ac[0].0, ac[0].1);
                }
            }
        }
    }
}

/// A picture (RGBA, its alpha left out) as JPEG.
pub fn encode(rgba: &[u8], w: u16, h: u16, quality: u8) -> Result<Vec<u8>, String> {
    let (wide, high) = (usize::from(w), usize::from(h));
    if wide == 0 || high == 0 || rgba.len() < wide * high * 4 {
        return Err(format!("no picture of {w} x {h}"));
    }
    let head = Head::of(w, h, quality).ok_or("the JPEG's header was not made")?;
    // room for a detailed scene at once: the key panel's is 84 KB
    let mut out = Vec::with_capacity(head.bytes.len() + wide * high);
    out.extend_from_slice(&head.bytes);
    let mut bits = Bits { out, held: 0, free: 64 };
    body(rgba, wide, high, &head, &mut bits);
    let mut out = bits.end();
    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theirs(rgba: &[u8], w: u16, h: u16, quality: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut out, quality);
        encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
        encoder.encode(rgba, w, h, jpeg_encoder::ColorType::Rgba).unwrap();
        out
    }

    /// Pictures of every kind: flat, soft, noise at full swing, lines of a pixel, and soft with noise in it.
    fn picture(kind: usize, w: u16, h: u16) -> Vec<u8> {
        let noise = |i: usize| ((i as u32).wrapping_mul(2_654_435_761) >> 11) as u8;
        (0..usize::from(w) * usize::from(h))
            .flat_map(|i| {
                let (x, y) = (i % usize::from(w), i / usize::from(w));
                let soft = |k: f32| (127.5 + 127.5 * ((x as f32 * 0.03 + y as f32 * 0.021) * k).sin()) as u8;
                match kind {
                    0 => [27, 26, 32, 255],
                    1 => [soft(1.0), soft(1.7), soft(0.6), 255],
                    2 => [noise(i * 3) & 128, noise(i * 3 + 1), noise(i * 3 + 2) | 127, 255],
                    3 => [if x % 2 == 0 { 255 } else { 0 }, if y % 2 == 0 { 255 } else { 0 }, if (x + y) % 3 == 0 { 255 } else { 0 }, 255],
                    _ => [soft(1.3).saturating_add(noise(i) >> 4), soft(0.9), if x / 40 % 2 == 0 { 255 } else { soft(2.0) }, 255],
                }
            })
            .collect()
    }

    #[test]
    fn the_file_is_the_crates_byte_for_byte() {
        for (w, h) in [(480, 272), (240, 240), (72, 72), (83, 61), (8, 8), (1, 1), (17, 9)] {
            for kind in 0..5 {
                let px = picture(kind, w, h);
                for quality in [60, 85, 90, 93, 95, 97, 98, 100] {
                    let (ours, theirs) = (encode(&px, w, h, quality).unwrap(), theirs(&px, w, h, quality));
                    assert!(ours == theirs, "{w}x{h}, picture {kind}, quality {quality}: {} and {} bytes", ours.len(), theirs.len());
                }
            }
        }
        assert!(encode(&[], 0, 4, 90).is_err() && encode(&[0; 8], 4, 4, 90).is_err());
    }

    /// `cargo test --release -p hubdeck jpeg_timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn jpeg_timing() {
        for (name, kind) in [("flat", 0), ("soft", 1), ("mixed", 4), ("noise", 2)] {
            let px = picture(kind, 480, 272);
            let best = |f: &dyn Fn() -> usize| (0..60).map(|_| (std::time::Instant::now(), std::hint::black_box(f())).0.elapsed()).min().unwrap().as_secs_f64() * 1000.0;
            let (a, b) = (best(&|| theirs(&px, 480, 272, 95).len()), best(&|| encode(&px, 480, 272, 95).unwrap().len()));
            println!("{name}: {} KB, the crate {a:.2} ms, ours {b:.2} ms", encode(&px, 480, 272, 95).unwrap().len() / 1024);
        }
    }
}
