//! The colour of an entity that was just hurt: any colour, by kind of damage, mixed and faded your
//! way. A port of DamageTint (Polyfrost, LGPL-3.0).
use horizon_hooks::look::{Look, Tint};
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    /// In the order of the shader (`tint_over` in entity.wgsl).
    pub enum Blend {
        Normal "normal" "Normal",
        Additive "additive" "Additive",
        Multiply "multiply" "Multiply",
        Screen "screen" "Screen",
        Subtract "subtract" "Subtract",
        Invert "invert" "Invert",
        Darken "darken" "Darken",
        Lighten "lighten" "Lighten",
        Overlay "overlay" "Overlay",
        Difference "difference" "Difference",
        Exclusion "exclusion" "Exclusion",
        Dodge "color_dodge" "Color Dodge",
        Burn "color_burn" "Color Burn",
        HardLight "hard_light" "Hard Light",
        SoftLight "soft_light" "Soft Light",
    }
}
choice! {
    pub enum Smoothing {
        Frame "frame" "Every frame",
        Tick "tick" "Every tick",
    }
}

const RED: Colour = Colour::new(0x4DFF_0000);

settings! {
    pub struct DamageTint in DAMAGE_TINT = ("damage_tint", "Damage Tint",
        "Change the red flash of what was just hurt: its colour, how it mixes and how it fades.",
        Category::Combat, "enabled", icon = "droplet") {
        enabled: bool = false => Opt::switch("Enabled"),
        colour: Colour = RED => Opt::colour("Colour").needs("enabled"),
        blend: Blend = Blend::Normal => Opt::dropdown("Blend mode", Blend::CHOICES)
            .about("How the tint mixes with the entity's colours. The colour's opacity is how strong it is. Shader packs only know Normal.")
            .needs("enabled"),

        kinds: bool = false => Opt::switch("A colour for each kind of damage")
            .about("Some servers don't say how an entity was hurt, and then it gets the colour above.")
            .at("General", "By kind of damage").needs("enabled"),
        melee: Colour = RED => Opt::colour("Melee").at("General", "By kind of damage").needs("enabled").only_with("kinds"),
        mace: Colour = RED => Opt::colour("Mace smash").at("General", "By kind of damage").needs("enabled").only_with("kinds"),
        ranged: Colour = RED => Opt::colour("Ranged").at("General", "By kind of damage").needs("enabled").only_with("kinds"),
        explosion: Colour = RED => Opt::colour("Explosion").at("General", "By kind of damage").needs("enabled").only_with("kinds"),
        magic: Colour = RED => Opt::colour("Magic").at("General", "By kind of damage").needs("enabled").only_with("kinds"),
        crit: Colour = Colour::new(0x66CF_A62B) => Opt::colour("Critical hit").at("General", "By kind of damage").needs("enabled").only_with("kinds"),

        fade_in: bool = false => Opt::switch("Fade in").at("General", "Fading").needs("enabled"),
        fade_in_ticks: f32 = 3.0 => Opt::slider("Fade in for", 1.0, 5.0).step(1.0).unit(" ticks")
            .at("General", "Fading").needs("enabled").only_with("fade_in"),
        fade_out: bool = false => Opt::switch("Fade out").at("General", "Fading").needs("enabled"),
        fade_out_ticks: f32 = 10.0 => Opt::slider("Fade out for", 1.0, 10.0).step(1.0).unit(" ticks")
            .about("The tint lasts 10 ticks in all, so fading in leaves less time for this.")
            .at("General", "Fading").needs("enabled").only_with("fade_out"),
        fade_dead: bool = false => Opt::switch("Fade out dead entities too")
            .at("General", "Fading").needs("enabled").only_with("fade_out"),
        smoothing: Smoothing = Smoothing::Frame => Opt::radio("Change", Smoothing::CHOICES)
            .about("Every tick changes it in steps, 20 times a second.")
            .at("General", "Fading").needs("enabled"),
    }
}

/// What hurt an entity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Other,
    Melee,
    Mace,
    Ranged,
    Explosion,
    Magic,
    Crit,
}

/// What a client knows of a hit.
pub struct Hit<'a> {
    /// The damage type's id.
    pub damage: &'a str,
    /// Whether the damage type has a tag.
    pub tagged: &'a dyn Fn(&str) -> bool,
    /// What touched the entity is a projectile.
    pub projectile: bool,
    /// What touched the entity is alive and did it itself.
    pub living: bool,
}

impl Kind {
    pub fn of(hit: &Hit<'_>) -> Self {
        let tagged = hit.tagged;
        let damage = hit.damage.strip_prefix("minecraft:").unwrap_or(hit.damage);
        if tagged("minecraft:is_mace_smash") {
            Self::Mace
        } else if tagged("minecraft:is_projectile") {
            Self::Ranged
        } else if tagged("minecraft:is_explosion") {
            Self::Explosion
        } else if matches!(
            damage,
            "magic" | "indirect_magic" | "sonic_boom" | "dragon_breath" | "wither"
        ) {
            Self::Magic
        } else if tagged("minecraft:is_player_attack")
            || matches!(damage, "mob_attack" | "mob_attack_no_aggro")
        {
            Self::Melee
        } else if hit.projectile {
            Self::Ranged
        } else if hit.living {
            Self::Melee
        } else {
            Self::Other
        }
    }
}

/// Whether anything asks what kind of damage it was.
pub fn by_kind() -> bool {
    let s = DAMAGE_TINT.get();
    s.enabled && s.kinds
}

/// The settings as the renderer has them.
pub(crate) fn dress(look: &mut Look) {
    let s = DAMAGE_TINT.get();
    look.frame.tint = s.enabled.then(|| {
        let of = |colour: &Colour| {
            let [a, r, g, b] = (if s.kinds { colour } else { &s.colour })
                .now()
                .to_be_bytes();
            u32::from_le_bytes([r, g, b, a])
        };
        Tint {
            colours: [
                of(&s.colour),
                of(&s.melee),
                of(&s.mace),
                of(&s.ranged),
                of(&s.explosion),
                of(&s.magic),
                of(&s.crit),
            ],
            blend: s.blend as u32,
            fade_in: if s.fade_in { s.fade_in_ticks } else { 0.0 },
            fade_out: if s.fade_out { s.fade_out_ticks } else { 0.0 },
            fade_dead: s.fade_dead,
            every_tick: s.smoothing == Smoothing::Tick,
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(damage: &str, tags: &[&str], projectile: bool, living: bool) -> Kind {
        Kind::of(&Hit {
            damage,
            tagged: &|tag| tags.contains(&tag),
            projectile,
            living,
        })
    }

    #[test]
    fn damage_is_told_apart_by_its_type_then_by_what_dealt_it() {
        let arrow = ["minecraft:is_projectile"];
        assert_eq!(kind("minecraft:arrow", &arrow, true, false), Kind::Ranged);
        let player = ["minecraft:is_player_attack"];
        assert_eq!(kind("player_attack", &player, false, true), Kind::Melee);
        let mace = ["minecraft:is_mace_smash", "minecraft:is_player_attack"];
        assert_eq!(kind("mace_smash", &mace, false, true), Kind::Mace);
        assert_eq!(kind("minecraft:wither", &[], false, false), Kind::Magic);
        assert_eq!(kind("minecraft:fall", &[], false, false), Kind::Other);
        assert_eq!(kind("a:mod", &[], true, false), Kind::Ranged);
        assert_eq!(kind("a:mod", &[], false, true), Kind::Melee);
    }

    #[test]
    fn out_of_the_box_it_is_minecrafts_red() {
        let mut look = Look::default();
        dress(&mut look);
        assert_eq!(look.frame.tint, None);
        DAMAGE_TINT.change(|s| s.enabled = true);
        dress(&mut look);
        DAMAGE_TINT.change(|s| s.enabled = false);
        let tint = look.frame.tint.expect("on");
        // Minecraft's texel keeps 0xB2 of the entity's own colour, which leaves 0x4D for the red.
        assert_eq!(tint.colours[0].to_le_bytes(), [255, 0, 0, 0xFF - 0xB2]);
        assert_eq!(tint.strength(10, 0, 0.5), 1.0);
    }
}
