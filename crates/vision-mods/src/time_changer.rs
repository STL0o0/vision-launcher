//! The time of day and the moon only you see. A port of PolyTime (Polyfrost, GPL-3.0).
use crate::keys;
use horizon_hooks::look::Look;
use std::{
    sync::{LazyLock, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use vision_config::{Category, Opt, choice, keybind::Keybind, settings};
use vision_net::Wire;

choice! {
    pub enum Moon {
        Default "default" "Default",
        Full "full" "Full Moon",
        WaningGibbous "waning_gibbous" "Waning Gibbous",
        LastQuarter "last_quarter" "Last Quarter",
        WaningCrescent "waning_crescent" "Waning Crescent",
        New "new" "New Moon",
        WaxingCrescent "waxing_crescent" "Waxing Crescent",
        FirstQuarter "first_quarter" "First Quarter",
        WaxingGibbous "waxing_gibbous" "Waxing Gibbous",
    }
}
choice! {
    pub enum Shown {
        Clock "clock" "Clock",
        Ticks "ticks" "Ticks",
    }
}

settings! {
    pub struct TimeChanger in TIME_CHANGER = ("time_changer", "Time Changer",
        "Pick the time of day you see. The world's own time stays as it is.",
        Category::World, "enabled", icon = "clock") {
        enabled: bool = false => Opt::switch("Enabled"),
        time: f32 = 12.0 => Opt::slider("Time", 0.0, 24.0).step(0.05).format(shown)
            .about("In hours, like 13.5 for 13:30.")
            .needs("enabled").only_without("real").only_without("fast"),
        shown: Shown = Shown::Clock => Opt::radio("Show it as", Shown::CHOICES).needs("enabled").only_without("real"),
        time_sunrise: () = () => Opt::button("Sunrise", "Set").at("General", "Presets").needs("enabled").only_without("real").only_without("fast"),
        time_day: () = () => Opt::button("Day", "Set").at("General", "Presets").needs("enabled").only_without("real").only_without("fast"),
        time_sunset: () = () => Opt::button("Sunset", "Set").at("General", "Presets").needs("enabled").only_without("real").only_without("fast"),
        time_night: () = () => Opt::button("Night", "Set").at("General", "Presets").needs("enabled").only_without("real").only_without("fast"),
        real: bool = false => Opt::switch("Real time")
            .about("The sun is where it is outside your window. ipwho.is is asked where your internet address is.")
            .at("General", "Moving").needs("enabled"),
        fast: bool = false => Opt::switch("Fast time").at("General", "Moving").needs("enabled").only_without("real"),
        speed: f32 = 10.0 => Opt::slider("Speed", 0.1, 100.0).step(0.1).unit("x")
            .at("General", "Moving").needs("enabled").only_with("fast").only_without("real"),
        moon: Moon = Moon::Default => Opt::dropdown("Moon phase", Moon::CHOICES)
            .at("General", "Moon").needs("enabled").only_without("real_moon"),
        real_moon: bool = false => Opt::switch("Real moon phase").at("General", "Moon").needs("enabled"),
        forward: Keybind = Keybind::key("key.keyboard.right.bracket") => Opt::keys("Forward")
            .about("Moves the time forward while it is held.").at("General", "Keys").needs("enabled").only_without("real"),
        backward: Keybind = Keybind::key("key.keyboard.left.bracket") => Opt::keys("Backward")
            .about("Moves the time back while it is held.").at("General", "Keys").needs("enabled").only_without("real"),
        key_speed: f32 = 1.0 => Opt::slider("Speed of the keys", 0.1, 12.0).step(0.1).unit(" h/s")
            .at("General", "Keys").needs("enabled").only_without("real"),
    }
}

/// The day's ticks at `hours` past midnight.
fn ticks(hours: f32) -> i64 {
    ((hours * 1000.0).round() as i64 + 18_000).rem_euclid(24_000)
}

fn clock(hours: f64) -> String {
    let seconds = (hours * 3600.0).round() as i64 % 86_400;
    format!("{:02}:{:02}", seconds / 3600, seconds / 60 % 60)
}

fn shown(hours: f64) -> String {
    match TIME_CHANGER.get().shown {
        Shown::Clock => clock(hours),
        Shown::Ticks => ticks(hours as f32).to_string(),
    }
}

/// What the page's button `key` does.
pub(crate) fn press(key: &str) -> bool {
    let hours = match key {
        "time_sunrise" => 5.44,
        "time_day" => 9.02,
        "time_sunset" => 18.88,
        "time_night" => 20.81,
        _ => return false,
    };
    TIME_CHANGER.change(|t| t.time = hours);
    true
}

/// Where the sun is over a place, in hours of UTC.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sun {
    noon: f64,
    /// From sunrise to noon, and from noon to sunset: 0 when it never rises, 12 when it never sets.
    half_day: f64,
}

impl Sun {
    /// Over `(latitude, longitude)` in degrees, `days` after noon of 1 January 2000.
    fn at((latitude, longitude): (f64, f64), days: f64) -> Self {
        let anomaly = (357.529 + 0.985_600_28 * days).to_radians();
        let mean = 280.459 + 0.985_647_36 * days;
        let ecliptic = (mean + 1.915 * anomaly.sin() + 0.020 * (2.0 * anomaly).sin()).to_radians();
        let tilt = 23.439_f64.to_radians();
        let ascension = (tilt.cos() * ecliptic.sin())
            .atan2(ecliptic.cos())
            .to_degrees();
        let declination = (tilt.sin() * ecliptic.sin()).asin();
        let off = (mean - ascension + 180.0).rem_euclid(360.0) - 180.0;
        let latitude = latitude.to_radians();
        // The sun's upper edge, bent up by the air.
        let edge = (-0.833_f64).to_radians().sin();
        let rises = (edge - latitude.sin() * declination.sin())
            / (latitude.cos() * declination.cos()).max(1e-9);
        Self {
            noon: (12.0 - longitude / 15.0 - off / 15.0).rem_euclid(24.0),
            half_day: rises.clamp(-1.0, 1.0).acos().to_degrees() / 15.0,
        }
    }

    /// The game's hour at `hour`, where the sun rises at 5 and sets at 19.
    fn game_hour(&self, hour: f64) -> f64 {
        if self.half_day >= 12.0 {
            return 6.0;
        }
        if self.half_day <= 0.0 {
            return 18.0;
        }
        let past = (hour - self.noon + 12.0).rem_euclid(24.0) - 12.0;
        let off = past.abs();
        let away = if off <= self.half_day {
            off / self.half_day * 7.0
        } else {
            7.0 + (off - self.half_day) / (12.0 - self.half_day) * 5.0
        };
        (12.0 + away * past.signum()).rem_euclid(24.0)
    }
}

/// Days since noon of 1 January 2000, in UTC.
fn days_now() -> f64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    since.as_secs_f64() / 86_400.0 - 10_957.5
}

/// The game's index of the moon's phase `days` after noon of 1 January 2000: 0 is full.
fn moon_index(days: f64) -> u8 {
    const NEW_MOON: f64 = 5.26;
    const ROUND: f64 = 29.530_588_853;
    let phase = ((days - NEW_MOON) / ROUND).rem_euclid(1.0);
    ((phase * 8.0).round() as u8 + 4) % 8
}

static PLACE: LazyLock<Wire<(f64, f64)>> = LazyLock::new(Wire::default);

/// Where the player's internet address is, once it is known. Only asked for when a real time or
/// weather is on.
pub(crate) fn place() -> Option<(f64, f64)> {
    const DAY: Duration = Duration::from_secs(24 * 3600);
    PLACE.poll("here", DAY, Duration::from_secs(30), vision_net::place)
}

static MOVED: Mutex<Option<Instant>> = Mutex::new(None);

/// How long ago the last frame was, to move the time while a key is held.
fn since_last() -> f32 {
    let now = Instant::now();
    let last = MOVED.lock().unwrap_or_else(|e| e.into_inner()).replace(now);
    last.map_or(0.0, |last| now.duration_since(last).as_secs_f32().min(0.1))
}

impl TimeChanger {
    fn ticks_now(&self) -> Option<i64> {
        if self.real {
            let days = days_now();
            let hour = (days + 0.5).rem_euclid(1.0) * 24.0;
            return place().map(|at| ticks(Sun::at(at, days).game_hour(hour) as f32));
        }
        if self.fast {
            let ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            let at = ms.as_secs_f64() * 20.0 * f64::from(self.speed);
            return Some(at.rem_euclid(24_000.0) as i64);
        }
        Some(ticks(self.time))
    }
    fn moon_now(&self) -> Option<u8> {
        if self.real_moon {
            return Some(moon_index(days_now()));
        }
        (self.moon as u8).checked_sub(1)
    }
}

/// The settings as the renderer has them.
pub(crate) fn dress(look: &mut Look) {
    let mut t = TIME_CHANGER.get();
    if !t.enabled {
        look.clock = None;
        look.moon = None;
        return;
    }
    let passed = since_last();
    let way =
        f32::from(u8::from(keys::down(&t.forward))) - f32::from(u8::from(keys::down(&t.backward)));
    if way != 0.0 && !t.real {
        TIME_CHANGER.change(|t| t.time = (t.time + way * t.key_speed * passed).clamp(0.0, 24.0));
        t = TIME_CHANGER.get();
    }
    look.clock = t.ticks_now();
    look.moon = t.moon_now();
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONDON: (f64, f64) = (51.5, -0.12);
    const TROMSO: (f64, f64) = (69.6, 18.9);
    /// Days from noon of 1 January 2000 to noon of the day so many days after 1 January 2026.
    const fn in_2026(day: u32) -> f64 {
        9497.0 + day as f64
    }

    #[test]
    fn hours_are_ticks() {
        assert_eq!((ticks(12.0), ticks(24.0), ticks(6.0)), (6000, 18_000, 0));
        assert_eq!(
            (clock(5.44), clock(13.5), clock(24.0)),
            ("05:26".into(), "13:30".into(), "00:00".into())
        );
    }

    #[test]
    fn the_sun_rises_when_it_does() {
        // London: 1 December 2026 7:43 to 15:55, 21 June 3:43 to 20:21 (UTC).
        let sun = Sun::at(LONDON, in_2026(334));
        assert!((sun.noon - sun.half_day - 7.72).abs() < 0.1, "{sun:?}");
        assert!((sun.noon + sun.half_day - 15.92).abs() < 0.1, "{sun:?}");
        let sun = Sun::at(LONDON, in_2026(171));
        assert!((sun.noon - sun.half_day - 3.72).abs() < 0.1, "{sun:?}");
        assert_eq!(Sun::at(TROMSO, in_2026(171)).game_hour(3.0), 6.0);
        assert_eq!(Sun::at(TROMSO, in_2026(354)).game_hour(12.0), 18.0);
    }

    #[test]
    fn the_sky_never_jumps() {
        for (at, day) in [
            (LONDON, 334),
            (LONDON, 9),
            ((64.1, -21.9), 170),
            ((-33.9, 151.2), 60),
        ] {
            let sun = Sun::at(at, in_2026(day));
            assert!((sun.game_hour(sun.noon) - 12.0).abs() < 1e-6);
            assert!((sun.game_hour(sun.noon - sun.half_day) - 5.0).abs() < 1e-6);
            for minute in 0..1440 {
                let hour = |m: i32| sun.game_hour(f64::from(m) / 60.0);
                let step = (hour(minute + 1) - hour(minute)).rem_euclid(24.0);
                assert!(step.min(24.0 - step) < 0.5, "{at:?} at {minute}");
            }
        }
    }

    #[test]
    fn the_moon_is_full_when_it_is() {
        // Full on 3 January 2026 and new on 18 January.
        assert_eq!(moon_index(in_2026(2)), 0);
        assert_eq!(moon_index(in_2026(17)), 4);
        assert_eq!(
            TimeChanger {
                moon: Moon::New,
                ..Default::default()
            }
            .moon_now(),
            Some(4)
        );
        assert_eq!(TimeChanger::default().moon_now(), None);
    }
}
