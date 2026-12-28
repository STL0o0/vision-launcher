//! Where a song is, smoothly. Players say so now and then and not always right; the difference
//! is caught up with instead of jumped over, after EvergreenHUD's (Polyfrost, GPL-3.0).
use crate::Playing;
use std::{sync::Arc, time::Instant};

/// Farther off than this is a jump the player made.
const AHEAD: f64 = 1500.0;
const BEHIND: f64 = 1000.0;
/// How fast the difference goes away.
const CATCH_UP: f64 = 250.0;
const HOLD_BACK: f64 = 150.0;
/// Not looked at for so long, it starts over.
const STALE: f64 = 1000.0;
/// The player gets this long to notice that it was told to go elsewhere.
const HOLD: f64 = 1500.0;

#[derive(Default)]
pub(crate) struct Position {
    shown: f64,
    last: Option<(Instant, Arc<Playing>)>,
    sought: Option<Instant>,
}

impl Position {
    pub fn seek(&mut self, to: f64, now: Instant) {
        self.shown = to;
        self.sought = Some(now);
        if let Some((at, _)) = &mut self.last {
            *at = now;
        }
    }

    pub fn at(&mut self, playing: &Arc<Playing>, now: Instant) -> f64 {
        let target = playing.at(now);
        let since = |then: Instant| now.saturating_duration_since(then).as_secs_f64() * 1000.0;
        let gone = self.last.as_ref().filter(|(_, last)| last.is_same(playing));
        let gone = gone.map(|(at, _)| since(*at)).filter(|gone| *gone <= STALE);
        self.last = Some((now, playing.clone()));
        let Some(gone) = gone else {
            self.sought = None;
            self.shown = target;
            return target;
        };
        let advancing = playing.playing && playing.rate > 0.0;
        let expected = self.shown + if advancing { gone * playing.rate } else { 0.0 };
        let error = target - expected;
        let near = error > -BEHIND * playing.rate.clamp(0.1, 1.0) && error < AHEAD;
        if let Some(sought) = self.sought
            && (since(sought) > HOLD || near && playing.read > sought)
        {
            self.sought = None;
        }
        self.shown = if self.sought.is_some() {
            expected
        } else if !advancing || !near {
            target
        } else {
            let smooth = if error < 0.0 { HOLD_BACK } else { CATCH_UP };
            (expected + error * (1.0 - (-gone / smooth).exp())).max(self.shown)
        };
        if playing.length > 0.0 {
            self.shown = self.shown.min(playing.length);
        }
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Can;
    use std::time::Duration;

    #[test]
    fn it_glides_over_small_errors_and_jumps_over_big_ones() {
        let start = Instant::now();
        let song = |position, read| {
            Arc::new(Playing {
                source: "a".into(),
                title: "b".into(),
                artist: "c".into(),
                album: String::new(),
                playing: true,
                position,
                length: 100_000.0,
                rate: 1.0,
                can: Can::default(),
                art: None,
                read,
            })
        };
        let after = |ms| start + Duration::from_millis(ms);
        let mut position = Position::default();
        assert_eq!(position.at(&song(5000.0, start), start), 5000.0);
        assert_eq!(position.at(&song(5000.0, start), after(100)), 5100.0);
        // 300 ms behind what it should be: nearer, but not there at once, and never back.
        let glide = position.at(&song(5500.0, after(100)), after(200));
        assert!(glide > 5200.0 && glide < 5600.0, "{glide}");
        let slower = position.at(&song(5000.0, after(200)), after(201));
        assert!(slower >= glide);
        assert_eq!(position.at(&song(50_000.0, after(202)), after(202)), 50_000.0);
        // Told to go elsewhere, it stays there until the player has followed.
        position.seek(10_000.0, after(203));
        let held = position.at(&song(50_000.0, after(202)), after(303));
        assert_eq!(held, 10_100.0);
        let there = position.at(&song(10_150.0, after(350)), after(350));
        assert!((10_140.0..10_200.0).contains(&there), "{there}");
    }
}
