//! Freelook and Freecam: looking round without turning, and flying off without moving. Vision's own.
use crate::keys;
use std::sync::Mutex;
use vision_config::{Category, Opt, choice, keybind::Keybind, settings};

choice! {
    pub enum Mode {
        Hold "hold" "Hold",
        Toggle "toggle" "Toggle",
    }
}

settings! {
    pub struct Freelook in FREELOOK = ("freelook", "Freelook",
        "Look around while you keep walking and facing where you were. Off on Hypixel, which doesn't allow it.",
        Category::Utility, "enabled", icon = "eye") {
        enabled: bool = false => Opt::switch("Enabled"),
        key: Keybind = Keybind::key("key.keyboard.left.alt") => Opt::keys("Key").needs("enabled"),
        mode: Mode = Mode::Hold => Opt::radio("How it works", Mode::CHOICES)
            .about("Hold looks around while the key is down. Toggle starts and ends with a press.").needs("enabled"),
        behind: bool = false => Opt::switch("See yourself")
            .about("Looks at you from behind instead of out of your eyes.").needs("enabled"),
        glide: bool = true => Opt::switch("Glide back").about("The view goes back smoothly when it ends.").needs("enabled"),
    }
}

settings! {
    pub struct Freecam in FREECAM = ("freecam", "Freecam",
        "The camera flies off with your movement keys while you stay where you are. Off on Hypixel, which doesn't allow it.",
        Category::Utility, "enabled", icon = "camera") {
        enabled: bool = false => Opt::switch("Enabled"),
        key: Keybind = Keybind::key("key.keyboard.f6") => Opt::keys("Key").about("Turns it on and off.").needs("enabled"),
        speed: f32 = 11.0 => Opt::slider("Speed", 1.0, 40.0).step(1.0).unit(" blocks/s")
            .about("Jump flies up, sneak flies down, and sprint is twice as fast.").needs("enabled"),
        says: bool = true => Opt::switch("Show when it is on").needs("enabled"),
    }
}

/// Seconds the view takes to go back.
const BACK: f32 = 0.18;
/// What the mouse's units are in degrees, as the player's own view has them.
const DEGREES: f64 = 0.15;

#[derive(Clone, Copy, Debug, Default)]
struct State {
    looking: bool,
    /// How far the view is turned away from the player's, in degrees.
    away: [f32; 2],
    look_down: bool,
    cam_down: bool,
    cam: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    looking: false,
    away: [0.0; 2],
    look_down: false,
    cam_down: false,
    cam: false,
});

fn state<T>(what: impl FnOnce(&mut State) -> T) -> T {
    what(&mut STATE.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Whether a key that `was` down goes down now. The release has to be seen too, or the next press is none.
pub(crate) fn pressed(was: &mut bool, down: bool) -> bool {
    !std::mem::replace(was, down) && down
}

impl State {
    fn look(&mut self, down: bool, mode: Mode, allowed: bool, glide: bool, seconds: f32) {
        let pressed = pressed(&mut self.look_down, down);
        self.looking = allowed
            && match mode {
                Mode::Hold => down,
                Mode::Toggle => self.looking != pressed,
            };
        if !self.looking && self.away != [0.0; 2] {
            let left = if glide { (-seconds / (BACK / 4.0)).exp() } else { 0.0 };
            self.away = self.away.map(|a| a * left);
            if self.away.iter().all(|a| a.abs() < 0.05) {
                self.away = [0.0; 2];
            }
        }
    }

    fn turn(&mut self, x: f64, y: f64, pitch: f32) {
        self.away[0] += (x * DEGREES) as f32;
        let to = (pitch + self.away[1] + (y * DEGREES) as f32).clamp(-90.0, 90.0);
        self.away[1] = to - pitch;
    }

    fn fly(&mut self, down: bool, allowed: bool) {
        let pressed = pressed(&mut self.cam_down, down);
        self.cam = allowed && self.cam != pressed;
    }
}

/// A frame begins. `allowed` is false where nobody plays or a server doesn't want it.
pub fn frame(allowed: bool, seconds: f32) {
    let (look, cam) = (FREELOOK.get(), FREECAM.get());
    let (look_key, cam_key) = (look.enabled && keys::down(&look.key), cam.enabled && keys::down(&cam.key));
    state(|s| {
        s.fly(cam_key, allowed && cam.enabled);
        s.look(look_key, look.mode, allowed && look.enabled && !s.cam, look.glide, seconds);
    });
}

/// The mouse turned the view this far. Whether Freelook took it, so that the player stays.
pub fn turned(x: f64, y: f64, pitch: f32) -> bool {
    state(|s| {
        if s.looking {
            s.turn(x, y, pitch);
        }
        s.looking
    })
}

/// How far the view is turned from the player's, when it is at all.
pub fn away() -> Option<[f32; 2]> {
    state(|s| (s.looking || s.away != [0.0; 2]).then_some(s.away))
}

pub fn from_behind() -> bool {
    state(|s| s.looking) && FREELOOK.get().behind
}

pub fn flies() -> bool {
    state(|s| s.cam)
}

/// The player died, left or went to another world.
pub fn land() {
    state(|s| (s.cam, s.looking, s.away) = (false, false, [0.0; 2]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_round_leaves_the_player_as_they_are() {
        let mut s = State::default();
        s.look(true, Mode::Hold, true, true, 0.01);
        assert!(s.looking);
        // Right behind, and no further up than straight up.
        s.turn(1200.0, -2000.0, 10.0);
        assert_eq!(s.away, [180.0, -100.0]);
        s.look(false, Mode::Hold, true, true, 0.01);
        assert!(!s.looking && s.away[0] < 180.0 && s.away[0] > 100.0, "it glides");
        for _ in 0..60 {
            s.look(false, Mode::Hold, true, true, 0.02);
        }
        assert_eq!(s.away, [0.0; 2]);
    }

    #[test]
    fn a_press_starts_and_another_ends_it() {
        let mut s = State::default();
        for (down, on) in [(true, true), (true, true), (false, true), (true, false), (false, false)] {
            s.look(down, Mode::Toggle, true, false, 0.01);
            assert_eq!(s.looking, on);
        }
        for (down, on) in [(true, true), (false, true), (true, false)] {
            s.fly(down, true);
            assert_eq!(s.cam, on);
        }
        s.fly(false, true);
        s.fly(true, true);
        s.fly(true, false);
        assert!(!s.cam, "a server that doesn't allow it");
        s.look(true, Mode::Hold, false, false, 0.01);
        assert!(!s.looking);
    }
}
