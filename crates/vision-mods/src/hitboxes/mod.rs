//! Hitboxes to your liking, for each kind of entity. A port of PolyHitbox (Polyfrost, GPL-3.0).
mod draw;
mod flat;
#[cfg(test)]
mod tests;

pub use draw::{Cam, Pen, View};
pub(crate) use draw::{LINE_PIXELS, LINE_PULL};

use crate::Mix;
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use vision_config::{
    Category, Colour, Keybind, Opt, choice, joined, keybind::Press, option::Kind as Of, settings,
};

choice! {
    /// When a hitbox is drawn.
    pub enum Shown {
        Always "always" "Always",
        Toggled "toggled" "Toggled",
        Hovered "hovered" "Hovered",
        Never "never" "Never",
        Held "held" "Held",
    }
}
choice! {
    pub enum Line {
        Normal "normal" "Normal",
        Dashed "dashed" "Dashed",
        Corners "corners" "Corners only",
    }
}
choice! {
    pub enum Shape {
        Exact "exact" "Exact",
        Surrounding "surrounding" "Surrounding square",
        Fitted "fitted" "Fitted square",
    }
}

const WIDTH: &str = "Line width, as a multiple of Minecraft's 2.5 pixel lines.";
/// One pixel: a narrower line can miss every pixel.
const THINNEST: f64 = 0.4;

settings! {
    pub struct General {
        enabled: bool = false => Opt::switch("Enabled").about("Draws hitboxes, in place of Minecraft's own."),
        hide_in_f1: bool = true => Opt::switch("Hide with the HUD (F1)").needs("enabled"),
        thin: bool = true => Opt::switch("Thinner lines far away")
            .about("Lines get thinner the farther away the hitbox is. Off, they keep their width on the screen.")
            .needs("enabled"),
        toggle: Keybind = Keybind { keys: vec!["key.keyboard.f3".into(), "key.keyboard.b".into()], modifiers: 0 } =>
            Opt::keys("Toggle keybind")
                .about("Turns the \"Toggled\" hitboxes on and off, and hides and shows the \"Always\" ones, like Minecraft's F3+B.")
                .needs("enabled"),
        retain: bool = true => Opt::switch("Remember the toggle")
            .about("Keeps \"Toggled\" hitboxes on over a restart, rather than starting with them off.")
            .needs("enabled"),
        toggled: bool = false => Opt::switch("Toggled").internal(),
        items: Vec<String> = Vec::new() => Opt::new("Held items", Of::ItemList)
            .about("The items that show the hitboxes set to \"Held\" while you hold them.")
            .at("General", "While holding").needs("enabled"),
        offhand: bool = true => Opt::switch("The other hand too").at("General", "While holding").needs("enabled"),
        keep: f32 = 0.0 => Opt::slider("Keep showing for", 0.0, 10.0).step(0.5).unit(" s")
            .about("How long the hitboxes stay after you switch to another item.")
            .at("General", "While holding").needs("enabled"),
    }
}

settings! {
    /// How the hitboxes of one kind of entity look.
    pub struct Look {
        own: bool = false => Opt::switch("Its own settings").about("Off, it looks like the General ones."),
        shown: Shown = Shown::Always => Opt::radio("When", Shown::CHOICES)
            .about("\"Toggled\" follows the toggle keybind, \"Hovered\" is what you aim at, and \"Held\" shows while you hold one of the Held items."),
        grounded: bool = true => Opt::switch("Arrows in blocks").about("Draws hitboxes for arrows stuck in blocks."),
        line: Line = Line::Normal => Opt::dropdown("Line style", Line::CHOICES)
            .about("Corners only leaves out the middle of each edge."),
        dash: f32 = 10.0 => Opt::slider("Dash length", 1.0, 20.0).step(1.0).only_if("line", &["dashed"]),
        hover: bool = false => Opt::switch("Another colour when aimed at"),
        hurt: bool = false => Opt::switch("Another colour after a hit")
            .about("For the short time it can't take damage again. Goes before the colours for aiming."),
        outline: bool = true => Opt::switch("Outline").about("The box around the hitbox."),
        outline_color: Colour = Colour::WHITE => Opt::colour("Outline colour").only_with("outline"),
        outline_hover: Colour = Colour::new(0xFFFF_5555) => Opt::colour("Outline colour when aimed at").only_with("outline").only_with("hover"),
        outline_hurt: Colour = Colour::new(0xFF55_FF55) => Opt::colour("Outline colour after a hit").only_with("outline").only_with("hurt"),
        outline_width: f32 = 1.0 => Opt::slider("Outline width", THINNEST, 3.0).step(0.05).about(WIDTH).only_with("outline"),
        eyes: bool = true => Opt::switch("Eye height").about("A line at the height it sees from."),
        eyes_color: Colour = Colour::new(0xFFFF_0000) => Opt::colour("Eye height colour").only_with("eyes"),
        eyes_hover: Colour = Colour::new(0xFFFF_0000) => Opt::colour("Eye height colour when aimed at").only_with("eyes").only_with("hover"),
        eyes_hurt: Colour = Colour::new(0xFF55_FF55) => Opt::colour("Eye height colour after a hit").only_with("eyes").only_with("hurt"),
        eyes_width: f32 = 1.0 => Opt::slider("Eye height width", THINNEST, 3.0).step(0.05).about(WIDTH).only_with("eyes"),
        ray: bool = true => Opt::switch("View ray").about("A line where it is looking."),
        ray_color: Colour = Colour::new(0xFF00_00FF) => Opt::colour("View ray colour").only_with("ray"),
        ray_hover: Colour = Colour::new(0xFF00_00FF) => Opt::colour("View ray colour when aimed at").only_with("ray").only_with("hover"),
        ray_hurt: Colour = Colour::new(0xFF55_FF55) => Opt::colour("View ray colour after a hit").only_with("ray").only_with("hurt"),
        ray_width: f32 = 1.0 => Opt::slider("View ray width", THINNEST, 3.0).step(0.05).about(WIDTH).only_with("ray"),
        sides: bool = false => Opt::switch("Sides").about("Fills the faces of the hitbox."),
        sides_color: Colour = Colour::new(0x3FFF_FFFF) => Opt::colour("Side colour").only_with("sides"),
        sides_hover: Colour = Colour::new(0x3FFF_5555) => Opt::colour("Side colour when aimed at").only_with("sides").only_with("hover"),
        sides_hurt: Colour = Colour::new(0x3F55_FF55) => Opt::colour("Side colour after a hit").only_with("sides").only_with("hurt"),
        flat: bool = false => Opt::switch("Flat (2D)")
            .about("Draws it as a flat shape on your screen instead of a box. The view ray stays 3D."),
        shape: Shape = Shape::Exact => Opt::dropdown("2D shape", Shape::CHOICES)
            .about("Exact follows the edge of the box. Surrounding square leaves some room around it, and Fitted square fits it tightly.")
            .only_with("flat"),
        on_screen: bool = false => Opt::switch("Keep on screen")
            .about("Stops the shape at the edge of the screen when part of the hitbox is outside it.").only_with("flat"),
        mix: Mix = Mix::Normal => Opt::dropdown("Blend mode", Mix::CHOICES)
            .about("How it mixes with what's behind it. Invert shows up on any background."),
        over: bool = false => Opt::switch("Draw over the entity")
            .about("Shows the hitbox on top of the entity it belongs to. Blocks and other entities in the way still cover it."),
    }
}

/// The options of a kind of entity: folded away under its name, each needing its own switch.
fn fold(mut option: Opt, name: &'static str, prefix: &str) -> Option<Opt> {
    let key = option.key.strip_prefix(prefix).unwrap_or(option.key);
    let first = prefix == "all_";
    if key == "own" && first || key == "grounded" && prefix != "arrow_" {
        return option.internal().into();
    }
    if first {
        option = option.needs("enabled");
    } else if !matches!(key, "own" | "grounded") {
        option = option.only_with(own_key(prefix));
    }
    Some(option.at("General", "Hitboxes").fold(name))
}

fn own_key(prefix: &str) -> &'static str {
    PARTS
        .iter()
        .find(|(p, _)| *p == prefix)
        .map_or("all_own", |(_, own)| own)
}

macro_rules! kinds {
    ($($sort:ident $field:ident $prefix:literal $own:literal $name:literal;)*) => {
        /// The kinds of entity with settings of their own.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Sort { $($sort),* }

        impl Sort {
            pub const ALL: &'static [Self] = &[$(Self::$sort),*];
        }

        const PARTS: &[(&str, &str)] = &[$(($prefix, $own)),*];

        joined! {
            pub struct Hitboxes in HITBOXES = ("hitboxes", "Hitboxes",
                "Hitboxes for each kind of entity with your own colours, widths, styles and shapes.",
                Category::Combat, "enabled", icon = "maximise") {
                general: General = General::default() => "", |o| Some(o);
                $($field: Look = Look::default() => $prefix, |o| fold(o, $name, $prefix);)*
            }
        }

        impl Hitboxes {
            pub fn look(&self, sort: Sort) -> &Look {
                match sort { $(Sort::$sort => &self.$field),* }
            }
        }
    };
}

kinds! {
    All all "all_" "all_own" "General";
    Player player "player_" "player_own" "Player";
    Myself myself "self_" "self_own" "Self";
    Mob mob "mob_" "mob_own" "Mob";
    Monster monster "monster_" "monster_own" "Monster";
    Projectile projectile "projectile_" "projectile_own" "Projectile";
    Arrow arrow "arrow_" "arrow_own" "Arrow";
    Fireball fireball "fireball_" "fireball_own" "Fireball";
    WitherSkull wither_skull "wither_skull_" "wither_skull_own" "Wither Skull";
    EnderPearl ender_pearl "ender_pearl_" "ender_pearl_own" "Ender Pearl";
    SnowballEgg snowball_egg "snowball_egg_" "snowball_egg_own" "Snowball & Egg";
    WindCharge wind_charge "wind_charge_" "wind_charge_own" "Wind Charge";
    Frame frame "frame_" "frame_own" "Frames";
    ArmorStand armor_stand "armor_stand_" "armor_stand_own" "Armor Stand";
    Item item "item_" "item_own" "Item";
    EndCrystal end_crystal "end_crystal_" "end_crystal_own" "End Crystal";
    Xp xp "xp_" "xp_own" "XP";
}

impl Hitboxes {
    /// The settings a kind goes by: its own, else for the lesser projectiles those of all
    /// projectiles, else the general ones.
    pub fn effective(&self, sort: Sort) -> &Look {
        let own = self.look(sort);
        let thrown = matches!(
            sort,
            Sort::EnderPearl | Sort::SnowballEgg | Sort::WindCharge
        );
        if own.own {
            own
        } else if thrown && self.projectile.own {
            &self.projectile
        } else {
            &self.all
        }
    }

    /// Whether any kind is drawn by what the player holds.
    fn by_held(&self) -> bool {
        Sort::ALL
            .iter()
            .any(|s| self.effective(*s).shown == Shown::Held)
    }
}

impl Look {
    fn draws(&self) -> bool {
        self.sides || self.outline || self.eyes || self.ray
    }
}

/// The "Always" hitboxes are hidden, until the toggle or a restart.
static HIDDEN: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);
static HELD_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// A key went down in the game. Whether it was the toggle.
pub fn pressed(press: &Press<'_>) -> bool {
    let settings = HITBOXES.get();
    if !settings.general.enabled || !press.completes(&settings.general.toggle) {
        return false;
    }
    drop(settings);
    HITBOXES.change(|h| h.general.toggled = !h.general.toggled);
    HIDDEN.fetch_xor(true, Ordering::Relaxed);
    true
}

/// Whether hitboxes are the mod's, and Minecraft draws none and keeps its F3+B.
pub fn is_on() -> bool {
    HITBOXES.get().general.enabled
}

fn full(id: &str) -> String {
    let id = id.trim().to_ascii_lowercase();
    if id.is_empty() || id.contains(':') {
        id
    } else {
        format!("minecraft:{id}")
    }
}

/// What the game knows as a frame begins.
#[derive(Clone, Copy, Debug, Default)]
pub struct Now<'a> {
    pub hud_hidden: bool,
    pub main_hand: Option<&'a str>,
    pub off_hand: Option<&'a str>,
}

/// One frame's choices.
pub struct Frame {
    settings: std::sync::Arc<Hitboxes>,
    toggled: bool,
    hidden: bool,
    held: bool,
}

/// What a hitbox is of.
#[derive(Clone, Copy, Debug)]
pub struct Subject {
    pub sort: Sort,
    /// The entity the player aims at.
    pub aimed: bool,
    /// It was just hit.
    pub hurt: bool,
    /// An arrow stuck in a block.
    pub grounded: bool,
    /// The `0xrrggbb` of its team, for the outline and the sides unless it is aimed at or hurt.
    pub team: Option<u32>,
}

impl Frame {
    /// Whether any hitbox changes, or shows only, when the player aims at it.
    pub fn by_aim(&self) -> bool {
        Sort::ALL.iter().any(|sort| {
            let look = self.settings.effective(*sort);
            look.shown == Shown::Hovered || look.hover
        })
    }
}

/// Starts a frame, or `None` when none of the hitboxes show.
pub fn frame(now: Now<'_>) -> Option<Frame> {
    let settings = HITBOXES.get();
    let general = &settings.general;
    if !general.enabled || general.hide_in_f1 && now.hud_hidden {
        return None;
    }
    let mut toggled = general.toggled;
    if !STARTED.swap(true, Ordering::Relaxed) && toggled && !general.retain {
        toggled = false;
        HITBOXES.change(|h| h.general.toggled = false);
    }
    let held = settings.by_held() && holding(general, &now);
    let frame = Frame {
        toggled,
        hidden: HIDDEN.load(Ordering::Relaxed),
        held,
        settings,
    };
    let any = Sort::ALL.iter().any(|sort| {
        frame
            .look(&Subject {
                sort: *sort,
                aimed: true,
                hurt: false,
                grounded: false,
                team: None,
            })
            .is_some()
    });
    any.then_some(frame)
}

fn holding(general: &General, now: &Now<'_>) -> bool {
    let off = now.off_hand.filter(|_| general.offhand);
    let listed = |id: &str| general.items.iter().any(|item| full(item) == id);
    let mut held_at = HELD_AT.lock().unwrap_or_else(|e| e.into_inner());
    if [now.main_hand, off].into_iter().flatten().any(listed) {
        *held_at = Some(Instant::now());
        return true;
    }
    let keep = Duration::from_secs_f32(general.keep.max(0.0));
    held_at.is_some_and(|at| !keep.is_zero() && at.elapsed() <= keep)
}

/// The colours a hitbox is drawn in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Inks {
    pub sides: u32,
    pub outline: u32,
    pub eyes: u32,
    pub ray: u32,
}

impl Frame {
    pub fn thin(&self) -> bool {
        self.settings.general.thin
    }

    /// How `subject`'s hitbox looks, or `None` when it has none now.
    pub fn look(&self, subject: &Subject) -> Option<&Look> {
        if subject.grounded && !self.settings.arrow.grounded {
            return None;
        }
        let look = self.settings.effective(subject.sort);
        let shown = match look.shown {
            Shown::Always => !self.hidden,
            Shown::Toggled => self.toggled,
            Shown::Hovered => subject.aimed,
            Shown::Never => false,
            Shown::Held => self.held,
        };
        (shown && look.draws()).then_some(look)
    }
}

impl Look {
    pub(crate) fn inks(&self, subject: &Subject) -> Inks {
        let (aimed, hurt) = (subject.aimed, subject.hurt);
        let pick = |usual: &Colour, hover: &Colour, hit: &Colour| {
            if self.hurt && hurt {
                hit.now()
            } else if self.hover && aimed {
                hover.now()
            } else {
                usual.now()
            }
        };
        let team = subject.team.filter(|_| !aimed && !hurt);
        let teamed = |ink: u32| team.map_or(ink, |rgb| ink & 0xFF00_0000 | rgb);
        Inks {
            sides: teamed(pick(&self.sides_color, &self.sides_hover, &self.sides_hurt)),
            outline: teamed(pick(
                &self.outline_color,
                &self.outline_hover,
                &self.outline_hurt,
            )),
            eyes: pick(&self.eyes_color, &self.eyes_hover, &self.eyes_hurt),
            ray: pick(&self.ray_color, &self.ray_hover, &self.ray_hurt),
        }
    }
}
