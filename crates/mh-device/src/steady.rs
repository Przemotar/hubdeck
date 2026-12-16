//! Faders that lie still: a slider left between two values reports both in turn, for some modules two or
//! three percent apart, many times a second (#19). Each report looked like a move: the volume flickered and
//! the window jumped to that fader while something else was being edited.
//!
//! A fader goes on freely in the direction it moves; turning back takes a little more than its jitter. The
//! jitter is learned per fader: swings in a narrow band, one after another, faster than a hand makes them.

use std::time::{Duration, Instant};

/// Turning back takes at least this much (percent): a healthy fader between two values swings by one.
const LEAST: u8 = 2;
/// Swings wider than this are a hand, never jitter.
const WIDEST: u8 = 6;
/// So many turns of direction inside one narrow band within [`WITHIN`] are jitter.
const TURNS: u8 = 6;
const WITHIN: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Steady {
    /// The value told last.
    told: u8,
    /// The way it last moved: up, down or not yet.
    up: Option<bool>,
    /// How much turning back takes for this fader.
    play: u8,
    raw: u8,
    raw_up: Option<bool>,
    /// The narrow band the reports have stayed in since `since`, and how often they turned in it.
    low: u8,
    high: u8,
    turns: u8,
    since: Instant,
}

impl Steady {
    pub(crate) fn new(value: u8, now: Instant) -> Self {
        Steady { told: value, up: None, play: LEAST, raw: value, raw_up: None, low: value, high: value, turns: 0, since: now }
    }

    /// The next report: the value to tell, or None while the fader lies still.
    pub(crate) fn next(&mut self, value: u8, now: Instant) -> Option<u8> {
        self.learn(value, now);
        if value == self.told {
            return None;
        }
        let up = value > self.told;
        // the ends are always told: a mute or a full volume must not stop a step short
        let goes = matches!(value, 0 | 100) || self.up == Some(up) || value.abs_diff(self.told) >= self.play;
        goes.then(|| {
            (self.told, self.up) = (value, Some(up));
            value
        })
    }

    /// Notice jitter and make `play` a step wider than it.
    fn learn(&mut self, value: u8, now: Instant) {
        if value == self.raw {
            return;
        }
        let up = value > self.raw;
        if self.raw_up.is_some_and(|was| was != up) {
            self.turns = self.turns.saturating_add(1);
        }
        (self.raw, self.raw_up) = (value, Some(up));
        (self.low, self.high) = (self.low.min(value), self.high.max(value));
        if self.high - self.low > WIDEST || now.duration_since(self.since) > WITHIN {
            (self.low, self.high, self.turns, self.since) = (value, value, 0, now);
        } else if self.turns >= TURNS {
            self.play = self.play.max(self.high - self.low + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a fader at `start` tells for these reports, one every 10 ms.
    fn told(start: u8, reports: &[u8]) -> Vec<u8> {
        let t = Instant::now();
        let mut s = Steady::new(start, t);
        reports.iter().enumerate().filter_map(|(i, v)| s.next(*v, t + Duration::from_millis(10 * i as u64))).collect()
    }

    #[test]
    fn a_fader_between_two_values_lies_still() {
        // issue #19: the diagnostics page flickering between two numbers
        let jitter: Vec<u8> = (0..500).map(|i| 26 + (i % 2) as u8).collect();
        assert!(told(26, &jitter).len() <= 1, "{:?}", told(26, &jitter).len());
    }

    #[test]
    fn wider_jitter_is_learned() {
        // Discord, 2026-12-05: "my sliders are constantly flickering within a ~2-3% range"
        let jitter: Vec<u8> = [50, 53, 51, 52, 50, 53, 50, 52].into_iter().cycle().take(800).collect();
        let told = told(50, &jitter);
        assert!(told.len() <= 8, "only until it is learned: {}", told.len());
    }

    #[test]
    fn a_hand_is_followed_step_by_step() {
        let up: Vec<u8> = (1..=100).collect();
        assert_eq!(told(0, &up).len(), 99, "only the first step waits for the second");
        assert_eq!(told(0, &up).last(), Some(&100));
        // up and back down: every value on the way down but the first
        let there_and_back: Vec<u8> = (41..=60).chain((40..60).rev()).collect();
        let t = told(40, &there_and_back);
        assert!(t.contains(&60) && t.ends_with(&[43, 42, 41, 40]), "{t:?}");
    }

    #[test]
    fn the_ends_are_always_reached() {
        // a fader that learned a wide jitter still mutes and still reaches 100
        let mut reports: Vec<u8> = [4, 1, 3, 2, 4, 1].into_iter().cycle().take(200).collect();
        reports.push(0);
        assert_eq!(told(3, &reports).last(), Some(&0));
        let mut reports: Vec<u8> = [96, 99, 97, 98].into_iter().cycle().take(200).collect();
        reports.push(100);
        assert_eq!(told(97, &reports).last(), Some(&100));
    }

    #[test]
    fn a_real_move_after_jitter_is_followed() {
        let mut reports: Vec<u8> = [50, 53, 51, 52].into_iter().cycle().take(400).collect();
        reports.extend((20..50).rev());
        let t = told(50, &reports);
        assert_eq!(t.last(), Some(&20));
        assert!(t.ends_with(&[25, 24, 23, 22, 21, 20]), "{t:?}");
    }
}
