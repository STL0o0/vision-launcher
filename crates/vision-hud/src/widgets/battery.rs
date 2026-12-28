//! The computer's battery.
use crate::{
    Facts, Paper,
    canvas::{Align, fade},
    facts::Battery,
    kind::{Content, Group, Kind, Pen, Set, Widget},
    rows,
};
use vision_config::Opt;

pub static BATTERY: Kind = Kind::new(
    ("battery", "Battery", Group::Info, "lightning-01"),
    "How full your laptop's battery is.",
    || {
        rows![
            "percent": Opt::switch("Show the percentage") => true,
            "left": Opt::switch("Show the time left").about("While nothing charges it.") => false,
            "hide": Opt::switch("Hide while charging") => false,
            "low": Opt::slider("Low at", 5.0, 50.0).step(5.0).unit("%") => 20.0,
            "charging_colour": Opt::colour("Charging").at("General", "Colours") => 0xFF34_C759,
            "saver_colour": Opt::colour("Battery saver").at("General", "Colours") => 0xFFFF_CC00,
            "low_colour": Opt::colour("Low").at("General", "Colours") => 0xFFFF_453A,
        ]
    },
    || Box::new(Cell),
)
.tags(&["laptop", "power", "charge"]);

const CELL: (f32, f32) = (24.0, 11.0);
const GAP: f32 = 3.0;

struct Cell;

fn label(set: Set, battery: Battery) -> String {
    let mut out = Vec::new();
    if set.on("percent") {
        out.push(format!("{}%", battery.percent.min(100)));
    }
    if set.on("left")
        && !battery.charging
        && let Some(left) = battery.left
    {
        let (h, m) = (left / 3600, left / 60 % 60);
        out.push(if h > 0 {
            format!("{h}h {m}m")
        } else {
            format!("{m}m")
        });
    }
    out.join(" ")
}

impl Widget for Cell {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        let Some(battery) = facts.battery else {
            return Content::Nothing;
        };
        if battery.charging && set.on("hide") && !facts.editing {
            return Content::Nothing;
        }
        let label = label(set, battery);
        let wide = if label.is_empty() {
            0.0
        } else {
            GAP + pen.width(&label)
        };
        Content::Own(CELL.0 + wide, CELL.1.max(pen.line()))
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (_, h): (f32, f32)) {
        let Some(battery) = facts.battery else {
            return;
        };
        let ink = paper.look.ink;
        let percent = f32::from(battery.percent.min(100));
        let fill = if battery.charging {
            set.ink("charging_colour")
        } else if percent <= set.num("low") {
            set.ink("low_colour")
        } else if battery.saver {
            set.ink("saver_colour")
        } else {
            ink
        };
        let top = (h - CELL.1) / 2.0;
        let faint = fade(ink, 0.5);
        let canvas = &mut paper.canvas;
        canvas.outline([0.0, top, 22.0, CELL.1], 2.5, 1.0, faint);
        canvas.rect([22.5, top + 3.0, 1.5, 5.0], 0.75, faint);
        if percent > 0.0 {
            let wide = (18.0 * percent / 100.0).max(1.5);
            canvas.rect([2.0, top + 2.0, wide, 7.0], 1.0, fill);
        }
        if battery.charging {
            // The bolt, with room round it so that it shows on the fill.
            let bolt = [
                (0.62, 0.0),
                (0.0, 0.58),
                (0.45, 0.58),
                (0.36, 1.0),
                (1.0, 0.40),
                (0.55, 0.40),
            ];
            let points = bolt.map(|(x, y)| (8.5 + x * 5.0, top + 2.0 + y * 7.0));
            canvas.path(&points, true, 1.6, 0xC000_0000);
            canvas.shape((11.0, top + 5.5), &points, ink);
        }
        let label = label(set, battery);
        let at = (CELL.0 + GAP, h / 2.0 - paper.look.middle());
        paper.text(&label, at, Align::Left, ink);
    }
}
