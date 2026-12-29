//! Light in the dark. A port of PolyFullBright (Polyfrost, GPL-3.0).
use horizon_hooks::look::Look;
use vision_config::{Category, Opt, settings};

settings! {
    pub struct FullBright in FULL_BRIGHT = ("full_bright", "Full Bright",
        "See in the dark: caves and nights are lit without a torch.",
        Category::Render, "enabled", icon = "sun") {
        enabled: bool = false => Opt::switch("Enabled"),
        level: f32 = 15.0 => Opt::slider("Light level", 0.0, 15.0).step(1.0)
            .about("How bright everything is. What the world does by its light, such as mobs spawning, stays the same.")
            .needs("enabled"),
    }
}

/// The settings as the renderer has them.
pub(crate) fn dress(look: &mut Look) {
    let f = FULL_BRIGHT.get();
    look.gamma = f.enabled.then_some(f.level);
}
