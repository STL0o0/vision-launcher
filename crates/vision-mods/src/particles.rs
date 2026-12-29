//! Every type of particle to your liking: its colour, size, amount and more. A port of
//! OverflowParticles (Polyfrost, GPL-3.0).
use crate::Mix;
use horizon_client_render::{
    gfx::vision_shapes::Blend,
    particles::{
        ParticleType,
        looks::{ParticleLook, ParticleLooks},
    },
};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock},
    time::{Duration, Instant},
};
use vision_config::{
    About, Category, Colour, Live, Opt, Settings, Value, choice, module::join, settings,
};

choice! {
    /// Which hits show the extra particles.
    pub enum Hits {
        Every "every" "Every hit",
        Takers "takers" "Skip holograms",
        Real "real" "Only real damage",
    }
}
choice! {
    pub enum Style {
        Tint "tint" "Tint",
        Replace "replace" "Replace",
    }
}
choice! {
    pub enum Runners {
        Seen "seen" "Visible entities only",
        All "all" "All",
    }
}

settings! {
    pub struct General {
        enabled: bool = false => Opt::switch("Enabled").about("Turns everything here on or off."),
        clean: bool = true => Opt::switch("Hide my potion particles")
            .about("Hides the particles of your own potion effects.").at("General", "Features").needs("enabled"),
        bright: bool = false => Opt::switch("Ignore lighting on particles")
            .about("Particles stay fully bright, even in the dark.").at("General", "Features").needs("enabled"),
        ghosts: bool = false => Opt::switch("Particles pass through blocks")
            .about("Particles fly through blocks instead of hitting them.").at("General", "Features").needs("enabled"),
        shield: bool = false => Opt::switch("Particle shield")
            .about("Hides particles that get too close to your eyes.").at("General", "Particle shield").needs("enabled"),
        shield_size: f32 = 1.4 => Opt::slider("Shield size", 0.0, 5.0).step(0.1)
            .about("How close a particle may come to your eyes, in blocks.").at("General", "Particle shield").needs("enabled").needs("shield"),
        crits: bool = false => Opt::switch("Always show critical")
            .about("Shows critical hit particles on every hit.").at("General", "Hit particles").needs("enabled"),
        sharp: bool = false => Opt::switch("Always show sharpness")
            .about("Shows enchanted hit particles on every hit.").at("General", "Hit particles").needs("enabled"),
        hits: Hits = Hits::Every => Opt::dropdown("Hit particles on", Hits::CHOICES)
            .about("Skip holograms: not on things that never took damage. Only real damage: only on hits that hurt.")
            .at("General", "Hit particles").needs("enabled"),
    }
}

const SHOW: &str = "Steps out of the menu for a moment to show this particle in front of you.";

settings! {
    /// The look of one type of particle.
    pub struct One {
        shown: bool = true => Opt::switch("Shown"),
        custom: bool = false => Opt::switch("Custom colour"),
        style: Style = Style::Tint => Opt::radio("Colour style", Style::CHOICES).needs("custom"),
        colour: Colour = Colour::WHITE => Opt::colour("Colour").needs("custom"),
        mix: Mix = Mix::Normal => Opt::dropdown("Blend mode", Mix::CHOICES)
            .about("How the particles mix with what is behind them."),
        fade: bool = false => Opt::switch("Fade").about("They fade away rather than just disappearing."),
        fade_start: f32 = 0.5 => Opt::slider("Fade start", 0.0, 1.0).step(0.01)
            .about("When they start to fade. 0 is right away, 0.5 is halfway, 1 is at the end.").needs("fade"),
        size: f32 = 1.0 => Opt::slider("Size", 0.5, 5.0).step(0.1).unit("×"),
        amount: f32 = 1.0 => Opt::slider("Amount", 0.0, 10.0).step(0.1).unit("×"),
        digging: bool = false => Opt::switch("Hide digging particles").about("The crumbs of a block being mined or broken."),
        running: bool = false => Opt::switch("Hide running and landing particles").about("The crumbs under the feet of what sprints or falls."),
        runners: Runners = Runners::All => Opt::radio("Hide them for", Runners::CHOICES)
            .about("With visible entities only, the crumbs still give away someone invisible.").needs("running"),
        preview: () = () => Opt::new("Preview", vision_config::option::Kind::Button("Show")).about(SHOW),
    }
}

/// The types with settings of their own, in the order the page has them, and their names.
pub fn types() -> &'static [(ParticleType, &'static str)] {
    static TYPES: LazyLock<Vec<(ParticleType, &'static str)>> = LazyLock::new(|| {
        let mut all: Vec<_> = ParticleType::ALL
            .iter()
            // An apparition is no particle, and falling dust goes with the blocks.
            .filter(|ty| !matches!(ty, ParticleType::ElderGuardian | ParticleType::FallingDust))
            .map(|ty| (*ty, name(*ty)))
            .collect();
        let first = [ParticleType::Crit, ParticleType::EnchantedHit];
        all.sort_by_key(|(ty, name)| (first.iter().position(|f| f == ty).unwrap_or(2), *name));
        all
    });
    &TYPES
}

fn name(ty: ParticleType) -> &'static str {
    use ParticleType as T;
    match ty {
        T::ExplosionEmitter => "Large Explosion",
        T::Firework => "Firework Spark",
        T::Bubble => "Water Bubble",
        T::Splash => "Water Splash",
        T::Fishing => "Water Wake",
        T::Underwater => "Suspended",
        T::Crit => "Critical",
        T::EnchantedHit => "Magic Critical (Sharpness)",
        T::Effect => "Splash Potion",
        T::InstantEffect => "Instant Potion",
        T::EntityEffect => "Potion",
        T::Witch => "Witch Spell",
        T::DrippingWater => "Water Drip",
        T::DrippingLava => "Lava Drip",
        T::Enchant => "Enchantment Rune",
        T::Dust => "Redstone",
        T::ItemSlime => "Slime",
        T::Item => "Item Eat / Break",
        T::Block => "Blocks",
        T::Rain => "Rain Drop",
        T::TotemOfUndying => "Totem",
        T::CurrentDown => "Bubble Column Down",
        T::Nautilus => "Conduit (Nautilus)",
        T::CampfireCosySmoke => "Campfire Smoke",
        T::DrippingHoney => "Honey Drip",
        T::DrippingObsidianTear => "Obsidian Tear Drip",
        T::DrippingDripstoneWater => "Dripstone Water Drip",
        T::DrippingDripstoneLava => "Dripstone Lava Drip",
        T::GustEmitterSmall => "Gust Emitter (Small)",
        T::GustEmitterLarge => "Gust Emitter (Large)",
        // Its id, as a title.
        _ => {
            let words = ty.name().split('_').map(|word| {
                let (first, rest) = word.split_at(word.len().min(1));
                first.to_uppercase() + rest
            });
            words.collect::<Vec<_>>().join(" ").leak()
        }
    }
}

/// `option` of the type `ty` in its place on the page, or none when that type has no such option.
fn placed(option: Opt, ty: ParticleType, name: &'static str) -> Option<Opt> {
    let of = |keys: &[&str]| keys.iter().any(|k| own_key(option.key) == *k);
    // A firework is over before it could fade.
    let burst = matches!(
        ty,
        ParticleType::Explosion | ParticleType::ExplosionEmitter | ParticleType::Firework
    );
    if ty == ParticleType::Block {
        if of(&["custom", "style", "colour", "mix", "size", "amount"]) {
            return None;
        }
    } else if of(&["digging", "running", "runners"]) || burst && of(&["fade", "fade_start"]) {
        return None;
    }
    let first = matches!(ty, ParticleType::Crit | ParticleType::EnchantedHit);
    let option = option.at("Particles", "").fold(name).needs("enabled");
    Some(if of(&["shown"]) {
        Opt {
            title: name,
            ..option.heads(first)
        }
    } else {
        option.needs(format!("{}.shown", ty.name()).leak())
    })
}

/// The option's name without its type.
fn own_key(key: &str) -> &str {
    key.rsplit_once('.').map_or(key, |(_, own)| own)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Particles {
    pub general: General,
    /// By place in [`types`].
    each: Vec<One>,
}

impl Default for Particles {
    fn default() -> Self {
        Self {
            general: General::default(),
            each: vec![One::default(); types().len()],
        }
    }
}

impl Particles {
    fn place(id: &str) -> Option<usize> {
        static PLACES: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| {
            types()
                .iter()
                .enumerate()
                .map(|(i, (ty, _))| (ty.name(), i))
                .collect()
        });
        PLACES.get(id).copied()
    }

    pub fn of(&self, ty: ParticleType) -> Option<&One> {
        self.each.get(Self::place(ty.name())?)
    }

    fn looks(&self) -> ParticleLooks {
        let changed = types().iter().zip(&self.each).filter_map(|((ty, _), one)| {
            let mix = Blend::from(one.mix);
            let look = ParticleLook {
                shown: one.shown,
                colour: one.custom.then(|| {
                    let rgba = one.colour.now().to_be_bytes().map(|c| f32::from(c) / 255.0);
                    let [a, r, g, b] = rgba;
                    ([r, g, b, a], one.style == Style::Replace)
                }),
                blend: mix,
                fade: one.fade.then_some(one.fade_start),
                size: one.size,
                amount: one.amount,
            };
            (look != ParticleLook::default()).then_some((*ty, look))
        });
        ParticleLooks {
            bright: self.general.bright,
            ghosts: self.general.ghosts,
            shield: if self.general.shield {
                self.general.shield_size
            } else {
                0.0
            },
            clean: self.general.clean,
            ..ParticleLooks::new(changed)
        }
    }

    /// Whether a colour changes by itself.
    fn moves(&self) -> bool {
        self.each.iter().any(|one| one.custom && one.colour.chroma)
    }
}

impl Settings for Particles {
    const ABOUT: About = About {
        id: "particles",
        name: "Particles",
        text: "Colour, resize, multiply or hide each kind of particle.",
        category: Category::Render,
        toggle: Some("enabled"),
        icon: Some("sparkles"),
    };
    fn options() -> &'static [Opt] {
        static OPTIONS: OnceLock<Vec<Opt>> = OnceLock::new();
        OPTIONS.get_or_init(|| {
            let mut all = General::options().to_vec();
            for (ty, name) in types() {
                join::<One>(&mut all, &format!("{}.", ty.name()), |option| {
                    placed(option, *ty, name)
                });
            }
            all
        })
    }
    fn value(&self, key: &str) -> Option<Value> {
        match key.split_once('.') {
            Some((id, own)) => self.each[Self::place(id)?].value(own),
            None => self.general.value(key),
        }
    }
    fn assign(&mut self, key: &str, value: &Value) -> bool {
        match key.split_once('.') {
            Some((id, own)) => {
                Self::place(id).is_some_and(|place| self.each[place].assign(own, value))
            }
            None => self.general.assign(key, value),
        }
    }
    fn element(key: &str) -> Value {
        match key.split_once('.') {
            Some((_, own)) => One::element(own),
            None => General::element(key),
        }
    }
}

pub static PARTICLES: Live<Particles> = Live::new();

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the engine changes of the particles; none with the mod off.
pub fn looks() -> Option<Arc<ParticleLooks>> {
    /// Of which settings, and whether one of their colours moves.
    type Kept = (u64, bool, Option<Arc<ParticleLooks>>);
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let mut kept = lock(&KEPT);
    let version = PARTICLES.version();
    if let Some((of, false, looks)) = &*kept
        && *of == version
    {
        return looks.clone();
    }
    let now = PARTICLES.get();
    let on = now.general.enabled;
    let looks = on.then(|| Arc::new(now.looks()));
    *kept = Some((version, on && now.moves(), looks.clone()));
    looks
}

/// Whether the particles of the player's own potions stay away.
pub fn hides_own() -> bool {
    let now = PARTICLES.get();
    now.general.enabled && now.general.clean
}

fn blocks(what: impl FnOnce(&One) -> bool) -> bool {
    let now = PARTICLES.get();
    now.general.enabled && now.of(ParticleType::Block).is_some_and(what)
}

/// Whether a block being mined or broken gives no crumbs.
pub fn hides_digging() -> bool {
    blocks(|one| one.digging)
}

/// Whether something running or landing gives no crumbs. `invisible`: it can't be seen itself.
pub fn hides_running(invisible: bool) -> bool {
    blocks(|one| one.running && (one.runners == Runners::All || !invisible))
}

/// The extra particles of a hit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extra {
    pub crit: bool,
    pub sharp: bool,
}

impl Extra {
    pub fn any(self) -> bool {
        self.crit || self.sharp
    }
}

#[derive(Default)]
struct Struck {
    /// What took damage before, so is no hologram.
    takers: HashSet<i32>,
    /// The hit that waits for its damage.
    waits: Option<(i32, Extra)>,
}

static STRUCK: LazyLock<Mutex<Struck>> = LazyLock::new(Mutex::default);

/// This player hit the living entity `id`; `crit` and `magic` when the game shows those particles
/// itself. What to show now.
pub fn hit(id: i32, crit: bool, magic: bool) -> Extra {
    let now = PARTICLES.get();
    let general = &now.general;
    let extra = Extra {
        crit: general.enabled && general.crits && !crit,
        sharp: general.enabled && general.sharp && !magic,
    };
    let mut struck = lock(&STRUCK);
    struck.waits = None;
    let at_once = match general.hits {
        Hits::Every => true,
        Hits::Takers => struck.takers.contains(&id),
        Hits::Real => false,
    };
    if at_once {
        return extra;
    }
    struck.waits = extra.any().then_some((id, extra));
    Extra::default()
}

/// The entity `id` took damage. What to show for the hit that did it.
pub fn hurt(id: i32) -> Extra {
    let now = PARTICLES.get();
    if !now.general.enabled || now.general.hits == Hits::Every {
        return Extra::default();
    }
    let mut struck = lock(&STRUCK);
    struck.takers.insert(id);
    match struck.waits {
        Some((of, extra)) if of == id => {
            struck.waits = None;
            extra
        }
        _ => Extra::default(),
    }
}

/// The world is another one: its entities' ids mean others.
pub fn forget() {
    let mut struck = lock(&STRUCK);
    struck.takers.clear();
    struck.waits = None;
    *lock(&PREVIEW) = None;
}

/// How long a preview keeps the menu away.
const PREVIEW_FOR: Duration = Duration::from_secs(3);
static PREVIEW: Mutex<Option<(ParticleType, Instant)>> = Mutex::new(None);

pub fn press(key: &str) -> bool {
    let Some(id) = key.strip_suffix(".preview") else {
        return false;
    };
    let ty = ParticleType::from_name(id);
    *lock(&PREVIEW) = ty.map(|ty| (ty, Instant::now()));
    ty.is_some()
}

/// The particle to show in front of the player, and since when.
pub fn preview() -> Option<(ParticleType, Duration)> {
    let (ty, since) = (*lock(&PREVIEW))?;
    let since = since.elapsed();
    (since < PREVIEW_FOR).then_some((ty, since))
}

/// Ends the preview.
pub fn end_preview() {
    *lock(&PREVIEW) = None;
}

/// How many of `ty` the preview makes `tick` ticks in, and whether around a body rather than at
/// one spot.
pub fn preview_at(ty: ParticleType, tick: u64) -> (u32, bool) {
    use ParticleType as T;
    match ty {
        // As a hit gives them: three ticks of them, again and again.
        T::Crit | T::EnchantedHit => (u32::from(tick % 12 < 3), true),
        T::TotemOfUndying => (u32::from(tick % 100 < 30), true),
        // Big ones, one at a time.
        T::Explosion
        | T::ExplosionEmitter
        | T::SonicBoom
        | T::Gust
        | T::SmallGust
        | T::GustEmitterLarge
        | T::GustEmitterSmall
        | T::SweepAttack
        | T::Flash
        | T::Shriek
        | T::BlockMarker => (u32::from(tick.is_multiple_of(30)), false),
        _ => (u32::from(tick.is_multiple_of(2)), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vision_config::Module;

    #[test]
    fn every_type_has_a_fold_with_what_it_can_change() {
        let mut keys = HashSet::new();
        assert!(PARTICLES.options().iter().all(|o| keys.insert(o.key)));
        let of = |id: &str| {
            let head = format!("{id}.");
            let own = PARTICLES.options().iter();
            own.filter_map(|o| o.key.strip_prefix(head.as_str()))
                .collect::<Vec<_>>()
        };
        assert_eq!(of("flame").len(), 10);
        assert_eq!(of("explosion").len(), 8, "it is over before it could fade");
        assert_eq!(
            of("block"),
            [
                "shown",
                "fade",
                "fade_start",
                "digging",
                "running",
                "runners",
                "preview"
            ]
        );
        assert!(of("elder_guardian").is_empty());
        assert_eq!(types()[0].1, "Critical");
        assert_eq!(types()[1].1, "Magic Critical (Sharpness)");
        assert_eq!(name(ParticleType::SoulFireFlame), "Soul Fire Flame");
        // Every option can be read, and those a page needs are there.
        for option in PARTICLES.options() {
            assert!(PARTICLES.value(option.key).is_some(), "{}", option.key);
            for when in &option.when {
                assert!(PARTICLES.value(when.key).is_some(), "{}", when.key);
            }
        }
    }

    #[test]
    fn a_type_looks_as_it_is_set() {
        let mut set = Particles::default();
        assert_eq!(
            set.looks(),
            ParticleLooks {
                clean: true,
                ..ParticleLooks::new([])
            }
        );
        assert!(set.assign("flame.custom", &Value::Bool(true)));
        assert!(set.assign(
            "flame.colour",
            &vision_config::Field::to_value(&Colour::new(0x80FF_0000))
        ));
        assert!(set.assign("flame.size", &Value::Number(2.0)));
        assert!(!set.assign("nothing.size", &Value::Number(2.0)));
        let looks = set.looks();
        let look = looks.of(ParticleType::Flame).expect("a look");
        assert_eq!(look.size, 2.0);
        let (rgba, replaces) = look.colour.expect("a colour");
        assert_eq!(rgba.map(|c| (c * 255.0) as u8), [255, 0, 0, 128]);
        assert!(!replaces);
        assert!(looks.of(ParticleType::Smoke).is_none());
        // Falling dust goes with the blocks.
        set.assign("block.shown", &Value::Bool(false));
        assert!(
            !set.looks()
                .of(ParticleType::FallingDust)
                .expect("a look")
                .shown
        );
    }

    #[test]
    fn hits_show_more_where_they_are_asked_to() {
        forget();
        PARTICLES.change(|p| {
            p.general.enabled = true;
            p.general.crits = true;
            p.general.sharp = true;
        });
        let both = Extra {
            crit: true,
            sharp: true,
        };
        assert_eq!(hit(1, false, false), both);
        assert_eq!(
            hit(1, true, false),
            Extra {
                crit: false,
                sharp: true
            }
        );
        PARTICLES.change(|p| p.general.hits = Hits::Real);
        assert!(!hit(1, false, false).any());
        assert!(!hurt(2).any(), "another one");
        assert_eq!(hurt(1), both);
        assert!(!hurt(1).any(), "once");
        PARTICLES.change(|p| p.general.hits = Hits::Takers);
        assert_eq!(hit(1, false, false), both);
        assert!(!hit(3, false, false).any(), "it never took damage");
        assert_eq!(hurt(3), both);
        PARTICLES.reset_all();
        forget();
    }
}
