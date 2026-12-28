//! Clocks: the player's, the world's and how long they have played.
use crate::{
    Facts, Paper,
    canvas::Align,
    kind::{Content, Group, Kind, Pen, Plain, Set, Widget},
    rows,
};
use std::f32::consts::{FRAC_PI_2, TAU};
use vision_config::Opt;

pub static DIGITAL: Kind = Kind::new(
    ("digital_clock", "Digital Clock", Group::Info, "sun"),
    "The time where you are.",
    || {
        rows![
            "full": Opt::switch("24-hour clock") => true,
            "seconds": Opt::switch("Show seconds") => true,
        ]
    },
    || {
        Box::new(Plain(|set, facts| {
            let (h, m, s, _) = facts.wall();
            let (h, end) = if set.on("full") {
                (h, "")
            } else {
                ((h + 11) % 12 + 1, if h < 12 { " AM" } else { " PM" })
            };
            let seconds = if set.on("seconds") {
                format!(":{s:02}")
            } else {
                String::new()
            };
            Content::value(format!("{h:02}:{m:02}{seconds}{end}"))
        }))
    },
)
.affix("Clock: ", "")
.tags(&["time", "real time"]);

pub static GAME_TIME: Kind = Kind::new(
    ("game_time", "In-Game Time", Group::Info, "moon"),
    "The time of day in the world.",
    || rows!["half": Opt::switch("12-hour clock") => false],
    || {
        Box::new(Plain(|set, facts| {
            let minutes = (facts.clock + 6000).rem_euclid(24_000) * 60 / 1000;
            let (h, m) = (minutes / 60, minutes % 60);
            Content::value(if set.on("half") {
                let end = if h < 12 { "AM" } else { "PM" };
                format!("{:02}:{m:02} {end}", (h + 11) % 12 + 1)
            } else {
                format!("{h:02}:{m:02}")
            })
        }))
    },
)
.affix("In-Game Time: ", "")
.tags(&["world time", "clock"]);

pub static PLAY_TIME: Kind = Kind::new(
    ("play_time", "Play Time", Group::Info, "refresh"),
    "How long you have been playing.",
    || rows!["seconds": Opt::switch("Show seconds") => true],
    || {
        Box::new(Plain(|set, facts| {
            let played = if facts.example {
                5025
            } else {
                facts.now as u64
            };
            let (h, m, s) = (played / 3600, played / 60 % 60, played % 60);
            Content::value(if set.on("seconds") {
                format!("{h:02}:{m:02}:{s:02}")
            } else {
                format!("{h:02}:{m:02}")
            })
        }))
    },
)
.affix("Time Played: ", "")
.tags(&["session"]);

pub static ANALOGUE: Kind = Kind::new(
    ("clock", "Clock", Group::Info, "sun"),
    "A clock with hands.",
    || rows![
        "hand": Opt::slider("Hand width", 1.0, 10.0).step(1.0).unit(" px") => 2.0,
        "ticking": Opt::switch("Tick once a second") => false,
        "details": Opt::multi("Face", &[("fives", "5-minute marks"), ("minutes", "Minute marks"), ("numbers", "Numbers")]) => &["fives"][..],
        "hour_colour": Opt::colour("Hour hand").at("General", "Colours") => 0xFF78_B4FF,
        "minute_colour": Opt::colour("Minute hand").at("General", "Colours") => 0xFFFF_FFFF,
        "second_colour": Opt::colour("Second hand").at("General", "Colours") => 0xFFAA_AAAA,
    ],
    || Box::new(Analogue),
)
.sized((64.0, 64.0), (16.0, 16.0))
.tags(&["time", "analog"]);

struct Analogue;

/// How far the edge of the face is along a direction: a box with rounded corners.
fn edge((hw, hh): (f32, f32), corner: f32, (dx, dy): (f32, f32)) -> f32 {
    let along = |half: f32, d: f32| {
        if d.abs() < 1e-5 {
            f32::MAX
        } else {
            half / d.abs()
        }
    };
    let straight = along(hw, dx).min(along(hh, dy));
    if dx.abs() * straight <= hw - corner || dy.abs() * straight <= hh - corner {
        return straight;
    }
    let (cx, cy) = (dx.signum() * (hw - corner), dy.signum() * (hh - corner));
    let b = dx * cx + dy * cy;
    let inside = b * b - (cx * cx + cy * cy - corner * corner);
    if inside < 0.0 {
        straight
    } else {
        b + inside.sqrt()
    }
}

impl Widget for Analogue {
    fn content(&mut self, _: Set, _: &Facts, pen: &Pen) -> Content {
        let (w, h) = pen.look.fixed.unwrap_or((64.0, 64.0));
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let (cx, cy, radius) = (w / 2.0, h / 2.0, w.min(h) / 2.0);
        let corner = match paper.look.back {
            Some(_) => paper.look.radius.clamp(0.0, radius),
            None => radius,
        };
        let to = |turn: f32, long: f32| {
            let (sin, cos) = (turn * TAU - FRAC_PI_2).sin_cos();
            (cx + long * cos, cy + long * sin)
        };
        let out = |turn: f32| {
            let (sin, cos) = (turn * TAU - FRAC_PI_2).sin_cos();
            edge((w / 2.0, h / 2.0), corner, (cos, sin))
        };
        let (hand, ink) = (set.num("hand"), paper.look.ink);
        let (fives, minutes) = (set.has("details", "fives"), set.has("details", "minutes"));
        for i in 0..60 {
            let five = i % 5 == 0;
            if if five { !fives } else { !minutes } {
                continue;
            }
            let (long, wide) = match (i % 15 == 0, five) {
                (true, _) => (0.15, 0.7),
                (_, true) => (0.09, 0.4),
                _ => (0.05, 0.25),
            };
            let turn = i as f32 / 60.0;
            let outer = out(turn) - radius * 0.03;
            let ends = (to(turn, outer - radius * long), to(turn, outer));
            paper.canvas.stroke(ends.0, ends.1, hand * wide, ink);
        }
        if set.has("details", "numbers") {
            let inset = radius * if fives || minutes { 0.32 } else { 0.2 };
            // A fifth of the face high, whatever the text size is.
            let by = radius * 0.2 / 8.0 / paper.look.text_scale;
            for hour in 1..=12 {
                let turn = hour as f32 / 12.0;
                let (x, y) = to(turn, (out(turn) - inset).max(0.0));
                let y = y - paper.look.middle() * by;
                paper.text_by(&hour.to_string(), (x, y), Align::Centre, by, ink);
            }
        }
        let (h, m, s, ms) = facts.wall();
        let part = if set.on("ticking") {
            0.0
        } else {
            ms as f32 / 1000.0
        };
        let seconds = s as f32 + part;
        let minutes = m as f32 + seconds / 60.0;
        let hours = (h % 12) as f32 + minutes / 60.0;
        for (turn, long, wide, key) in [
            (seconds / 60.0, 0.9, 0.6, "second_colour"),
            (minutes / 60.0, 0.75, 0.9, "minute_colour"),
            (hours / 12.0, 0.4, 1.0, "hour_colour"),
        ] {
            let tip = to(turn, radius * long);
            paper
                .canvas
                .stroke((cx, cy), tip, hand * wide, set.ink(key));
        }
        let ink = set.ink("hour_colour");
        paper.canvas.circle((cx, cy), hand * 0.6, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_face_ends_at_its_edge() {
        let half = (30.0, 20.0);
        assert_eq!(edge(half, 0.0, (1.0, 0.0)), 30.0);
        assert_eq!(edge(half, 0.0, (0.0, -1.0)), 20.0);
        let slant = std::f32::consts::FRAC_1_SQRT_2;
        assert!((edge((20.0, 20.0), 20.0, (slant, slant)) - 20.0).abs() < 1e-3);
        assert!((edge((20.0, 20.0), 0.0, (slant, slant)) - 28.284).abs() < 1e-2);
    }
}
