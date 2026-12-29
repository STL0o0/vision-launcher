//! Dropped items that stay still, and how many of a stack are drawn. A port of DroppedItemTweaks
//! (Polyfrost, LGPL-3.0).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct DroppedItems in DROPPED_ITEMS = ("dropped_items", "Dropped Items",
        "Dropped items that lie still, don't turn, or show as fewer than they are.",
        Category::Render, "enabled", icon = "down") {
        enabled: bool = false => Opt::switch("Enabled"),
        still: bool = false => Opt::switch("Static items").about("Dropped items don't bob up and down.").needs("enabled"),
        no_spin: bool = false => Opt::switch("No spinning").about("Dropped items don't turn. They don't face you either.").needs("enabled"),
        most: f32 = 0.0 => Opt::slider("Most drawn of a stack", 0.0, 5.0).step(1.0)
            .format(|v| if v < 1.0 { "As in Minecraft".into() } else { v.to_string() })
            .about("Minecraft draws up to 5 of a big stack. Fewer are faster.").needs("enabled"),
    }
}

/// How far up a dropped item is, how far it is turned and how many of it are drawn, for what
/// Minecraft has.
pub fn seen(bob: f32, spin: f32, copies: u32) -> (f32, f32, u32) {
    let set = DROPPED_ITEMS.get();
    if !set.enabled {
        return (bob, spin, copies);
    }
    (
        if set.still { 0.0 } else { bob },
        if set.no_spin { 0.0 } else { spin },
        match set.most as u32 {
            0 => copies,
            most => copies.min(most),
        },
    )
}
