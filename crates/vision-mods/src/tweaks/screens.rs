//! Inventories and chests with a size, a background and a way out of their own. A port of
//! BetterScreens (Polyfrost, GPL-3.0).
use vision_config::{Category, Opt, choice, settings};

choice! {
    pub enum Scale {
        Off "off" "As the menus",
        Small "1" "1 (small)",
        Normal "2" "2 (normal)",
        Large "3" "3 (large)",
        Larger "4" "4",
        Auto "auto" "As large as fits",
    }
}

/// What Minecraft's darkening ends in at the bottom.
const DARK: f32 = 208.0 / 255.0 * 100.0;

settings! {
    pub struct BetterScreens in BETTER_SCREENS = ("better_screens", "Better Screens",
        "Your inventory and chests: how big, how dark behind them, and closed by a click beside them.",
        Category::Utility, "enabled", icon = "maximise") {
        enabled: bool = false => Opt::switch("Enabled"),
        scale: Scale = Scale::Off => Opt::dropdown("Inventory scale", Scale::CHOICES)
            .about("The size of inventories and chests, whatever Minecraft's GUI Scale is. The rest of the screen follows it while one is open.").needs("enabled"),
        dark: f32 = DARK => Opt::slider("Background opacity", 0.0, 100.0).step(0.5).unit("%")
            .about("How dark it is behind an open inventory. Minecraft has 81.5%.").needs("enabled"),
        opacity: f32 = 100.0 => Opt::slider("Inventory opacity", 0.0, 100.0).step(1.0).unit("%")
            .about("Of the inventory's or chest's own panel. The items stay as they are.").needs("enabled"),
        click_out: bool = false => Opt::switch("Click beside to close")
            .about("A click outside an inventory closes it. With an item on the cursor it still throws it.").needs("enabled"),
        keep_open: bool = false => Opt::switch("Keep my screens open")
            .about("A server can't close your chat, your options or the pause menu.").needs("enabled"),
    }
}

/// The GUI scale while an inventory is open: 0 for as large as fits.
pub fn scale() -> Option<u32> {
    let set = BETTER_SCREENS.get();
    match set.scale {
        Scale::Off => None,
        _ if !set.enabled => None,
        Scale::Auto => Some(0),
        n => Some(n as u32),
    }
}

/// The darkening behind an inventory from top to bottom, for Minecraft's own colours.
pub fn darkness([top, bottom]: [u32; 2]) -> [u32; 2] {
    let set = BETTER_SCREENS.get();
    if !set.enabled {
        return [top, bottom];
    }
    let low = set.dark / 100.0;
    // The top is a little lighter, as Minecraft's.
    let high = match set.dark {
        0.0 => 0.0,
        _ => (low - 16.0 / 255.0).max(0.0),
    };
    let ink =
        |colour: u32, alpha: f32| colour & 0x00FF_FFFF | ((alpha * 255.0).round() as u32) << 24;
    [ink(top, high), ink(bottom, low)]
}

/// How much of an inventory's panel is seen, 0 to 1.
pub fn opacity() -> f32 {
    let set = BETTER_SCREENS.get();
    match set.enabled {
        true => (set.opacity / 100.0).clamp(0.0, 1.0),
        false => 1.0,
    }
}

pub fn clicks_out() -> bool {
    let set = BETTER_SCREENS.get();
    set.enabled && set.click_out
}

pub fn keeps_open() -> bool {
    let set = BETTER_SCREENS.get();
    set.enabled && set.keep_open
}
