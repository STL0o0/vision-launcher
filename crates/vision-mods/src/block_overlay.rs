//! Your own look for the block you aim at. A port of PolyBlockOverlay (Polyfrost, GPL-3.0).
use crate::hitboxes::{Cam, LINE_PIXELS, LINE_PULL};
use horizon_client_render::gfx::vision_shapes::{Blend, Corner, Paint, Shapes};
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    pub enum Mode {
        Hidden "hidden" "Hidden",
        Vanilla "vanilla" "Minecraft's",
        Side "side" "The side you aim at",
        Full "full" "The whole block",
    }
}

const OWN: &[&str] = &["side", "full"];

settings! {
    pub struct BlockOverlay in BLOCK_OVERLAY = ("block_overlay", "Block Overlay",
        "Your own outline and overlay on the block you aim at.",
        Category::Render, "enabled", icon = "cube") {
        enabled: bool = false => Opt::switch("Enabled"),
        mode: Mode = Mode::Vanilla => Opt::dropdown("Mode", Mode::CHOICES)
            .about("What to mark on the block you aim at. Hidden leaves it plain.").needs("enabled"),
        plants: bool = false => Opt::switch("Hide on plants")
            .about("Doesn't mark grass, flowers, crops and other plants.")
            .at("General", "Where").needs("enabled").only_if("mode", OWN),
        barriers: bool = true => Opt::switch("Barriers").about("Marks barrier blocks too.")
            .at("General", "Where").needs("enabled").only_if("mode", OWN),
        persistent: bool = false => Opt::switch("Always show")
            .about("Marks blocks you can't break or build on too, in Adventure and Spectator mode.")
            .at("General", "Where").needs("enabled").only_if("mode", OWN),
        through: bool = false => Opt::switch("Ignore depth")
            .about("Draws it over everything in front of it.")
            .at("General", "Where").needs("enabled").only_if("mode", OWN),
        gradient: bool = false => Opt::switch("Gradient")
            .about("Blends each side from the first colour to the second.")
            .at("General", "Look").needs("enabled").only_if("mode", OWN),
        outline: bool = true => Opt::switch("Outline")
            .at("General", "Outline").needs("enabled").only_if("mode", OWN),
        width: f32 = 1.0 => Opt::slider("Line width", 0.1, 5.0).step(0.1).unit(" px")
            .at("General", "Outline").needs("enabled").only_if("mode", OWN).only_with("outline"),
        outline_color: Colour = Colour::new(0xFF00_0000) => Opt::colour("Outline colour")
            .at("General", "Outline").needs("enabled").only_if("mode", OWN).only_with("outline"),
        outline_second: Colour = Colour::new(0xFF00_0000) => Opt::colour("Second outline colour")
            .at("General", "Outline").needs("enabled").only_if("mode", OWN).only_with("outline").only_with("gradient"),
        overlay: bool = false => Opt::switch("Overlay").about("Covers the block with a colour.")
            .at("General", "Overlay").needs("enabled").only_if("mode", OWN),
        shaped: bool = false => Opt::switch("Shaped overlay")
            .about("The colour follows the shape of the block, such as a fence or a flower, rather than a box round it.")
            .at("General", "Overlay").needs("enabled").only_if("mode", OWN).only_with("overlay"),
        overlay_color: Colour = Colour::new(0x40FF_FFFF) => Opt::colour("Overlay colour")
            .at("General", "Overlay").needs("enabled").only_if("mode", OWN).only_with("overlay"),
        overlay_second: Colour = Colour::new(0x40FF_FFFF) => Opt::colour("Second overlay colour")
            .at("General", "Overlay").needs("enabled").only_if("mode", OWN).only_with("overlay").only_with("gradient").only_without("shaped"),
    }
}

type V = [f64; 3];

/// The box is this much bigger than the block, so it isn't lost in its faces.
const PADDING: f64 = 0.002;

/// The block to mark, relative to the camera.
pub struct Marked<'a> {
    pub min: V,
    pub max: V,
    /// The way the side aimed at faces.
    pub side: [i32; 3],
    /// The faces of its model, where the overlay follows them.
    pub faces: &'a [[V; 4]],
}

/// What to do with the mark Minecraft draws round a block.
pub enum Mark {
    Vanilla,
    None,
    /// None, but [`Own::draw`].
    Own(Own),
}

pub struct Own(std::sync::Arc<BlockOverlay>);

pub fn mark() -> Mark {
    let set = BLOCK_OVERLAY.get();
    match set.mode {
        _ if !set.enabled => Mark::Vanilla,
        Mode::Vanilla => Mark::Vanilla,
        Mode::Hidden => Mark::None,
        Mode::Side | Mode::Full => Mark::Own(Own(set)),
    }
}

/// The sides of a box in Minecraft's order, each with its way and its corners in turn: for every
/// axis whether the corner is at the far end of it.
const SIDES: [([i32; 3], [[u8; 3]; 4]); 6] = [
    ([0, -1, 0], [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]),
    ([0, 1, 0], [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]]),
    ([0, 0, -1], [[0, 1, 0], [1, 1, 0], [1, 0, 0], [0, 0, 0]]),
    ([0, 0, 1], [[0, 1, 1], [0, 0, 1], [1, 0, 1], [1, 1, 1]]),
    ([-1, 0, 0], [[0, 1, 0], [0, 0, 0], [0, 0, 1], [0, 1, 1]]),
    ([1, 0, 0], [[1, 1, 0], [1, 1, 1], [1, 0, 1], [1, 0, 0]]),
];

impl Own {
    pub fn plants(&self) -> bool {
        !self.0.plants
    }
    pub fn barriers(&self) -> bool {
        self.0.barriers
    }
    pub fn persistent(&self) -> bool {
        self.0.persistent
    }
    /// Whether [`Marked::faces`] is asked for.
    pub fn shaped(&self) -> bool {
        self.0.overlay && self.0.shaped
    }

    pub fn draw(&self, cam: &Cam, marked: &Marked<'_>, out: &mut Shapes) {
        let set = &*self.0;
        let min = marked.min.map(|c| c - PADDING);
        let max = marked.max.map(|c| c + PADDING);
        let colours = |first: Colour, second: Colour| {
            let first = first.now();
            [first, if set.gradient { second.now() } else { first }]
        };
        let sides = SIDES
            .iter()
            .filter(|(way, _)| set.mode == Mode::Full || *way == marked.side)
            .map(|(way, corners)| {
                let at = corners.map(|corner| -> V {
                    std::array::from_fn(|i| if corner[i] == 0 { min[i] } else { max[i] })
                });
                // Seen from its back, a side is not covered.
                let back = (0..3).all(|i| match way[i] {
                    0 => true,
                    w if w < 0 => min[i] <= 0.0,
                    _ => max[i] >= 0.0,
                });
                (at, back)
            });
        if set.overlay && !set.shaped {
            let ink = colours(set.overlay_color, set.overlay_second);
            for (at, back) in sides.clone() {
                if !back {
                    self.quad(at, [0, 1, 0, 1].map(|i: usize| ink[i]), out);
                }
            }
        }
        if set.overlay && set.shaped {
            let ink = set.overlay_color.now();
            for face in marked.faces {
                let normal = normal(face);
                let ahead: f64 = (0..3).map(|i| normal[i] * face[0][i]).sum();
                if ahead < 0.0 {
                    self.quad(face.map(|p| p.map(|c| c * LINE_PULL)), [ink; 4], out);
                }
            }
        }
        if set.outline {
            let ink = colours(set.outline_color, set.outline_second);
            let width = set.width / LINE_PIXELS as f32;
            for (at, _) in sides {
                for i in 0..4 {
                    let next = (i + 1) % 4;
                    let Some(strip) = cam.strip(at[i], at[next], width, |depth| depth) else {
                        continue;
                    };
                    let (from, to) = (ink[i % 2], ink[next % 2]);
                    self.quad(
                        strip.map(|p| p.map(|c| c * LINE_PULL)),
                        [from, to, to, from],
                        out,
                    );
                }
            }
        }
    }

    fn quad(&self, at: [V; 4], argb: [u32; 4], out: &mut Shapes) {
        if argb.iter().all(|c| c >> 24 == 0) {
            return;
        }
        let faintest = argb.into_iter().min_by_key(|c| c >> 24).unwrap_or(0);
        let paint = Paint::of(Blend::Normal, faintest, self.0.through);
        out.run(paint).extend([0, 1, 2, 0, 2, 3].map(|i| Corner {
            at: at[i].map(|c| c as f32),
            color: argb[i],
        }));
    }
}

/// The way a model's face looks out. Its corners go round it counterclockwise.
fn normal(face: &[V; 4]) -> V {
    let edge = |to: usize| -> V { std::array::from_fn(|i| face[to][i] - face[0][i]) };
    let (a, b) = (edge(1), edge(2));
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block 4 to 5 ahead of a camera that looks along +z.
    fn drawn(set: BlockOverlay) -> Vec<(Paint, Vec<Corner>)> {
        let cam = Cam::new(
            [0.0; 3],
            [0.0, 0.0, 1.0],
            [-1.0, 0.0, 0.0],
            70.0,
            [1920, 1080],
        );
        let mut out = Shapes::default();
        let front = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]].map(|[x, y]| [x, y, 4.5]);
        let mut back = front;
        back.reverse();
        let marked = Marked {
            min: [0.0, 0.0, 4.0],
            max: [1.0, 1.0, 5.0],
            side: [0, 0, -1],
            faces: &[front, back],
        };
        Own(std::sync::Arc::new(set)).draw(&cam, &marked, &mut out);
        out.runs().map(|(p, c)| (p, c.to_vec())).collect()
    }
    fn set(change: impl FnOnce(&mut BlockOverlay)) -> BlockOverlay {
        let mut set = BlockOverlay {
            enabled: true,
            mode: Mode::Side,
            ..Default::default()
        };
        change(&mut set);
        set
    }

    #[test]
    fn sides_face_out_and_go_round() {
        for (way, corners) in SIDES {
            let at = corners.map(|c| c.map(f64::from));
            assert_eq!(normal(&at).map(|c| c as i32), way);
            for i in 0..4 {
                let apart = (0..3).filter(|a| corners[i][*a] != corners[(i + 1) % 4][*a]);
                assert_eq!(apart.count(), 1, "{way:?}");
            }
        }
    }

    #[test]
    fn the_side_aimed_at_or_every_one_gets_four_lines() {
        let side = drawn(set(|_| {}));
        assert_eq!(side.len(), 1);
        assert!(side[0].0.solid && !side[0].0.through);
        assert_eq!(side[0].1.len(), 4 * 6);
        let full = drawn(set(|s| s.mode = Mode::Full));
        assert_eq!(full[0].1.len(), 6 * 4 * 6);
        assert!(drawn(set(|s| s.outline = false)).is_empty());
        assert!(drawn(set(|s| s.through = true))[0].0.through);
    }

    #[test]
    fn the_overlay_covers_what_faces_the_camera() {
        let only = |change: fn(&mut BlockOverlay)| {
            drawn(set(|s| {
                (s.outline, s.overlay, s.mode) = (false, true, Mode::Full);
                change(s);
            }))
        };
        // The camera is at the corner of the block's left and bottom planes: only its front.
        let plain = only(|_| {});
        assert_eq!(plain[0].1.len(), 6);
        assert!(plain[0].1.iter().all(|c| c.color == 0x40FF_FFFF));
        let shaped = only(|s| s.shaped = true);
        assert_eq!(shaped[0].1.len(), 6);
        assert!((shaped[0].1[0].at[2] - 4.5).abs() < 0.03);
        let two = only(|s| {
            s.gradient = true;
            s.overlay_second = Colour::new(0x80FF_0000);
        });
        let second = two[0].1.iter().filter(|c| c.color == 0x80FF_0000);
        assert_eq!(second.count(), 2);
    }
}
