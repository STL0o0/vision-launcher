//! The HUD that says a recording runs.
use std::{
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    time::{SystemTime, UNIX_EPOCH},
};
use vision_config::{Colour, Opt};
use vision_hud::{
    Content, Facts, Kind, Paper, Pen, Set, Widget,
    canvas::{Align, fade},
    kind::Group,
    rows,
};

/// A take runs and isn't paused.
static RUNS: AtomicBool = AtomicBool::new(false);

pub fn show(runs: bool) {
    RUNS.store(runs, Relaxed);
}

const BLINK_MS: u128 = 500;

/// "● Recording".
pub static RECORDING: Kind = Kind::new(
    ("recording", "Recording", Group::Info, "camera"),
    "A dot and a word while Replay records.",
    || {
        let dot = |opt: Opt| opt.at("General", "Dot").needs("dot");
        rows![
            "text": Opt::text("Text") => "Recording",
            "dot": Opt::switch("Show dot").at("General", "Dot") => true,
            "dot_size": dot(Opt::slider("Dot size", 2.0, 24.0).step(1.0)) => 7.0,
            "dot_radius": dot(Opt::slider("Corner radius", 0.0, 12.0).step(0.5)) => 3.5,
            "dot_colour": dot(Opt::colour("Dot color")) => Colour::new(0xFFFF_5555),
            "blink": dot(Opt::switch("Blink")) => false,
            "glow": dot(Opt::slider("Glow", 0.0, 12.0).step(0.5)) => 0.0,
            "pixelated": dot(Opt::switch("Pixelated")) => false,
            "gap": dot(Opt::slider("Gap", 0.0, 12.0).step(0.5)) => 3.0,
        ]
    },
    || Box::new(Recording),
)
.tags(&["replay", "clip", "video", "film"]);

/// How far each row of a dot made of pixels is in from its sides.
fn pixel_insets(size: f32, radius: f32) -> Vec<u32> {
    let cells = size as u32;
    let end = cells as f32 - radius;
    let inset = |row: u32| {
        let y = row as f32 + 0.5;
        let dy = (radius - y).max(y - end).max(0.0);
        let half = (radius * radius - dy * dy).max(0.0).sqrt();
        ((radius - 0.5 - half).ceil().max(0.0) as u32).min(cells / 2)
    };
    (0..cells).map(inset).collect()
}

struct Recording;

/// The dot's side, when there is one, and what is between it and the text.
fn sizes(set: Set) -> (f32, f32) {
    let size = if set.on("dot") {
        set.num("dot_size")
    } else {
        0.0
    };
    let both = size > 0.0 && !set.text("text").is_empty();
    (size, if both { set.num("gap") } else { 0.0 })
}

impl Widget for Recording {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        let (size, gap) = sizes(set);
        let text = set.text("text");
        if !(facts.example || RUNS.load(Relaxed)) || size <= 0.0 && text.is_empty() {
            return Content::Nothing;
        }
        let line = if text.is_empty() { 0.0 } else { pen.line() };
        Content::Own(size + gap + pen.width(text), size.max(line))
    }

    fn draw(&mut self, set: Set, _: &Facts, paper: &mut Paper, (_, height): (f32, f32)) {
        let (size, gap) = sizes(set);
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |t| t.as_millis());
        if size > 0.0 && !(set.on("blink") && ms / BLINK_MS % 2 == 1) {
            let ink = set.ink("dot_colour");
            let radius = set.num("dot_radius").min(size / 2.0);
            let top = (height - size) / 2.0;
            let glow = set.num("glow");
            if glow > 0.0 {
                let middle = (size / 2.0, top + size / 2.0);
                paper.canvas.glow(middle, size / 2.0 + glow, fade(ink, 0.6));
            }
            if set.on("pixelated") {
                for (row, inset) in pixel_insets(size, radius).into_iter().enumerate() {
                    let x = inset as f32;
                    let at = [x, top + row as f32, size - x * 2.0, 1.0];
                    paper.canvas.rect(at, 0.0, ink);
                }
            } else {
                paper.canvas.rect([0.0, top, size, size], radius, ink);
            }
        }
        let look = paper.look;
        let text = look.cased(set.text("text"));
        let at = (size + gap, (height - look.line()) / 2.0 + look.middle());
        if let Some((ink, (dx, dy), _)) = look.shadow {
            let under = (at.0 + dx, at.1 + dy);
            (paper.canvas).text(&text, under, look.cut(), Align::Left, ink);
        }
        (paper.canvas).text(&text, at, look.cut(), Align::Left, look.ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pixel_dot_follows_its_corner_radius() {
        assert_eq!(pixel_insets(7.0, 3.5), [2, 1, 0, 0, 0, 1, 2]);
        assert_eq!(pixel_insets(6.0, 2.0), [1, 0, 0, 0, 0, 1]);
        assert_eq!(pixel_insets(4.0, 0.0), [0; 4]);
    }
}
