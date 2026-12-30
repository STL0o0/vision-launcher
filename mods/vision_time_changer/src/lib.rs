//! The time of day only you see. A port of PolyTime (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, Hooks, Registrar, RegistrationContext, RenderFramePreEvent, SettingChangedEvent,
    SkyEnvironmentEvent,
};
use std::sync::Mutex;
use vision_config::{Category, Keybind, Opt, Page, choice, clock, settings};

choice! {
    pub enum Moon {
        Default "default" "The world's",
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

settings! {
    pub struct Time in TIME = ("vision_time_changer", "Time Changer", "", Category::World) {
        time: f32 = 12.0 => Opt::slider("Time", 0.0, 24.0).step(0.25)
            .about("In hours, like 13.5 for 13:30."),
        fast: bool = false => Opt::switch("Fast time").about("The day goes by at a speed of your own."),
        speed: f32 = 10.0 => Opt::slider("Speed", 1.0, 100.0).step(1.0).only_with("fast"),
        moon: Moon = Moon::Default => Opt::dropdown("Moon phase", Moon::CHOICES),
        forward: Keybind = Keybind::key("key.keyboard.right.bracket") => Opt::keys("Time forward"),
        backward: Keybind = Keybind::key("key.keyboard.left.bracket") => Opt::keys("Time back"),
        key_speed: f32 = 1.0 => Opt::slider("Speed of the keys", 0.1, 12.0).step(0.1)
            .about("How many hours a second the keys move the time by."),
    }
}
static PAGE: Page = Page::new(&TIME);

/// The hours the keys moved the time by, and the ticks the fast time has gone.
#[derive(Default)]
struct Moved {
    keys: f32,
    fast: f64,
}

#[derive(Default)]
pub struct Mod {
    moved: Mutex<Moved>,
}

/// The day's ticks at `hours` past midnight.
fn ticks(hours: f64) -> i64 {
    ((hours * 1000.0).round() as i64 + 18_000).rem_euclid(24_000)
}

/// The world's time with the hour and the moon (0 for its own, 1 for full) of the player's.
fn seen(world: i64, tick: i64, moon: u8) -> i64 {
    let day = match moon.checked_sub(1) {
        Some(phase) => i64::from(phase),
        None => world.div_euclid(24_000),
    };
    day * 24_000 + tick
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == TIME_ID {
            PAGE.changed();
            // A new time on the slider is that time, not that and what the keys added.
            if event.key == "time" {
                self.moved.lock().unwrap_or_else(|e| e.into_inner()).keys = 0.0;
            }
        }
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
        let set = TIME.get();
        let passed = event.elapsed.as_secs_f64().min(0.1);
        let down = |key| f32::from(u8::from(host.playing() && host.is_down(TIME_ID, key)));
        let way = down("forward") - down("backward");
        let mut moved = self.moved.lock().unwrap_or_else(|e| e.into_inner());
        moved.keys = (moved.keys + way * set.key_speed * passed as f32) % 24.0;
        if set.fast {
            moved.fast = (moved.fast + passed * 20.0 * f64::from(set.speed)) % 24_000.0;
        }
    }

    fn sky_environment(&self, _: &dyn ClientHost, event: &mut SkyEnvironmentEvent) {
        let set = TIME.get();
        let moved = self.moved.lock().unwrap_or_else(|e| e.into_inner());
        let mut tick = ticks(f64::from(set.time + moved.keys));
        if set.fast {
            tick = (tick + moved.fast as i64) % 24_000;
        }
        event.day_time = seen(event.day_time, tick, set.moon as u8);
    }
}

const TIME_ID: &str = "vision_time_changer";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noon_is_noon_and_the_moon_is_picked() {
        assert_eq!(ticks(12.0), 6000);
        assert_eq!(ticks(0.0), 18_000);
        assert_eq!(seen(50_000, 6000, 0), 54_000, "the world's day");
        assert_eq!(seen(50_000, 6000, Moon::New as u8), 4 * 24_000 + 6000);
    }
}
