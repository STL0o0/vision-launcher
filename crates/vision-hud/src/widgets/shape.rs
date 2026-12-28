//! Shapes to build a layout with, and the player's head.
use crate::{
    Facts, Paper,
    kind::{Content, Group, Kind, Pen, Set, Widget},
    rows,
};
use vision_config::Opt;

pub static SHAPE: Kind = Kind::new(
    ("shape", "Shape", Group::Info, "maximise"),
    "A rectangle, ellipse, triangle, polygon, star or ring.",
    || rows![
        "shape": Opt::dropdown("Shape", &[("rectangle", "Rectangle"), ("ellipse", "Ellipse"), ("triangle", "Triangle"), ("polygon", "Polygon"), ("star", "Star"), ("ring", "Ring")]) => "rectangle",
        "colour": Opt::colour("Colour") => 0xFFFF_FFFF,
        "corner": Opt::slider("Corner radius", 0.0, 32.0).step(1.0).unit(" px").only_if("shape", &["rectangle"]) => 0.0,
        "sides": Opt::slider("Sides", 3.0, 12.0).step(1.0).only_if("shape", &["polygon"]) => 6.0,
        "points": Opt::slider("Points", 3.0, 12.0).step(1.0).only_if("shape", &["star"]) => 5.0,
        "inner": Opt::slider("Inner points", 5.0, 95.0).step(5.0).unit("%").about("How far out the star's inner points are.").only_if("shape", &["star"]) => 45.0,
        "thick": Opt::slider("Thickness", 5.0, 100.0).step(5.0).unit("%").only_if("shape", &["ring"]) => 20.0,
        "start": Opt::slider("Starts at", 0.0, 359.0).step(1.0).unit("°").only_if("shape", &["ring"]) => 0.0,
        "sweep": Opt::slider("Goes round", 1.0, 360.0).step(1.0).unit("°").only_if("shape", &["ring"]) => 360.0,
        "turn": Opt::slider("Turned by", 0.0, 359.0).step(1.0).unit("°").only_if("shape", &["rectangle", "ellipse", "triangle", "polygon", "star"]) => 0.0,
        "edge": Opt::switch("Outline").only_if("shape", &["rectangle", "ellipse", "triangle", "polygon", "star"]) => false,
        "edge_colour": Opt::colour("Outline colour").only_with("edge") => 0xFF00_0000,
        "edge_width": Opt::slider("Outline width", 0.5, 8.0).step(0.5).unit(" px").only_with("edge") => 1.0,
    ],
    || Box::new(Shape),
)
.sized((48.0, 48.0), (2.0, 2.0))
.bare()
.tags(&["rectangle", "circle", "star", "ring", "decoration"]);

struct Shape;

/// The corners of a shape in a box with its middle at 0, 0.
fn outline(set: Set, (rx, ry): (f32, f32)) -> Vec<(f32, f32)> {
    let around = |count: usize, reach: &dyn Fn(usize) -> f32| -> Vec<(f32, f32)> {
        let at = |i: usize| {
            let (sin, cos) = (i as f32 / count as f32 * std::f32::consts::TAU).sin_cos();
            (rx * reach(i) * sin, -ry * reach(i) * cos)
        };
        (0..count).map(at).collect()
    };
    match set.text("shape") {
        "ellipse" => around(72, &|_| 1.0),
        "triangle" => around(3, &|_| 1.0),
        "polygon" => around(set.count("sides").max(3), &|_| 1.0),
        "star" => {
            let inner = set.num("inner") / 100.0;
            let reach = |i: usize| if i.is_multiple_of(2) { 1.0 } else { inner };
            around(set.count("points").max(3) * 2, &reach)
        }
        _ => {
            let r = set.num("corner").min(rx).min(ry);
            if r < 0.5 {
                return vec![(-rx, -ry), (rx, -ry), (rx, ry), (-rx, ry)];
            }
            let corners = [
                (rx - r, r - ry),
                (rx - r, ry - r),
                (r - rx, ry - r),
                (r - rx, r - ry),
            ];
            let mut points = Vec::with_capacity(36);
            for (i, (cx, cy)) in corners.into_iter().enumerate() {
                for step in 0..9 {
                    let turn = (i as f32 + step as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
                    points.push((cx + r * turn.sin(), cy - r * turn.cos()));
                }
            }
            points
        }
    }
}

impl Widget for Shape {
    fn content(&mut self, _: Set, _: &Facts, pen: &Pen) -> Content {
        let (w, h) = pen.look.fixed.unwrap_or((48.0, 48.0));
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, _: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let (ink, middle) = (set.ink("colour"), (w / 2.0, h / 2.0));
        let canvas = &mut paper.canvas;
        if set.is("shape", "ring") {
            let radius = w.min(h) / 2.0;
            let thick = (radius * set.num("thick") / 100.0).clamp(0.5, radius);
            let turn = (set.num("start"), set.num("sweep"));
            return canvas.arc(middle, middle, turn, thick, ink);
        }
        let edge = if set.on("edge") {
            set.num("edge_width")
        } else {
            0.0
        };
        let half = (((w - edge) / 2.0).max(0.1), ((h - edge) / 2.0).max(0.1));
        let turn = set.num("turn");
        if set.is("shape", "rectangle") && turn == 0.0 {
            let rect = [edge / 2.0, edge / 2.0, half.0 * 2.0, half.1 * 2.0];
            canvas.rect(rect, set.num("corner"), ink);
            if edge > 0.0 {
                let radius = set.num("corner") + edge / 2.0;
                canvas.outline([0.0, 0.0, w, h], radius, edge, set.ink("edge_colour"));
            }
            return;
        }
        let (sin, cos) = turn.to_radians().sin_cos();
        let points: Vec<_> = outline(set, half)
            .into_iter()
            .map(|(x, y)| (middle.0 + x * cos - y * sin, middle.1 + x * sin + y * cos))
            .collect();
        canvas.shape(middle, &points, ink);
        if edge > 0.0 {
            canvas.path(&points, true, edge, set.ink("edge_colour"));
        }
    }
}

pub static HEAD: Kind = Kind::new(
    ("player_head", "Player Head", Group::Player, "group"),
    "Your own face.",
    || rows![
        "style": Opt::dropdown("Style", &[("face", "Face only"), ("flat", "With the hat"), ("raised", "With the hat raised")]) => "flat",
    ],
    || Box::new(Head),
)
.sized((16.0, 16.0), (8.0, 8.0))
.bare()
.tags(&["skin", "face"]);

struct Head;

impl Widget for Head {
    fn content(&mut self, _: Set, facts: &Facts, pen: &Pen) -> Content {
        if facts.skin.is_none() && !facts.example {
            return Content::Nothing;
        }
        let (w, h) = pen.look.fixed.unwrap_or((16.0, 16.0));
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let raised = set.is("style", "raised");
        let whole = w.min(h);
        let side = if raised { whole * 8.0 / 9.0 } else { whole };
        let square = |side: f32| [(w - side) / 2.0, (h - side) / 2.0, side, side];
        let canvas = &mut paper.canvas;
        let Some(skin) = &facts.skin else {
            return canvas.rect(square(side), 0.0, 0xFF7A_5C48);
        };
        // Texels of a skin 64 wide.
        let part = |u: f32| [u / 64.0, 8.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0];
        canvas.picture(skin, part(8.0), square(side), !0);
        if !set.is("style", "face") {
            canvas.picture(skin, part(40.0), square(whole), !0);
        }
    }
}
