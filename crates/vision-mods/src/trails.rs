//! A trail of particles behind the player as they walk.
use horizon_client_render::particles::ParticleType;
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    pub enum Trail {
        Heart "heart" "Hearts",
        Flame "flame" "Flames",
        SoulFireFlame "soul_fire_flame" "Blue flames",
        Dust "dust" "Dust in my colour",
        CherryLeaves "cherry_leaves" "Cherry petals",
        Snowflake "snowflake" "Snow",
        EndRod "end_rod" "White sparkles",
        Glow "glow" "Glow",
        ElectricSpark "electric_spark" "Electric sparks",
        Firework "firework" "Firework sparks",
        TotemOfUndying "totem_of_undying" "Totem",
        HappyVillager "happy_villager" "Green sparkles",
        Portal "portal" "Portal",
        ReversePortal "reverse_portal" "Portal, rising",
        Witch "witch" "Magic",
        Enchant "enchant" "Runes",
        Crit "crit" "Critical hits",
        EnchantedHit "enchanted_hit" "Magic critical hits",
        Note "note" "Music notes",
        Soul "soul" "Souls",
        SculkSoul "sculk_soul" "Sculk souls",
        Cloud "cloud" "Clouds",
        CampfireCosySmoke "campfire_cosy_smoke" "Campfire smoke",
        Smoke "smoke" "Smoke",
        Lava "lava" "Lava",
        ItemSlime "item_slime" "Slime",
        WaxOn "wax_on" "Golden sparkles",
        Splash "splash" "Water splashes",
    }
}
choice! {
    pub enum Place {
        Feet "feet" "On the ground",
        Body "body" "Around the body",
    }
}

impl Trail {
    pub fn particle(self) -> ParticleType {
        match self {
            Trail::Heart => ParticleType::Heart,
            Trail::Flame => ParticleType::Flame,
            Trail::SoulFireFlame => ParticleType::SoulFireFlame,
            Trail::Dust => ParticleType::Dust,
            Trail::CherryLeaves => ParticleType::CherryLeaves,
            Trail::Snowflake => ParticleType::Snowflake,
            Trail::EndRod => ParticleType::EndRod,
            Trail::Glow => ParticleType::Glow,
            Trail::ElectricSpark => ParticleType::ElectricSpark,
            Trail::Firework => ParticleType::Firework,
            Trail::TotemOfUndying => ParticleType::TotemOfUndying,
            Trail::HappyVillager => ParticleType::HappyVillager,
            Trail::Portal => ParticleType::Portal,
            Trail::ReversePortal => ParticleType::ReversePortal,
            Trail::Witch => ParticleType::Witch,
            Trail::Enchant => ParticleType::Enchant,
            Trail::Crit => ParticleType::Crit,
            Trail::EnchantedHit => ParticleType::EnchantedHit,
            Trail::Note => ParticleType::Note,
            Trail::Soul => ParticleType::Soul,
            Trail::SculkSoul => ParticleType::SculkSoul,
            Trail::Cloud => ParticleType::Cloud,
            Trail::CampfireCosySmoke => ParticleType::CampfireCosySmoke,
            Trail::Smoke => ParticleType::Smoke,
            Trail::Lava => ParticleType::Lava,
            Trail::ItemSlime => ParticleType::ItemSlime,
            Trail::WaxOn => ParticleType::WaxOn,
            Trail::Splash => ParticleType::Splash,
        }
    }
}

settings! {
    pub struct Trails in TRAILS = ("trails", "Trails",
        "Leaves a trail of particles behind you when you walk. Only you see it.",
        Category::Render, "enabled", icon = "sparkles") {
        enabled: bool = false => Opt::switch("Enabled"),
        particle: Trail = Trail::Heart => Opt::dropdown("Particle", Trail::CHOICES).needs("enabled"),
        colour: Colour = Colour::new(0xFF5A_B4FF) => Opt::colour("Colour")
            .needs("enabled").only_if("particle", &["dust"]),
        length: f32 = 6.0 => Opt::slider("Length", 1.0, 40.0).step(1.0).unit(" blocks")
            .about("How far behind you the trail goes.").needs("enabled"),
        amount: f32 = 3.0 => Opt::slider("Amount", 1.0, 10.0).step(1.0)
            .about("How many particles there are for each block you walk.").needs("enabled"),
        size: f32 = 0.7 => Opt::slider("Size", 0.2, 2.0).step(0.1).unit("×").needs("enabled"),
        spread: f32 = 0.3 => Opt::slider("Width", 0.0, 1.5).step(0.1).unit(" blocks").needs("enabled"),
        place: Place = Place::Feet => Opt::radio("Where", Place::CHOICES).needs("enabled"),
        air: bool = true => Opt::switch("In the air too")
            .about("While you jump, fall, fly or glide.").needs("enabled"),
    }
}

/// Where the player last left a particle, and when.
#[derive(Clone, Copy, Debug, Default)]
pub struct Walked {
    last: Option<([f64; 3], f64)>,
}

/// Faster than anyone walks: a teleport, which leaves no trail.
const JUMP: f64 = 8.0;
/// The shortest and longest a particle stays, in ticks.
const STAYS: (f64, f64) = (4.0, 1200.0);

impl Walked {
    /// The player is at `at`, `now` in ticks: the places where particles go, and for how many
    /// ticks they stay so that the trail is `length` blocks long.
    pub fn step(&mut self, at: [f64; 3], now: f64, amount: f32, length: f32) -> (Vec<[f64; 3]>, i32) {
        let Some((from, since)) = self.last else {
            self.last = Some((at, now));
            return (Vec::new(), 0);
        };
        let far = (0..3).map(|i| (at[i] - from[i]).powi(2)).sum::<f64>().sqrt();
        if far > JUMP {
            self.last = Some((at, now));
            return (Vec::new(), 0);
        }
        let gap = 1.0 / f64::from(amount.max(0.1));
        let count = (far / gap) as usize;
        if count == 0 {
            // Standing still isn't slow walking.
            if now - since > 10.0 {
                self.last = Some((from, now - 10.0));
            }
            return (Vec::new(), 0);
        }
        let along = |n: usize| std::array::from_fn(|i| from[i] + (at[i] - from[i]) * (n as f64 * gap / far));
        let places: Vec<_> = (1..=count).map(along).collect();
        let speed = far / (now - since).max(0.05);
        let stays = (f64::from(length) / speed).clamp(STAYS.0, STAYS.1);
        self.last = Some((places[count - 1], now));
        (places, stays as i32)
    }

    pub fn stop(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trail_is_as_long_as_it_is_set() {
        // Walking: 4.3 blocks a second.
        let mut walked = Walked::default();
        let speed = 4.3 / 20.0;
        let (mut left, mut stays) = (0, 0);
        for tick in 0..=200 {
            let (places, ticks) = walked.step([speed * f64::from(tick), 0.0, 0.0], f64::from(tick), 3.0, 6.0);
            left += places.len();
            stays = stays.max(ticks);
        }
        assert!((left as i32 - 129).abs() <= 1, "{left}");
        let long = f64::from(stays) * speed;
        assert!((5.0..8.0).contains(&long), "{long}");
    }

    #[test]
    fn standing_and_teleporting_leave_nothing() {
        let mut walked = Walked::default();
        walked.step([0.0; 3], 0.0, 3.0, 6.0);
        assert!(walked.step([0.0; 3], 50.0, 3.0, 6.0).0.is_empty());
        assert!(walked.step([500.0, 0.0, 0.0], 51.0, 3.0, 6.0).0.is_empty());
    }

    #[test]
    fn every_choice_is_the_particle_it_names() {
        for trail in Trail::ALL {
            assert_eq!(trail.id(), trail.particle().name());
        }
    }
}
