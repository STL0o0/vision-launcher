//! How long burning TNT has left, and how much of it is near. Vision's own.
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    pub enum Corner {
        TopLeft "top_left" "Top left",
        Top "top" "Top",
        TopRight "top_right" "Top right",
        Left "left" "Left",
        Right "right" "Right",
        BottomLeft "bottom_left" "Bottom left",
        BottomRight "bottom_right" "Bottom right",
    }
}

settings! {
    pub struct TntCounter in TNT_COUNTER = ("tnt_counter", "TNT Counter",
        "The time over every burning TNT, and how many there are near you.",
        Category::World, "enabled", icon = "clock") {
        enabled: bool = false => Opt::switch("Enabled"),
        fuse: bool = true => Opt::switch("Time over each").at("General", "Countdown").needs("enabled"),
        early: Colour = Colour::new(0xFF69_E878) => Opt::colour("Just lit").at("General", "Countdown").needs("enabled").needs("fuse"),
        late: Colour = Colour::new(0xFFFF_6060) => Opt::colour("About to go off").at("General", "Countdown").needs("enabled").needs("fuse"),
        count: bool = true => Opt::switch("How many are near").at("General", "Number").needs("enabled"),
        corner: Corner = Corner::Top => Opt::dropdown("Where", Corner::CHOICES).at("General", "Number").needs("enabled").needs("count"),
        ink: Colour = Colour::new(0xFFFF_FFFF) => Opt::colour("Colour").at("General", "Number").needs("enabled").needs("count"),
        range: f32 = 32.0 => Opt::slider("Range", 4.0, 128.0).step(4.0).unit(" blocks").needs("enabled"),
    }
}

/// A TNT burns this many ticks.
const WHOLE: f32 = 80.0;

/// What stands over one with `ticks` left, and its colour.
pub fn says(ticks: f32) -> (String, u32) {
    let set = TNT_COUNTER.get();
    let left = ticks.max(0.0);
    let gone = 1.0 - (left / WHOLE).clamp(0.0, 1.0);
    (format!("{:.1}s", left / 20.0), vision_config::colour::mix(set.early.now(), set.late.now(), gone))
}

pub fn counted(many: usize) -> String {
    format!("{many} TNT")
}

/// Where a text `wide` and ten high goes on a screen.
pub fn place(corner: Corner, (w, h): (f32, f32), wide: f32) -> (f32, f32) {
    let (left, mid, right) = (6.0, ((w - wide) / 2.0).floor(), w - wide - 6.0);
    let (top, middle, bottom) = (6.0, (h / 2.0 - 5.0).floor(), h - 16.0);
    match corner {
        Corner::TopLeft => (left, top),
        // Under a boss's bar and a compass.
        Corner::Top => (mid, 44.0),
        Corner::TopRight => (right, top),
        Corner::Left => (left, middle),
        Corner::Right => (right, middle),
        Corner::BottomLeft => (left, bottom),
        Corner::BottomRight => (right, bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fuse_is_seconds_and_gets_red() {
        let set = TNT_COUNTER.get();
        assert_eq!(says(80.0), ("4.0s".to_owned(), set.early.now()));
        assert_eq!(says(0.0), ("0.0s".to_owned(), set.late.now()));
        assert_eq!(says(33.0).0, "1.6s");
        for corner in Corner::ALL {
            let (x, y) = place(*corner, (480.0, 270.0), 40.0);
            assert!((0.0..=440.0).contains(&x) && (0.0..=260.0).contains(&y));
        }
    }
}
