//! What the hunger bar doesn't say: the saturation behind it, and what the food in the hand gives
//! back. Written from what AppleSkin (squeek502) shows; none of its code is here.
use vision_config::{Category, Opt, settings};

settings! {
    pub struct AppleSkin in APPLE_SKIN = ("apple_skin", "Apple Skin",
        "Shows your hidden saturation under the hunger bar, and what a food gives you before you eat it.",
        Category::Utility, "enabled", icon = "plus") {
        enabled: bool = true => Opt::switch("Enabled"),
        saturation: bool = true => Opt::switch("Saturation line").about("A golden line under the hunger bar. While it lasts you don't get hungry.").needs("enabled"),
        preview: bool = true => Opt::switch("Preview held food").about("What you would have after eating it blinks on the hunger bar.").needs("enabled"),
        tooltip: bool = true => Opt::switch("Food values on items").about("Hunger and saturation at the end of a food's description.").needs("enabled"),
    }
}

/// The line's colour, by which the HUD knows it as the hunger bar's.
pub const GOLD: u32 = 0xFF_D23D;
/// The most food there is, and as many saturation points.
const MOST: i32 = 20;

/// The food and saturation after eating what gives `gives`.
pub fn after(food: i32, saturation: f32, gives: (u32, f32)) -> (i32, f32) {
    let food = (food + i32::try_from(gives.0).unwrap_or(MOST)).clamp(0, MOST);
    (food, (saturation + gives.1).clamp(0.0, food as f32))
}

/// How much of the preview is seen, from 0 to 1, at `seconds`.
pub fn blink(seconds: f64) -> f32 {
    let wave = (seconds * std::f64::consts::TAU / 1.4).sin() * 0.5 + 0.5;
    0.15 + 0.7 * wave as f32
}

/// What a food's description ends with.
pub fn says((food, saturation): (u32, f32)) -> Option<String> {
    let set = APPLE_SKIN.get();
    (set.enabled && set.tooltip && food > 0)
        .then(|| format!("+{food} hunger, +{} saturation", (saturation * 10.0).round() / 10.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saturation_never_passes_the_food() {
        assert_eq!(after(10, 0.0, (8, 12.8)), (18, 12.8));
        assert_eq!(after(18, 10.0, (8, 12.8)), (20, 20.0));
        assert_eq!(after(2, 0.0, (4, 9.6)), (6, 6.0));
        assert_eq!(says((8, 12.800_001)).as_deref(), Some("+8 hunger, +12.8 saturation"));
        assert_eq!(says((0, 0.0)), None);
        for i in 0..50 {
            assert!((0.1..=0.9).contains(&blink(f64::from(i) * 0.1)));
        }
    }
}
