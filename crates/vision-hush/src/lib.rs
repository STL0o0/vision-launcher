//! Makes room for other programs: the game's music fades out while a browser, a player, a call or
//! another game makes a sound, and comes back once they have been quiet for a while. A thread of
//! its own listens; the game asks for [`level`] once a frame.
//!
//! Only how loud each program is gets read, never what it plays. Windows and Linux can say;
//! elsewhere the music is never touched.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux::Ears;
#[cfg(windows)]
use windows::Ears;

use std::{
    sync::{
        Mutex, Once,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

/// How often the other programs are listened to.
const EVERY: Duration = Duration::from_millis(250);
/// This many times in a row makes it a sound: a message's ping is over sooner.
const SURE: u32 = 3;
/// People stop between words and players between songs; the music waits this long.
const QUIET: Duration = Duration::from_secs(4);
/// How long the music takes to go and to come back, in seconds.
const GO: f32 = 0.5;
const COME: f32 = 2.0;

/// Whether another program is heard, out of single looks.
#[derive(Default)]
struct Judge {
    in_a_row: u32,
    last: Option<Instant>,
    others: bool,
}

impl Judge {
    fn hear(&mut self, sound: bool, now: Instant) -> bool {
        self.in_a_row = if sound { self.in_a_row + 1 } else { 0 };
        if sound {
            self.last = Some(now);
        }
        self.others = if self.others {
            self.last.is_some_and(|last| now - last < QUIET)
        } else {
            self.in_a_row >= SURE
        };
        self.others
    }
}

/// Where the music's volume is on its way.
struct Fade {
    level: f32,
    at: Option<Instant>,
}

impl Fade {
    fn step(&mut self, others: bool, now: Instant) -> f32 {
        let gone = self.at.replace(now).map_or(0.0, |at| (now - at).as_secs_f32());
        self.level = if others {
            (self.level - gone / GO).max(0.0)
        } else {
            (self.level + gone / COME).min(1.0)
        };
        self.level
    }
}

static WANTED: AtomicBool = AtomicBool::new(false);
static OTHERS: AtomicBool = AtomicBool::new(false);
static FADE: Mutex<Fade> = Mutex::new(Fade { level: 1.0, at: None });

/// How much of the music is to be heard now, from 0 to 1; always 1 when not `on`.
pub fn level(on: bool) -> f32 {
    static START: Once = Once::new();
    WANTED.store(on, Relaxed);
    if on {
        START.call_once(start);
    }
    let others = on && OTHERS.load(Relaxed);
    let mut fade = FADE.lock().unwrap_or_else(|e| e.into_inner());
    fade.step(others, Instant::now())
}

#[cfg(any(windows, target_os = "linux"))]
fn start() {
    let run = || {
        let mut ears = Ears::default();
        let mut judge = Judge::default();
        loop {
            if WANTED.load(Relaxed) {
                OTHERS.store(judge.hear(ears.hear(), Instant::now()), Relaxed);
            } else if judge.last.is_some() {
                judge = Judge::default();
                ears = Ears::default();
                OTHERS.store(false, Relaxed);
            }
            std::thread::sleep(EVERY);
        }
    };
    if let Err(e) = std::thread::Builder::new().name("vision-hush".into()).spawn(run) {
        log::warn!("the music won't stop for other programs: {e}");
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn start() {
    let _ = (EVERY, Judge::default().hear(false, Instant::now()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ping_is_no_sound_and_a_pause_no_end() {
        let start = Instant::now();
        let at = |quarters: u32| start + EVERY * quarters;
        let mut judge = Judge::default();
        assert!(!judge.hear(true, at(0)));
        assert!(!judge.hear(true, at(1)));
        assert!(!judge.hear(false, at(2)), "a ping");
        assert!(!judge.hear(true, at(3)));
        assert!(!judge.hear(true, at(4)));
        assert!(judge.hear(true, at(5)), "a song");
        for quarter in 6..21 {
            assert!(judge.hear(false, at(quarter)), "between two words");
        }
        assert!(!judge.hear(false, at(21)), "over");
        assert!(!judge.hear(true, at(22)), "and a ping is one again");
    }

    #[test]
    fn the_music_goes_faster_than_it_comes() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut fade = Fade { level: 1.0, at: None };
        assert_eq!(fade.step(true, at(0)), 1.0);
        assert!((fade.step(true, at(250)) - 0.5).abs() < 1e-3);
        assert_eq!(fade.step(true, at(600)), 0.0);
        assert!((fade.step(false, at(1600)) - 0.5).abs() < 1e-3);
        assert_eq!(fade.step(false, at(9000)), 1.0);
    }
}
