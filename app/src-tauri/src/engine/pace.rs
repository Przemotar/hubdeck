//! The living deck at its full 24 pictures a second. The keys module takes about 2.1 MB a second, on every computer alike
//! (`PROTOCOL.md`), so a scene full of small detail went at 15 to 18. A moving scene's picture is packed at the highest
//! quality that still fits its time, in full colour always; a light scene keeps the full quality, and so does everything
//! that is no moving scene (owner, 2026-12-23: 24 pictures a second is the aim; it narrows his full quality of 2026-10-26).

use std::time::{Duration, Instant};

use super::render::KEY_QUALITY;

/// What the module takes in the time of one picture: at 85 KB his deck's log had 23.5 a second, at 65 KB 25.
const ROOM: f32 = 83.0 * 1024.0;
/// What a picture weighs at each quality beside the full one, on nine scenes with his icons (2026-12-23); the last is the
/// lowest that is used.
const WEIGHT: [(u8, f32); 7] = [(KEY_QUALITY, 1.0), (97, 0.93), (96, 0.83), (95, 0.68), (94, 0.64), (93, 0.60), (92, 0.56)];
/// How much of each new picture goes into the mean: about half a second counts, so one heavy picture (a spark, a flash) does
/// not take the quality down; the deck shows it a few milliseconds late.
const SHARE: f32 = 0.12;
/// A step up is tried when it would have fitted for this long.
const CALM: Duration = Duration::from_secs(2);
/// After a step up that did not hold, the next try waits longer, up to this.
const LONGEST: Duration = Duration::from_secs(60);

/// The quality of one keys module's moving scene.
#[derive(Clone, Copy)]
pub struct Pace {
    /// Its place in [`WEIGHT`].
    at: usize,
    /// The mean weight of the last pictures, as it would be at this quality; 0 before the first.
    mean: f32,
    lighter_since: Option<Instant>,
    /// When the last step up was, and how long the next one waits.
    rose: Option<Instant>,
    wait: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self { at: 0, mean: 0.0, lighter_since: None, rose: None, wait: CALM }
    }
}

impl Pace {
    pub fn quality(&self) -> u8 {
        WEIGHT[self.at].0
    }

    fn go(&mut self, to: usize) {
        self.mean *= WEIGHT[to].1 / WEIGHT[self.at].1;
        (self.at, self.lighter_since) = (to, None);
    }

    /// A picture packed at [`Pace::quality`] came out at `bytes`: the quality for the next one.
    pub fn weighed(&mut self, bytes: usize, now: Instant) {
        let bytes = bytes as f32;
        // another scene, much heavier than the one before, is not waited for
        self.mean = if self.mean == 0.0 || bytes > self.mean * 1.25 { bytes } else { self.mean + (bytes - self.mean) * SHARE };
        let at = |to: usize| self.mean * WEIGHT[to].1 / WEIGHT[self.at].1;
        if self.mean > ROOM {
            let to = (self.at + 1..WEIGHT.len()).find(|i| at(*i) <= ROOM).unwrap_or(WEIGHT.len() - 1);
            if to != self.at {
                // the last step up was one too many
                self.wait = if self.rose.is_some_and(|t| now.duration_since(t) < Duration::from_secs(10)) { (self.wait * 4).min(LONGEST) } else { CALM };
                self.go(to);
            }
        } else if self.at > 0 && at(self.at - 1) <= ROOM * 0.98 {
            if now.duration_since(*self.lighter_since.get_or_insert(now)) >= self.wait {
                self.rose = Some(now);
                self.go(self.at - 1);
            }
        } else {
            self.lighter_since = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: Duration = Duration::from_millis(42);

    /// Pictures of a scene that weigh `full(i)` KB at the full quality, one after another; `ratio` is how much less than
    /// [`WEIGHT`] says a lower quality takes off. The weights as they came out, and how often the quality changed.
    fn run(p: &mut Pace, from: Instant, n: u32, ratio: f32, full: impl Fn(u32) -> f32) -> (Vec<f32>, u32) {
        let (mut out, mut changes) = (Vec::new(), 0);
        for i in 0..n {
            let kb = full(i) * (1.0 - (1.0 - WEIGHT[p.at].1) * ratio);
            let was = p.at;
            p.weighed((kb * 1024.0) as usize, from + PICTURE * i);
            changes += u32::from(p.at != was);
            out.push(kb);
        }
        (out, changes)
    }

    #[test]
    fn a_light_scene_keeps_the_full_quality_through_its_sparks() {
        let mut p = Pace::default();
        // the lava lamp: 82 KB, now and then one picture of 88
        let (_, changes) = run(&mut p, Instant::now(), 2000, 1.0, |i| if i % 40 == 7 { 88.0 } else { 81.5 });
        assert_eq!((p.quality(), changes), (KEY_QUALITY, 0));
    }

    #[test]
    fn a_heavy_one_fits_from_its_second_picture() {
        for full in [94.0, 110.0, 128.0, 138.0] {
            let mut p = Pace::default();
            let (kb, _) = run(&mut p, Instant::now(), 3, 1.0, |_| full);
            assert!(kb[1] <= 83.0 && p.quality() >= 93, "{full} KB: {} at {}", kb[1], p.quality());
        }
        let mut p = Pace::default();
        run(&mut p, Instant::now(), 5, 1.0, |_| 300.0);
        assert_eq!(p.quality(), 92, "no lower than the last one");
    }

    #[test]
    fn it_goes_no_lower_than_it_must_when_a_scene_packs_worse_than_the_table() {
        let mut p = Pace::default();
        // 86 KB, a lower quality takes off a tenth less than it does elsewhere: 97 is enough
        let (kb, _) = run(&mut p, Instant::now(), 3000, 0.9, |i| 86.0 + 1.5 * (i as f32 * 0.31).sin());
        assert_eq!(p.quality(), 97);
        assert!(kb.iter().skip(100).sum::<f32>() / 2900.0 <= 83.0);
    }

    #[test]
    fn it_rises_again_when_the_scene_is_lighter() {
        let (mut p, now) = (Pace::default(), Instant::now());
        run(&mut p, now, 100, 1.0, |_| 138.0);
        assert!(p.quality() <= 93);
        run(&mut p, now + PICTURE * 100, 600, 1.0, |_| 70.0);
        assert_eq!(p.quality(), KEY_QUALITY);
    }

    #[test]
    fn a_weight_at_the_edge_does_not_swing() {
        let mut p = Pace::default();
        // five minutes of a scene that breathes slowly round what fits
        let (_, changes) = run(&mut p, Instant::now(), 7200, 0.93, |i| 90.0 + 4.0 * (i as f32 * 0.02).sin());
        assert!(changes <= 40, "{changes} changes in five minutes");
    }
}
