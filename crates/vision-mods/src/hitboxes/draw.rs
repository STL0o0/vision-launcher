//! The faces a hitbox is drawn with. Everything is relative to the camera, in blocks.
use super::{Inks, Line, Look, Subject, flat::Flat};
use horizon_client_render::gfx::vision_shapes::{Paint, Shapes};

/// Minecraft's line width in pixels, which is one unit of width here.
pub(crate) const LINE_PIXELS: f64 = 2.5;
const NEAR: f64 = 0.05;
const PULL_NEAR: f64 = NEAR * 1.02;
/// From here on, lines that thin with the distance stop growing.
const THIN_FROM: f64 = 4.0;
const FLAT_NEAR: f64 = 0.1;
/// How far a model may hang out of its hitbox.
const MODEL_MARGIN: f64 = 0.5;
const CONTACT: f64 = 1.0e-4;
const MAX_MITER: f64 = 4.0;
/// Lines are drawn this much nearer than what they lie on, as Minecraft's are.
pub(crate) const LINE_PULL: f64 = (1.0 - 1.0 / 256.0) * (1.0 - 1.0 / 4096.0);
const DASH_STEP: f64 = 0.005;
const MIN_DASH: f64 = 0.03;
const MAX_DASHES: f64 = 1024.0;
/// More blocks than this between the camera and an entity are not looked at.
const MAX_SCAN: i64 = 1 << 16;
/// How finely a line and a face are cut where a block is in the way.
const LINE_PIECE: f64 = 0.125;
const MAX_LINE_PIECES: usize = 64;
const FACE_PIECE: f64 = 0.25;
const MAX_FACE_PIECES: usize = 16;

type V = [f64; 3];
type Box3 = (V, V);

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn along(a: V, b: V, t: f64) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn length(a: V) -> f64 {
    dot(a, a).sqrt()
}
/// A box round points.
fn round(points: impl IntoIterator<Item = V>) -> Box3 {
    let mut out = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in points {
        for i in 0..3 {
            out.0[i] = out.0[i].min(p[i]);
            out.1[i] = out.1[i].max(p[i]);
        }
    }
    out
}

/// Where the camera looks, and how big a pixel is.
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub at: V,
    pub forward: V,
    pub right: V,
    pub down: V,
    /// Half a line's width at a depth of one block.
    half: f64,
    /// Half the screen at a depth of one block.
    edge: [f64; 2],
}

impl Cam {
    /// `fov` is the vertical one in degrees, `size` the picture in pixels.
    pub fn new(at: V, forward: V, right: V, fov: f64, size: [u32; 2]) -> Self {
        let tall = (fov.to_radians() * 0.5).tan();
        let [w, h] = size.map(|s| f64::from(s.max(1)));
        Self {
            at,
            forward,
            right,
            down: cross(forward, right),
            half: 0.5 * LINE_PIXELS * tall / (h * 0.5),
            edge: [tall * w / h, tall],
        }
    }
    fn depth(&self, p: V) -> f64 {
        dot(p, self.forward)
    }
    /// A line as a strip that faces the camera, without what is behind it: its corners at both
    /// sides of `from`, then of `to`, in turn. `wide` is how far off it is as wide as it is at a
    /// depth.
    pub(crate) fn strip(
        &self,
        from: V,
        to: V,
        width: f32,
        wide: impl Fn(f64) -> f64,
    ) -> Option<[V; 4]> {
        let (d0, d1) = (self.depth(from), self.depth(to));
        if d0 < NEAR && d1 < NEAR {
            return None;
        }
        let cut = (NEAR - d0) / (d1 - d0);
        let a = if d0 < NEAR {
            along(from, to, cut)
        } else {
            from
        };
        let b = if d1 < NEAR { along(from, to, cut) } else { to };
        let way: V = std::array::from_fn(|i| b[i] - a[i]);
        if dot(way, way) < 1.0e-12 {
            return None;
        }
        // Both ends share it: way × b = way × (a + way) = way × a.
        let normal = cross(way, a);
        let ahead = dot(normal, self.forward);
        let side: V = std::array::from_fn(|i| normal[i] - ahead * self.forward[i]);
        let long = length(side);
        let unit = if long < 1.0e-6 {
            0.0
        } else {
            f64::from(width) * self.half / long
        };
        let half = [a, b].map(|p| unit * wide(self.depth(p)));
        let off = |p: V, by: f64| -> V { std::array::from_fn(|i| p[i] + side[i] * by) };
        Some([
            off(a, half[0]),
            off(b, half[1]),
            off(b, -half[1]),
            off(a, -half[0]),
        ])
    }
    /// The point at `depth` seen at `p`.
    fn seen(&self, p: [f64; 2], depth: f64) -> V {
        let way = self.way(p);
        way.map(|w| w * depth)
    }
    fn way(&self, p: [f64; 2]) -> V {
        std::array::from_fn(|i| self.forward[i] + p[0] * self.right[i] + p[1] * self.down[i])
    }
}

/// One hitbox to draw.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub min: V,
    pub max: V,
    /// The height it sees from.
    pub eye: f64,
    /// From its eyes to where it looks.
    pub ray: [V; 2],
}

/// How far what is drawn is pulled towards the camera to lie over the entity, and the blocks in
/// front of which it is not.
#[derive(Default)]
struct Pull {
    target: f64,
    far: f64,
    squash: f64,
    blocks: Vec<Box3>,
}

impl Pull {
    fn scale(&self, depth: f64) -> f64 {
        if depth < NEAR - 1.0e-12 {
            return 1.0;
        }
        1.0 / ((self.target + (1.0 / depth - self.far) * self.squash) * depth)
    }
    /// Whether a block is between where `area` is and where it is pulled to.
    fn blocked(&self, area: &Box3, least: f64) -> bool {
        self.blocks.iter().any(|b| swept(b, area, least))
    }
}

/// Whether `area`, scaled about the camera by anything from `least` to 1, touches `block`.
pub(super) fn swept(block: &Box3, area: &Box3, least: f64) -> bool {
    let (mut lo, mut hi) = (least.min(1.0), 1.0f64);
    for i in 0..3 {
        // s * area.min < block.max and s * area.max > block.min
        for (a, b) in [(area.0[i], block.1[i]), (-area.1[i], -block.0[i])] {
            if a > 0.0 {
                hi = hi.min(b / a);
            } else if a < 0.0 {
                lo = lo.max(b / a);
            } else if b <= 0.0 {
                return false;
            }
        }
    }
    lo < hi
}

/// Adds the boxes of the block at a place, in the world.
pub type Blocks<'a> = &'a dyn Fn([i32; 3], &mut Vec<[f64; 6]>);

/// Draws hitboxes into a frame's shapes.
pub struct Pen<'a> {
    pub cam: Cam,
    pub thin: bool,
    pub shapes: &'a mut Shapes,
    pub blocks: Blocks<'a>,
}

/// The parts of a line of `length` that are drawn.
fn pieces(line: Line, length: f64, dash: f64) -> impl Iterator<Item = (f64, f64)> {
    let (piece, step) = match line {
        Line::Normal => (length, length),
        Line::Dashed => (dash, dash * 2.0),
        Line::Corners => (length * 0.25, length * 0.75),
    };
    let mut start = 0.0;
    std::iter::from_fn(move || {
        (start < length && step > 0.0).then(|| {
            let from = start;
            start += step;
            (from, (from + piece).min(length))
        })
    })
}

impl Pen<'_> {
    pub fn draw(&mut self, view: &View, look: &Look, subject: &Subject) {
        let inks = look.inks(subject);
        let mut stroke = Stroke {
            cam: self.cam,
            thin: self.thin,
            look,
            pull: None,
            out: self.shapes,
        };
        let blocks = self.blocks;
        if look.flat {
            if let Some(mut flat) = stroke.flatten(view) {
                if look.over {
                    stroke.pull = stroke.pull_flat(view, &flat, blocks);
                }
                stroke.flat(view, &mut flat, &inks);
            }
        } else {
            if look.over {
                stroke.pull = stroke.pull_box(view, blocks);
            }
            stroke.solid(view, &inks);
        }
        stroke.pull = None;
        if look.ray {
            let [from, to] = view.ray;
            stroke.line(inner(look.line), from, to, look.ray_width, inks.ray);
        }
    }
}

/// The eye line and the view ray have no corners to keep.
fn inner(line: Line) -> Line {
    if line == Line::Corners {
        Line::Normal
    } else {
        line
    }
}

struct FlatShape {
    shape: Flat,
    /// Its depth when it lies over the entity, and otherwise.
    pulled: f64,
    middle: f64,
    /// The entity's feet: nothing is drawn below them.
    floor: f64,
}

impl FlatShape {
    fn depth(&self, cam: &Cam, p: [f64; 2], depth: f64) -> f64 {
        let slope = cam.way(p)[1];
        if self.floor >= 0.0 || slope * depth >= self.floor {
            depth
        } else {
            (self.floor / slope * LINE_PULL).max(depth.min(FLAT_NEAR))
        }
    }
    fn above(&self, cam: &Cam, p: [f64; 2], depth: f64) -> f64 {
        if self.floor >= 0.0 {
            1.0
        } else {
            cam.way(p)[1] * depth - self.floor
        }
    }
}

struct Stroke<'a> {
    cam: Cam,
    thin: bool,
    look: &'a Look,
    pull: Option<Pull>,
    out: &'a mut Shapes,
}

impl Stroke<'_> {
    /// A line's width stays the same on the screen as its depth grows, or thins.
    fn width_at(&self, depth: f64, width: f32) -> f64 {
        let depth = depth.max(NEAR);
        if !self.thin {
            return depth;
        }
        let least = (1.0 / (f64::from(width) * LINE_PIXELS)).min(1.0);
        depth.min(THIN_FROM).max(depth * least)
    }

    fn put(&mut self, at: [V; 4], argb: u32, line: bool, pulled: bool) {
        let paint = Paint::of(self.look.mix.into(), argb, false);
        let pull = self.pull.as_ref().filter(|_| pulled);
        let at = at.map(|p| {
            let mut by = pull.map_or(1.0, |pull| pull.scale(self.cam.depth(p)));
            if line {
                by = by.min(LINE_PULL);
            }
            p.map(|c| (c * by) as f32)
        });
        self.out.quad(paint, at, argb);
    }

    /// Whether a block hides `at` where it would be pulled to.
    fn hidden(&self, at: &[V]) -> bool {
        self.pull.as_ref().is_some_and(|pull| {
            let least = at
                .iter()
                .map(|p| pull.scale(self.cam.depth(*p)))
                .fold(1.0, f64::min);
            pull.blocked(&round(at.iter().copied()), least)
        })
    }

    fn solid(&mut self, view: &View, inks: &Inks) {
        let look = self.look;
        let (min, max) = (view.min, view.max);
        if look.sides {
            // An inverted colour laid twice is gone: only the near faces, unless inside.
            let inside = (0..3).all(|i| min[i] <= 0.0 && max[i] >= 0.0);
            let all = look.mix != crate::Mix::Invert || inside;
            for axis in 0..3 {
                for (side, faces_us) in [(min[axis], min[axis] > 0.0), (max[axis], max[axis] < 0.0)]
                {
                    if all || faces_us {
                        self.face(face(min, max, axis, side), inks.sides);
                    }
                }
            }
        }
        if look.outline {
            self.edges(look.line, min, max, look.outline_width, inks.outline);
        }
        if look.eyes {
            let at = |y: f64, p: V| [p[0], view.eye + y, p[2]];
            let (min, max) = (at(-0.01, min), at(0.01, max));
            self.edges(inner(look.line), min, max, look.eyes_width, inks.eyes);
        }
    }

    fn edges(&mut self, line: Line, min: V, max: V, width: f32, argb: u32) {
        let corner = |i: usize| -> V {
            std::array::from_fn(|a| if i >> a & 1 == 0 { min[a] } else { max[a] })
        };
        for axis in 0..3 {
            for i in (0..8).filter(|i| i >> axis & 1 == 0) {
                self.line(line, corner(i), corner(i | 1 << axis), width, argb);
            }
        }
    }

    fn line(&mut self, line: Line, from: V, to: V, width: f32, argb: u32) {
        let split = self.hidden(&[from, to]);
        if line == Line::Normal && !split {
            self.ribbon(from, to, width, argb);
            return;
        }
        let total = length(std::array::from_fn(|i| to[i] - from[i]));
        if !total.is_finite() || total < 1.0e-6 {
            return;
        }
        let dash = (f64::from(self.look.dash) * DASH_STEP).max(MIN_DASH);
        for (start, end) in pieces(line, total, dash.max(total / MAX_DASHES)) {
            let count = if split {
                (((end - start) / LINE_PIECE).ceil() as usize).clamp(1, MAX_LINE_PIECES)
            } else {
                1
            };
            let at = |i: usize| start + (end - start) * i as f64 / count as f64;
            for i in 0..count {
                let (a, b) = (at(i) / total, at(i + 1) / total);
                self.ribbon(along(from, to, a), along(from, to, b), width, argb);
            }
        }
    }

    /// A line as a strip that faces the camera.
    fn ribbon(&mut self, from: V, to: V, width: f32, argb: u32) {
        let wide = |depth| self.width_at(depth, width);
        let Some(strip) = self.cam.strip(from, to, width, wide) else {
            return;
        };
        let [a, b, c, d] = strip;
        let pulled = !self.hidden(&[along(a, d, 0.5), along(b, c, 0.5)]);
        self.put(strip, argb, true, pulled);
    }

    fn face(&mut self, at: [V; 4], argb: u32) {
        for (cell, hidden) in self.cells(at, FACE_PIECE, MAX_FACE_PIECES, |s, c| s.hidden(c)) {
            self.put(cell, argb, false, !hidden);
        }
    }

    /// `at` whole, or in cells of `size` where a block hides some of it.
    fn cells(
        &self,
        at: [V; 4],
        size: f64,
        most: usize,
        hidden: impl Fn(&Self, &[V; 4]) -> bool,
    ) -> Vec<([V; 4], bool)> {
        if self.pull.as_ref().is_none_or(|p| p.blocks.is_empty()) || !hidden(self, &at) {
            return vec![(at, false)];
        }
        let gap = |a: usize, b: usize| length(std::array::from_fn(|i| at[a][i] - at[b][i]));
        let count = |a: f64, b: f64| ((a.max(b) / size).ceil() as usize).clamp(1, most);
        let columns = count(gap(0, 1), gap(3, 2));
        let rows = count(gap(0, 3), gap(1, 2));
        let point = |c: usize, r: usize| {
            let (u, v) = (c as f64 / columns as f64, r as f64 / rows as f64);
            along(along(at[0], at[1], u), along(at[3], at[2], u), v)
        };
        let mut out = Vec::with_capacity(columns * rows);
        for c in 0..columns {
            for r in 0..rows {
                let cell = [
                    point(c, r),
                    point(c + 1, r),
                    point(c + 1, r + 1),
                    point(c, r + 1),
                ];
                let hidden = hidden(self, &cell);
                out.push((cell, hidden));
            }
        }
        out
    }

    fn pull_to(&self, view: &View) -> Option<(Pull, f64)> {
        let (look, cam) = (self.look, &self.cam);
        let centre = along(view.min, view.max, 0.5);
        let middle = cam.depth(centre);
        let extent: f64 = (0..3)
            .map(|i| (view.max[i] - view.min[i]) * cam.forward[i].abs())
            .sum::<f64>()
            * 0.5;
        let width = |on: bool, w: f32| if on { f64::from(w) } else { 0.0 };
        let width = width(look.outline, look.outline_width).max(width(look.eyes, look.eyes_width));
        let margin = (width * cam.half * (middle + extent)).max(0.0);
        let far = middle + extent + margin;
        let near = middle - extent - margin;
        let model = near - MODEL_MARGIN * cam.forward.iter().map(|c| c.abs()).sum::<f64>();
        let target = model.max(PULL_NEAR);
        if far <= target {
            return None;
        }
        let (target, far) = (1.0 / target, 1.0 / far);
        let span = 1.0 / near.max(NEAR) - far;
        let squash = if span > 0.0 {
            ((1.0 / PULL_NEAR - target) / span).min(1.0)
        } else {
            1.0
        };
        let pull = Pull {
            target,
            far,
            squash,
            blocks: Vec::new(),
        };
        Some((pull, far / target))
    }

    fn pull_box(&self, view: &View, blocks: Blocks<'_>) -> Option<Pull> {
        let (mut pull, least) = self.pull_to(view)?;
        self.look_round(&mut pull, &(view.min, view.max), least, blocks)
            .then_some(pull)
    }

    fn pull_flat(&self, view: &View, flat: &FlatShape, blocks: Blocks<'_>) -> Option<Pull> {
        let (mut pull, _) = self.pull_to(view)?;
        let least = (pull.scale(flat.pulled) * flat.pulled / flat.middle).min(1.0);
        let area = self.flat_area(flat, &flat.shape.points);
        self.look_round(&mut pull, &area, least, blocks)
            .then_some(pull)
    }

    /// Where the flat shape's `points` are when it isn't pulled.
    fn flat_area(&self, flat: &FlatShape, points: &[[f64; 2]]) -> Box3 {
        let cam = &self.cam;
        round(points.iter().flat_map(|&p| {
            let at = cam.seen(p, flat.depth(cam, p, flat.middle));
            let whole = cam.seen(p, flat.middle);
            let cut = flat.floor < 0.0 && whole[1] < flat.floor;
            [
                at,
                if cut {
                    [whole[0], flat.floor, whole[2]]
                } else {
                    at
                },
            ]
        }))
    }

    /// Finds the blocks `area` passes on its way to the camera. Whether they could be looked at.
    fn look_round(&self, pull: &mut Pull, area: &Box3, least: f64, blocks: Blocks<'_>) -> bool {
        let at = self.cam.at;
        let from: [i32; 3] =
            std::array::from_fn(|i| (area.0[i].min(area.0[i] * least) + at[i]).floor() as i32 - 1);
        let to: [i32; 3] =
            std::array::from_fn(|i| (area.1[i].max(area.1[i] * least) + at[i]).floor() as i32 + 1);
        let count: i64 = (0..3)
            .map(|i| i64::from(to[i]) - i64::from(from[i]) + 1)
            .fold(1, i64::saturating_mul);
        if count > MAX_SCAN {
            return false;
        }
        let mut found = Vec::new();
        for x in from[0]..=to[0] {
            for y in from[1]..=to[1] {
                for z in from[2]..=to[2] {
                    let cell = [x, y, z];
                    let whole = (
                        std::array::from_fn(|i| f64::from(cell[i]) - at[i] - 1.0),
                        std::array::from_fn(|i| f64::from(cell[i]) - at[i] + 2.0),
                    );
                    if swept(&whole, area, least) {
                        blocks(cell, &mut found);
                    }
                }
            }
        }
        pull.blocks.extend(
            found
                .iter()
                .map(|b| {
                    (
                        std::array::from_fn(|i| b[i] - at[i] + CONTACT),
                        std::array::from_fn(|i| b[i + 3] - at[i] - CONTACT),
                    )
                })
                .filter(|b| swept(b, area, least)),
        );
        true
    }

    fn flatten(&self, view: &View) -> Option<FlatShape> {
        let (cam, look) = (&self.cam, self.look);
        let corners = std::array::from_fn(|i| {
            let p: V = std::array::from_fn(|a| {
                if i >> a & 1 == 0 {
                    view.min[a]
                } else {
                    view.max[a]
                }
            });
            [dot(p, cam.right), dot(p, cam.down), cam.depth(p)]
        });
        let (mut shape, closest) = Flat::of(&corners, NEAR)?;
        let pixel = 2.0 * cam.half / LINE_PIXELS;
        if !shape.shape(look.shape, pixel * 0.5, cam.edge) {
            return None;
        }
        if look.on_screen {
            let inset = pixel * (f64::from(look.outline_width) * LINE_PIXELS * 0.5 + 1.0);
            for (a, b, edge) in [
                (1.0, 0.0, cam.edge[0]),
                (-1.0, 0.0, cam.edge[0]),
                (0.0, 1.0, cam.edge[1]),
                (0.0, -1.0, cam.edge[1]),
            ] {
                shape.clip(a, b, edge - inset);
            }
        }
        (shape.points.len() >= 3).then(|| FlatShape {
            shape,
            pulled: closest.max(FLAT_NEAR),
            middle: cam.depth(along(view.min, view.max, 0.5)).max(FLAT_NEAR),
            floor: view.min[1],
        })
    }

    fn flat(&mut self, view: &View, flat: &mut FlatShape, inks: &Inks) {
        let look = self.look;
        let points = std::mem::take(&mut flat.shape.points);
        let n = points.len();
        if look.sides {
            for i in (1..n - 1).step_by(2) {
                let last = (i + 2).min(n - 1);
                let at = [points[0], points[i], points[i + 1], points[last]];
                self.flat_quad(flat, at, inks.sides, false);
            }
        }
        let depth = if self.pull.is_some() {
            flat.pulled
        } else {
            flat.middle
        };
        let half =
            |s: &Self, width: f32| f64::from(width) * s.cam.half * s.width_at(depth, width) / depth;
        let dash = |length: f64| {
            ((f64::from(look.dash) * DASH_STEP).max(MIN_DASH) / depth).max(length / MAX_DASHES)
        };
        if look.outline {
            let half = half(self, look.outline_width);
            for i in 0..n {
                let j = (i + 1) % n;
                let (a, b) = (points[i], points[j]);
                let long = (b[0] - a[0]).hypot(b[1] - a[1]);
                let u = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
                let first = lean(points[(i + n - 1) % n], a, u) * half;
                let last = -lean(b, points[(j + 1) % n], u) * half;
                for (start, end) in pieces(look.line, long, dash(long)) {
                    let from = if start == 0.0 { first } else { 0.0 };
                    let to = if end > long - 1.0e-9 { last } else { 0.0 };
                    // The inner edge stops where its two corners meet.
                    let inner = ((end - start) / (from - to)).min(1.0);
                    let at = |t: f64, side: f64| {
                        [
                            a[0] + u[0] * t + u[1] * half * side,
                            a[1] + u[1] * t - u[0] * half * side,
                        ]
                    };
                    let quad = [
                        at(start - from, 1.0),
                        at(end - to, 1.0),
                        at(end + to * inner, -1.0),
                        at(start + from * inner, -1.0),
                    ];
                    self.flat_quad(flat, quad, inks.outline, true);
                }
            }
        }
        flat.shape.points = points;
        if look.eyes {
            let cam = &self.cam;
            let mut eyes = along(view.min, view.max, 0.5);
            eyes[1] = view.eye;
            let far = cam.depth(eyes);
            let y = dot(eyes, cam.down) / far;
            if far >= NEAR
                && let Some((from, to)) = flat.shape.chord(y)
            {
                let half = half(self, look.eyes_width);
                for (start, end) in pieces(inner(look.line), to - from, dash(to - from)) {
                    let (a, b) = (from + start, from + end);
                    let quad = [[a, y - half], [b, y - half], [b, y + half], [a, y + half]];
                    self.flat_quad(flat, quad, inks.eyes, true);
                }
            }
        }
    }

    fn flat_quad(&mut self, flat: &FlatShape, at: [[f64; 2]; 4], argb: u32, line: bool) {
        let (size, most) = if line {
            (LINE_PIECE, MAX_LINE_PIECES)
        } else {
            (FACE_PIECE, MAX_FACE_PIECES)
        };
        let lifted = at.map(|p| [p[0], p[1], 0.0]);
        let cells = self.cells(lifted, size / flat.middle, most, |s, cell| {
            s.flat_hidden(flat, cell.map(|c| [c[0], c[1]]))
        });
        for (cell, hidden) in cells {
            let pulled = self.pull.is_some() && !hidden;
            self.flat_cut(flat, cell.map(|c| [c[0], c[1]]), argb, line, pulled);
        }
    }

    fn flat_hidden(&self, flat: &FlatShape, at: [[f64; 2]; 4]) -> bool {
        let Some(pull) = &self.pull else {
            return false;
        };
        let cam = &self.cam;
        let least = at
            .iter()
            .map(|&p| {
                let pulled = flat.depth(cam, p, flat.pulled);
                pull.scale(pulled) * pulled / flat.depth(cam, p, flat.middle)
            })
            .fold(1.0, f64::min);
        pull.blocked(&self.flat_area(flat, &at), least)
    }

    /// Draws a piece of the flat shape, cut where it meets the ground.
    fn flat_cut(&mut self, f: &FlatShape, at: [[f64; 2]; 4], argb: u32, line: bool, pulled: bool) {
        let cam = self.cam;
        let depth = if pulled { f.pulled } else { f.middle };
        let above = at.map(|p| f.above(&cam, p, depth));
        let put = |s: &mut Self, at: [[f64; 2]; 4]| {
            let at = at.map(|p| cam.seen(p, f.depth(&cam, p, depth)));
            s.put(at, argb, line, pulled);
        };
        if above.iter().all(|a| *a >= 0.0) || above.iter().all(|a| *a <= 0.0) {
            put(self, at);
            return;
        }
        for upper in [false, true] {
            let mut part = Vec::with_capacity(6);
            for i in 0..4 {
                let j = (i + 1) % 4;
                if (above[i] >= 0.0) == upper {
                    part.push(at[i]);
                }
                if (above[i] >= 0.0) != (above[j] >= 0.0) {
                    let t = above[i] / (above[i] - above[j]);
                    part.push([0, 1].map(|a| at[i][a] + (at[j][a] - at[i][a]) * t));
                }
            }
            for i in (1..part.len().saturating_sub(1)).step_by(2) {
                let last = (i + 2).min(part.len() - 1);
                put(self, [part[0], part[i], part[i + 1], part[last]]);
            }
        }
    }
}

/// How far a corner's outer edge reaches past it, for lines that turn from `from → to` to `u`.
fn lean(from: [f64; 2], to: [f64; 2], u: [f64; 2]) -> f64 {
    let d = [to[0] - from[0], to[1] - from[1]];
    let long = d[0].hypot(d[1]);
    let cross = (d[0] * u[1] - d[1] * u[0]) / long;
    let dot = (d[0] * u[0] + d[1] * u[1]) / long;
    (cross.abs() / (1.0 + dot).max(1.0e-12)).min(MAX_MITER)
}

/// The face of a box across `axis` at `side`.
fn face(min: V, max: V, axis: usize, side: f64) -> [V; 4] {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    [(min, min), (max, min), (max, max), (min, max)].map(|(a, b)| {
        let mut p = [0.0; 3];
        (p[axis], p[u], p[v]) = (side, a[u], b[v]);
        p
    })
}
