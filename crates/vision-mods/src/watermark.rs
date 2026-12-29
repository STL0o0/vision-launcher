//! Vision's logo over inventories, for videos and pictures. A port of PolyPlus'
//! watermark (Polyfrost, GPL-3.0).
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    pub enum Spot {
        TopLeft "top_left" "Top left",
        Top "top_center" "Top",
        TopRight "top_right" "Top right",
        Left "left_center" "Left",
        Right "right_center" "Right",
        BottomLeft "bottom_left" "Bottom left",
        Bottom "bottom_center" "Bottom",
        BottomRight "bottom_right" "Bottom right",
    }
}

settings! {
    pub struct Watermark in WATERMARK = ("watermark", "Watermark",
        "Vision's logo on your inventory and chests, for videos and pictures.",
        Category::Render, "enabled", icon = "logo") {
        enabled: bool = false => Opt::switch("Enabled"),
        spot: Spot = Spot::BottomRight => Opt::dropdown("Position", Spot::CHOICES)
            .about("You can also drag it with an inventory open.").needs("enabled"),
        size: f32 = 100.0 => Opt::slider("Size", 50.0, 400.0).step(5.0).unit("%").needs("enabled"),
        x: f32 = 6.0 => Opt::slider("From the side", 0.0, 200.0).step(1.0).needs("enabled"),
        y: f32 = 6.0 => Opt::slider("From the top or bottom", 0.0, 200.0).step(1.0).needs("enabled"),
        themed: bool = false => Opt::switch("Accent colour").about("The one of your theme.").needs("enabled"),
        colour: Colour = Colour::WHITE => Opt::colour("Colour").needs("enabled").only_without("themed"),
    }
}

/// The letters' size and the logo's height, at 100%.
const LETTERS: f32 = 12.5;
const HEIGHT: f32 = 17.0;

/// Which third of `size` the middle `at` is in: -1, 0 or 1.
fn third(at: f32, size: f32) -> i32 {
    i32::from(at > size * 2.0 / 3.0) - i32::from(at < size / 3.0)
}

impl Spot {
    fn sides(self) -> (i32, i32) {
        match self {
            Self::TopLeft => (-1, -1),
            Self::Top => (0, -1),
            Self::TopRight => (1, -1),
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
            Self::BottomLeft => (-1, 1),
            Self::Bottom => (0, 1),
            Self::BottomRight => (1, 1),
        }
    }

    fn at(sides: (i32, i32)) -> Self {
        let all = [
            Self::TopLeft,
            Self::Top,
            Self::TopRight,
            Self::Left,
            Self::Right,
            Self::BottomLeft,
            Self::Bottom,
        ];
        let found = all.into_iter().find(|spot| spot.sides() == sides);
        found.unwrap_or(Self::BottomRight)
    }
}

impl Watermark {
    pub fn letters(&self) -> f32 {
        LETTERS * self.size / 100.0
    }

    /// Where the logo is, `wide` at its size, on a screen of `w` by `h`: left, top, width, height.
    pub fn place(&self, [w, h]: [f32; 2], wide: f32) -> [f32; 4] {
        let k = self.size / 100.0;
        let tall = HEIGHT * k;
        let along = |side, whole: f32, own: f32, off: f32| match side {
            -1 => off * k,
            0 => (whole - own) / 2.0,
            _ => whole - off * k - own,
        };
        let (x, y) = self.spot.sides();
        [
            along(x, w, wide, self.x),
            along(y, h, tall, self.y),
            wide,
            tall,
        ]
    }

    /// The logo was dragged to `left, top`: the nearest edges hold it from now on.
    pub fn moved(&mut self, [w, h]: [f32; 2], [left, top]: [f32; 2], wide: f32) {
        let k = self.size / 100.0;
        let tall = HEIGHT * k;
        let (x, y) = (left + wide / 2.0, top + tall / 2.0);
        let mut sides = (third(x, w), third(y, h));
        if sides == (0, 0) {
            // It has no place in the middle.
            if (x / w - 0.5).abs() >= (y / h - 0.5).abs() {
                sides.0 = if x < w / 2.0 { -1 } else { 1 };
            } else {
                sides.1 = if y < h / 2.0 { -1 } else { 1 };
            }
        }
        self.spot = Spot::at(sides);
        let off = |v: f32| (v / k).clamp(0.0, 200.0);
        match sides.0 {
            -1 => self.x = off(left),
            1 => self.x = off(w - left - wide),
            _ => {}
        }
        match sides.1 {
            -1 => self.y = off(top),
            1 => self.y = off(h - top - tall),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragged_it_stays_where_it_was_let_go() {
        let screen = [640.0, 360.0];
        let mut set = Watermark {
            size: 200.0,
            ..Watermark::default()
        };
        assert_eq!(set.place(screen, 120.0), [508.0, 314.0, 120.0, 34.0]);
        for (to, spot) in [
            ([10.0, 20.0], Spot::TopLeft),
            ([500.0, 300.0], Spot::BottomRight),
            ([5.0, 160.0], Spot::Left),
            ([250.0, 4.0], Spot::Top),
        ] {
            set.moved(screen, to, 120.0);
            assert_eq!(set.spot, spot);
            let [x, y, ..] = set.place(screen, 120.0);
            let (dx, dy) = spot.sides();
            assert!(dx == 0 || (x - to[0]).abs() < 0.01);
            assert!(dy == 0 || (y - to[1]).abs() < 0.01);
        }
        // Not in the middle.
        set.moved(screen, [300.0, 170.0], 120.0);
        assert_eq!(set.spot, Spot::Right);
    }
}
