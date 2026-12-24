//! The songs that played since HubDeck started, newest first, so one that is over can still get its heart: the like key
//! held and the dial turned back (owner, 2026-12-22: his most pressed key by far). In memory only.

use std::time::Instant;

/// Enough for an hour; the dial goes back one song a step.
const KEEP: usize = 15;

#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// Spotify's name for it: only with one can it be liked.
    pub uri: Option<String>,
    pub cover: Option<Cover>,
    pub liked: Option<bool>,
    began: Instant,
}

/// A cover as a data URI, and its leading colour as the lights take it.
#[derive(Debug, Clone, PartialEq)]
pub struct Cover {
    pub uri: String,
    pub tone: String,
}

#[derive(Default)]
pub struct Songs(Vec<Song>);

impl Songs {
    /// The player names a song. The one playing already only gets its cover, which comes a moment later; one that comes
    /// again moves to the front with what is known of it.
    pub fn plays(&mut self, title: &str, artist: &str, cover: Option<Cover>, now: Instant) {
        if title.trim().is_empty() {
            return;
        }
        let at = self.0.iter().position(|s| s.title == title && s.artist == artist);
        if at == Some(0) {
            if cover.is_some() {
                self.0[0].cover = cover;
            }
            return;
        }
        let known = at.map(|i| self.0.remove(i));
        let (uri, old, liked) = known.map_or((None, None, None), |s| (s.uri, s.cover, s.liked));
        self.0.insert(0, Song { title: title.into(), artist: artist.into(), uri, cover: cover.or(old), liked, began: now });
        self.0.truncate(KEEP);
    }

    /// Spotify says what plays there now and whether it is liked. Its answer may come after the next song began, so it
    /// goes to the newest song of that name.
    pub fn named(&mut self, title: &str, uri: &str, liked: Option<bool>) {
        if let Some(s) = self.0.iter_mut().take(3).find(|s| s.title == title) {
            s.uri = Some(uri.into());
            s.liked = liked.or(s.liked);
        }
    }

    pub fn liked(&mut self, uri: &str, liked: bool) {
        for s in self.0.iter_mut().filter(|s| s.uri.as_deref() == Some(uri)) {
            s.liked = Some(liked);
        }
    }

    pub fn get(&self, i: usize) -> Option<&Song> {
        self.0.get(i)
    }

    /// The songs the dial goes through: the one playing, and those before it that can get a heart. Their places here.
    pub fn choices(&self) -> Vec<usize> {
        (0..self.0.len()).filter(|&i| i == 0 || self.0[i].uri.is_some()).collect()
    }

    /// Whole minutes since the song at `i` ended, that is since the next one began; None for the one playing.
    pub fn over_for(&self, i: usize, now: Instant) -> Option<u64> {
        let next = self.0.get(i.checked_sub(1)?)?;
        Some(now.saturating_duration_since(next.began).as_secs() / 60)
    }
}

/// `now`, `just now`, `34 min ago`.
pub fn when(minutes: Option<u64>, polish: bool) -> String {
    match (minutes, polish) {
        (None, false) => "playing now".into(),
        (None, true) => "gra teraz".into(),
        (Some(0), false) => "just now".into(),
        (Some(0), true) => "przed chwilą".into(),
        (Some(m), false) => format!("{m} min ago"),
        (Some(m), true) => format!("{m} min temu"),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_song_that_is_over_is_found_with_its_time() {
        let (mut s, t) = (Songs::default(), Instant::now());
        let at = |m: u64| t + Duration::from_secs(m * 60);
        s.plays("A", "x", None, at(0));
        s.named("A", "spotify:track:a", Some(false));
        s.plays("B", "y", None, at(4));
        s.plays("C", "z", None, at(8));
        s.named("C", "spotify:track:c", None);
        // B was never named by Spotify (another player): it cannot be liked, the dial passes over it
        assert_eq!(s.choices(), [0, 2]);
        assert_eq!((s.over_for(0, at(34)), s.over_for(2, at(38))), (None, Some(34)));
        assert_eq!(when(s.over_for(2, at(38)), true), "34 min temu");
        s.liked("spotify:track:a", true);
        assert_eq!(s.get(2).and_then(|a| a.liked), Some(true));
    }

    #[test]
    fn the_same_song_is_there_once() {
        let (mut s, t) = (Songs::default(), Instant::now());
        s.plays("A", "x", None, t);
        let cover = Cover { uri: "data:c".into(), tone: "#ff0000".into() };
        s.plays("A", "x", Some(cover.clone()), t);
        s.named("A", "spotify:track:a", None);
        s.plays("B", "y", None, t);
        s.plays("A", "x", None, t);
        let a = s.get(0).unwrap();
        assert_eq!((s.0.len(), a.uri.as_deref(), a.cover.as_ref()), (2, Some("spotify:track:a"), Some(&cover)));
        s.plays("", "", None, t);
        for i in 0..40 {
            s.plays(&format!("S{i}"), "", None, t);
        }
        assert_eq!(s.0.len(), KEEP);
    }

    #[test]
    fn a_late_answer_goes_to_the_song_it_is_about() {
        let (mut s, t) = (Songs::default(), Instant::now());
        s.plays("A", "x", None, t);
        s.plays("B", "y", None, t);
        s.named("A", "spotify:track:a", None);
        assert_eq!((s.get(0).unwrap().uri.as_deref(), s.get(1).unwrap().uri.as_deref()), (None, Some("spotify:track:a")));
    }
}
