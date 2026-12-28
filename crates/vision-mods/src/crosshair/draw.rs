//! What is drawn where: rectangles in the window's pixels, for the game and the editor alike.
use super::{CROSSHAIR, Crosshair, Mix, Profile, Target, Which, axes, pixels::Pixels};
use std::sync::{Arc, Mutex, PoisonError};
use vision_config::colour;

/// The texels a cell is drawn with at most.
const FINEST: usize = 16;
/// The side of Minecraft's crosshair.
const SPRITE: f32 = 15.0;
/// How far up or down one looks for the wings to be right above or below.
const FULL_SWING: f32 = 30.0;

/// The window's pixels, and how many of them a GUI pixel is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub screen: [f32; 2],
    pub gui: f32,
}

/// The game as it is while the crosshair is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub view: View,
    /// Minecraft would show its crosshair now.
    pub shown: bool,
    pub first_person: bool,
    /// The camera looks at the player.
    pub mirrored: bool,
    pub debug_screen: bool,
    /// The debug screen would show its axes.
    pub debug_axes: bool,
    pub spectating: bool,
    pub elytra: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub target: Target,
    /// The ticks a bow or crossbow has been drawn.
    pub bow: Option<f32>,
    /// How far the attack has recovered, 0 to 1.
    pub strength: f32,
    pub health: f32,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            view: View {
                screen: [0.0; 2],
                gui: 1.0,
            },
            shown: true,
            first_person: true,
            mirrored: false,
            debug_screen: false,
            debug_axes: false,
            spectating: false,
            elytra: false,
            yaw: 0.0,
            pitch: 0.0,
            target: Target::Other,
            bow: None,
            strength: 1.0,
            health: 20.0,
        }
    }
}

/// Four corners in the window's pixels, in order round it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [[f32; 2]; 4],
    pub argb: u32,
    pub mix: Option<Mix>,
}

/// Minecraft's own crosshair, somewhere else or in another colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub rect: [f32; 4],
    pub argb: u32,
    pub mix: Option<Mix>,
}

/// Where something was drawn, in GUI pixels: left, top and side.
pub type Bounds = [i32; 3];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub quads: Vec<Quad>,
    pub sprite: Option<Sprite>,
    /// Minecraft's crosshair isn't drawn.
    pub replaced: bool,
    /// The attack indicator isn't either.
    pub alone: bool,
    /// Where the wings are, and how far below them the attack indicator goes.
    pub wings: Option<(Bounds, i32)>,
}

impl Drawn {
    pub fn is_empty(&self) -> bool {
        self.quads.is_empty() && self.sprite.is_none()
    }
}

pub fn draw(frame: &Frame) -> Drawn {
    let all = CROSSHAIR.get();
    let mut out = Drawn::default();
    axes::draw(&all.axes, frame, &mut out.quads);
    if all.axes.shown(frame) && all.axes.hide_crosshair {
        (out.replaced, out.alone) = (true, true);
        return out;
    }
    let mut chosen = None;
    if all.general.enabled {
        chosen = all.chosen(frame.target);
        if all.elytra.enabled
            && frame.elytra
            && visible(&all, frame, all.elytra.third_person, all.elytra.spectator)
        {
            out.wings = profile(&all, Which::Elytra, frame, None, &mut out.quads)
                .map(|b| (b, all.elytra.attack_indicator_gap.round() as i32));
        }
    }
    if let Some(which) = chosen {
        out.replaced = true;
        let p = all.profile(which);
        if visible(&all, frame, p.third_person, p.spectator) {
            profile(&all, which, frame, None, &mut out.quads);
        }
    } else if all.vanilla.enabled {
        out.replaced = true;
        if visible(&all, frame, all.vanilla.third_person, all.vanilla.spectator) {
            out.sprite = Some(vanilla(&all, frame.view, None));
        }
    }
    out
}

/// One of the crosshairs round `centre`, as the preview shows it.
pub fn preview(which: Which, view: View, centre: [f32; 2]) -> Vec<Quad> {
    let mut quads = Vec::new();
    let frame = Frame {
        view,
        ..Frame::default()
    };
    profile(&CROSSHAIR.get(), which, &frame, Some(centre), &mut quads);
    quads
}

pub fn preview_vanilla(view: View, centre: [f32; 2]) -> Sprite {
    vanilla(&CROSSHAIR.get(), view, Some(centre))
}

fn visible(all: &Crosshair, frame: &Frame, third_person: bool, spectator: bool) -> bool {
    if frame.shown {
        return true;
    }
    if (!frame.first_person && !third_person) || (frame.debug_screen && !all.axes.enabled) {
        return false;
    }
    if frame.spectating {
        spectator
    } else {
        !frame.first_person
    }
}

/// The left or top edge of something `size` wide, on a whole pixel.
fn centred(screen: f32, size: f32, centre: Option<f32>) -> f32 {
    centre
        .map_or((screen - size) / 2.0, |c| c - size / 2.0)
        .floor()
}

fn vanilla(all: &Crosshair, view: View, centre: Option<[f32; 2]>) -> Sprite {
    let own = &all.vanilla;
    let texel = if own.enabled && own.scale {
        own.scale_value
    } else {
        view.gui
    };
    let size = SPRITE * texel;
    let edge = |i: usize| {
        if centre.is_some() || own.centered {
            return centred(view.screen[i], size, centre.map(|c| c[i]));
        }
        // Minecraft's place, grown round its middle.
        let width = (view.screen[i] / view.gui).ceil();
        ((width - SPRITE) / 2.0).trunc() * view.gui + SPRITE / 2.0 * (view.gui - texel)
    };
    let mix = own.mix();
    let argb = match (own.enabled, mix) {
        (false, _) => u32::MAX,
        (true, Some(_)) => own.blending_color.now(),
        (true, None) => own.color.now(),
    };
    Sprite {
        rect: [edge(0), edge(1), size, size],
        argb: faded(argb, mix),
        mix,
    }
}

/// A rectangle of texels in one colour.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Patch {
    rect: [f32; 4],
    argb: u32,
}

#[derive(Debug)]
struct Art {
    /// Texels along the side.
    side: f32,
    drawn: Vec<Patch>,
    outline: Vec<Patch>,
}

#[derive(Clone, Debug, PartialEq)]
struct Made {
    image: String,
    circles: String,
    grid: super::Grid,
    stretch: bool,
    outline: Option<f32>,
    texels: usize,
}

fn art(which: Which, p: &Profile, texels: usize) -> Option<Arc<Art>> {
    type Kept = Option<(Made, Option<Arc<Art>>)>;
    static KEPT: Mutex<[Kept; 4]> = Mutex::new([const { None }; 4]);
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let slot = &mut kept[which as usize];
    if let Some((made, art)) = slot
        && made.texels == texels
        && made.outline == p.outline.then_some(p.outline_thickness)
        && (made.grid, made.stretch) == (p.grid, p.stretch)
        && made.image == p.image
        && made.circles == p.circles
    {
        return art.clone();
    }
    let art = paint(p, texels).map(Arc::new);
    let made = Made {
        image: p.image.clone(),
        circles: p.circles.clone(),
        grid: p.grid,
        stretch: p.stretch,
        outline: p.outline.then_some(p.outline_thickness),
        texels,
    };
    *slot = Some((made, art.clone()));
    art
}

fn paint(p: &Profile, texels: usize) -> Option<Art> {
    let (pixels, shapes) = (p.pixels(), p.shapes());
    if pixels.is_empty() && shapes.list.is_empty() {
        return None;
    }
    let mut drawn = pixels.scaled(texels);
    shapes.paint(&mut drawn, texels, None);
    let mut outline = Vec::new();
    if p.outline {
        let square = pixels.outline(p.outline_thickness, texels);
        if shapes.list.is_empty() {
            outline = square.as_ref().map(patches).unwrap_or_default();
        } else {
            let mut filled = pixels.silhouette().scaled(texels);
            shapes.paint(&mut filled, texels, Some(u32::MAX));
            let mut ring = Pixels::new(filled.size);
            for (i, cover) in shapes
                .coverage(texels, p.outline_thickness)
                .into_iter()
                .enumerate()
            {
                let grown = if square.as_ref().is_some_and(|s| s.argb[i] != 0) {
                    1.0
                } else {
                    cover
                };
                let alpha = grown * (1.0 - (filled.argb[i] >> 24) as f32 / 255.0);
                if alpha > 0.0 {
                    ring.argb[i] = ((alpha * 255.0).round() as u32) << 24 | 0xFF_FFFF;
                }
            }
            outline = patches(&ring);
        }
    }
    Some(Art {
        side: drawn.size as f32,
        drawn: patches(&drawn),
        outline,
    })
}

/// The texels as as few rectangles as rows of one colour make.
fn patches(of: &Pixels) -> Vec<Patch> {
    let mut out: Vec<Patch> = Vec::new();
    // The patches that reach down to the row above.
    let mut above: Vec<usize> = Vec::new();
    for (y, row) in of.argb.chunks_exact(of.size).enumerate() {
        let mut here = Vec::new();
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            let (left, w) = (x as f32, run.len() as f32);
            x += run.len();
            if run[0] >> 24 == 0 {
                continue;
            }
            let same = |&&i: &&usize| {
                out[i].rect[0] == left && out[i].rect[2] == w && out[i].argb == run[0]
            };
            let i = above.iter().find(same).copied().unwrap_or_else(|| {
                out.push(Patch {
                    rect: [left, y as f32, w, 0.0],
                    argb: run[0],
                });
                out.len() - 1
            });
            out[i].rect[3] += 1.0;
            here.push(i);
        }
        above = here;
    }
    out
}

/// Where the square of a crosshair is, and how it is turned and spread.
struct Placed {
    left: f32,
    top: f32,
    /// The window's pixels in one of `side`'s.
    unit: f32,
    side: f32,
    cells: usize,
    spread: f32,
    turn: (f32, f32),
}

impl Placed {
    fn layer(
        &self,
        patches: &[Patch],
        texels: f32,
        mix: Option<Mix>,
        tint: impl Fn(u32) -> u32,
        out: &mut Vec<Quad>,
    ) {
        if self.spread <= 0.0 {
            self.part(
                patches,
                [0.0, 0.0, texels, texels],
                [0.0, 0.0, self.side],
                mix,
                &tint,
                out,
            );
            return;
        }
        // Four corners that share the middle row and column.
        let span = self.cells.div_ceil(2);
        let (per_cell, cell) = (texels / self.cells as f32, self.side / self.cells as f32);
        let side = (span as f32 * cell).round();
        for (down, right) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let from = |far: usize| (far * (self.cells - span)) as f32;
            let to = |far: usize| {
                (from(far) * cell).round() + if far == 0 { -self.spread } else { self.spread }
            };
            let source = [
                from(right) * per_cell,
                from(down) * per_cell,
                span as f32 * per_cell,
                span as f32 * per_cell,
            ];
            self.part(
                patches,
                source,
                [to(right), to(down), side],
                mix,
                &tint,
                out,
            );
        }
    }

    fn part(
        &self,
        patches: &[Patch],
        [sx, sy, sw, sh]: [f32; 4],
        [x, y, side]: [f32; 3],
        mix: Option<Mix>,
        tint: &impl Fn(u32) -> u32,
        out: &mut Vec<Quad>,
    ) {
        let half = self.side / 2.0;
        let corner = |tx: f32, ty: f32| {
            let (px, py) = (
                x + (tx - sx) / sw * side - half,
                y + (ty - sy) / sh * side - half,
            );
            let (sin, cos) = self.turn;
            [
                self.left + (px * cos - py * sin + half) * self.unit,
                self.top + (px * sin + py * cos + half) * self.unit,
            ]
        };
        for patch in patches {
            let [px, py, pw, ph] = patch.rect;
            let (l, t) = (px.max(sx), py.max(sy));
            let (r, b) = ((px + pw).min(sx + sw), (py + ph).min(sy + sh));
            let argb = tint(patch.argb);
            if l < r && t < b && argb >> 24 != 0 {
                out.push(Quad {
                    corners: [corner(l, t), corner(r, t), corner(r, b), corner(l, b)],
                    argb: faded(argb, mix),
                    mix,
                });
            }
        }
    }
}

pub(super) fn profile(
    all: &Crosshair,
    which: Which,
    frame: &Frame,
    centre: Option<[f32; 2]>,
    out: &mut Vec<Quad>,
) -> Option<Bounds> {
    let p = all.profile(which);
    let (cells, gui) = (p.grid.cells(), frame.view.gui);
    let factor = if p.scale { p.scale_value / gui } else { 1.0 };
    let texels = ((gui * factor - 1e-4).ceil() as usize).clamp(1, FINEST);
    let art = art(which, p, texels)?;

    let away = match which {
        Which::Elytra if p.orbit => {
            let angle = (-frame.pitch * 90.0 / FULL_SWING)
                .clamp(-90.0, 90.0)
                .to_radians();
            [angle.cos() * p.orbit_radius, angle.sin() * p.orbit_radius]
        }
        Which::Elytra => [p.offset_x, p.offset_y],
        _ => [0.0; 2],
    };
    // Smooth: whole cells that are scaled. Otherwise a whole number of GUI pixels.
    let (side, scale) = if p.scale_smooth {
        (cells as f32, factor)
    } else {
        ((cells as f32 * factor).round().max(1.0), 1.0)
    };
    let edge = |i: usize| {
        let at = centred(
            frame.view.screen[i],
            side * scale * gui,
            centre.map(|c| c[i]),
        );
        let by = if p.scale_smooth {
            away[i].round() * factor
        } else {
            (away[i] * side / cells as f32).round()
        };
        at + by * gui
    };
    let (left, top) = (edge(0), edge(1));

    let mut spread = 0.0f32;
    if which != Which::Elytra {
        if let (true, Some(ticks)) = (p.bow, frame.bow) {
            spread = (1.0 - (ticks / 20.0).clamp(0.0, 1.0)) * p.bow_scale;
        }
        if p.attack {
            spread = spread.max((1.0 - frame.strength.clamp(0.0, 1.0)) * p.attack_scale);
        }
    }
    let placed = Placed {
        left,
        top,
        unit: scale * gui,
        side,
        cells,
        spread: (spread * factor / scale).round(),
        turn: p.rotation.to_radians().sin_cos(),
    };
    let line = p.outline_color.now();
    placed.layer(&art.outline, art.side, None, |c| times(c, line), out);
    let mix = p.mix();
    let tint = if mix.is_some() {
        p.blending_color.now()
    } else {
        u32::MAX
    };
    let low = (p.health && frame.health <= p.health_threshold).then(|| p.health_color.now());
    // Under a solid colour the drawing would only show through its own see-through cells.
    if low.is_none_or(|c| c >> 24 != 0xFF) {
        placed.layer(&art.drawn, art.side, mix, |c| times(c, tint), out);
    }
    if let Some(low) = low {
        placed.layer(
            &art.drawn,
            art.side,
            None,
            |c| times(c | 0xFF_FFFF, low),
            out,
        );
    }
    let gui_px = |v: f32| (v / gui).floor() as i32;
    Some([gui_px(left), gui_px(top), (side * scale).ceil() as i32])
}

/// Each channel of the one times the other's.
fn times(a: u32, b: u32) -> u32 {
    if b == u32::MAX {
        return a;
    }
    [24, 16, 8, 0].into_iter().fold(0, |out, s| {
        out | (((a >> s & 255) * (b >> s & 255) + 127) / 255) << s
    })
}

/// These mixes don't look at the opacity, so a see-through colour goes towards the one that
/// changes nothing.
pub(super) fn faded(argb: u32, mix: Option<Mix>) -> u32 {
    let nothing = match mix {
        Some(Mix::Multiply | Mix::Darken) => 0xFF_FFFF,
        Some(Mix::Screen | Mix::Invert | Mix::Lighten) => 0,
        _ => return argb,
    };
    let alpha = argb >> 24;
    alpha << 24 | colour::mix(nothing, argb & 0xFF_FFFF, alpha as f32 / 255.0)
}
