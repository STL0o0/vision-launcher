//! A map of the land around the player. The game paints it (`horizon_client_render::minimap`), as
//! [`look`] tells it to; this puts it on the screen, with the ways round it and the player in it.
use crate::{
    Facts, Paper,
    canvas::{Align, fade},
    kind::{Content, Group, Kind, Pen, Set, Widget},
    rows,
};
use vision_config::Opt;

/// What the game's picture of the map is called.
const PICTURE: &str = "horizon/minimap";
/// How many of its pixels are on a side.
const DOTS: f32 = 128.0;
/// The land of the example, in cells on a side.
const CELLS: usize = 32;

pub static MINIMAP: Kind = Kind::new(
    ("minimap", "Minimap", Group::Info, "globe"),
    "The land around you, seen from above.",
    || rows![
        "shape": Opt::dropdown("Shape", &[("round", "Round"), ("square", "Square")]) => "round",
        "across": Opt::slider("Blocks across", 32.0, 512.0).step(16.0).about("Fewer show the land closer.") => 128.0,
        "turn": Opt::switch("Turn with me").about("Where you look is up. Otherwise north is.") => true,
        "ways": Opt::switch("Show N, E, S and W") => true,
        "place": Opt::switch("Show where I am").about("Your coordinates under the map.") => false,
        "caves": Opt::switch("Show caves").about("The floor around you while you are under ground. Some servers don't allow it.") => false,
        "me": Opt::colour("Your arrow").at("General", "Colours") => 0xFFFF_FFFF,
        "edge": Opt::colour("Edge").at("General", "Colours") => 0xE614_1416,
    ],
    || Box::new(Minimap),
)
.sized((96.0, 96.0), (40.0, 40.0))
.bare()
.tags(&["map", "radar", "world", "coordinates"]);

/// How the map is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapLook {
    pub round: bool,
    pub turns: bool,
    /// Of the world, to a pixel of the picture.
    pub blocks_per_pixel: f32,
    pub caves: bool,
}

/// How the first minimap the player has wants its map; none without one. There is one picture,
/// so a second minimap shows the same.
pub fn look() -> Option<MapLook> {
    if vision_config::refused(MINIMAP.id) {
        return None;
    }
    crate::LAYER.pieces().iter().find_map(|piece| {
        let state = piece.state();
        if piece.kind.id != MINIMAP.id || state.hidden {
            return None;
        }
        let set = Set(&state.values);
        Some(MapLook {
            round: set.is("shape", "round"),
            turns: set.on("turn"),
            blocks_per_pixel: set.num("across").clamp(16.0, 1024.0) / DOTS,
            caves: set.on("caves"),
        })
    })
}

struct Minimap;

/// Where north is from the middle of the map; x goes right and y down.
fn north(turns: bool, yaw: f32) -> (f32, f32) {
    if turns {
        yaw.to_radians().sin_cos()
    } else {
        (0.0, -1.0)
    }
}

/// A made-up land: a lake with a beach, fields and woods.
fn land(x: usize, y: usize) -> u32 {
    let (u, v) = (x as f32 / CELLS as f32, y as f32 / CELLS as f32);
    let wave = (u * 9.0).sin() * 0.05 + (v * 13.0 + 1.0).cos() * 0.04;
    let lake = ((u - 0.27).powi(2) + (v - 0.68).powi(2)).sqrt() + wave;
    let woods = (u * 7.0 + 0.6).sin() * (v * 6.0 + 2.2).cos();
    match (x + y) % 2 {
        _ if lake < 0.17 => 0xFF37_37DC,
        0 if lake < 0.25 => 0xFF40_40FF,
        _ if lake < 0.25 => 0xFF37_37DC,
        _ if lake < 0.3 => 0xFFF7_E9A3,
        0 if woods > 0.35 => 0xFF00_6A00,
        _ if woods > 0.35 => 0xFF00_7C00,
        0 => 0xFF6D_9930,
        _ => 0xFF7F_B238,
    }
}

impl Widget for Minimap {
    fn content(&mut self, _: Set, facts: &Facts, pen: &Pen) -> Content {
        if vision_config::refused(MINIMAP.id) && !facts.example {
            return Content::Nothing;
        }
        let (w, h) = pen.look.fixed.unwrap_or((96.0, 96.0));
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let look = paper.look;
        let words = if set.on("place") { look.line() * 1.3 } else { 0.0 };
        let side = w.min(h - words).max(8.0);
        let (x, y) = ((w - side) / 2.0, (h - words - side) / 2.0);
        let (middle, half) = ((w / 2.0, y + side / 2.0), side / 2.0);
        let (round, turns) = (set.is("shape", "round"), set.on("turn"));
        let whole = [0.0, 0.0, 1.0, 1.0];
        let canvas = &mut paper.canvas;
        if facts.example || !facts.map || !canvas.picture(PICTURE, whole, [x, y, side, side], !0) {
            let dark = 0xC814_1414;
            match round {
                true => canvas.circle(middle, half, dark),
                false => canvas.rect([x, y, side, side], 0.0, dark),
            }
            let cell = side / CELLS as f32;
            for i in (0..CELLS * CELLS).filter(|_| facts.example) {
                let (cx, cy) = (i % CELLS, i / CELLS);
                let off = |c: usize| (c as f32 + 0.5) * 2.0 / CELLS as f32 - 1.0;
                if !round || off(cx).hypot(off(cy)) < 0.98 {
                    let at = [x + cx as f32 * cell, y + cy as f32 * cell, cell, cell];
                    canvas.rect(at, 0.0, land(cx, cy));
                }
            }
        }
        // Over the picture's own edge, two of its pixels.
        let (thick, edge) = ((side * 2.5 / DOTS).max(1.0), set.ink("edge"));
        match round {
            true => canvas.arc(middle, (half, half), (0.0, 360.0), thick, edge),
            false => canvas.outline([x, y, side, side], 0.0, thick, edge),
        }
        // The player: an arrow that points where they look.
        let yaw = if turns { 0.0 } else { facts.yaw + 180.0 };
        let (sin, cos) = yaw.to_radians().sin_cos();
        let size = (side * 0.05).clamp(3.0, 7.0);
        let arrow = |by: f32| {
            [(0.0, -1.3), (0.95, 1.0), (0.0, 0.5), (-0.95, 1.0)].map(|(px, py)| {
                let (px, py) = (px * size * by, py * size * by);
                (middle.0 + px * cos - py * sin, middle.1 + px * sin + py * cos)
            })
        };
        canvas.shape(middle, &arrow(1.35), fade(0xFF00_0000, 0.75));
        canvas.shape(middle, &arrow(1.0), set.ink("me"));
        if set.on("ways") {
            let (nx, ny) = north(turns, facts.yaw);
            let away = half - thick - look.line() * 0.55;
            for (name, (dx, dy)) in
                [("N", (nx, ny)), ("E", (-ny, nx)), ("S", (-nx, -ny)), ("W", (ny, -nx))]
            {
                // On a square one they go along its sides.
                let reach = if round { away } else { away / dx.abs().max(dy.abs()) };
                let at = (middle.0 + dx * reach, middle.1 + dy * reach - look.middle());
                let ink = fade(look.ink, if name == "N" { 1.0 } else { 0.8 });
                // Sand and snow are as light as the letters.
                paper.text(name, (at.0 + 0.6, at.1 + 0.6), Align::Centre, fade(0xFF00_0000, 0.8));
                paper.text(name, at, Align::Centre, ink);
            }
        }
        if words > 0.0 {
            let [px, py, pz] = facts.position.map(|v| v.floor() as i64);
            let at = (w / 2.0, y + side + words * 0.65 - look.middle());
            paper.text(&format!("{px} {py} {pz}"), at, Align::Centre, look.ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_is_ahead_of_who_looks_there() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-4;
        assert!(near(north(true, 180.0), (0.0, -1.0)));
        // Facing south it is behind, facing east it is to the left.
        assert!(near(north(true, 0.0), (0.0, 1.0)));
        assert!(near(north(true, -90.0), (-1.0, 0.0)));
        assert!(near(north(false, 33.0), (0.0, -1.0)));
    }
}
