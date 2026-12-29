//! View Bobbing for the hand alone, or not while it holds a map. A port of ShakeTweaks (Polyfrost,
//! GPL-3.0).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct SteadyView in STEADY_VIEW = ("steady_view", "Steady View",
        "Keeps the view still while you walk, but not your hand; or a map you hold.",
        Category::Render, "enabled", icon = "camera") {
        enabled: bool = false => Opt::switch("Enabled").about("Both need Minecraft's View Bobbing on."),
        view: bool = true => Opt::switch("No screen bobbing").about("Only your hand still bounces.").needs("enabled"),
        map: bool = false => Opt::switch("No map bobbing").about("Your hand doesn't bounce while it holds a map.").needs("enabled"),
    }
}

/// Whether the world and the hand bob; `map` when one is held.
pub fn bobs(map: impl FnOnce() -> bool) -> [bool; 2] {
    let set = STEADY_VIEW.get();
    if !set.enabled {
        return [true; 2];
    }
    [!set.view, !(set.map && map())]
}
