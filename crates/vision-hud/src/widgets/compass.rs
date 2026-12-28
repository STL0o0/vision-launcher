//! Which way the player looks.
use crate::{
    Facts, Paper,
    canvas::{Align, fade},
    kind::{Content, Group, Kind, Pen, Plain, Set, Widget},
    rows,
};
use vision_config::Opt;

/// Between -180 and 180.
pub(super) fn wrapped(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// Degrees clockwise from north.
fn bearing(yaw: f32) -> f32 {
    (yaw + 180.0).rem_euclid(360.0)
}

/// Whether X and Z grow (1) or shrink (-1) straight ahead.
pub(super) fn lean(yaw: f32) -> (i8, i8) {
    let yaw = wrapped(yaw);
    let sign = |v: f32| if v.abs() < 1e-4 { 0 } else { v.signum() as i8 };
    let (sin, cos) = yaw.to_radians().sin_cos();
    (sign(-sin), sign(cos))
}

const WAYS: [(&str, &str, &str); 8] = [
    ("North", "N", "-Z"),
    ("North East", "NE", "+X -Z"),
    ("East", "E", "+X"),
    ("South East", "SE", "+X +Z"),
    ("South", "S", "+Z"),
    ("South West", "SW", "-X +Z"),
    ("West", "W", "-X"),
    ("North West", "NW", "-X -Z"),
];

/// The nearest of [`WAYS`]; the four main ones reach 15 degrees either side.
fn way(yaw: f32, between: bool) -> usize {
    let bearing = bearing(yaw);
    let main = (bearing / 90.0).round();
    if !between || (bearing - main * 90.0).abs() <= 15.0 {
        return main as usize % 4 * 2;
    }
    (bearing / 90.0) as usize % 4 * 2 + 1
}

pub static FACING: Kind = Kind::new(
    ("facing", "Facing", Group::Info, "hud"),
    "The direction you look in, in words.",
    || rows![
        "word": Opt::switch("Show the direction").about("Such as North.") => true,
        "style": Opt::dropdown("Written", &[("full", "In full"), ("short", "Short")]).needs("word") => "full",
        "between": Opt::switch("Show the ones between").about("North East, South East, South West and North West.") => true,
        "bearing": Opt::switch("Show the bearing").about("The exact direction in degrees.") => false,
        "axis": Opt::switch("Show the axis").about("The one you go along, such as +X.") => false,
    ],
    || Box::new(Plain(facing)),
)
.affix("Facing: ", "")
.tags(&["direction", "cardinal"]);

fn facing(set: Set, facts: &Facts) -> Content {
    let (full, short, axis) = WAYS[way(facts.yaw, set.on("between"))];
    let degrees = bearing(facts.yaw).round() as i32 % 360;
    let axis = if set.on("axis") {
        format!(" {axis}")
    } else {
        String::new()
    };
    if !set.on("word") {
        return Content::value(format!("{degrees}°{axis}"));
    }
    let word = if set.is("style", "short") {
        short
    } else {
        full
    };
    let bearing = if set.on("bearing") {
        format!(" ({degrees}°)")
    } else {
        String::new()
    };
    Content::value(format!("{word}{axis}{bearing}"))
}

pub static COMPASS: Kind = Kind::new(
    ("direction", "Direction", Group::Player, "hud"),
    "A compass strip that turns with you.",
    || rows![
        "span": Opt::slider("Degrees in view", 45.0, 270.0).step(5.0).unit("°").about("Fewer make it turn faster.") => 120.0,
        "between": Opt::switch("Show NE, SE, SW and NW") => true,
        "ticks": Opt::switch("Show ticks") => true,
        "heading": Opt::switch("Show the bearing").about("The exact direction in degrees, over the strip.") => false,
        "fade": Opt::switch("Fade at the edges") => true,
        "marker": Opt::colour("Marker colour").at("General", "Colours") => 0xFFFF_5555,
        "tick_colour": Opt::colour("Tick colour").at("General", "Colours") => 0xFFAA_AAAA,
    ],
    || Box::new(Compass),
)
.sized((140.0, 24.0), (32.0, 12.0))
.tags(&["compass", "cardinal"]);

struct Compass;

impl Widget for Compass {
    fn content(&mut self, _: Set, _: &Facts, pen: &Pen) -> Content {
        let (w, h) = pen.look.fixed.unwrap_or((140.0, 24.0));
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let facing = bearing(facts.yaw);
        let ink = paper.look.ink;
        let (line, middle) = (paper.look.line(), paper.look.middle());
        let top = if set.on("heading") { line * 1.2 } else { 0.0 };
        if top > 0.0 {
            let text = format!("{}°", facing.round() as i32 % 360);
            paper.text(&text, (w / 2.0, top / 2.0 - middle), Align::Centre, ink);
        }
        let ticks = if set.on("ticks") {
            (h - top) * 0.3
        } else {
            0.0
        };
        let (half, by) = (set.num("span") / 2.0, w / set.num("span"));
        // Fades over the outer part of the strip.
        let faded = |ink: u32, away: f32| {
            let away = away.abs() / half;
            if set.on("fade") && away > 0.55 {
                fade(ink, 1.0 - (away - 0.55) / 0.45)
            } else {
                ink
            }
        };
        let hair = (1.0 / paper.canvas.place.scale / paper.canvas.place.gui).max(0.5);
        if ticks > 0.0 {
            let ink = set.ink("tick_colour");
            for degrees in (0..360).step_by(15) {
                let away = wrapped(degrees as f32 - facing);
                if away.abs() <= half {
                    let long = if degrees % 45 == 0 {
                        ticks
                    } else {
                        ticks / 2.0
                    };
                    let x = w / 2.0 + away * by - hair / 2.0;
                    let rect = [x, h - long, hair, long];
                    paper.canvas.rect(rect, 0.0, faded(ink, away));
                }
            }
        }
        let row = top + (h - top - ticks) / 2.0 - middle;
        for (i, (_, short, _)) in WAYS.iter().enumerate() {
            let away = wrapped(i as f32 * 45.0 - facing);
            if away.abs() > half || i % 2 == 1 && !set.on("between") {
                continue;
            }
            let at = (w / 2.0 + away * by, row);
            // Never over the end of the strip.
            let room = paper.canvas.width(short, paper.look.cut()) / 2.0;
            if at.0 - room >= -1.0 && at.0 + room <= w + 1.0 {
                paper.text(short, at, Align::Centre, faded(ink, away));
            }
        }
        let rect = [w / 2.0 - hair / 2.0, top, hair, h - top];
        paper.canvas.rect(rect, 0.0, set.ink("marker"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minecrafts_yaw_is_a_direction() {
        for (yaw, name) in [
            (180.0, "North"),
            (-180.0, "North"),
            (-90.0, "East"),
            (0.0, "South"),
            (90.0, "West"),
            (-135.0, "North East"),
            (45.0, "South West"),
            (374.0, "South"),
            (20.0, "South West"),
        ] {
            assert_eq!(WAYS[way(yaw, true)].0, name, "{yaw}");
        }
        assert_eq!(WAYS[way(-130.0, false)].0, "East");
        assert_eq!(lean(0.0), (0, 1));
        assert_eq!(lean(-90.0), (1, 0));
        assert_eq!(lean(135.0), (-1, -1));
    }
}
