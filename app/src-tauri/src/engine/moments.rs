//! Moments: the dial holds what matters now (owner, 2026-12-21, his yes on the page "Momenty i schowek": on the dial,
//! all six). A call, a screenshot, a Claude Code session that waits, a download, a timer that rang and a new song each
//! take the dial's screen while they matter; one press does the one thing that is for, a turn changes its value or
//! looks through what else waits, a hold puts it away. The keys stay where they are. Without any, the dial is what the
//! user made it. What happens and what follows is decided here, without the engine's state, so it can be tested; the
//! engine tells what happened (`mod.rs`) and does what a press asks for.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// A press this soon after a moment came was meant for what the dial showed before.
const MEANT_BEFORE: Duration = Duration::from_millis(600);
/// A dial held this long puts the moment away.
pub const HOLD: Duration = Duration::from_millis(600);
/// A call over a picture the user gave the dial: long enough to mute, then the picture is back.
const CALL_OVER_PICTURE: Duration = Duration::from_secs(8);
/// No more wait at once: the oldest that goes by itself makes room.
const MOST: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Call,
    Shot,
    Claude,
    Download,
    Timer,
    Song,
}

impl Kind {
    /// Its name in the usage reports, with "seen" and "used" (`insights.rs`).
    fn step(self, used: bool) -> &'static str {
        match (self, used) {
            (Kind::Call, false) => "dial.call.seen",
            (Kind::Call, true) => "dial.call.used",
            (Kind::Shot, false) => "dial.shot.seen",
            (Kind::Shot, true) => "dial.shot.used",
            (Kind::Claude, false) => "dial.claude.seen",
            (Kind::Claude, true) => "dial.claude.used",
            (Kind::Download, false) => "dial.download.seen",
            (Kind::Download, true) => "dial.download.used",
            (Kind::Timer, false) => "dial.timer.seen",
            (Kind::Timer, true) => "dial.timer.used",
            (Kind::Song, false) => "dial.song.seen",
            (Kind::Song, true) => "dial.song.used",
        }
    }

    /// It goes by itself after so long; the others stay until what they are about is over.
    fn stays(self) -> Option<Duration> {
        match self {
            Kind::Shot => Some(Duration::from_secs(20)),
            Kind::Song => Some(Duration::from_secs(6)),
            Kind::Call | Kind::Claude | Kind::Download | Kind::Timer => None,
        }
    }

    /// Its light on the dial and the edge.
    pub fn colour(self) -> &'static str {
        match self {
            Kind::Call => "#37d67a",
            Kind::Shot => "#4fb4ff",
            Kind::Claude => "#ff9a3d",
            Kind::Download => "#8ee0d0",
            Kind::Timer => "#ffd23d",
            Kind::Song => "#ff8f3a",
        }
    }

    /// It asks for the user: the edge breathes.
    pub fn asks(self) -> bool {
        matches!(self, Kind::Claude | Kind::Timer)
    }
}

/// Look > Motion > Moments: which of them come.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub on: bool,
    pub call: bool,
    pub shot: bool,
    pub claude: bool,
    pub download: bool,
    pub timer: bool,
    pub song: bool,
}

impl Default for Settings {
    fn default() -> Self {
        // on a Mac reading the downloads folder brings up the system's question, so it waits until somebody turns it on:
        // at the first start, over whatever they were doing, nobody knew what it was for (2026-12-24)
        let download = !cfg!(target_os = "macos");
        Self { on: true, call: true, shot: true, claude: false, download, timer: true, song: true }
    }
}

impl Settings {
    pub fn wants(&self, kind: Kind) -> bool {
        self.on
            && match kind {
                Kind::Call => self.call,
                Kind::Shot => self.shot,
                Kind::Claude => self.claude,
                Kind::Download => self.download,
                Kind::Timer => self.timer,
                Kind::Song => self.song,
            }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    pub kind: Kind,
    /// Which one of its kind: a session, a timer's control, a file.
    pub id: String,
    /// The large word and the small one under it.
    pub title: String,
    pub sub: String,
    /// A picture behind the words, as an SVG takes it.
    pub picture: Option<String>,
    /// 0..=1 on the ring; None: the time it has left, or a whole ring.
    pub share: Option<f32>,
    /// Off: the microphone is muted, the file is not whole yet, the song cannot be liked.
    pub ready: bool,
    pub came: Instant,
    /// Only for a while since then: a call, when the dial has a picture of the user's own (Discord, 2026-12-26: "i want
    /// my gif to show 24/7"). None: for as long as its kind stays.
    pub brief: Option<Instant>,
}

impl Moment {
    /// It goes by itself after so long. A file that is whole is news for a while, one on its way for as long as it comes.
    pub fn stays(&self) -> Option<Duration> {
        match self.kind {
            Kind::Download if self.ready => Some(Duration::from_secs(20)),
            Kind::Call if self.brief.is_some() => Some(CALL_OVER_PICTURE),
            kind => kind.stays(),
        }
    }

    /// When its time began.
    fn since(&self) -> Instant {
        self.brief.unwrap_or(self.came)
    }

    /// A press does something for it: the dial says what.
    fn acts(&self) -> bool {
        self.ready || !matches!(self.kind, Kind::Download | Kind::Song)
    }
}

impl Do {
    /// What was taken of what the dial offered, for the usage reports; a call's volume is a turn a notch, so only its mute counts.
    pub fn step(&self) -> Option<&'static str> {
        let kind = match self {
            Do::Mic => Kind::Call,
            Do::Paste => Kind::Shot,
            Do::Window(_) => Kind::Claude,
            Do::Open(_) => Kind::Download,
            Do::TimerStop(_) | Do::TimerMore(_) => Kind::Timer,
            Do::Like(_) => Kind::Song,
            Do::CallVolume(_) | Do::Own | Do::Nothing => return None,
        };
        Some(kind.step(true))
    }
}

/// What a press or a turn asks the engine to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// Turn the microphone on or off.
    Mic,
    /// The call app's volume, in detents.
    CallVolume(i32),
    Paste,
    /// The window of this Claude Code session.
    Window(String),
    /// Stop the timer on this control, or let it ring again in a minute.
    TimerStop(String),
    TimerMore(String),
    Open(String),
    /// This song.
    Like(String),
    /// The dial's own press: there is nothing to do for what it shows.
    Own,
    /// Only the screen changes.
    Nothing,
}

#[derive(Debug, Default)]
pub struct Moments {
    list: Vec<Moment>,
    at: usize,
    down: Option<(Instant, bool)>,
    /// The last turn that was the dial's own: one under way does not become a moment's.
    own: Option<Instant>,
}

impl Moments {
    /// The one on the screen.
    pub fn shown(&self) -> Option<&Moment> {
        self.list.get(self.at)
    }

    /// How many wait, and which of them is shown.
    pub fn place(&self) -> (usize, usize) {
        (self.list.len(), self.at)
    }

    pub fn has(&self, kind: Kind, id: &str) -> bool {
        self.list.iter().any(|m| m.kind == kind && m.id == id)
    }

    /// Something happened. The newest is shown; the same one again only changes its words and stays in its place.
    pub fn happen(&mut self, kind: Kind, id: &str, title: &str, sub: &str, now: Instant) -> &mut Moment {
        if let Some(i) = self.list.iter().position(|m| m.kind == kind && m.id == id) {
            let m = &mut self.list[i];
            (m.title, m.sub) = (title.into(), sub.into());
            return m;
        }
        // one song, one screenshot at a time
        if kind.stays().is_some() {
            self.list.retain(|m| m.kind != kind);
        }
        if self.list.len() >= MOST {
            let old = self.list.iter().rposition(|m| m.kind.stays().is_some() || m.kind == Kind::Download).unwrap_or(self.list.len() - 1);
            self.list.remove(old);
        }
        // one the user is just using keeps the screen: a song must not take the mute away under his finger
        // and so does a call: its mute is not to give way to a file (`place` says that something waits)
        let call = self.list.iter().position(|m| m.kind == Kind::Call).filter(|_| kind != Kind::Call);
        let first = match call {
            _ if self.down.is_some() => self.at.min(self.list.len()) + usize::from(!self.list.is_empty()),
            Some(i) => i + 1,
            None => 0,
        };
        super::insights::note_step(kind.step(false));
        self.list.insert(first, Moment { kind, id: id.into(), title: title.into(), sub: sub.into(), picture: None, share: None, ready: true, came: now, brief: None });
        if self.down.is_none() {
            self.at = call.unwrap_or(0);
        }
        &mut self.list[first]
    }

    pub fn set_ready(&mut self, kind: Kind, id: &str, ready: bool) {
        if let Some(m) = self.list.iter_mut().find(|m| m.kind == kind && m.id == id) {
            m.ready = ready;
        }
    }

    /// What it was about is over. True when the screen changes.
    pub fn over(&mut self, kind: Kind, id: &str) -> bool {
        let Some(i) = self.list.iter().position(|m| m.kind == kind && m.id == id) else { return false };
        self.take(i);
        true
    }

    /// All of a kind are over, or were switched off.
    pub fn over_all(&mut self, wanted: impl Fn(Kind) -> bool) -> bool {
        let before = self.list.len();
        while let Some(i) = self.list.iter().position(|m| !wanted(m.kind)) {
            self.take(i);
        }
        self.list.len() != before
    }

    fn take(&mut self, i: usize) {
        self.list.remove(i);
        if i < self.at || self.at >= self.list.len() {
            self.at = self.at.saturating_sub(1);
        }
    }

    /// Those whose time is over go, and one held long enough. True when the screen changes.
    pub fn tick(&mut self, now: Instant) -> bool {
        let before = self.list.len();
        while let Some(i) = self.list.iter().position(|m| m.stays().is_some_and(|s| now.saturating_duration_since(m.since()) >= s)) {
            self.take(i);
        }
        if let Some((at, true)) = self.down
            && now.duration_since(at) >= HOLD
            && self.at < self.list.len()
        {
            // the finger is still down: its release does nothing more
            self.down = Some((at, false));
            self.take(self.at);
        }
        self.list.len() != before
    }

    /// The ring: a value, else the time it has left, else whole.
    pub fn ring(&self, now: Instant) -> f32 {
        self.shown().map_or(0.0, |m| m.share.unwrap_or_else(|| m.stays().map_or(1.0, |s| 1.0 - now.saturating_duration_since(m.since()).as_secs_f32() / s.as_secs_f32()).clamp(0.0, 1.0)))
    }

    /// The dial goes down or up. None: the press is not for a moment, the dial's own action has it.
    pub fn press(&mut self, down: bool, now: Instant) -> Option<Do> {
        if down {
            let m = self.shown()?;
            // one that came while the finger was on its way
            if now.duration_since(m.came) < MEANT_BEFORE {
                return None;
            }
            self.down = Some((now, true));
            return Some(Do::Nothing);
        }
        let (_, live) = self.down.take()?;
        let Some(m) = self.list.get(self.at).filter(|_| live) else { return Some(Do::Nothing) };
        let what = match m.kind {
            Kind::Call => return Some(Do::Mic),
            _ if !m.acts() => return Some(Do::Own),
            Kind::Shot => Do::Paste,
            Kind::Claude => Do::Window(m.id.clone()),
            Kind::Download => Do::Open(m.id.clone()),
            Kind::Timer => Do::TimerStop(m.id.clone()),
            Kind::Song => Do::Like(m.id.clone()),
        };
        self.take(self.at);
        Some(what)
    }

    /// The dial turns. None: it does what it always does.
    pub fn turn(&mut self, by: i32, now: Instant) -> Option<Do> {
        let what = self.turned(by, now);
        if what.is_none() {
            self.own = Some(now);
        }
        what
    }

    fn turned(&mut self, by: i32, now: Instant) -> Option<Do> {
        // the volume's next step is not for what came while he turned
        let soon = |t: Instant| now.saturating_duration_since(t) < MEANT_BEFORE;
        if self.shown().is_some_and(|m| soon(m.came)) || self.own.is_some_and(soon) {
            return None;
        }
        if self.list.len() > 1 {
            self.at = (self.at as i64 + i64::from(by.signum())).rem_euclid(self.list.len() as i64) as usize;
            return Some(Do::Nothing);
        }
        let m = self.shown()?;
        match m.kind {
            Kind::Call => Some(Do::CallVolume(by)),
            Kind::Timer => {
                let id = m.id.clone();
                self.take(0);
                Some(Do::TimerMore(id))
            }
            _ => None,
        }
    }
}

/// Which of the files a browser writes really grow. One left behind by a download given up (his `.part` of 749 MB,
/// 2026-12-22) is no news, nor is one that stood for a minute; it is again when it goes on.
#[derive(Default)]
pub struct Growing {
    /// Each file's size, and when it last grew (`None`: not since it was first seen lying there).
    seen: Option<std::collections::HashMap<String, (u64, Option<Instant>)>>,
}

const STANDS: Duration = Duration::from_secs(60);

impl Growing {
    pub fn of(&mut self, files: Vec<(String, u64)>, now: Instant) -> Vec<(String, u64)> {
        let before = self.seen.take();
        let next: std::collections::HashMap<String, (u64, Option<Instant>)> = files
            .iter()
            .map(|(name, size)| {
                let grew = match before.as_ref().map(|b| b.get(name)) {
                    None => None,            // the first look: what lies there may be years old
                    Some(None) => Some(now), // it came while we looked
                    Some(Some((was, at))) => {
                        if was == size {
                            *at
                        } else {
                            Some(now)
                        }
                    }
                };
                (name.clone(), (*size, grew))
            })
            .collect();
        let going = files.into_iter().filter(|(name, _)| next[name].1.is_some_and(|at| now.duration_since(at) < STANDS)).collect();
        self.seen = Some(next);
        going
    }
}

/// Files a browser is still writing, and what they are called when they are whole. `names`: the folder's files with
/// their sizes; `before`: the same a moment ago.
pub fn downloads(names: &[(String, u64)]) -> Vec<(String, u64)> {
    names
        .iter()
        .filter_map(|(n, size)| [".crdownload", ".part", ".download", ".opdownload"].iter().find_map(|end| n.strip_suffix(end)).map(|n| (n.to_string(), *size)))
        .filter(|(n, _)| !n.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn later(t: Instant, ms: u64) -> Instant {
        t + Duration::from_millis(ms)
    }

    fn click(m: &mut Moments, now: Instant) -> Option<Do> {
        m.press(true, now)?;
        m.press(false, later(now, 100))
    }

    #[test]
    fn each_press_does_the_one_thing() {
        let t = Instant::now();
        for (kind, what, stays) in [
            (Kind::Call, Do::Mic, true),
            (Kind::Shot, Do::Paste, false),
            (Kind::Claude, Do::Window("a".into()), false),
            (Kind::Download, Do::Open("a".into()), false),
            (Kind::Timer, Do::TimerStop("a".into()), false),
            (Kind::Song, Do::Like("a".into()), false),
        ] {
            let mut m = Moments::default();
            m.happen(kind, "a", "t", "", t);
            assert_eq!(click(&mut m, later(t, 1000)), Some(what), "{kind:?}");
            assert_eq!(m.shown().is_some(), stays, "{kind:?}");
        }
    }

    #[test]
    fn without_a_moment_the_dial_is_the_users() {
        let mut m = Moments::default();
        assert_eq!((m.press(true, Instant::now()), m.press(false, Instant::now()), m.turn(1, Instant::now())), (None, None, None));
    }

    #[test]
    fn a_press_on_its_way_is_not_the_new_moments() {
        let t = Instant::now();
        let mut m = Moments::default();
        m.happen(Kind::Claude, "a", "", "", t);
        assert_eq!((m.press(true, later(t, 300)), m.press(false, later(t, 350))), (None, None));
        assert!(m.shown().is_some());
    }

    #[test]
    fn what_comes_under_the_finger_waits_behind() {
        let t = Instant::now();
        let mut m = Moments::default();
        m.happen(Kind::Call, "zoom", "", "", t);
        m.press(true, later(t, 1000));
        m.happen(Kind::Song, "s", "", "", later(t, 1050));
        assert_eq!(m.press(false, later(t, 1100)), Some(Do::Mic));
        assert_eq!((m.shown().map(|m| m.kind), m.place()), (Some(Kind::Call), (2, 0)));
    }

    #[test]
    fn a_hold_puts_it_away_and_does_nothing_else() {
        let t = Instant::now();
        let mut m = Moments::default();
        m.happen(Kind::Claude, "a", "", "", t);
        m.press(true, later(t, 1000));
        assert!(!m.tick(later(t, 1300)));
        assert!(m.tick(later(t, 1700)) && m.shown().is_none());
        assert_eq!(m.press(false, later(t, 1800)), Some(Do::Nothing));
    }

    #[test]
    fn a_turn_looks_through_them_or_changes_the_one() {
        let t = Instant::now();
        let mut m = Moments::default();
        m.happen(Kind::Call, "zoom", "", "", t);
        let after = later(t, 1000);
        assert_eq!(m.turn(-2, after), Some(Do::CallVolume(-2)));
        m.happen(Kind::Claude, "a", "", "", t);
        assert_eq!(m.shown().map(|m| m.kind), Some(Kind::Call), "a call keeps the dial, the other waits");
        assert_eq!((m.turn(1, after), m.shown().map(|m| m.kind)), (Some(Do::Nothing), Some(Kind::Claude)));
        assert_eq!((m.turn(1, after), m.shown().map(|m| m.kind)), (Some(Do::Nothing), Some(Kind::Call)));
        m.over(Kind::Call, "zoom");
        assert_eq!(m.turn(1, after), None, "a waiting session has nothing to turn: the dial's own turn works");
        m.over(Kind::Claude, "a");
        m.happen(Kind::Timer, "keys.3", "", "", t);
        assert_eq!((m.turn(1, later(t, 3000)), m.shown()), (Some(Do::TimerMore("keys.3".into())), None));
    }

    #[test]
    fn the_volume_turned_when_a_timer_rings_stays_the_volume() {
        let t = Instant::now();
        let mut m = Moments::default();
        assert_eq!(m.turn(1, t), None);
        m.happen(Kind::Timer, "keys.3", "", "", later(t, 100));
        // he goes on turning, a step every 300 ms, for longer than the first moment of it
        for i in 1..8 {
            assert_eq!(m.turn(1, later(t, i * 300)), None, "step {i}");
        }
        assert_eq!(m.turn(1, later(t, 7 * 300 + 700)), Some(Do::TimerMore("keys.3".into())), "after a rest it is meant");
    }

    #[test]
    fn a_file_that_is_whole_goes_by_itself_and_one_on_its_way_leaves_the_dials_press() {
        let t = Instant::now();
        let mut m = Moments::default();
        m.happen(Kind::Download, "a.zip", "", "", t).ready = false;
        assert!(!m.tick(later(t, 600_000)), "it comes for as long as it comes");
        assert_eq!(click(&mut m, later(t, 1000)), Some(Do::Own));
        assert!(m.shown().is_some(), "and stays on the dial");
        m.over(Kind::Download, "a.zip");
        m.happen(Kind::Download, "C:\\a.zip", "", "", t);
        assert!(!m.tick(later(t, 19_000)) && m.tick(later(t, 21_000)) && m.shown().is_none());
        m.happen(Kind::Song, "s", "", "", t).ready = false;
        assert_eq!(click(&mut m, later(t, 1000)), Some(Do::Own), "a song that cannot be liked");
    }

    #[test]
    fn a_picture_and_a_song_go_by_themselves_the_others_wait() {
        let t = Instant::now();
        let mut m = Moments::default();
        for k in [Kind::Claude, Kind::Shot, Kind::Song] {
            m.happen(k, "a", "", "", t);
        }
        assert!((m.ring(later(t, 3000)) - 0.5).abs() < 0.01, "half of the song's six seconds");
        assert!(m.tick(later(t, 7000)));
        assert_eq!(m.shown().map(|m| m.kind), Some(Kind::Shot));
        assert!(m.tick(later(t, 21_000)));
        assert!(!m.tick(later(t, 3_600_000)));
        assert_eq!(m.shown().map(|m| m.kind), Some(Kind::Claude));
    }

    #[test]
    fn a_call_gives_the_users_own_picture_back() {
        let t = Instant::now();
        let mut m = Moments::default();
        m.happen(Kind::Call, "discord", "", "", t);
        assert!(!m.tick(later(t, 3_600_000)), "without a picture it stays for the whole call");
        m.happen(Kind::Call, "discord", "", "", t).brief = Some(later(t, 5000));
        assert_eq!(click(&mut m, later(t, 6000)), Some(Do::Mic), "it still mutes");
        assert!(!m.tick(later(t, 12_900)) && m.tick(later(t, 13_100)) && m.shown().is_none());
        assert_eq!((m.press(true, later(t, 14_000)), m.turn(1, later(t, 14_000))), (None, None), "and the dial is the user's");
    }

    #[test]
    fn many_at_once_keep_what_asks_for_him() {
        let t = Instant::now();
        let mut m = Moments::default();
        m.happen(Kind::Claude, "a", "", "", t);
        for i in 0..12 {
            m.happen(Kind::Download, &i.to_string(), "", "", t);
        }
        assert!(m.has(Kind::Claude, "a") && m.place().0 == MOST);
    }

    #[test]
    fn one_switched_off_goes_at_once() {
        let mut m = Moments::default();
        m.happen(Kind::Song, "a", "", "", Instant::now());
        m.happen(Kind::Call, "a", "", "", Instant::now());
        let set = Settings { call: false, ..Settings::default() };
        assert!(m.over_all(|k| set.wants(k)));
        assert_eq!((m.place(), m.shown().map(|m| m.kind)), ((1, 0), Some(Kind::Song)));
        assert!(!Settings { on: false, ..Settings::default() }.wants(Kind::Song));
    }

    #[test]
    fn a_file_being_downloaded_is_known_by_its_ending() {
        let files = [("raport.pdf.crdownload".to_string(), 10), ("a.zip.part".into(), 5), ("done.pdf".into(), 9), (".part".into(), 1)];
        assert_eq!(downloads(&files), [("raport.pdf".to_string(), 10), ("a.zip".to_string(), 5)]);
    }

    #[test]
    fn only_a_file_that_grows_is_a_download() {
        let (mut g, t) = (Growing::default(), Instant::now());
        let at = |s: u64| t + Duration::from_secs(s);
        let f = |n: &str, size| (n.to_string(), size);
        assert!(g.of(vec![f("old.zip", 749)], at(0)).is_empty(), "left behind before HubDeck started");
        assert_eq!(g.of(vec![f("old.zip", 749), f("new.zip", 1)], at(2)), [f("new.zip", 1)]);
        assert_eq!(g.of(vec![f("old.zip", 749), f("new.zip", 1)], at(40)), [f("new.zip", 1)], "a short break");
        assert!(g.of(vec![f("old.zip", 749), f("new.zip", 1)], at(70)).is_empty(), "it stood for a minute");
        assert_eq!(g.of(vec![f("old.zip", 760), f("new.zip", 1)], at(72)), [f("old.zip", 760)], "gone on with");
    }
}
