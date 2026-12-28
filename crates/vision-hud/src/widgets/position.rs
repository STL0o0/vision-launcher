//! Where the player is.
use super::info::{digits, with, written};
use crate::{
    Facts,
    kind::{Content, Group, Kind, Plain, Set},
    rows,
    text::{Line, Run, run},
    widgets::compass::{lean, wrapped},
};
use vision_config::Opt;

pub static POSITION: Kind = Kind::new(
    ("position", "Position", Group::Info, "move"),
    "Your coordinates.",
    || {
        with(
            rows![
                "across": Opt::radio("Direction", &[("down", "Below each other"), ("across", "In one line")]) => "down",
                "dimension": Opt::radio("Coordinates of", &[("overworld", "The Overworld"), ("nether", "The Nether"), ("current", "Where you are")]).about("The Overworld's coordinates are eight times the Nether's.") => "current",
                "labels": Opt::switch("Show X, Y and Z") => true,
                "facing": Opt::switch("Show which way you face").about("+ or - by the coordinate that grows or shrinks ahead of you.") => false,
                "aligned": Opt::switch("Line the signs up").needs("facing").only_if("across", &["down"]) => true,
                "x": Opt::checkbox("X").at("General", "Values") => true,
                "y": Opt::checkbox("Y").at("General", "Values") => true,
                "z": Opt::checkbox("Z").at("General", "Values") => true,
                "yaw": Opt::checkbox("Yaw").at("General", "Values") => false,
                "pitch": Opt::checkbox("Pitch").at("General", "Values") => false,
                "coloured": Opt::switch("A colour for each label").at("General", "Colours").needs("labels") => false,
                "x_colour": Opt::colour("X").at("General", "Colours").only_with("coloured") => 0xFFFF_5555,
                "y_colour": Opt::colour("Y").at("General", "Colours").only_with("coloured") => 0xFF55_FF55,
                "z_colour": Opt::colour("Z").at("General", "Colours").only_with("coloured") => 0xFF55_55FF,
                "yaw_colour": Opt::colour("Yaw").at("General", "Colours").only_with("coloured") => 0xFFFF_FFFF,
                "pitch_colour": Opt::colour("Pitch").at("General", "Colours").only_with("coloured") => 0xFFFF_FFFF,
            ],
            digits(2.0),
        )
    },
    || Box::new(Plain(position)),
)
.affix("", "")
.tags(&["coords", "coordinates", "xyz", "location"]);

fn position(set: Set, facts: &Facts) -> Content {
    // A stream would show where the player lives while they style it.
    let made_up;
    let facts = if facts.editing && !facts.example {
        made_up = facts.example();
        &made_up
    } else {
        facts
    };
    let by = match (set.text("dimension"), facts.dimension.as_str()) {
        ("overworld", "minecraft:the_nether") => 8.0,
        ("nether", "minecraft:overworld") => 0.125,
        _ => 1.0,
    };
    let [x, y, z] = facts.position;
    let (east, south) = lean(facts.yaw);
    let values = [
        ("x", "X", x * by, east),
        ("y", "Y", y, 0),
        ("z", "Z", z * by, south),
        ("yaw", "Yaw", f64::from(wrapped(facts.yaw)), 0),
        ("pitch", "Pitch", f64::from(facts.pitch), 0),
    ];
    let mut entries: Vec<Vec<Line>> = Vec::new();
    for (key, label, value, sign) in values {
        if !set.on(key) {
            continue;
        }
        let mut cell = Vec::new();
        if set.on("labels") {
            let colour = set
                .on("coloured")
                .then(|| set.ink(&format!("{key}_colour")));
            cell.push(Run {
                text: format!("{label}: "),
                colour,
            });
        }
        cell.push(run(written(set, value)));
        let mut cells = vec![cell];
        if set.on("facing") && sign != 0 {
            cells.push(vec![run(if sign > 0 { "  (+)" } else { "  (-)" })]);
        }
        entries.push(cells);
    }
    if entries.is_empty() {
        return Content::Nothing;
    }
    let across = set.is("across", "across");
    let mut lines = if across {
        let mut line: Vec<Line> = Vec::new();
        for (i, cells) in entries.into_iter().enumerate() {
            if i > 0 {
                line.push(vec![run(", ")]);
            }
            line.extend(cells);
        }
        vec![line]
    } else {
        entries
    };
    let (prefix, suffix) = (set.text("prefix"), set.text("suffix"));
    if !prefix.is_empty() {
        lines[0][0].insert(0, run(prefix));
    }
    if !suffix.is_empty()
        && let Some(cell) = lines.last_mut().and_then(|line| line.last_mut())
    {
        cell.push(run(suffix));
    }
    if set.on("brackets") {
        for line in &mut lines {
            line[0].insert(0, run("["));
            if let Some(cell) = line.last_mut() {
                cell.push(run("]"));
            }
        }
    }
    Content::Cells(lines, !across && set.on("facing") && set.on("aligned"))
}
