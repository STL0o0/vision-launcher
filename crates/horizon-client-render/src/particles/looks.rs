//! What Vision's Particles mod (`vision_mods::particles`, a port of Polyfrost's OverflowParticles,
//! GPL-3.0) changes of each type of particle: whether it is there, how many come, and how they look.
use super::{
    AtomicBool, Behaviour, Mutex, Ordering, Particle, ParticleEngine, ParticleOptions,
    ParticleType, RandomSource, Vertex,
};
pub use crate::gfx::vision_shapes::Blend;
use std::sync::Arc;

/// One type's own look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleLook {
    pub shown: bool,
    /// A colour, and whether it takes the place of the particle's own instead of tinting it.
    pub colour: Option<([f32; 4], bool)>,
    pub blend: Blend,
    /// The part of its life after which it fades out.
    pub fade: Option<f32>,
    pub size: f32,
    /// How many come for one.
    pub amount: f32,
}

impl Default for ParticleLook {
    fn default() -> Self {
        Self {
            shown: true,
            colour: None,
            blend: Blend::Normal,
            fade: None,
            size: 1.0,
            amount: 1.0,
        }
    }
}

impl ParticleLook {
    /// What is left of a particle's opacity at `age` of its `lifetime` ticks.
    fn left(&self, age: i32, lifetime: i32) -> f32 {
        let Some(from) = self.fade.filter(|_| lifetime > 0 && age >= 0) else {
            return 1.0;
        };
        let life = age as f32 / lifetime as f32;
        1.0 - ((life - from) / (1.0 - from).max(1e-6)).clamp(0.0, 1.0)
    }

    /// `rgba` with this look's colour.
    fn coloured(&self, rgba: [f32; 4]) -> [f32; 4] {
        let Some((colour, replaces)) = self.colour else {
            return match self.blend {
                Blend::Invert => [1.0, 1.0, 1.0, rgba[3]],
                _ => rgba,
            };
        };
        let mut out = rgba;
        for (i, (out, own)) in out.iter_mut().zip(colour).enumerate() {
            // Inverting takes the plain colour, but keeps how clear the particle is.
            let base = if replaces || (self.blend == Blend::Invert && i < 3) {
                1.0
            } else {
                *out
            };
            *out = own * base;
        }
        out
    }
}

/// Every type's look, and what is done to all particles.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleLooks {
    /// By type ([`ParticleLooks::new`]).
    pub each: Vec<Option<ParticleLook>>,
    /// Lit fully, whatever the light where they are.
    pub bright: bool,
    /// They go through blocks.
    pub ghosts: bool,
    /// None comes closer to the camera than this many blocks.
    pub shield: f32,
    /// None from this player's own effects.
    pub clean: bool,
}

impl ParticleLooks {
    pub fn new(looks: impl IntoIterator<Item = (ParticleType, ParticleLook)>) -> Self {
        let mut each = vec![None; ParticleType::ALL.len()];
        for (ty, look) in looks {
            each[ty as usize] = Some(look);
        }
        // Dust that falls from a block looks as its crumbs do.
        each[ParticleType::FallingDust as usize] = each[ParticleType::Block as usize];
        Self {
            each,
            bright: false,
            ghosts: false,
            shield: 0.0,
            clean: false,
        }
    }

    pub fn of(&self, ty: ParticleType) -> Option<&ParticleLook> {
        self.each[ty as usize].as_ref()
    }

    /// `particle`'s look; one of a mod's or a resource pack's own types has none.
    pub(super) fn of_particle(&self, particle: &Particle) -> Option<&ParticleLook> {
        let foreign = particle.polytone_type.is_some()
            || matches!(
                particle.behaviour,
                Behaviour::Mod { .. } | Behaviour::Controlled { .. }
            );
        if foreign { None } else { self.of(particle.ty) }
    }

    /// Whether the shield keeps a particle at `at` from a camera at `camera`.
    pub(super) fn keeps_off(&self, at: [f64; 3], camera: [f64; 3]) -> bool {
        let shield = f64::from(self.shield);
        let far: f64 = at.iter().zip(camera).map(|(a, c)| (a - c).powi(2)).sum();
        shield > 0.0 && far < shield * shield
    }
}

/// What a frame's particle is drawn with.
pub(super) struct Drawn {
    pub rgba: [f32; 4],
    pub blend: Blend,
    /// It is partly see-through because of its look, so it needs the translucent layer.
    pub clear: bool,
}

/// How `look` draws `particle`, which would be drawn in `rgba`.
pub(super) fn drawn(look: &ParticleLook, particle: &Particle, rgba: [f32; 4]) -> Drawn {
    let mut out = look.coloured(rgba);
    out[3] *= look.left(particle.age, particle.lifetime);
    Drawn {
        rgba: out,
        blend: look.blend,
        clear: out[3] < rgba[3].min(1.0) - 1e-4,
    }
}

/// The last frame's quads that mix with the picture in another way than the usual, by how.
#[derive(Default)]
pub(super) struct Blended {
    runs: Mutex<Vec<(Blend, Vec<Vertex>)>>,
    any: AtomicBool,
}

impl Blended {
    pub fn clear(&self) {
        if self.any.swap(false, Ordering::AcqRel) {
            self.lock().clear();
        }
    }
    pub fn add(&self, runs: Vec<(Blend, Vec<Vertex>)>) {
        if runs.is_empty() {
            return;
        }
        let mut kept = self.lock();
        for (blend, quads) in runs {
            run(&mut kept, blend).extend(quads);
        }
        self.any.store(true, Ordering::Release);
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<(Blend, Vec<Vertex>)>> {
        self.runs.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The quads of `runs` that mix as `blend` does.
pub(super) fn run(runs: &mut Vec<(Blend, Vec<Vertex>)>, blend: Blend) -> &mut Vec<Vertex> {
    let i = runs.iter().position(|r| r.0 == blend).unwrap_or_else(|| {
        runs.push((blend, Vec::new()));
        runs.len() - 1
    });
    &mut runs[i].1
}

/// How far copies of a particle may be from it.
fn spread(ty: ParticleType) -> f64 {
    use ParticleType as T;
    match ty {
        T::Explosion | T::ExplosionEmitter | T::SonicBoom | T::Gust => 0.5,
        _ => 0.125,
    }
}

impl ParticleEngine {
    /// Sets the looks (`None` for the game's own).
    pub fn dress(&mut self, looks: Option<&Arc<ParticleLooks>>) {
        let same = match (&self.looks, looks) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if !same {
            self.looks = looks.cloned();
        }
    }

    pub fn looks(&self) -> Option<&ParticleLooks> {
        self.looks.as_deref()
    }

    /// The last frame's quads to draw with [`Blend`]s, for `Renderer::stage_blended_particles`.
    pub fn take_blended(&self) -> Vec<(Blend, Vec<Vertex>)> {
        if self.blended.any.swap(false, Ordering::AcqRel) {
            std::mem::take(&mut *self.blended.lock())
        } else {
            Vec::new()
        }
    }

    /// Whether `options` are made as they are: not of a hidden type, nor one that comes in
    /// another amount, whose copies this makes.
    pub(super) fn made_plainly(
        &mut self,
        options: &ParticleOptions,
        p: [f64; 3],
        v: [f64; 3],
    ) -> bool {
        let looks = self
            .looks
            .as_ref()
            .filter(|_| options.mod_particle.is_none());
        let Some(look) = looks.and_then(|l| l.of(options.ty)) else {
            return true;
        };
        if !look.shown {
            return false;
        }
        if self.counted || look.amount == 1.0 {
            return true;
        }
        let (copies, spread) = (look.amount.ceil() as u32, spread(options.ty));
        self.counted = true;
        for copy in 0..copies {
            let mut at = p;
            if copy > 0 {
                for c in &mut at {
                    *c += (self.random.next_double() * 2.0 - 1.0) * spread;
                }
            }
            self.create(options, at, v);
        }
        self.counted = false;
        false
    }

    /// Runs `each` for every one of a burst of `count` particles of type `ty`, which is as large as
    /// that type's amount makes it.
    pub fn burst(&mut self, ty: ParticleType, count: u32, mut each: impl FnMut(&mut Self)) {
        let amount = self
            .looks()
            .and_then(|l| l.of(ty))
            .map_or(1.0, |l| l.amount);
        let before = std::mem::replace(&mut self.counted, true);
        for _ in 0..(count as f32 * amount) as u32 {
            each(self);
        }
        self.counted = before;
    }

    /// Whether `particle` joins the live ones; the looks may let it through blocks.
    pub(super) fn joins(&self, particle: &mut Particle) -> bool {
        let Some(looks) = self.looks() else {
            return true;
        };
        particle.free_move |= looks.ghosts;
        looks.of_particle(particle).is_none_or(|look| look.shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::particles::{
        DVec3, HashMap, HashSet, LegacyRandom, Quat, Rect, ResourceSource, Sprite, TrackingBody,
        TrackingTarget,
    };

    fn engine(looks: ParticleLooks) -> ParticleEngine {
        let mut engine = ParticleEngine::new(
            &ResourceSource::indexed(Default::default()),
            &HashMap::new(),
            &HashSet::new(),
        );
        let whole = Rect {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            w: 16,
            h: 16,
        };
        engine.atlas.insert("test:smoke".into(), (whole, false));
        engine.dress(Some(&Arc::new(looks)));
        engine
    }

    fn look(change: impl FnOnce(&mut ParticleLook)) -> ParticleLook {
        let mut look = ParticleLook::default();
        change(&mut look);
        look
    }

    #[test]
    fn colours_tint_or_replace_and_inverting_keeps_how_clear_it_is() {
        let own = [0.5, 1.0, 0.0, 0.8];
        let red = [1.0, 0.0, 0.0, 0.5];
        let tint = look(|l| l.colour = Some((red, false)));
        assert_eq!(tint.coloured(own), [0.5, 0.0, 0.0, 0.4]);
        let replace = look(|l| l.colour = Some((red, true)));
        assert_eq!(replace.coloured(own), red);
        let invert = look(|l| l.blend = Blend::Invert);
        assert_eq!(invert.coloured(own), [1.0, 1.0, 1.0, 0.8]);
    }

    #[test]
    fn a_particle_fades_after_its_part_of_its_life() {
        let fades = look(|l| l.fade = Some(0.5));
        assert_eq!(fades.left(2, 10), 1.0);
        assert!((fades.left(75, 100) - 0.5).abs() < 1e-6);
        assert_eq!(fades.left(10, 10), 0.0);
        assert_eq!(look(|_| {}).left(9, 10), 1.0);
        // From the very end: it never divides by nothing.
        assert_eq!(look(|l| l.fade = Some(1.0)).left(5, 10), 1.0);
    }

    #[test]
    fn hidden_types_never_come_and_amounts_make_copies() {
        let options = ParticleOptions::simple(ParticleType::Flame);
        let made = |looks| {
            let mut engine = engine(looks);
            assert!(engine.made_plainly(
                &ParticleOptions::simple(ParticleType::Smoke),
                [0.0; 3],
                [0.0; 3]
            ));
            let plain = engine.made_plainly(&options, [0.0; 3], [0.0; 3]);
            let mut burst = 0;
            engine.burst(ParticleType::Flame, 16, |engine| {
                assert!(engine.made_plainly(&options, [0.0; 3], [0.0; 3]) || !plain);
                burst += 1;
            });
            (plain, burst)
        };
        let of = |change: fn(&mut ParticleLook)| {
            made(ParticleLooks::new([(ParticleType::Flame, look(change))]))
        };
        assert_eq!(made(ParticleLooks::new([])), (true, 16));
        assert_eq!(of(|l| l.shown = false), (false, 16));
        assert_eq!(of(|l| l.size = 2.0), (true, 16));
        // Its copies are made in its place, and a burst counts more of them instead.
        let mut engine = engine(ParticleLooks::new([(
            ParticleType::Flame,
            look(|l| l.amount = 2.5),
        )]));
        assert!(!engine.made_plainly(&options, [0.0; 3], [0.0; 3]));
        let mut burst = 0;
        engine.burst(ParticleType::Flame, 16, |engine| {
            assert!(engine.made_plainly(&options, [0.0; 3], [0.0; 3]));
            burst += 1;
        });
        assert_eq!(burst, 40);
    }

    #[test]
    fn what_mixes_another_way_is_drawn_apart_and_the_shield_keeps_off() {
        let smoke = |at: f64| {
            let mut random = LegacyRandom::new(1);
            let at = [at, 0.0, 0.0];
            let mut p = Particle::moving(&mut random, ParticleType::Smoke, at, [0.0; 3]);
            p.sprite = Sprite::Named("test:smoke".into());
            p
        };
        let drawn = |looks: ParticleLooks| {
            let mut engine = engine(looks);
            engine.particles.extend([smoke(1.0), smoke(4.0)]);
            let mut out = Vec::new();
            engine.render_in_view(DVec3::ZERO, Quat::IDENTITY, 0.0, None, &|_| 0, &mut out);
            let blended = engine.take_blended();
            assert!(engine.take_blended().is_empty(), "taken once");
            let runs: Vec<_> = blended.iter().map(|(b, v)| (*b, v.len())).collect();
            (out.len(), runs)
        };
        assert_eq!(drawn(ParticleLooks::new([])), (8, vec![]));
        let mut shield = ParticleLooks::new([]);
        shield.shield = 2.0;
        assert_eq!(drawn(shield), (4, vec![]));
        let mixed =
            ParticleLooks::new([(ParticleType::Smoke, look(|l| l.blend = Blend::Multiply))]);
        assert_eq!(drawn(mixed), (0, vec![(Blend::Multiply, 8)]));
    }

    #[test]
    fn the_players_own_emitters_stay_away_when_asked() {
        let body = TrackingBody {
            feet: [0.0; 3],
            width: 0.6,
            height: 1.8,
        };
        let emitters = |clean| {
            let mut looks = ParticleLooks::new([]);
            looks.clean = clean;
            let mut engine = engine(looks);
            for target in [TrackingTarget::LocalPlayer, TrackingTarget::Entity(3)] {
                let options = ParticleOptions::simple(ParticleType::Crit);
                engine.tracking_emitter(options, target, body);
            }
            engine.emitters.len()
        };
        assert_eq!((emitters(false), emitters(true)), (2, 1));
    }
}
