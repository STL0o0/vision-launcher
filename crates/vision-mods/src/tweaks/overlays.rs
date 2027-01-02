//! What covers the screen while you burn or dive. A port of Easeify's overlay options (Polyfrost,
//! LGPL-3.0), and how see-through they are, from PolyPatcher's list of features.
use vision_config::{Category, Opt, settings};

settings! {
    pub struct Overlays in OVERLAYS = ("overlays", "Overlays",
        "Lowers the fire on your screen, or leaves out the fire and the water.",
        Category::Render, "enabled", icon = "layers") {
        enabled: bool = false => Opt::switch("Enabled"),
        shield: f32 = 0.0 => Opt::slider("Lower the shield", 0.0, 0.5).step(0.01)
            .format(|v| format!("{:.0}%", v * 100.0)).about("How far down a raised shield is, so that it covers less.").needs("enabled"),
        fire: f32 = 0.0 => Opt::slider("Lower the fire", 0.0, 0.5).step(0.01)
            .format(|v| format!("{:.0}%", v * 100.0)).about("How far down the flames on your screen are.").needs("enabled"),
        fire_seen: f32 = 100.0 => Opt::slider("Fire opacity", 0.0, 100.0).step(1.0).unit("%").about("Of what Minecraft has.").needs("enabled"),
        no_fire: bool = false => Opt::switch("No fire when it can't hurt")
            .about("Leaves the flames out in Creative and with Fire Resistance.").needs("enabled"),
        pumpkin: f32 = 100.0 => Opt::slider("Pumpkin opacity", 0.0, 100.0).step(1.0).unit("%").about("The edges you see with a carved pumpkin on.").needs("enabled"),
        no_water: bool = false => Opt::switch("No water overlay").about("Leaves out the water over your eyes.").needs("enabled"),
    }
}

/// How far down a raised shield is in the hand, in blocks.
pub fn shield() -> f32 {
    let set = OVERLAYS.get();
    if set.enabled { set.shield * 1.1 } else { 0.0 }
}

/// How far down the flames are, as a part of their height, and whether they are drawn at all.
pub fn fire(harmless: bool) -> (f32, bool) {
    let set = OVERLAYS.get();
    match set.enabled {
        true => (set.fire, !(set.no_fire && harmless)),
        false => (0.0, true),
    }
}

/// How much of the pumpkin's edges is seen, 0 to 1.
pub fn pumpkin() -> f32 {
    let set = OVERLAYS.get();
    if set.enabled {
        set.pumpkin / 100.0
    } else {
        1.0
    }
}

pub(crate) fn frame() {
    let set = OVERLAYS.get();
    let seen = if set.enabled {
        set.fire_seen / 100.0
    } else {
        1.0
    };
    horizon_client_render::vision::fire(seen);
}

pub fn water() -> bool {
    let set = OVERLAYS.get();
    !(set.enabled && set.no_water)
}
