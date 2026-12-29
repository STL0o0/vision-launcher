//! The enchantment glint: its colours, speed, angles and size for held, dropped, framed and
//! inventory items, armour's colour, and shiny potions. A port of GlintColorizer (Polyfrost,
//! GPL-3.0).
use horizon_hooks::look::{Glints, Look, Strokes};
use std::{sync::Mutex, time::Instant};
use vision_config::{Category, Colour, Opt, joined, settings};

/// 1.8's purple, and 1.7's.
const PURPLE: Colour = Colour::new(0xFF80_40CC);
const OLD: Colour = Colour::new(0xFF61_309B);

settings! {
    pub struct General {
        enabled: bool = false => Opt::switch("Enabled"),
        everywhere: Colour = PURPLE => Opt::colour("Colour for everything").at("Everything", "").needs("enabled"),
        glint_apply: () = () => Opt::button("Use it everywhere", "Apply")
            .about("Gives every kind of item and armour this colour in place of their own.")
            .at("Everything", "").needs("enabled"),
        glint_old: () = () => Opt::button("Minecraft 1.7's colour", "Apply")
            .about("For held, dropped and framed items and shiny potions. The inventory's and armour's stay.")
            .at("Everything", "").needs("enabled"),
        no_armour: bool = false => Opt::switch("No glint on armour").at("Armour", "").needs("enabled"),
        armour: Colour = PURPLE => Opt::colour("Colour").at("Armour", "").needs("enabled").only_without("no_armour"),
    }
}

settings! {
    /// The glint of one kind of item, which has two strokes.
    pub struct Glint {
        apart: bool = false => Opt::switch("A colour for each stroke")
            .about("The glint is two patterns that cross each other."),
        colour: Colour = PURPLE => Opt::colour("Colour").only_without("apart"),
        first: Colour = PURPLE => Opt::colour("First stroke's colour").only_with("apart"),
        second: Colour = PURPLE => Opt::colour("Second stroke's colour").only_with("apart"),
        speed: f32 = 1.0 => Opt::slider("Speed", 0.1, 10.0).step(0.1).unit("x"),
        first_angle: f32 = -50.0 => Opt::slider("First stroke's angle", -180.0, 180.0).step(1.0).unit("°"),
        second_angle: f32 = 10.0 => Opt::slider("Second stroke's angle", -180.0, 180.0).step(1.0).unit("°"),
        scale: f32 = 1.0 => Opt::slider("Pattern size", 0.0, 8.0).step(0.1).unit("x")
            .about("How often the pattern repeats: more is finer."),
    }
}

settings! {
    pub struct Potions {
        shiny: bool = false => Opt::switch("Shiny potions")
            .about("Lights up the slot behind every potion that has an effect, as in 1.7."),
        full_slot: bool = false => Opt::switch("Over the full slot").only_with("shiny"),
        behind_only: bool = false => Opt::switch("Behind the potion only")
            .about("Leaves the glint on the potion itself out.").only_with("shiny"),
        opaque: bool = false => Opt::switch("Opaque")
            .about("Covers the slot instead of lighting it up, so its background doesn't change the colour.")
            .only_with("shiny"),
        by_potion: bool = false => Opt::switch("The potion's own colour")
            .about("Colours the glint of potions by what they do."),
        own: bool = false => Opt::switch("Its own glint")
            .about("Off, shiny potions have the glint of the inventory's items."),
    }
}

fn kind(option: Opt, tab: &'static str) -> Option<Opt> {
    Some(option.at(tab, "").needs("enabled"))
}

joined! {
    pub struct Glinting in GLINT = ("glint", "Enchantment Glint",
        "Your own colours, speed and pattern for the shimmer of enchanted items.",
        Category::Render, "enabled", icon = "sparkles") {
        general: General = General::default() => "", Some;
        held: Glint = Glint::default() => "held_", |o| kind(o, "Held");
        inventory: Glint = Glint::default() => "inventory_", |o| kind(o, "Inventory");
        dropped: Glint = Glint::default() => "dropped_", |o| kind(o, "Dropped");
        framed: Glint = Glint::default() => "framed_", |o| kind(o, "Framed");
        potions: Potions = Potions::default() => "potion_", |o| kind(o, "Potions");
        potion: Glint = Glint::default() => "shiny_", |o| kind(o.fold("Glint"), "Potions").map(|o| o.only_with("potion_own"));
    }
}

/// What the page's button `key` does.
pub(crate) fn press(key: &str) -> bool {
    match key {
        "glint_apply" => GLINT.change(|g| {
            let colour = g.general.everywhere;
            g.general.armour = colour;
            for glint in [
                &mut g.held,
                &mut g.inventory,
                &mut g.dropped,
                &mut g.framed,
                &mut g.potion,
            ] {
                glint.colour = colour;
                glint.apart = false;
            }
        }),
        "glint_old" => GLINT.change(|g| {
            for glint in [&mut g.held, &mut g.dropped, &mut g.framed, &mut g.potion] {
                glint.colour = OLD;
            }
        }),
        _ => return false,
    }
    true
}

/// How long the strokes take to go round once, in milliseconds.
const ROUND: [f64; 2] = [3000.0, 4873.0];

/// How far the strokes of each kind of item are, in rounds. They go on from where they are when
/// the speed changes.
#[derive(Clone, Copy, Default)]
struct Clock {
    last: Option<Instant>,
    rounds: [[f64; 2]; 5],
}
static CLOCK: Mutex<Clock> = Mutex::new(Clock {
    last: None,
    rounds: [[0.0; 2]; 5],
});

impl Clock {
    fn turn(&mut self, speeds: [f32; 5]) {
        let now = Instant::now();
        let passed = self
            .last
            .replace(now)
            .map_or(0.0, |last| now.duration_since(last).as_secs_f64() * 1000.0);
        for (rounds, speed) in self.rounds.iter_mut().zip(speeds) {
            for (at, round) in rounds.iter_mut().zip(ROUND) {
                *at = (*at + passed * f64::from(speed) / round).fract();
            }
        }
    }
}

impl Glint {
    fn strokes(&self, at: [f64; 2]) -> Strokes {
        let texel = |c: &Colour| {
            let [_, r, g, b] = c.now().to_be_bytes();
            u32::from_le_bytes([r, g, b, 0xFF])
        };
        let turn = |angle: f32, offset: f64| {
            let (sin, cos) = angle.to_radians().sin_cos();
            [cos * self.scale, sin * self.scale, offset as f32]
        };
        Strokes {
            colours: if self.apart {
                [texel(&self.first), texel(&self.second)]
            } else {
                [texel(&self.colour); 2]
            },
            turns: [
                turn(self.first_angle, at[0]),
                turn(self.second_angle, -at[1]),
            ],
        }
    }
}

/// The glint 1.7 and 1.8 had, for Old Animations.
fn old() -> Option<Glints> {
    use crate::old::{ArmorGlint, ItemGlint};
    let set = crate::old::on()?;
    let world = match set.item_glint {
        ItemGlint::V1_7 => OLD,
        ItemGlint::V1_8 => PURPLE,
        _ => return None,
    };
    let at = {
        let mut clock = CLOCK.lock().unwrap_or_else(|e| e.into_inner());
        clock.turn([1.0; 5]);
        clock.rounds[0]
    };
    let strokes = |colour| {
        Glint {
            colour,
            ..Glint::default()
        }
        .strokes(at)
    };
    let gui = strokes(PURPLE);
    Some(Glints {
        world: [strokes(world); 3],
        inventory: gui,
        potion: gui,
        armour: if set.armor_glint == ArmorGlint::V1_8 {
            u32::from_le_bytes([0x80, 0x40, 0xCC, 0xFF])
        } else {
            0
        },
    })
}

/// The settings as the renderer has them.
pub(crate) fn dress(look: &mut Look) {
    let g = GLINT.get();
    if !g.general.enabled {
        look.glints = old();
        return;
    }
    let rounds = {
        let mut clock = CLOCK.lock().unwrap_or_else(|e| e.into_inner());
        clock.turn([&g.held, &g.dropped, &g.framed, &g.inventory, &g.potion].map(|k| k.speed));
        clock.rounds
    };
    let [_, r, gr, b] = g.general.armour.now().to_be_bytes();
    look.glints = Some(Glints {
        world: [
            g.held.strokes(rounds[0]),
            g.dropped.strokes(rounds[1]),
            g.framed.strokes(rounds[2]),
        ],
        inventory: g.inventory.strokes(rounds[3]),
        potion: if g.potions.own {
            g.potion.strokes(rounds[4])
        } else {
            g.inventory.strokes(rounds[3])
        },
        armour: if g.general.no_armour {
            0xFF00_0000
        } else {
            u32::from_le_bytes([r, gr, b, 0xFF])
        },
    });
}

/// How a potion with an effect is drawn in a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shiny {
    /// The slot behind it lights up.
    pub behind: bool,
    /// Beyond the item, over all of the slot.
    pub full_slot: bool,
    pub opaque: bool,
    /// The potion itself has the glint.
    pub over: bool,
    /// The glint takes the potion's colour.
    pub by_potion: bool,
}

/// How potions with an effect are drawn, or `None` when they are like any item.
pub fn shiny() -> Option<Shiny> {
    let g = GLINT.get();
    let p = &g.potions;
    (g.general.enabled && (p.shiny || p.by_potion)).then_some(Shiny {
        behind: p.shiny,
        full_slot: p.full_slot,
        opaque: p.opaque,
        over: p.shiny && !p.behind_only,
        by_potion: p.by_potion,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strokes_turn_grow_and_have_their_colours() {
        let glint = Glint {
            apart: true,
            second: Colour::new(0xFF11_2233),
            first_angle: 90.0,
            scale: 2.0,
            ..Glint::default()
        };
        let strokes = glint.strokes([0.25, 0.5]);
        assert_eq!(strokes.colours[0].to_le_bytes(), [0x80, 0x40, 0xCC, 0xFF]);
        assert_eq!(strokes.colours[1].to_le_bytes(), [0x11, 0x22, 0x33, 0xFF]);
        let [u, v] = strokes.uv(0, [1.0, 0.0]);
        assert!((u - 0.25).abs() < 1e-5 && (v - 2.0).abs() < 1e-5, "{u} {v}");
        let [u, _] = strokes.uv(1, [0.0, 0.0]);
        assert_eq!(u, -0.5);
    }

    #[test]
    fn the_strokes_go_on_from_where_they_are() {
        let mut clock = Clock::default();
        clock.turn([1.0; 5]);
        assert_eq!(clock.rounds, [[0.0; 2]; 5]);
        clock.last = clock
            .last
            .map(|at| at - std::time::Duration::from_millis(1500));
        clock.turn([1.0, 2.0, 1.0, 1.0, 1.0]);
        assert!(
            (clock.rounds[0][0] - 0.5).abs() < 0.05,
            "{:?}",
            clock.rounds
        );
        assert!(clock.rounds[1][0] < 0.1 || clock.rounds[1][0] > 0.9);
    }
}
