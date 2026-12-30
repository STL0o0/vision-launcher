//! Your own look for the block you aim at. A port of PolyBlockOverlay (Polyfrost, GPL-3.0).
use mod_api::{
    BlockHighlightEvent, ClientHost, CrosshairTarget, Flow, Hooks, Registrar, RegistrationContext,
    RenderFramePreEvent, SettingChangedEvent, SubmitCustomGeometryEvent, WorldDepth, WorldLine,
    WorldQuad,
};
use std::sync::Mutex;
use vision_config::{Category, Colour, Opt, Page, choice, clock, settings};

choice! {
    pub enum Mode {
        Full "full" "The whole block",
        Side "side" "The side you aim at",
        Hidden "hidden" "Hidden",
    }
}

settings! {
    pub struct Overlay in OVERLAY = ("vision_block_overlay", "Block Overlay", "", Category::Render) {
        mode: Mode = Mode::Full => Opt::dropdown("Mode", Mode::CHOICES)
            .about("What to mark on the block you aim at. Hidden leaves it plain."),
        through: bool = false => Opt::switch("Ignore depth")
            .about("Draws it over everything in front of it."),
        outline: bool = true => Opt::switch("Outline").at("General", "Outline"),
        width: f32 = 2.0 => Opt::slider("Line width", 0.5, 10.0).step(0.5)
            .at("General", "Outline").only_with("outline"),
        outline_color: Colour = Colour::new(0xFF40_5DFF) => Opt::colour("Outline colour")
            .at("General", "Outline").only_with("outline"),
        fill: bool = true => Opt::switch("Overlay").about("Covers the block with a colour.")
            .at("General", "Overlay"),
        fill_color: Colour = Colour::new(0x3340_5DFF) => Opt::colour("Overlay colour")
            .at("General", "Overlay").only_with("fill"),
    }
}
static PAGE: Page = Page::new(&OVERLAY);

type V = [f64; 3];

/// The box is this much bigger than the block, so it isn't lost in its faces.
const PADDING: f64 = 0.002;

/// The sides of a box, each with its way and its corners in turn: for every axis whether the
/// corner is at the far end of it.
const SIDES: [([i32; 3], [[u8; 3]; 4]); 6] = [
    ([0, -1, 0], [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]),
    ([0, 1, 0], [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]]),
    ([0, 0, -1], [[0, 1, 0], [1, 1, 0], [1, 0, 0], [0, 0, 0]]),
    ([0, 0, 1], [[0, 1, 1], [0, 0, 1], [1, 0, 1], [1, 1, 1]]),
    ([-1, 0, 0], [[0, 1, 0], [0, 0, 0], [0, 0, 1], [0, 1, 1]]),
    ([1, 0, 0], [[1, 1, 0], [1, 1, 1], [1, 0, 1], [1, 0, 0]]),
];

/// The box round all of `boxes` in the block at `pos`, or the whole block when it has none, as a flower.
fn around(pos: [i32; 3], boxes: &[[f64; 6]]) -> (V, V) {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for b in boxes {
        for i in 0..3 {
            min[i] = min[i].min(b[i]);
            max[i] = max[i].max(b[i + 3]);
        }
    }
    if boxes.is_empty() {
        (min, max) = ([0.0; 3], [1.0; 3]);
    }
    let at = |i: usize| f64::from(pos[i]);
    (
        std::array::from_fn(|i| at(i) + min[i] - PADDING),
        std::array::from_fn(|i| at(i) + max[i] + PADDING),
    )
}

#[derive(Default)]
pub struct Mod {
    /// The block this frame marks.
    marked: Mutex<Option<[i32; 3]>>,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
        *self.marked.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn block_highlight(&self, _: &dyn ClientHost, event: &mut BlockHighlightEvent) -> Flow {
        *self.marked.lock().unwrap_or_else(|e| e.into_inner()) = Some(event.pos);
        Flow::Cancel
    }

    fn submit_custom_geometry(
        &self,
        host: &dyn ClientHost,
        event: &mut SubmitCustomGeometryEvent<'_>,
    ) {
        let set = OVERLAY.get();
        let marked = *self.marked.lock().unwrap_or_else(|e| e.into_inner());
        let Some(pos) = marked.filter(|_| set.mode != Mode::Hidden) else {
            return;
        };
        let face = match host.crosshair_target() {
            Some(CrosshairTarget::Block { hit, .. }) => Some(hit.face),
            _ => None,
        };
        let (min, max) = around(pos, &host.block_collision(pos));
        let depth = if set.through {
            WorldDepth::ThroughWalls
        } else {
            WorldDepth::Tested
        };
        let sides = SIDES
            .iter()
            .filter(|(way, _)| set.mode == Mode::Full || Some(*way) == face)
            .map(|(_, corners)| {
                corners.map(|corner| -> V {
                    std::array::from_fn(|i| if corner[i] == 0 { min[i] } else { max[i] })
                })
            });
        if set.fill {
            let ink = set.fill_color.now();
            let quads: Vec<_> = sides
                .clone()
                .map(|at| WorldQuad::new(at, ink, depth))
                .collect();
            let _ = event.draw.quads(&quads);
        }
        if set.outline {
            let ink = set.outline_color.now();
            let mut lines: Vec<WorldLine> = Vec::new();
            for at in sides {
                for i in 0..4 {
                    let (from, to) = (at[i], at[(i + 1) % 4]);
                    // Two sides share each edge.
                    if !lines.iter().any(|l| l.from == to && l.to == from || l.from == from && l.to == to) {
                        lines.push(WorldLine::new(from, to, ink, set.width, depth));
                    }
                }
            }
            let _ = event.draw.lines(&lines);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flower_is_marked_as_a_whole_block() {
        let (min, max) = around([1, 2, 3], &[]);
        assert!((min[0] - 0.998).abs() < 1e-9 && (max[1] - 3.002).abs() < 1e-9);
        let (_, max) = around([0; 3], &[[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]]);
        assert!((max[1] - 0.502).abs() < 1e-9);
    }
}
