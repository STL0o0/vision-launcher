//! Shields as they really are: another player's goes up when it begins to block, and a hit it
//! stops sounds like one. Written from the bug reports MC-105068 and MC-238293.
use vision_config::{Category, Opt, settings};

settings! {
    pub struct ShieldFixes in SHIELD_FIXES = ("shield_fixes", "Shield Fixes",
        "Shows another player's shield only when it really blocks, and plays the block sound when it stops a hit.",
        Category::Combat, "enabled", icon = "check-circle") {
        enabled: bool = true => Opt::switch("Enabled"),
        honest: bool = true => Opt::switch("Raise it when it blocks").about("A shield needs a quarter of a second before it blocks. Until then you still hit the player, so it is shown down.").needs("enabled"),
        sound: bool = true => Opt::switch("Block sound").about("Some servers send the hurt sound for a hit that a shield stopped.").needs("enabled"),
    }
}

/// Ticks before a shield blocks.
const DELAY: i32 = 5;

/// Whether a shield that has been held up for `ticks` is drawn up.
pub fn up(ticks: i32) -> bool {
    let set = SHIELD_FIXES.get();
    !(set.enabled && set.honest) || ticks > DELAY
}

/// The sound for `name` from a player whose shield has been up for `ticks`; `hurt` when the
/// server said that they were hurt just now.
pub fn sound(name: &str, ticks: i32, hurt: bool) -> Option<&'static str> {
    let set = SHIELD_FIXES.get();
    let is_hurt = name.trim_start_matches("minecraft:").starts_with("entity.player.hurt");
    (set.enabled && set.sound && is_hurt && ticks > DELAY && !hurt).then_some("minecraft:item.shield.block")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_stopped_hit_sounds_like_the_shield() {
        assert!(!up(1) && !up(DELAY) && up(DELAY + 1));
        assert!(sound("minecraft:entity.player.hurt", 9, false).is_some());
        assert!(sound("minecraft:entity.player.hurt", 9, true).is_none());
        assert!(sound("minecraft:entity.player.hurt", 2, false).is_none());
        assert!(sound("minecraft:entity.cow.hurt", 9, false).is_none());
    }
}
