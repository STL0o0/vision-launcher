//! A trail of particles behind the player as they walk.
use mod_api::{
    ClientHost, ClientTickPostEvent, Hooks, ParticleKey, ParticleOptions, Registrar,
    RegistrationContext, RenderFramePreEvent, SettingChangedEvent,
};
use std::sync::{Mutex, OnceLock};
use vision_config::{Category, Colour, Opt, Page, choice, clock, settings};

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

settings! {
    pub struct Trails in TRAILS = ("vision_trails", "Trails", "", Category::Render) {
        particle: Trail = Trail::Heart => Opt::dropdown("Particle", Trail::CHOICES),
        colour: Colour = Colour::new(0xFF5A_B4FF) => Opt::solid("Colour")
            .only_if("particle", &["dust"]),
        amount: f32 = 3.0 => Opt::slider("Amount", 1.0, 10.0).step(1.0)
            .about("How many particles there are for each block you walk."),
        size: f32 = 1.0 => Opt::slider("Size of the dust", 0.2, 2.0).step(0.1).only_if("particle", &["dust"]),
        spread: f32 = 0.3 => Opt::slider("Width", 0.0, 1.5).step(0.1),
        place: Place = Place::Feet => Opt::radio("Where", Place::CHOICES),
        air: bool = true => Opt::switch("In the air too")
            .about("While you jump, fall, fly or glide."),
    }
}

static PAGE: Page = Page::new(&TRAILS);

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

/// A number from 0 to 1 that looks like chance.
fn chance(seed: &mut u32) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    f64::from(*seed) / f64::from(u32::MAX)
}

pub struct Mod {
    /// The particles of [`Trail::ALL`], in order.
    particles: OnceLock<Vec<ParticleKey>>,
    walked: Mutex<(Walked, f64, u32)>,
}

impl Default for Mod {
    fn default() -> Self {
        Self {
            particles: OnceLock::new(),
            walked: Mutex::new((Walked::default(), 0.0, 0x9E37_79B9)),
        }
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
        let keys = Trail::CHOICES
            .iter()
            .map(|(id, _)| registrar.particle_key(&format!("minecraft:{id}")))
            .collect();
        let _ = self.particles.set(keys);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let set = TRAILS.get();
        let mut walked = self.walked.lock().unwrap_or_else(|e| e.into_inner());
        let (walked, now, seed) = &mut *walked;
        let at = host
            .camera_entity()
            .and_then(|me| me.position(host))
            .filter(|_| set.air || host.local_is_on_ground());
        let (Some(at), false) = (at, host.is_paused()) else {
            walked.stop();
            return;
        };
        *now += 1.0;
        let (places, _) = walked.step(at, *now, set.amount, 1.0);
        let Some(key) = self.particles.get().and_then(|all| all.get(set.particle as usize)) else {
            return;
        };
        let [_, r, g, b] = set.colour.now().to_be_bytes().map(|c| f32::from(c) / 255.0);
        let mut options = ParticleOptions::simple(*key);
        options.color = [r, g, b, 1.0];
        options.scale = set.size;
        let wide = f64::from(set.spread);
        for place in places {
            let mut off = || (chance(seed) - 0.5) * wide;
            let (x, z) = (off(), off());
            let up = match set.place {
                Place::Feet => 0.1,
                Place::Body => 0.2 + chance(seed) * 1.4,
            };
            host.add_particle(&options, [place[0] + x, place[1] + up, place[2] + z], [0.0; 3]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_go_along_the_way() {
        let mut walked = Walked::default();
        assert!(walked.step([0.0; 3], 0.0, 2.0, 6.0).0.is_empty());
        let (places, _) = walked.step([2.0, 0.0, 0.0], 1.0, 2.0, 6.0);
        assert_eq!(places.len(), 4);
        assert!(walked.step([90.0, 0.0, 0.0], 2.0, 2.0, 6.0).0.is_empty(), "a teleport");
    }
}
