//! Entities and block entities that aren't drawn, or not from afar, for more frames. Written from
//! the feature list in PolyPatcher's README (Polyfrost); no code of it was read.
use vision_config::{Category, Opt, settings};

fn blocks(v: f64) -> String {
    match v {
        0.0 => "As in Minecraft".into(),
        v => format!("{v} blocks"),
    }
}

macro_rules! limit {
    ($name:literal) => {
        Opt::slider($name, 0.0, 128.0)
            .step(4.0)
            .format(blocks)
            .at("Distances", "Drawn up to")
            .needs("enabled")
    };
}

settings! {
    pub struct EntityLimits in ENTITY_LIMITS = ("entity_limits", "Entity Limits",
        "Leaves out what you don't need to see, or don't need to see from afar. Fewer things to draw, more frames.",
        Category::Performance, "enabled", icon = "filter") {
        enabled: bool = false => Opt::switch("Enabled").at("Hide", "Hide"),
        stands: bool = false => Opt::switch("Armour stands").about("Their names stay.").at("Hide", "Hide").needs("enabled"),
        frames: bool = false => Opt::switch("Item frames").at("Hide", "Hide").needs("enabled"),
        maps: bool = false => Opt::switch("Item frames with maps").at("Hide", "Hide").needs("enabled").only_without("frames"),
        grounded: bool = false => Opt::switch("Arrows in the ground").at("Hide", "Hide").needs("enabled"),
        attached: bool = false => Opt::switch("Arrows in bodies").about("Bees' stingers too.").at("Hide", "Hide").needs("enabled"),
        falling: bool = false => Opt::switch("Falling blocks").at("Hide", "Hide").needs("enabled"),
        heads: bool = false => Opt::switch("Heads and skulls").about("Placed ones. Those worn stay.").at("Hide", "Hide").needs("enabled"),
        books: bool = false => Opt::switch("Enchanting table books").at("Hide", "Hide").needs("enabled"),
        ghosts: bool = false => Opt::switch("See-through players")
            .about("Invisible team mates, and what a spectator sees of the invisible.").at("Hide", "Hide").needs("enabled"),
        everything: f32 = 0.0 => limit!("Every creature").about("The nearest of this and the ones below counts."),
        hostile: f32 = 0.0 => limit!("Monsters"),
        passive: f32 = 0.0 => limit!("Animals and other peaceful ones"),
        players: f32 = 0.0 => limit!("Players"),
        block: f32 = 0.0 => Opt::slider("Block entities", 0.0, 64.0).step(4.0).format(blocks)
            .about("Signs' text, heads, banners, beds, books and so on.").at("Distances", "Drawn up to").needs("enabled"),
    }
}

/// What a creature is, for how far it is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Player,
    Hostile,
    Passive,
}

/// The limits for one frame.
#[derive(Clone, Copy, Default, Debug)]
pub struct Limits {
    pub stands: bool,
    pub frames: bool,
    /// Only the frames with maps in them.
    pub maps: bool,
    pub grounded: bool,
    pub attached: bool,
    pub falling: bool,
    pub ghosts: bool,
    far: [f32; 3],
}

impl Limits {
    /// Whether a creature this far away (squared) is left out.
    pub fn hides(&self, kind: Kind, distance_squared: f64) -> bool {
        let most = f64::from(self.far[kind as usize]);
        most > 0.0 && distance_squared > most * most
    }
}

pub fn limits() -> Limits {
    of(&ENTITY_LIMITS.get())
}

fn of(set: &EntityLimits) -> Limits {
    if !set.enabled {
        return Limits::default();
    }
    let near = |own: f32| match (own, set.everything) {
        (0.0, all) => all,
        (own, 0.0) => own,
        (own, all) => own.min(all),
    };
    Limits {
        stands: set.stands,
        frames: set.frames,
        maps: set.maps,
        grounded: set.grounded,
        attached: set.attached,
        falling: set.falling,
        ghosts: set.ghosts,
        far: [set.players, set.hostile, set.passive].map(near),
    }
}

pub(crate) fn frame() {
    let set = ENTITY_LIMITS.get();
    let on = set.enabled;
    horizon_client_render::vision::block_entities(
        on && set.heads,
        on && set.books,
        if on { set.block } else { 0.0 },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_limit_counts() {
        let mut set = EntityLimits {
            everything: 48.0,
            hostile: 64.0,
            players: 16.0,
            ..Default::default()
        };
        assert!(!of(&set).hides(Kind::Player, 1e9));
        set.enabled = true;
        let limits = of(&set);
        assert!(limits.hides(Kind::Player, 17.0 * 17.0));
        assert!(!limits.hides(Kind::Player, 16.0 * 16.0));
        assert!(limits.hides(Kind::Hostile, 49.0 * 49.0));
        assert!(limits.hides(Kind::Passive, 49.0 * 49.0));
        set.everything = 0.0;
        assert!(!of(&set).hides(Kind::Hostile, 63.0 * 63.0));
        assert!(!of(&set).hides(Kind::Passive, 1e9));
    }
}
