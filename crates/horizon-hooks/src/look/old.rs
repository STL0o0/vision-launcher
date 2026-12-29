//! What Vision's Old Animations changes in the engine's own crates, which cannot ask the mod.
//! Apart from [`super::Look`], as poses read it for every creature drawn: while the mod is off
//! that is one atomic load.
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Every field's default is the game as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Old {
    /// Arms wave as they did before the game's release.
    pub wavy_arms: bool,
    /// A left arm's swing mirrors a right arm's.
    pub mirror_swing: bool,
    /// A blocking arm does not follow the head.
    pub lock_block_arm: bool,
    /// An arm blocking with no shield is 1.7's.
    pub sword_block_arm: bool,
    /// The arms of a drawn bow do not sway.
    pub bow_arms: bool,
    /// The dying keep walking.
    pub death_limbs: bool,
    /// Players are upside down, and everything else.
    pub upside_players: bool,
    pub upside_all: bool,
    /// Slim arms hang half a pixel lower.
    pub slim_arms: bool,
    /// A hurt player's cape turns red, does not turn with a swing, leans without end, and moves
    /// as 1.12's.
    pub cape_tint: bool,
    pub cape_still: bool,
    pub cape_leans: bool,
    pub cape_1_12: bool,
    /// Armour, and what is worn on the head, turns red with who wears it.
    pub armour_red: bool,
    /// Its glint does too.
    pub glint_red: bool,
    /// The hurt overlay's texel and armour's glint, as in [`super::Frame`]; 0 for today's.
    pub hurt_texel: u32,
    pub armour_glint: u32,
    /// Particles change their sprite between ticks.
    pub smooth_particles: bool,
    /// Pixels that can hardly be seen are not there where flat items are given their edges.
    pub faint_pixels: bool,
    /// The crosshair is a pixel further right, and shows no empty attack bar.
    pub right_crosshair: bool,
    pub calm_attack: bool,
    /// Hearts do not flash white, only what holds them.
    pub steady_hearts: bool,
    pub tab: Tab,
    /// The chat ends 28 pixels over the window's bottom, not 40.
    pub low_chat: bool,
    /// Lists with room to spare are centred, end in black, and mark what is chosen in grey.
    pub centred_lists: bool,
    pub list_ends: bool,
    pub grey_choice: bool,
    /// Buttons' labels are light grey, and yellow under the mouse.
    pub widget_text: bool,
    /// A tooltip's box is drawn as before it had sprites.
    pub tooltips: bool,
    /// The durability bar's empty part is a dark shade of its colour.
    pub bar_back: bool,
    /// A line through text is half a pixel higher.
    pub high_strike: bool,
    /// The title's panorama is 1.12's: wide, swaying and blurred.
    pub panorama: bool,
    /// F3's axes are 1.8's.
    pub thin_axes: bool,
    /// F3's text has nothing behind it, and a shadow.
    pub bare_debug: bool,
    pub debug_shadow: bool,
    pub world: World,
}

/// How the world, its light and its sky look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct World {
    /// The light of 1.12's lightmap, whose torches flicker more.
    pub lightmap: bool,
    /// The Nether's creatures and items are lit from above, those in screens as items are.
    pub shading: bool,
    /// The line around a block is thinner, and further from it.
    pub outline: bool,
    /// The texture over the view under water is half opaque.
    pub water_overlay: bool,
    /// The sky fades into its fog by depth, not by distance.
    pub planar_sky: bool,
    /// Below the horizon the sky is a blue plane.
    pub blue_void: bool,
    /// A black box is around whoever is below the horizon.
    pub void_box: bool,
    /// Clouds go as far, and are as clear, as before 1.21.6.
    pub clouds: bool,
    pub blocks: Blocks,
}

/// How blocks look: sections have to be meshed again where one changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Blocks {
    /// A block that is turned or varied at random is not.
    pub first_variant: bool,
    /// The sides of grass have no grass in the biome's colour.
    pub fast_grass: bool,
    /// Water is as 1.12's texture is, but in swamps.
    pub water: bool,
}

impl Blocks {
    fn bits(self) -> u8 {
        u8::from(self.first_variant) | u8::from(self.fast_grass) << 1 | u8::from(self.water) << 2
    }
}

/// How the player list looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Now,
    /// 1.7's rows, which fill from left to right.
    Rows,
    NoHeads,
}

static ON: AtomicBool = AtomicBool::new(false);
static OLD: RwLock<Option<Old>> = RwLock::new(None);
/// [`Blocks`] of [`OLD`], as meshing asks for every block.
static BLOCKS: AtomicU8 = AtomicU8::new(0);
/// Particles are in the air near the bottom of the world.
static VOID: AtomicBool = AtomicBool::new(false);

/// What is changed now.
pub fn get() -> Old {
    if !ON.load(Ordering::Relaxed) {
        return Old::default();
    }
    OLD.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .unwrap_or_default()
}

/// How blocks look.
#[inline]
pub fn blocks() -> Blocks {
    let bits = BLOCKS.load(Ordering::Relaxed);
    Blocks {
        first_variant: bits & 1 != 0,
        fast_grass: bits & 2 != 0,
        water: bits & 4 != 0,
    }
}

/// Whether the void's particles are in this level.
pub fn void_particles() -> bool {
    VOID.load(Ordering::Relaxed)
}

pub fn set_void_particles(on: bool) {
    VOID.store(on, Ordering::Relaxed);
}

pub fn set(next: Old) {
    if next == get() {
        return;
    }
    *OLD.write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(next);
    BLOCKS.store(next.world.blocks.bits(), Ordering::Relaxed);
    ON.store(next != Old::default(), Ordering::Relaxed);
}
