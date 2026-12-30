//! What Vision's Particles mod (`vision_mods::particles`) needs of the game: the extra particles
//! of a hit, the player's own potions, and the preview.
use super::Game;
use horizon_client::particles::{ParticleOptions, ParticleType, TrackingBody, TrackingTarget};
use horizon_core::random::RandomSource;
use vision_client::mods::{
    particles::{self, Extra},
    trails,
};

/// A tick, in seconds.
const TICK: f32 = 0.05;
/// How far in front of the eyes the preview shows a particle.
const AHEAD: f32 = 2.5;

impl Game<'_> {
    /// One of `ty`, for a command or a preview: what it needs to know is made up.
    pub(super) fn example_particle(&mut self, ty: ParticleType) -> ParticleOptions {
        match ty {
            ParticleType::Dust => ParticleOptions::dust([1.0, 0.0, 0.0], 1.0),
            ParticleType::Block
            | ParticleType::FallingDust
            | ParticleType::DustPillar
            | ParticleType::BlockCrumble
            | ParticleType::BlockMarker => {
                ParticleOptions::block(ty, "block/stone".into(), 0x80_80_80)
            }
            ParticleType::Item => {
                self.item_particle(&horizon_client::items::ItemStack::new("minecraft:apple", 1))
            }
            ParticleType::ItemSlime | ParticleType::ItemSnowball | ParticleType::ItemCobweb => {
                self.ensure_item_particle_sprites();
                ParticleOptions::simple(ty)
            }
            _ => ParticleOptions::simple(ty),
        }
    }

    /// A frame begins: how the particles look, and the one the menu shows.
    pub(in crate::game) fn vision_particles_frame(&mut self) {
        self.particles.dress(particles::looks().as_ref());
        self.vision_trail();
        let Some((ty, since)) = particles::preview().filter(|_| self.title.is_none()) else {
            self.previewed = None;
            return;
        };
        let now = (since.as_secs_f32() / TICK) as u64;
        // Another press begins again.
        let from = self.previewed.filter(|last| *last <= now);
        for tick in from.map_or(0, |last| last + 1)..=now {
            self.preview_tick(ty, tick);
        }
        self.previewed = Some(now);
    }

    /// The particles the player leaves behind as they walk.
    fn vision_trail(&mut self) {
        let set = trails::TRAILS.get();
        let walks = set.enabled && !self.pause && self.title.is_none() && !self.spectator();
        let Some((at, ground)) = self
            .player
            .as_ref()
            .filter(|_| walks && !self.own_invisible())
            .map(|p| ([p.position.x, p.position.y, p.position.z], p.ground.on_ground))
        else {
            self.trail.stop();
            return;
        };
        let now = self.started.elapsed().as_secs_f64() / f64::from(TICK);
        let (places, ticks) = self.trail.step(at, now, set.amount, set.length);
        if places.is_empty() || !(ground || set.air) {
            return;
        }
        let options = match set.particle {
            trails::Trail::Dust => {
                let [_, r, g, b] = set.colour.now().to_be_bytes().map(|c| f32::from(c) / 255.0);
                ParticleOptions::dust([r, g, b], 1.0)
            }
            other => self.example_particle(other.particle()),
        };
        let (low, high) = match set.place {
            trails::Place::Feet => (0.08, 0.2),
            trails::Place::Body => (0.2, 1.6),
        };
        let wide = f64::from(set.spread);
        for [x, y, z] in places {
            let r = self.particles.random();
            let [dx, dy, dz] = std::array::from_fn(|_| r.next_double());
            let at = [
                x + (dx - 0.5) * wide,
                y + low + dy * (high - low),
                z + (dz - 0.5) * wide,
            ];
            self.particles.trail(&options, at, ticks, set.size);
        }
    }

    fn preview_tick(&mut self, ty: ParticleType, tick: u64) {
        let Some(eye) = self.eye_position() else {
            return;
        };
        let look = crate::game::view_vector(self.yaw, self.pitch);
        let at: [f64; 3] = std::array::from_fn(|i| eye[i] + look[i] * f64::from(AHEAD));
        let options = self.example_particle(ty);
        let (count, around) = particles::preview_at(ty, tick);
        for _ in 0..count {
            if around {
                let (width, height) = (0.6, 1.8);
                let feet = [at[0], at[1] - height / 2.0, at[2]];
                self.particles.emit(
                    &options,
                    TrackingBody {
                        feet,
                        width,
                        height,
                    },
                );
            } else {
                let r = self.particles.random();
                let at = at.map(|c| c + (r.next_double() - 0.5) * 0.6);
                self.particles.create(&options, at, [0.0; 3]);
            }
        }
        // The menu stops the world, and its particles with it.
        if self.pause {
            self.tick_particle_engine();
        }
    }

    /// Whether a particle of `ty` the server put at `at` is of this player's own potions.
    pub(in crate::game) fn vision_hides_particle(&self, ty: ParticleType, at: [f64; 3]) -> bool {
        if self.hypixel.hides_particle(ty.name()) {
            return true;
        }
        if ty == ParticleType::Block && particles::hides_running(self.none_seen_at(at)) {
            return true;
        }
        if ty != ParticleType::EntityEffect
            || !self.camera_type.is_first_person()
            || !particles::hides_own()
        {
            return false;
        }
        self.player.as_ref().is_some_and(|p| {
            let (half, height) = (
                f64::from(p.dimensions.width) / 2.0 + 1.0,
                f64::from(p.dimensions.height),
            );
            (at[0] - p.position.x).abs() < half
                && (at[2] - p.position.z).abs() < half
                && (p.position.y - 0.5..p.position.y + height + 0.5).contains(&at[1])
        })
    }

    /// Whether what stands at `at` is there but can't be seen.
    fn none_seen_at(&self, at: [f64; 3]) -> bool {
        let stands = |p: horizon_core::geometry::Vec3| {
            (p.x - at[0]).abs() < 1.0 && (p.y - at[1]).abs() < 1.0 && (p.z - at[2]).abs() < 1.0
        };
        if self.player.as_ref().is_some_and(|p| stands(p.position)) {
            return self.own_invisible();
        }
        let mut there = self.mobs.iter().filter(|m| stands(m.position)).peekable();
        there.peek().is_some() && there.all(|m| m.is_invisible())
    }

    /// This player hit entity `id`.
    pub(in crate::game) fn vision_hit_particles(&mut self, id: i32) {
        // The game shows its own for these two.
        let crit = self.critical_attack(self.attack_strength_scale());
        let magic = self.held().is_some_and(|s| !s.enchantments().is_empty());
        let extra = particles::hit(id, crit, magic);
        self.show_extra(id, extra);
    }

    /// Entity `id` took damage.
    pub(in crate::game) fn vision_hurt_particles(&mut self, id: i32) {
        self.show_extra(id, particles::hurt(id));
    }

    fn show_extra(&mut self, id: i32, extra: Extra) {
        if !extra.any() {
            return;
        }
        let Some(m) = self.mob_index.get(&self.mobs, id as u32) else {
            return;
        };
        let body = super::render_tick::mob_tracking_body(m);
        let kinds = [
            (extra.sharp, ParticleType::EnchantedHit),
            (extra.crit, ParticleType::Crit),
        ];
        for (_, ty) in kinds.into_iter().filter(|(on, _)| *on) {
            self.particles.tracking_emitter(
                ParticleOptions::simple(ty),
                TrackingTarget::Entity(id),
                body,
            );
        }
    }
}
