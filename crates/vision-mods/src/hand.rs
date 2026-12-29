//! How your hand and what it holds are seen. A port of REDACTION's hand options (Polyfrost, GPL-3.0).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct HandView in HAND_VIEW = ("hand_view", "Hand View",
        "Your hand and what it holds: always bright, and with its own field of view.",
        Category::Render, "enabled", icon = "eye") {
        enabled: bool = false => Opt::switch("Enabled"),
        bright: bool = false => Opt::switch("Always bright")
            .about("Your hand and what it holds are lit as in full light, wherever you are.").needs("enabled"),
        own_fov: bool = false => Opt::switch("Own field of view")
            .about("Your hand has a field of view of its own.").needs("enabled"),
        fov: f32 = 125.0 => Opt::slider("Hand FOV", 10.0, 170.0).step(1.0).unit("°")
            .about("Minecraft's is 70. The more, the smaller your hand.").needs("enabled").needs("own_fov"),
    }
}

/// Whether the hand is drawn in full light.
pub fn bright() -> bool {
    let set = HAND_VIEW.get();
    set.enabled && set.bright
}

/// The hand's field of view for the one it `has`, which Minecraft starts from 70.
pub fn fov(has: f32) -> f32 {
    const OWN: f32 = 70.0;
    let set = HAND_VIEW.get();
    match set.enabled && set.own_fov {
        true => has / OWN * set.fov.clamp(10.0, 170.0),
        false => has,
    }
}
