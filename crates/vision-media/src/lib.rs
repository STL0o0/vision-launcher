//! What the computer is playing: the song, where it is, its cover, and the player's buttons.
//! It is asked of the system's own media controls, so that Spotify, a browser and every other
//! player work without signing in anywhere. Windows and Linux have a source; elsewhere nothing
//! ever plays.
#![forbid(unsafe_code)]
#[cfg(target_os = "linux")]
mod linux;
mod position;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux::Players;
#[cfg(windows)]
use windows::Players;

use position::Position;
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// What the player lets others do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can {
    pub previous: bool,
    pub next: bool,
    pub toggle: bool,
    pub seek: bool,
}

/// An album cover as the player gave it: a PNG or JPEG file. Two are the same when they are one.
#[derive(Debug)]
pub struct Art {
    pub bytes: Vec<u8>,
}
impl PartialEq for Art {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

/// A song when it was last read. Times are in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    /// The player, by the name the system knows it by.
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position: f64,
    /// 0 when the player doesn't say.
    pub length: f64,
    /// How fast it plays; 1 is as it was recorded.
    pub rate: f64,
    pub can: Can,
    pub art: Option<Arc<Art>>,
    pub read: Instant,
}

impl Playing {
    /// Where it is at `now` if nothing happened since it was read.
    pub fn at(&self, now: Instant) -> f64 {
        let gone = now.saturating_duration_since(self.read).as_secs_f64() * 1000.0;
        let at = self.position + if self.playing { gone * self.rate } else { 0.0 };
        if self.length > 0.0 { at.min(self.length) } else { at }
    }
    fn is_same(&self, other: &Self) -> bool {
        (&self.source, &self.title, &self.artist) == (&other.source, &other.title, &other.artist)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Previous,
    Toggle,
    Next,
    /// To so many milliseconds.
    Seek(f64),
}

/// Which players count.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    /// Parts of the names of those that do; empty for all.
    pub sources: Vec<String>,
    /// Music players come before browsers.
    pub music_first: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            music_first: true,
        }
    }
}

/// Parts of the names browsers go by. The digits are Firefox's.
const BROWSERS: [&str; 9] = [
    "chrome", "firefox", "308046b0af4a39cb", "msedge", "opera", "brave", "vivaldi", "chromium", "arc.exe",
];

impl Filter {
    /// How much a player is wanted, the most first; none when it isn't.
    fn rank(&self, source: &str, playing: bool, current: bool) -> Option<(bool, bool, bool)> {
        let source = source.to_lowercase();
        let wanted = |part: &String| source.contains(&part.trim().to_lowercase());
        if !self.sources.is_empty() && !self.sources.iter().any(wanted) {
            return None;
        }
        let music = self.music_first && !BROWSERS.iter().any(|b| source.contains(b));
        Some((playing, music, current))
    }
}

/// What is playing now.
#[derive(Clone, Debug, PartialEq)]
pub struct Now {
    pub playing: Arc<Playing>,
    /// Where it is in milliseconds, without the jumps players make when they say so.
    pub position: f64,
}

#[derive(Default)]
struct Desk {
    filter: Filter,
    commands: VecDeque<Command>,
    playing: Option<Arc<Playing>>,
    position: Position,
    /// When somebody last asked.
    asked: Option<Instant>,
    /// When it was last told to do something: the answer is looked for sooner.
    told: Option<Instant>,
    started: bool,
}

static DESK: LazyLock<(Mutex<Desk>, Condvar)> = LazyLock::new(Default::default);

fn desk() -> MutexGuard<'static, Desk> {
    DESK.0.lock().unwrap_or_else(|e| e.into_inner())
}

/// The players are left alone this long after the last question.
const BORED: Duration = Duration::from_secs(3);
/// How often they are looked at.
const EVERY: Duration = Duration::from_millis(400);
const SOON: Duration = Duration::from_millis(80);

/// What is playing now. The first call starts looking, so it answers nothing.
pub fn now() -> Option<Now> {
    let now = Instant::now();
    let mut desk = desk();
    let slept = desk.asked.is_none_or(|at| now - at > BORED);
    desk.asked = Some(now);
    if !desk.started {
        desk.started = true;
        start();
    } else if slept {
        DESK.1.notify_all();
    }
    let playing = desk.playing.clone()?;
    let position = desk.position.at(&playing, now);
    Some(Now { playing, position })
}

pub fn set_filter(filter: Filter) {
    let mut desk = desk();
    if desk.filter != filter {
        desk.filter = filter;
        DESK.1.notify_all();
    }
}

/// Tells the player that [`now`] speaks of to do something, when it can.
pub fn send(command: Command) {
    let mut desk = desk();
    let Some(playing) = &desk.playing else { return };
    let can = playing.can;
    let able = match command {
        Command::Previous => can.previous,
        Command::Toggle => can.toggle,
        Command::Next => can.next,
        Command::Seek(_) => can.seek,
    };
    if !able {
        return;
    }
    if let Command::Seek(to) = command {
        desk.position.seek(to, Instant::now());
    }
    desk.commands.push_back(command);
    desk.told = Some(Instant::now());
    DESK.1.notify_all();
}

#[cfg(any(windows, target_os = "linux"))]
fn start() {
    let run = || {
        let mut players = Players::default();
        let mut desk = desk();
        loop {
            let now = Instant::now();
            let commands = std::mem::take(&mut desk.commands);
            let wanted = desk.asked.is_some_and(|at| now - at <= BORED);
            if !wanted && commands.is_empty() {
                // What was playing is old by the time somebody asks again.
                desk.playing = None;
                players = Players::default();
                desk = DESK.1.wait(desk).unwrap_or_else(|e| e.into_inner());
                continue;
            }
            let filter = desk.filter.clone();
            drop(desk);
            let playing = players.look(&filter, commands).map(Arc::new);
            desk = crate::desk();
            desk.playing = playing;
            let soon = desk.told.is_some_and(|at| at.elapsed() < Duration::from_secs(1));
            let wait = if soon { SOON } else { EVERY };
            if desk.commands.is_empty() {
                let slept = DESK.1.wait_timeout(desk, wait);
                desk = slept.unwrap_or_else(|e| e.into_inner()).0;
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("vision-media".into()).spawn(run) {
        log::warn!("no media controls: {e}");
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn start() {
    let _ = (EVERY, SOON);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_music_player_comes_before_a_browser() {
        let mut filter = Filter::default();
        let spotify = filter.rank("Spotify.exe", true, false);
        assert!(spotify > filter.rank("MSEdge", true, true));
        assert!(spotify < filter.rank("Spotify.exe", true, true));
        assert!(filter.rank("Spotify.exe", false, true) < filter.rank("chrome", true, false));
        filter.music_first = false;
        assert!(filter.rank("Spotify.exe", true, false) < filter.rank("MSEdge", true, true));
        filter.sources = vec!["spotify".into()];
        assert!(filter.rank("MSEdge", true, true).is_none());
        assert!(filter.rank("SpotifyAB.SpotifyMusic", true, true).is_some());
    }
}
