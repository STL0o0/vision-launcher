//! The circles and lines of a crosshair: smooth at any size, unlike its cells.
use super::pixels::{Pixels, centring};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Circle { at: [f32; 2], radius: f32 },
    Line { from: [f32; 2], to: [f32; 2] },
}

/// Measured in cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub form: Form,
    pub thickness: f32,
    pub argb: u32,
}

impl Shape {
    /// The radius of a circle, the length of a line.
    pub fn extent(&self) -> f32 {
        match self.form {
            Form::Circle { radius, .. } => radius,
            Form::Line { from, to } => (to[0] - from[0]).hypot(to[1] - from[1]),
        }
    }

    /// From the point to the middle of the stroke.
    pub fn distance(&self, [x, y]: [f32; 2]) -> f32 {
        match self.form {
            Form::Circle { at, radius } => ((x - at[0]).hypot(y - at[1]) - radius).abs(),
            Form::Line { from, to } => {
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let length = dx.hypot(dy);
                if length == 0.0 {
                    return f32::INFINITY;
                }
                let (px, py) = (x - from[0], y - from[1]);
                let along = (px * dx + py * dy) / length;
                let across = (px * dy - py * dx).abs() / length;
                // Square ends that fade over one texel like the sides.
                across.max(self.thickness / 2.0 + (-along).max(along - length))
            }
        }
    }

    /// The box round it, without its thickness.
    fn bounds(&self) -> [f32; 4] {
        match self.form {
            Form::Circle {
                at: [x, y],
                radius: r,
            } => [x - r, y - r, x + r, y + r],
            Form::Line {
                from: [a, b],
                to: [c, d],
            } => [a.min(c), b.min(d), a.max(c), b.max(d)],
        }
    }

    fn map(self, point: impl Fn([f32; 2]) -> [f32; 2], by: f32) -> Self {
        Self {
            form: match self.form {
                Form::Circle { at, radius } => Form::Circle {
                    at: point(at),
                    radius: radius * by,
                },
                Form::Line { from, to } => Form::Line {
                    from: point(from),
                    to: point(to),
                },
            },
            thickness: self.thickness * by,
            ..self
        }
    }
    /// Seen in a mirror across the middle of a canvas of `size` cells.
    pub fn flipped(self, across: bool, down: bool, size: usize) -> Self {
        let edge = size as f32;
        let turn = |on: bool, v: f32| if on { edge - v } else { v };
        self.map(|[x, y]| [turn(across, x), turn(down, y)], 1.0)
    }

    /// Whether they look the same; a line may run the other way.
    pub fn same(&self, other: &Self) -> bool {
        let q = |v: f32| (v * 1000.0).round() as i32;
        let p = |[x, y]: [f32; 2]| [q(x), q(y)];
        let form = match (self.form, other.form) {
            (Form::Circle { at: a, radius: r }, Form::Circle { at: b, radius: s }) => {
                p(a) == p(b) && q(r) == q(s)
            }
            (Form::Line { from: a, to: b }, Form::Line { from: c, to: d }) => {
                (p(a), p(b)) == (p(c), p(d)) || (p(a), p(b)) == (p(d), p(c))
            }
            _ => false,
        };
        form && q(self.thickness) == q(other.thickness) && self.argb == other.argb
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shapes {
    pub size: usize,
    pub list: Vec<Shape>,
}

impl Shapes {
    pub fn new(size: usize) -> Self {
        Self {
            size,
            list: Vec::new(),
        }
    }

    pub fn resized(&self, size: usize, stretch: bool) -> Self {
        let list = self.list.iter();
        let list = if size == self.size {
            self.list.clone()
        } else if stretch {
            let by = size as f32 / self.size as f32;
            list.map(|s| s.map(|[x, y]| [x * by, y * by], by)).collect()
        } else {
            let by = centring(self.size, size) as f32;
            list.map(|s| s.map(|[x, y]| [x + by, y + by], 1.0))
                .collect()
        };
        Self { size, list }
    }

    /// The canvas's size, then each shape: `x:y:radius:thickness:colour` or
    /// `x:y:x:y:thickness:colour`.
    pub fn encode(&self) -> String {
        if self.list.is_empty() {
            return String::new();
        }
        let mut out = self.size.to_string();
        for s in &self.list {
            out.push(';');
            let _ = match s.form {
                Form::Circle { at: [x, y], radius } => write!(out, "{x:?}:{y:?}:{radius:?}"),
                Form::Line {
                    from: [a, b],
                    to: [c, d],
                } => write!(out, "{a:?}:{b:?}:{c:?}:{d:?}"),
            };
            let _ = write!(out, ":{:?}:{:x}", s.thickness, s.argb);
        }
        out
    }

    pub fn decode(text: &str) -> Option<Self> {
        let mut parts = text.split(';');
        let size: usize = parts
            .next()?
            .parse()
            .ok()
            .filter(|s| (1..=1024).contains(s))?;
        let shape = |part: &str| {
            let (numbers, colour) = part.rsplit_once(':')?;
            let n: Vec<f32> = numbers
                .split(':')
                .map(|v| v.parse().ok())
                .collect::<Option<_>>()?;
            if n.iter().any(|v| !v.is_finite()) {
                return None;
            }
            let (form, thickness) = match n[..] {
                [x, y, radius, thickness] => (Form::Circle { at: [x, y], radius }, thickness),
                [a, b, c, d, thickness] => (
                    Form::Line {
                        from: [a, b],
                        to: [c, d],
                    },
                    thickness,
                ),
                _ => return None,
            };
            let argb = u32::from_str_radix(colour, 16).ok()?;
            Some(Shape {
                form,
                thickness,
                argb,
            })
        };
        Some(Self {
            size,
            list: parts.map(shape).collect::<Option<_>>()?,
        })
    }

    pub fn load(text: &str, size: usize, stretch: bool) -> Self {
        Self::decode(text).map_or_else(|| Self::new(size), |s| s.resized(size, stretch))
    }

    /// Draws them over `target`, which has `scale` texels a cell.
    pub fn paint(&self, target: &mut Pixels, scale: usize, colour: Option<u32>) {
        for shape in &self.list {
            let argb = colour.unwrap_or(shape.argb);
            self.texels(shape, scale, 0.0, |i, cover| {
                target.argb[i] = over(target.argb[i], argb, cover)
            });
        }
    }

    /// How much of each texel they cover, `grow` cells thicker on every side.
    pub fn coverage(&self, scale: usize, grow: f32) -> Vec<f32> {
        let mut out = vec![0.0f32; (self.size * scale).pow(2)];
        for shape in &self.list {
            self.texels(shape, scale, grow, |i, cover| out[i] = out[i].max(cover));
        }
        out
    }

    fn texels(&self, shape: &Shape, scale: usize, grow: f32, mut each: impl FnMut(usize, f32)) {
        let (size, by) = (self.size * scale, scale as f32);
        let half = (shape.thickness / 2.0 + grow) * by;
        if half <= 0.0 {
            return;
        }
        let first = |v: f32| (v * by - half - 1.0).floor().max(0.0) as usize;
        let last =
            |v: f32| ((v * by + half + 1.0).ceil().max(-1.0) + 1.0).min(size as f32) as usize;
        let [left, top, right, bottom] = shape.bounds();
        // A stroke thinner than a texel is that much fainter.
        let peak = (half * 2.0).min(1.0);
        for y in first(top)..last(bottom) {
            for x in first(left)..last(right) {
                let at = [(x as f32 + 0.5) / by, (y as f32 + 0.5) / by];
                let cover = (half - shape.distance(at) * by + 0.5).clamp(0.0, peak);
                if cover > 0.0 {
                    each(y * size + x, cover);
                }
            }
        }
    }
}

/// `top` over `under`, of which it covers `cover`.
fn over(under: u32, top: u32, cover: f32) -> u32 {
    let alpha = (top >> 24) as f32 / 255.0 * cover;
    if alpha <= 0.0 {
        return under;
    }
    let left = (under >> 24) as f32 / 255.0 * (1.0 - alpha);
    let all = alpha + left;
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u32;
    [16, 8, 0]
        .into_iter()
        .fold(byte(all * 255.0) << 24, |out, shift| {
            let part = |c: u32| (c >> shift & 255) as f32;
            out | byte((part(top) * alpha + part(under) * left) / all) << shift
        })
}
