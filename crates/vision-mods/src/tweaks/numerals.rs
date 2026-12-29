//! Levels of enchantments and effects as numbers, or as Roman numerals however high they are. A
//! port of NumericalEnchantments (Polyfrost, GPL-3.0).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct Numerals in NUMERALS = ("numerals", "Numerical Enchantments",
        "Shows the levels of enchantments and effects as numbers instead of Roman numerals.",
        Category::Utility, "enabled", icon = "sparkles") {
        enabled: bool = false => Opt::switch("Enabled"),
        numbers: bool = true => Opt::switch("Numbers").about("Sharpness 5 rather than Sharpness V.").needs("enabled"),
        roman: bool = true => Opt::switch("Every Roman numeral")
            .about("Levels Minecraft has no name for, such as 12, are Roman numerals too.").needs("enabled").only_without("numbers"),
    }
}

/// The levels Minecraft allows.
const LEVELS: u32 = 255;

/// The texts of the levels in place of the language's, by key. None leaves them all as they are.
pub fn texts() -> Vec<(String, String)> {
    let set = NUMERALS.get();
    if !set.enabled || !(set.numbers || set.roman) {
        return Vec::new();
    }
    let shown = |level: u32| {
        if set.numbers {
            level.to_string()
        } else {
            roman(level)
        }
    };
    let enchantments = (1..=LEVELS).map(|n| (format!("enchantment.level.{n}"), shown(n)));
    // A potion's amplifier is one less than its level, and the first level goes without.
    let potions = (1..LEVELS).map(|n| (format!("potion.potency.{n}"), shown(n + 1)));
    enchantments.chain(potions).collect()
}

fn roman(mut n: u32) -> String {
    const PARTS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (value, letters) in PARTS {
        while n >= value {
            out += letters;
            n -= value;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numerals_are_roman() {
        let all = [
            (1, "I"),
            (4, "IV"),
            (12, "XII"),
            (49, "XLIX"),
            (255, "CCLV"),
        ];
        for (n, wanted) in all {
            assert_eq!(roman(n), wanted);
        }
    }
}
