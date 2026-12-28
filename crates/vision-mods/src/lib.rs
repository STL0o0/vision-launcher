//! Vision's built-in mods: each a module with its settings (`settings!`) and what it works out from
//! them. They are ports of Polyfrost's client mods (`docs/vision-ports.md`); the game asks them at
//! the places the originals mixed into, and none of them reaches into the game.
#![forbid(unsafe_code)]

pub mod crosshair;

use vision_config::Module;

/// Every mod with settings here, in the order the list has them.
pub fn modules() -> Vec<&'static dyn Module> {
    vec![&crosshair::CROSSHAIR]
}

/// What the button `key` of the mod `module` does. Whether it is one of these mods'.
pub fn press(module: &str, key: &str) -> bool {
    use crosshair::{CROSSHAIR, Which};
    match (module, Which::of(key)) {
        ("crosshair", Some(which)) if key.ends_with("_copy") => {
            CROSSHAIR.change(|c| c.copy_normal(which));
            true
        }
        _ => false,
    }
}
