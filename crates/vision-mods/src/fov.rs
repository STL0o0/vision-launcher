//! How much what you do widens or narrows the view. A port of FOVTweaks (Polyfrost, GPL-3.0).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct FovChanger in FOV_CHANGER = ("fov_changer", "FOV Changer",
        "Choose how much sprinting, flying, bows and effects change your field of view.",
        Category::Utility, "enabled", icon = "maximise") {
        enabled: bool = false => Opt::switch("Enabled"),
        sprinting: f32 = 1.0 => Opt::slider("Sprinting", -5.0, 5.0).step(0.1).unit("x")
            .about("1 is Minecraft's own, 0 is no change and below 0 is the other way.").needs("enabled"),
        flying: f32 = 1.0 => Opt::slider("Flying", -5.0, 5.0).step(0.1).unit("x").needs("enabled"),
        bow: f32 = 1.0 => Opt::slider("Drawing a bow", -5.0, 5.0).step(0.1).unit("x").needs("enabled"),
        speed: f32 = 1.0 => Opt::slider("Speed", -5.0, 5.0).step(0.1).unit("x").needs("enabled"),
        slowness: f32 = 1.0 => Opt::slider("Slowness", -5.0, 5.0).step(0.1).unit("x").needs("enabled"),
        water: bool = false => Opt::switch("No change under water").needs("enabled"),
    }
}

/// What the player is doing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Doing {
    pub flying: bool,
    pub sprinting: bool,
    /// The levels of the effects, from 1; 0 without them.
    pub speed: i32,
    pub slowness: i32,
    /// How many ticks a bow has been drawn.
    pub bow: Option<i32>,
}

impl FovChanger {
    fn modifier(&self, doing: &Doing) -> f32 {
        let mut by = 1.0;
        if doing.flying {
            by += 0.1 * self.flying;
        }
        if doing.sprinting {
            by += 0.15 * self.sprinting;
        }
        by += 0.1 * doing.speed as f32 * self.speed;
        by -= 0.075 * doing.slowness as f32 * self.slowness;
        if !by.is_finite() {
            by = 1.0;
        }
        if let Some(ticks) = doing.bow {
            let drawn = (ticks as f32 / 20.0).min(1.0);
            by *= 1.0 - drawn * drawn * 0.15 * self.bow;
        }
        by
    }
}

/// What the field of view is multiplied by; `None` for the game's own.
pub fn modifier(doing: &Doing) -> Option<f32> {
    let f = FOV_CHANGER.get();
    f.enabled.then(|| f.modifier(doing).clamp(0.1, 1.9))
}

/// The view stays as it is under water.
pub fn dry() -> bool {
    let f = FOV_CHANGER.get();
    f.enabled && f.water
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_thing_counts_as_much_as_it_is_set_to() {
        let mut f = FovChanger::default();
        let doing = Doing {
            sprinting: true,
            speed: 2,
            ..Default::default()
        };
        assert!((f.modifier(&doing) - 1.35).abs() < 1e-6);
        f.sprinting = 0.0;
        f.speed = -1.0;
        assert!((f.modifier(&doing) - 0.8).abs() < 1e-6);
        let bow = Doing {
            bow: Some(40),
            ..Default::default()
        };
        assert!((f.modifier(&bow) - 0.85).abs() < 1e-6);
        assert_eq!(f.modifier(&Doing::default()), 1.0);
    }
}
