//! What covers the screen while you burn or dive. A port of Easeify's overlay options (Polyfrost,
//! LGPL-3.0).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct Overlays in OVERLAYS = ("overlays", "Overlays",
        "Lowers the fire on your screen, or leaves out the fire and the water.",
        Category::Render, "enabled", icon = "layers") {
        enabled: bool = false => Opt::switch("Enabled"),
        fire: f32 = 0.0 => Opt::slider("Lower the fire", 0.0, 0.5).step(0.01)
            .format(|v| format!("{:.0}%", v * 100.0)).about("How far down the flames on your screen are.").needs("enabled"),
        no_fire: bool = false => Opt::switch("No fire when it can't hurt")
            .about("Leaves the flames out in Creative and with Fire Resistance.").needs("enabled"),
        no_water: bool = false => Opt::switch("No water overlay").about("Leaves out the water over your eyes.").needs("enabled"),
    }
}

/// How far down the flames are, as a part of their height, and whether they are drawn at all.
pub fn fire(harmless: bool) -> (f32, bool) {
    let set = OVERLAYS.get();
    match set.enabled {
        true => (set.fire, !(set.no_fire && harmless)),
        false => (0.0, true),
    }
}

pub fn water() -> bool {
    let set = OVERLAYS.get();
    !(set.enabled && set.no_water)
}
