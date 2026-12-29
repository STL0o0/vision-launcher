//! Which items the old poses and swings are for. Items are named without `minecraft:`.

/// `stack`'s id without its `minecraft:`.
pub fn name(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

pub fn sword(item: &str) -> bool {
    item.ends_with("_sword")
}

pub fn rod(item: &str) -> bool {
    matches!(
        item,
        "fishing_rod" | "carrot_on_a_stick" | "warped_fungus_on_a_stick"
    )
}

/// Held like a tool: upright, by its handle.
pub fn tool(item: &str) -> bool {
    ["_axe", "_pickaxe", "_shovel", "_hoe"]
        .iter()
        .any(|end| item.ends_with(end))
        || sword(item)
        || rod(item)
        || matches!(
            item,
            "mace" | "trident" | "stick" | "breeze_rod" | "blaze_rod"
        )
}

pub fn thin(item: &str) -> bool {
    ["_carpet", "_trapdoor", "_pressure_plate"]
        .iter()
        .any(|end| item.ends_with(end))
        || matches!(item, "snow" | "daylight_detector")
}

pub fn carpet(item: &str) -> bool {
    item.ends_with("_carpet") || item == "snow"
}

pub fn skull(item: &str) -> bool {
    item.ends_with("_skull") || item.ends_with("_head")
}

/// Keeps today's place in the hand.
pub fn kept(item: &str) -> bool {
    matches!(item, "shield" | "crossbow")
        || ["_banner", "_bed", "lightning_rod", "_spear"]
            .iter()
            .any(|end| item.ends_with(end))
        || item == "end_rod"
        || skull(item)
}

/// Thrown, poured or shorn with: 1.14 and older drew no swing for using it.
pub fn swings_not(item: &str) -> bool {
    item.ends_with("bucket")
        || item.ends_with("egg") && !item.ends_with("spawn_egg")
        || matches!(
            item,
            "arrow"
                | "spectral_arrow"
                | "tipped_arrow"
                | "snowball"
                | "ender_pearl"
                | "experience_bottle"
                | "splash_potion"
                | "lingering_potion"
                | "wind_charge"
                | "fire_charge"
                | "firework_rocket"
                | "trident"
                | "shears"
        )
}

/// Of those, what acts on the block it is used on, which has always swung.
pub fn works_on_blocks(item: &str) -> bool {
    matches!(item, "shears" | "fire_charge" | "firework_rocket")
}

pub fn ranged(item: &str) -> bool {
    matches!(item, "bow" | "crossbow")
}

/// 1.21.1's rarities where they differ from today's: 0 common, 1 uncommon, 2 rare, 3 epic.
pub fn rarity(item: &str) -> Option<u8> {
    match item {
        "golden_apple" | "end_crystal" => Some(2),
        "nether_star" | "elytra" | "dragon_head" => Some(1),
        "enchanted_golden_apple" => Some(3),
        "trident" => Some(0),
        _ => None,
    }
}

/// 1.10's colour of a durability bar, from green to red.
pub fn bar_colour(damage: i32, max: i32) -> u32 {
    let left = (255.0 - f64::from(damage) * 255.0 / f64::from(max.max(1))).round() as i32;
    let left = left.clamp(0, 255) as u32;
    (255 - left) << 16 | left << 8
}

pub fn potion(item: &str) -> bool {
    matches!(item, "potion" | "splash_potion" | "lingering_potion")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_told_apart() {
        assert!(tool("iron_axe") && tool("wooden_sword") && !tool("bow") && !tool("apple"));
        assert!(
            kept("creeper_head")
                && kept("red_bed")
                && kept("exposed_lightning_rod")
                && !kept("blaze_rod")
        );
        assert!(
            swings_not("blue_egg") && swings_not("lava_bucket") && !swings_not("pig_spawn_egg")
        );
        assert_eq!(name("minecraft:stone"), "stone");
        assert_eq!(bar_colour(0, 100), 0x00_FF00);
        assert_eq!(bar_colour(100, 100), 0xFF_0000);
    }
}
