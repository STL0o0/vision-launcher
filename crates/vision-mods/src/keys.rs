//! Which keys are held in the game, for the mods whose keys work while they are down.
use std::{collections::BTreeSet, sync::Mutex};
use vision_config::keybind::{ALT, CTRL, Keybind, META, SHIFT};

static HELD: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// What went down since the last frame: a quick press may be over before anybody looks.
static FRESH: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// A key or button went up or down; `playing` when the game had it, not a menu.
pub fn heard(name: &str, down: bool, playing: bool) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if !down {
        held.remove(name);
    } else if playing {
        held.insert(name.to_owned());
        FRESH.lock().unwrap_or_else(|e| e.into_inner()).insert(name.to_owned());
    }
}

/// Every mod has looked at the keys of this frame.
pub(crate) fn seen() {
    FRESH.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// The window lost the keyboard, and with it the releases to come.
pub fn forget() {
    HELD.lock().unwrap_or_else(|e| e.into_inner()).clear();
    seen();
}

/// Whether all of `bind` is held.
pub(crate) fn down(bind: &Keybind) -> bool {
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let either = |key: &str| {
        ["left", "right"]
            .iter()
            .any(|side| held.contains(&format!("key.keyboard.{side}.{key}")))
    };
    let modifiers = [
        (CTRL, "control"),
        (SHIFT, "shift"),
        (ALT, "alt"),
        (META, "win"),
    ]
    .iter()
    .filter(|(_, key)| either(key))
    .fold(0, |all, (bit, _)| all | bit);
    let fresh = FRESH.lock().unwrap_or_else(|e| e.into_inner());
    bind.is_down(modifiers, |key| held.contains(key) || fresh.contains(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_held_from_a_press_in_the_game_to_its_release() {
        let bind = Keybind {
            keys: vec!["key.keyboard.f13".into()],
            modifiers: SHIFT,
        };
        heard("key.keyboard.f13", true, false);
        heard("key.keyboard.left.shift", true, true);
        assert!(!down(&bind), "typed into a menu");
        heard("key.keyboard.f13", true, true);
        assert!(down(&bind));
        heard("key.keyboard.left.shift", false, false);
        assert!(!down(&bind));
        // A press that is over before the frame looks still counts, once.
        let quick = Keybind::key("key.keyboard.f14");
        heard("key.keyboard.f14", true, true);
        heard("key.keyboard.f14", false, true);
        assert!(down(&quick));
        seen();
        assert!(!down(&quick));
        heard("key.keyboard.f13", false, false);
    }
}
