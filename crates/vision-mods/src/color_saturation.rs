//! The colours of the whole picture: saturation, contrast, brightness and hue. A port of
//! ColorSaturation (Polyfrost, GPL-3.0).
use horizon_hooks::look::{Grade, Look};
use vision_config::{Category, Opt, settings};

settings! {
    pub struct ColorSaturation in COLOR_SATURATION = ("color_saturation", "Color Saturation",
        "Make the world more colourful, or less: saturation, contrast, brightness and hue.",
        Category::Render, "enabled", icon = "filter") {
        enabled: bool = false => Opt::switch("Enabled"),
        strength: f32 = 1.0 => Opt::slider("Saturation", -1.0, 5.0).step(0.05).unit("x")
            .about("0 is black and white. Below 0 the colours turn into their opposites.")
            .needs("enabled"),
        contrast: f32 = 1.0 => Opt::slider("Contrast", 0.0, 2.0).step(0.05).unit("x").needs("enabled"),
        brightness: f32 = 1.0 => Opt::slider("Brightness", 0.0, 2.0).step(0.05).unit("x").needs("enabled"),
        hue: f32 = 0.0 => Opt::slider("Hue shift", -180.0, 180.0).step(1.0).unit("°").needs("enabled"),
    }
}

impl ColorSaturation {
    /// `None` when it would change nothing.
    fn grade(&self) -> Option<Grade> {
        let same = [
            self.strength - 1.0,
            self.contrast - 1.0,
            self.brightness - 1.0,
            self.hue,
        ]
        .iter()
        .all(|off| off.abs() < 1e-4);
        (self.enabled && !same).then_some(Grade {
            saturation: self.strength,
            contrast: self.contrast,
            brightness: self.brightness,
            hue: self.hue,
        })
    }
}

/// The settings as the renderer has them.
pub(crate) fn dress(look: &mut Look) {
    look.grade = COLOR_SATURATION.get().grade();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_costs_nothing_until_a_colour_changes() {
        let mut mod_ = ColorSaturation {
            enabled: true,
            ..Default::default()
        };
        assert_eq!(mod_.grade(), None);
        mod_.hue = -20.0;
        assert_eq!(
            mod_.grade().map(|g| (g.hue, g.saturation)),
            Some((-20.0, 1.0))
        );
        mod_.enabled = false;
        assert_eq!(mod_.grade(), None);
    }
}
