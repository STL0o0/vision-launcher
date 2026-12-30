//! Draws in design pixels: the menu is laid out for a window 1391 by 700 as OneConfig's is,
//! and the canvas puts that on the screen at whatever size fits, on whole window pixels. A HUD
//! is drawn the same way, its own pixels put where it sits.
use horizon_client_render::{
    hud::{HudAtlas, HudBatch, Rect as Sprite},
    text::Text,
    vision::{self, Weight},
};
use vision_config::colour::mix;

/// `x, y, width, height`.
pub type Rect = [f32; 4];

pub fn inside([x, y, w, h]: Rect, (px, py): (f32, f32)) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

/// `rect` made smaller by `by` on every side.
pub fn inset([x, y, w, h]: Rect, by: f32) -> Rect {
    [x + by, y + by, w - 2.0 * by, h - 2.0 * by]
}

/// The part both have, or an empty rectangle.
pub fn overlap(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a[0].max(b[0]), a[1].max(b[1]));
    let right = (a[0] + a[2]).min(b[0] + b[2]);
    let bottom = (a[1] + a[3]).min(b[1] + b[3]);
    [x, y, (right - x).max(0.0), (bottom - y).max(0.0)]
}

/// Where the design sits on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The design's top left in GUI pixels.
    pub origin: (f32, f32),
    /// GUI pixels to a design pixel.
    pub scale: f32,
    /// Window pixels to a GUI pixel.
    pub gui: f32,
}

impl Place {
    /// Fits a design `size` in the middle of a `screen` of GUI pixels; at `zoom` 1 a 1920x1080
    /// window shows it pixel for pixel.
    pub fn centred(screen: (f32, f32), gui: f32, size: (f32, f32), zoom: f32) -> Self {
        let window = (screen.0 * gui, screen.1 * gui);
        let wanted = (window.0 / 1920.0).min(window.1 / 1080.0) * zoom;
        let most = (window.0 * 0.96 / size.0).min(window.1 * 0.94 / size.1);
        let px = wanted.min(most).max(0.2);
        let scale = px / gui;
        let snap = |v: f32| (v * gui).round() / gui;
        Self {
            origin: (
                snap((screen.0 - size.0 * scale) / 2.0),
                snap((screen.1 - size.1 * scale) / 2.0),
            ),
            scale,
            gui,
        }
    }

    pub fn to_design(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            (x - self.origin.0) / self.scale,
            (y - self.origin.1) / self.scale,
        )
    }

    pub fn to_gui(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            self.origin.0 + x * self.scale,
            self.origin.1 + y * self.scale,
        )
    }
}

/// Where a line of text stands on its x.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// A size and cut of text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub size: f32,
    pub weight: Weight,
}
pub const CAPTION: Type = Type {
    size: 11.0,
    weight: Weight::Regular,
};
pub const SMALL: Type = Type {
    size: 12.0,
    weight: Weight::Regular,
};
pub const BODY: Type = Type {
    size: 14.0,
    weight: Weight::Regular,
};
pub const LABEL: Type = Type {
    size: 14.0,
    weight: Weight::Medium,
};
pub const HEADING: Type = Type {
    size: 16.0,
    weight: Weight::SemiBold,
};
pub const TITLE_SMALL: Type = Type {
    size: 18.0,
    weight: Weight::SemiBold,
};
pub const TITLE: Type = Type {
    size: 24.0,
    weight: Weight::Medium,
};

pub struct Canvas<'a> {
    pub batch: &'a mut HudBatch,
    pub atlas: &'a HudAtlas,
    pub place: Place,
    /// Everything drawn is this opaque.
    pub alpha: f32,
    /// What every corner's radius is multiplied by.
    pub round: f32,
    /// Text is drawn with these.
    pub slant: Slant,
}

/// What the game does to a font's letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slant {
    pub bold: bool,
    pub italic: bool,
}

/// Measures text without drawing it.
#[derive(Clone, Copy)]
pub struct Ruler<'a> {
    pub atlas: &'a HudAtlas,
    pub place: Place,
    pub slant: Slant,
}

impl Ruler<'_> {
    /// Window pixels to the em for a design size, and the design size that comes to.
    fn px(&self, size: f32) -> (u32, f32) {
        let window = self.place.scale * self.place.gui;
        let px = (size * window).round().max(4.0);
        (px as u32, px / window)
    }

    fn styled(&self, text: &str, kind: Type) -> Text {
        let font = vision::sized_font(kind.weight, self.px(kind.size).0);
        let set = |on: bool| on.then_some(true);
        Text::literal(text).map_styles(|style| {
            style.font = Some(font.as_str().into());
            style.bold = set(self.slant.bold);
            style.italic = set(self.slant.italic);
        })
    }

    /// A line's width before the game's rounding up to a whole GUI pixel, its letters joined and
    /// ordered as they are drawn.
    fn advance(&self, line: &Text) -> f32 {
        let font = &self.atlas.font;
        let line = horizon_client_render::bidi::visual(line);
        let width: f32 = line.chars().map(|(c, style)| font.advance(c, style)).sum();
        width / self.place.scale
    }

    pub fn width(&self, text: &str, kind: Type) -> f32 {
        self.advance(&self.styled(text, kind))
    }

    /// `text` broken between words into lines of at most `width`.
    pub fn wrap(&self, text: &str, width: f32, kind: Type) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.lines() {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let longer = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if line.is_empty() || self.width(&longer, kind) <= width {
                    line = longer;
                } else {
                    lines.push(std::mem::replace(&mut line, word.to_owned()));
                }
            }
            lines.push(line);
        }
        lines
    }
}

/// Where text's baseline sits under the line's top in the game's fonts, in GUI pixels.
const BASELINE: f32 = 7.0;

impl Canvas<'_> {
    /// Where `rect` is in GUI pixels.
    pub fn at(&self, [x, y, w, h]: Rect) -> Rect {
        let (gx, gy) = self.place.to_gui((x, y));
        [gx, gy, w * self.place.scale, h * self.place.scale]
    }

    /// The batch's own packing, faded by the canvas.
    fn ink(&self, argb: u32) -> u32 {
        let argb = fade(argb, self.alpha);
        argb & 0xFF00_FF00 | (argb >> 16 & 0xFF) | (argb & 0xFF) << 16
    }

    pub fn rect(&mut self, rect: Rect, radius: f32, argb: u32) {
        let (rect, ink) = (self.at(rect), self.ink(argb));
        let radius = radius * self.round * self.place.scale;
        vision::rounded(self.batch, self.atlas, rect, radius, ink);
    }

    /// A line one window pixel wide inside `rect`.
    pub fn border(&mut self, rect: Rect, radius: f32, argb: u32) {
        let (rect, ink) = (self.at(rect), self.ink(argb));
        vision::outline(
            self.batch,
            rect,
            radius * self.round * self.place.scale,
            1.0 / self.place.gui,
            ink,
        );
    }

    /// A line `width` design pixels wide inside `rect`.
    pub fn outline(&mut self, rect: Rect, radius: f32, width: f32, argb: u32) {
        let (rect, ink, k) = (self.at(rect), self.ink(argb), self.place.scale);
        vision::outline(self.batch, rect, radius * self.round * k, width * k, ink);
    }

    pub fn circle(&mut self, (x, y): (f32, f32), radius: f32, argb: u32) {
        let round = std::mem::replace(&mut self.round, 1.0);
        self.rect(
            [x - radius, y - radius, 2.0 * radius, 2.0 * radius],
            radius,
            argb,
        );
        self.round = round;
    }

    /// A mark that is round like the corners are: a square with a Minecraft theme.
    pub fn dot(&mut self, (x, y): (f32, f32), radius: f32, argb: u32) {
        let side = 2.0 * radius;
        self.rect([x - radius, y - radius, side, side], radius, argb);
    }

    /// Square-cornered, from the `top` colour to the `bottom` one.
    pub fn fall(&mut self, rect: Rect, top: u32, bottom: u32) {
        let [x, y, w, h] = self.at(rect);
        let (top, bottom) = (self.ink(top), self.ink(bottom));
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        vision::shaded(self.batch, self.atlas, corners, [top, top, bottom, bottom]);
    }

    /// Square-cornered, from the `left` colour to the `right` one.
    pub fn sweep(&mut self, rect: Rect, left: u32, right: u32) {
        let [x, y, w, h] = self.at(rect);
        let (left, right) = (self.ink(left), self.ink(right));
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        vision::shaded(self.batch, self.atlas, corners, [left, right, right, left]);
    }

    /// Light fading out from `(x, y)`.
    pub fn glow(&mut self, (x, y): (f32, f32), radius: f32, argb: u32) {
        // The strength along the radius, as OneConfig's glow falls.
        const FALL: [(f32, f32); 6] = [
            (0.0, 0.95),
            (0.2, 0.77),
            (0.4, 0.42),
            (0.6, 0.13),
            (0.8, 0.018),
            (1.0, 0.0),
        ];
        const SIDES: usize = 40;
        let point = |r: f32, i: usize| {
            let (sin, cos) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let (gx, gy) = self
                .place
                .to_gui((x + cos * r * radius, y + sin * r * radius));
            [gx, gy]
        };
        let ink = |a: f32| self.ink(fade(argb, a));
        let mut quads = Vec::with_capacity(SIDES * FALL.len());
        for ring in FALL.windows(2) {
            let ((r0, a0), (r1, a1)) = (ring[0], ring[1]);
            for i in 0..SIDES {
                quads.push((
                    [
                        point(r0, i),
                        point(r0, i + 1),
                        point(r1, i + 1),
                        point(r1, i),
                    ],
                    [ink(a0), ink(a0), ink(a1), ink(a1)],
                ));
            }
        }
        for (corners, colours) in quads {
            vision::shaded(self.batch, self.atlas, corners, colours);
        }
    }

    /// With a radius of its own at each corner, from the top left clockwise. With `line` only
    /// a border that wide is drawn, inside the edges.
    pub fn corners(&mut self, rect: Rect, radii: [f32; 4], line: Option<f32>, argb: u32) {
        let draw = |canvas: &mut Self, radius: f32| match line {
            Some(line) => canvas.outline(rect, radius, line, argb),
            None => canvas.rect(rect, radius, argb),
        };
        if radii.iter().all(|r| *r == radii[0]) {
            return draw(self, radii[0]);
        }
        // Each quarter of the shape is the one with its corner's radius, met on whole pixels.
        let px = 1.0 / (self.place.scale * self.place.gui);
        let [x, y, w, h] = rect;
        let half = |v: f32| (v / 2.0 / px).round() * px;
        let (l, t) = (half(w), half(h));
        let quarters = [
            [x - px, y - px, l + px, t + px],
            [x + l, y - px, w - l + px, t + px],
            [x + l, y + t, w - l + px, h - t + px],
            [x - px, y + t, l + px, h - t + px],
        ];
        for (quarter, radius) in quarters.into_iter().zip(radii) {
            self.clip(quarter, |canvas| draw(canvas, radius));
        }
    }

    /// Fills a shape that `centre` can see all of the edge of, with smooth edges.
    pub fn shape(&mut self, centre: (f32, f32), edge: &[(f32, f32)], argb: u32) {
        let half = 0.5 / (self.place.scale * self.place.gui);
        let (ink, none) = (self.ink(argb), self.ink(argb & 0x00FF_FFFF));
        let count = edge.len();
        // Every point moved in and out by half a window pixel along both sides' normals.
        let moved: Vec<[(f32, f32); 2]> = (0..count)
            .map(|i| {
                let (before, at, after) = (
                    edge[(i + count - 1) % count],
                    edge[i],
                    edge[(i + 1) % count],
                );
                let normal = |a: (f32, f32), b: (f32, f32)| {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let long = dx.hypot(dy).max(1e-6);
                    let (nx, ny) = (dy / long, -dx / long);
                    let out = (a.0 - centre.0) * nx + (a.1 - centre.1) * ny;
                    if out < 0.0 { (-nx, -ny) } else { (nx, ny) }
                };
                let (m, n) = (normal(before, at), normal(at, after));
                let (sx, sy) = (m.0 + n.0, m.1 + n.1);
                let k = (2.0 / (sx * sx + sy * sy).max(0.25)).min(4.0) * half;
                [
                    (at.0 - sx * k, at.1 - sy * k),
                    (at.0 + sx * k, at.1 + sy * k),
                ]
            })
            .collect();
        let gui = |p: (f32, f32)| {
            let (x, y) = self.place.to_gui(p);
            [x, y]
        };
        for i in 0..count {
            let ([a, ao], [b, bo]) = (moved[i], moved[(i + 1) % count]);
            let middle = gui(centre);
            let fill = [middle, gui(a), gui(b), middle];
            let rim = [gui(a), gui(b), gui(bo), gui(ao)];
            vision::shaded(self.batch, self.atlas, fill, [ink; 4]);
            vision::shaded(self.batch, self.atlas, rim, [ink, ink, none, none]);
        }
    }

    pub fn triangle(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), argb: u32) {
        let [a, b, c] = [a, b, c].map(|p| {
            let (x, y) = self.place.to_gui(p);
            [x, y]
        });
        let ink = self.ink(argb);
        vision::shaded(self.batch, self.atlas, [a, b, c, a], [ink; 4]);
    }

    /// A straight line `width` wide with smooth sides.
    pub fn stroke(&mut self, from: (f32, f32), to: (f32, f32), width: f32, argb: u32) {
        self.path(&[from, to], false, width, argb);
    }

    /// A line `width` wide through `points`, round to the first again when `closed`.
    pub fn path(&mut self, points: &[(f32, f32)], closed: bool, width: f32, argb: u32) {
        let count = points.len();
        if count < 2 {
            return;
        }
        let px = 1.0 / (self.place.scale * self.place.gui);
        // Thinner than a pixel: a pixel wide and fainter.
        let ink = self.ink(fade(argb, (width / px).min(1.0)));
        let none = ink & 0x00FF_FFFF;
        let inner = (width.max(px) - px).max(0.0) / 2.0;
        let rows = [-inner - px, -inner, inner, inner + px];
        let normal = |a: (f32, f32), b: (f32, f32)| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy).max(1e-6);
            (dy / long, -dx / long)
        };
        let across: Vec<[[f32; 2]; 4]> = (0..count)
            .map(|i| {
                let at = points[i];
                let before = (i > 0 || closed).then(|| normal(points[(i + count - 1) % count], at));
                let after = (i + 1 < count || closed).then(|| normal(at, points[(i + 1) % count]));
                let (m, n) = (before.or(after), after.or(before));
                let (m, n) = (m.unwrap_or((0.0, 0.0)), n.unwrap_or((0.0, 0.0)));
                let (sx, sy) = (m.0 + n.0, m.1 + n.1);
                // Mitred, but never into a long spike.
                let k = (2.0 / (sx * sx + sy * sy).max(0.25)).min(2.0);
                rows.map(|row| {
                    let (x, y) = self
                        .place
                        .to_gui((at.0 + sx * k * row, at.1 + sy * k * row));
                    [x, y]
                })
            })
            .collect();
        let pieces = if closed { count } else { count - 1 };
        for i in 0..pieces {
            let (a, b) = (across[i], across[(i + 1) % count]);
            for (row, inks) in [
                (0, [none, none, ink, ink]),
                (1, [ink; 4]),
                (2, [ink, ink, none, none]),
            ] {
                if row == 1 && inner == 0.0 {
                    continue;
                }
                let corners = [a[row], b[row], b[row + 1], a[row + 1]];
                vision::shaded(self.batch, self.atlas, corners, inks);
            }
        }
    }

    /// Part of a ring with its middle at `centre`, `width` wide inside `radius`, from `start`
    /// degrees clockwise of the top for `sweep` degrees.
    pub fn arc(
        &mut self,
        centre: (f32, f32),
        (rx, ry): (f32, f32),
        (start, sweep): (f32, f32),
        width: f32,
        argb: u32,
    ) {
        let whole = sweep.abs() >= 360.0;
        let (rx, ry) = (rx - width / 2.0, ry - width / 2.0);
        let window = rx.max(ry) * self.place.scale * self.place.gui;
        let sides =
            (window.sqrt() * 8.0 * sweep.abs().min(360.0) / 360.0).clamp(3.0, 180.0) as usize;
        let count = if whole { sides } else { sides + 1 };
        let points: Vec<_> = (0..count)
            .map(|i| {
                let turn = start + sweep.clamp(-360.0, 360.0) * i as f32 / sides as f32;
                let (sin, cos) = turn.to_radians().sin_cos();
                (centre.0 + rx * sin, centre.1 - ry * cos)
            })
            .collect();
        self.path(&points, whole, width, argb);
    }

    /// The part `uv` (`u, v, width, height`, 0 to 1) of a picture in the atlas. False when the
    /// atlas doesn't have it.
    pub fn picture(&mut self, name: &str, uv: Rect, rect: Rect, argb: u32) -> bool {
        let Some(sprite) = self.atlas.sprites.get(name).copied() else {
            return false;
        };
        let across = |t: f32| sprite.u0 + (sprite.u1 - sprite.u0) * t;
        let down = |t: f32| sprite.v0 + (sprite.v1 - sprite.v0) * t;
        let part = Sprite {
            u0: across(uv[0]),
            v0: down(uv[1]),
            u1: across(uv[0] + uv[2]),
            v1: down(uv[1] + uv[3]),
            ..sprite
        };
        let ([x, y, w, h], ink) = (self.at(rect), self.ink(argb));
        self.batch.rect_uv(x, y, w, h, part, ink);
        true
    }

    /// The part `uv` (`u, v, width, height`, 0 to 1) of `photo`.
    pub fn photo(&mut self, photo: &crate::photo::Photo, uv: Rect, rect: Rect, argb: u32) {
        let (rect, ink) = (self.at(rect), self.ink(argb));
        let uv = [uv[0], uv[1], uv[0] + uv[2], uv[1] + uv[3]];
        self.batch.own_picture(&photo.picture, rect, uv, ink);
    }

    /// Slots like the hotbar's in `rect`, as Vision or the resource pack draws them.
    pub fn strip(&mut self, rect: Rect) {
        const NAME: &str = "gui/sprites/hud/hotbar";
        let white = self.ink(!0);
        let place = self.at(rect);
        if vision::widget(self.batch, self.atlas, NAME, place, white) {
            return;
        }
        // Both ends of the pack's, on one axis or both.
        let [x, y, w, h] = rect;
        let (hw, hh) = (w / 2.0, h / 2.0);
        for (u, x) in [(0.0, x), (1.0 - hw / 182.0, x + hw)] {
            for (v, y) in [(0.0, y), (0.5, y + hh)] {
                self.picture(NAME, [u, v, hw / 182.0, 0.5], [x, y, hw, hh], !0);
            }
        }
    }

    /// Shows the whole window as drawn so far inside `rect`, less `margin` of its width on
    /// either side.
    pub fn mirror(&mut self, rect: Rect, margin: f32) {
        let rect = self.at(rect);
        self.batch.mirror_region(rect, margin);
    }

    /// Blurs what is under `rect` so far.
    pub fn blur(&mut self, rect: Rect, radius: f32, strength: f32) {
        let rect = self.at(rect);
        let radius = radius * self.round * self.place.scale;
        self.batch.blur_region(rect, radius, strength);
    }

    /// Draws `what` with nothing outside `rect` showing.
    pub fn clip<T>(&mut self, rect: Rect, what: impl FnOnce(&mut Self) -> T) -> T {
        let start = self.mark();
        let out = what(self);
        self.clip_since(start, rect);
        out
    }

    /// Where the next thing drawn starts, for what changes things after they were drawn.
    pub fn mark(&self) -> usize {
        self.batch.vertices.len()
    }

    pub fn clip_since(&mut self, start: usize, rect: Rect) {
        let [x, y, w, h] = self.at(rect);
        self.batch.clip_since(start, x, y, x + w, y + h);
    }

    /// Makes what was drawn since `start` `by` times as big about `at` and moves it by `away`.
    /// Text moves smoothly this way; drawn anew it would sit on whole pixels.
    pub fn grow(&mut self, start: usize, at: (f32, f32), by: f32, away: (f32, f32)) {
        let ((x, y), k) = (self.place.to_gui(at), self.place.scale);
        for v in &mut self.batch.vertices[start..] {
            v.pos[0] = x + (v.pos[0] - x) * by + away.0 * k;
            v.pos[1] = y + (v.pos[1] - y) * by + away.1 * k;
        }
    }

    /// Colours the text drawn since `start` with `argb` left of `edge`.
    pub fn wipe(&mut self, start: usize, edge: f32, argb: u32) {
        /// How long the change takes, in pixels of the canvas.
        const SOFT: f32 = 4.0;
        let ink = self.ink(argb);
        let right = self.place.to_gui((edge + SOFT / 2.0, 0.0)).0;
        let soft = SOFT * self.place.scale;
        for v in &mut self.batch.vertices[start..] {
            v.color = mix(v.color, ink, ((right - v.pos[0]) / soft).clamp(0.0, 1.0));
        }
    }

    /// Fills what is between the two shapes, which `centre` can see all of the edges of.
    pub fn between(
        &mut self,
        centre: (f32, f32),
        outer: &[(f32, f32)],
        inner: &[(f32, f32)],
        argb: u32,
    ) {
        let half = 0.5 / (self.place.scale * self.place.gui);
        let (ink, none) = (self.ink(argb), self.ink(argb & 0x00FF_FFFF));
        let mut turns = crate::card::turns(centre, outer);
        turns.extend(crate::card::turns(centre, inner));
        turns.sort_by(f32::total_cmp);
        let rows = turns.into_iter().map(|turn| {
            let (sin, cos) = turn.sin_cos();
            let near = |p: (f32, f32), by: f32| {
                let (x, y) = self.place.to_gui((p.0 + cos * by, p.1 + sin * by));
                [x, y]
            };
            let (i, o) = (
                crate::card::leaves(centre, turn, inner),
                crate::card::leaves(centre, turn, outer),
            );
            [near(i, -half), near(i, half), near(o, -half), near(o, half)]
        });
        let rows: Vec<[[f32; 2]; 4]> = rows.collect();
        for i in 0..rows.len() {
            let (a, b) = (rows[i], rows[(i + 1) % rows.len()]);
            for (row, inks) in [
                (0, [none, none, ink, ink]),
                (1, [ink; 4]),
                (2, [ink, ink, none, none]),
            ] {
                let corners = [a[row], b[row], b[row + 1], a[row + 1]];
                vision::shaded(self.batch, self.atlas, corners, inks);
            }
        }
    }

    pub fn ruler(&self) -> Ruler<'_> {
        Ruler {
            atlas: self.atlas,
            place: self.place,
            slant: self.slant,
        }
    }

    pub fn width(&self, text: &str, kind: Type) -> f32 {
        self.ruler().width(text, kind)
    }

    /// One line of text with the middle of its capitals at `y`. Its width.
    pub fn text(
        &mut self,
        text: &str,
        (x, y): (f32, f32),
        kind: Type,
        align: Align,
        argb: u32,
    ) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let ruler = self.ruler();
        let line = ruler.styled(text, kind);
        let width = ruler.advance(&line);
        let em = ruler.px(kind.size).1;
        let x = match align {
            Align::Left => x,
            Align::Centre => x - width / 2.0,
            Align::Right => x - width,
        };
        // Poppins' capitals are 0.7 em high.
        let baseline = y + em * 0.35;
        self.line(&line, (x, baseline), argb);
        width
    }

    /// Puts a line on whole window pixels: its glyphs are drawn a pixel to a pixel.
    fn line(&mut self, line: &Text, at: (f32, f32), argb: u32) {
        let (gx, gy) = self.place.to_gui(at);
        let snap = |v: f32| (v * self.place.gui).round() / self.place.gui;
        let ink = self.ink(argb);
        if ink >> 24 > 0 {
            let y = snap(gy) - BASELINE;
            self.batch
                .text_styled(self.atlas, line, snap(gx), y, ink, false);
        }
    }

    /// `text` cut to `width` with an ellipsis when it is longer.
    pub fn fit(&self, text: &str, width: f32, kind: Type) -> String {
        if self.width(text, kind) <= width {
            return text.into();
        }
        let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        let fits = ends.partition_point(|&end| {
            self.width(&format!("{}…", text[..end].trim_end()), kind) <= width
        });
        let end = ends[fits.saturating_sub(1)];
        format!("{}…", text[..end].trim_end())
    }

    /// `text` broken between words into lines of at most `width`.
    pub fn wrap(&self, text: &str, width: f32, kind: Type) -> Vec<String> {
        self.ruler().wrap(text, width, kind)
    }

    /// Vision's logo with its left edge and the middle of its capitals at `at`.
    pub fn logo(&mut self, at: (f32, f32), size: f32, argb: u32) {
        let (at, size) = (self.place.to_gui(at), size * self.place.scale);
        let ink = self.ink(argb);
        vision::logo_at(self.batch, self.atlas, at, size, ink);
    }

    /// The icon `name` in a square of `size` with its middle at `(x, y)`.
    pub fn icon(&mut self, name: &str, (x, y): (f32, f32), size: f32, argb: u32) {
        let Some(icon) = vision::icon(name) else {
            debug_assert!(false, "no icon {name}");
            return;
        };
        let ruler = self.ruler();
        let glyph = ruler.styled(
            icon.encode_utf8(&mut [0; 4]),
            Type {
                size,
                weight: Weight::Icons,
            },
        );
        let size = ruler.px(size).1;
        self.line(&glyph, (x - size / 2.0, y + size / 2.0), argb);
    }
}

/// Between two colours, `t` from 0 to 1.
pub fn blend(from: u32, to: u32, t: f32) -> u32 {
    mix(from, to, t)
}

/// `argb` at `alpha` (0 to 1) of its own opacity.
pub fn fade(argb: u32, alpha: f32) -> u32 {
    let a = (argb >> 24) as f32 * alpha.clamp(0.0, 1.0);
    argb & 0x00FF_FFFF | (a.round() as u32) << 24
}
