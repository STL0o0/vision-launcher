//! Less time between moving the mouse and seeing it. A port of PolyReflex (Polyfrost,
//! GPL-3.0-or-later); the engine does the waiting (`gfx/low_latency.rs`).
use vision_config::{Category, Opt, option::Level, settings};

settings! {
    pub struct LowLatency in LOW_LATENCY = ("low_latency", "Low Latency",
        "The mouse and keys feel quicker: each frame begins as late as it can.",
        Category::Performance, "enabled", icon = "lightning-01") {
        enabled: bool = false => Opt::switch("Enabled")
            .about("Uses the graphics driver's own mode on NVIDIA and AMD, and Vision's own waiting elsewhere."),
        boost: bool = false => Opt::switch("Boost").about("Keeps an NVIDIA card at full speed even when it has little to do. It uses more power.").needs("enabled"),
        hint: () = () => Opt::info(Level::Info, "It helps most when the graphics card is the slow part. The FPS can be a little lower."),
    }
}

/// None while it is off, else whether the card is kept at full speed.
pub fn boost() -> Option<bool> {
    let set = LOW_LATENCY.get();
    set.enabled.then_some(set.boost)
}
