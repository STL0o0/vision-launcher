//! Motion blur, of three kinds. A port of PolyBlur (Polyfrost, GPL-3.0).
use horizon_hooks::look::{Blur, BlurKind, Look};
use vision_config::{Category, Opt, choice, settings};

choice! {
    pub enum Kind {
        Phosphor "phosphor" "Phosphor",
        Unity "unity" "Unity",
        Hybrid "hybrid" "Hybrid",
    }
}
choice! {
    pub enum Mode {
        Max "weighted_max" "Weighted Max",
        Mix "linear_mix" "Linear Mix",
        Decay "alpha_decay" "Alpha Decay",
    }
}

settings! {
    pub struct MotionBlur in MOTION_BLUR = ("motion_blur", "Motion Blur",
        "Smooths out how the picture moves: a trail of the last frames, or a blur along the camera's movement.",
        Category::Render, "enabled", icon = "move") {
        enabled: bool = false => Opt::switch("Enabled"),
        kind: Kind = Kind::Hybrid => Opt::dropdown("Blur type", Kind::CHOICES)
            .about("Phosphor smears the last frames together. Unity blurs along the camera's movement. Hybrid is Unity for the world and Phosphor for your hand.")
            .needs("enabled"),
        mode: Mode = Mode::Decay => Opt::dropdown("Phosphor mode", Mode::CHOICES)
            .about("How each frame mixes with the last one: how the trail looks and how long it stays.")
            .needs("enabled").only_if("kind", &["phosphor", "hybrid"]),
        strength: f32 = 3.0 => Opt::slider("Blur strength", 1.0, 10.0).step(0.5).needs("enabled"),
        hand_strength: f32 = 5.0 => Opt::slider("Hand blur strength", 1.0, 10.0).step(0.5)
            .needs("enabled").only_if("kind", &["hybrid"]),
        samples: f32 = 16.0 => Opt::slider("Samples", 4.0, 32.0).step(1.0)
            .about("How many samples Unity's blur is made of. More is smoother and costs more FPS.")
            .needs("enabled").only_if("kind", &["unity", "hybrid"]),
        velocity: bool = true => Opt::switch("Follow each pixel")
            .about("Blurs every pixel by how far it moved, which is more accurate. Shader packs do without it.")
            .needs("enabled").only_if("kind", &["unity", "hybrid"]),
        parallax: bool = true => Opt::switch("Blur while walking")
            .about("Also blurs when you walk, not only when you turn. Needs Follow each pixel.")
            .needs("enabled").only_if("kind", &["unity", "hybrid"]),
        hand: bool = true => Opt::switch("Blur the hand")
            .about("Blurs your held item along with the world.")
            .needs("enabled").only_if("kind", &["phosphor", "unity"]),
    }
}

impl MotionBlur {
    fn blur(&self) -> Option<Blur> {
        self.enabled.then_some(Blur {
            kind: match self.kind {
                Kind::Phosphor => BlurKind::Phosphor,
                Kind::Unity => BlurKind::Unity,
                Kind::Hybrid => BlurKind::Hybrid,
            },
            mode: self.mode as u8,
            world: self.strength,
            hand: self.hand_strength,
            samples: self.samples,
            velocity: self.velocity,
            parallax: self.parallax,
            over_hand: self.hand,
        })
    }
}

/// The settings as the renderer has them.
pub(crate) fn dress(look: &mut Look) {
    look.blur = MOTION_BLUR.get().blur();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modes_are_in_the_shaders_order() {
        let of = |mode| {
            MotionBlur {
                enabled: true,
                mode,
                ..Default::default()
            }
            .blur()
            .map(|b| b.mode)
        };
        assert_eq!(
            [of(Mode::Max), of(Mode::Mix), of(Mode::Decay)],
            [Some(0), Some(1), Some(2)]
        );
        assert_eq!(MotionBlur::default().blur(), None);
    }
}
