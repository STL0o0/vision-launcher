//! What a widget draws itself on: its own pixels, whatever size and place it has.
use crate::{
    Stack,
    canvas::{Align, Canvas, Rect, Type},
    look::Look,
    text::Line,
};
use horizon_client_render::hud::{HudAtlas, HudBatch};

/// What only the game can draw or do.
pub trait Host {
    /// An item in a square of `size` GUI pixels; with `marks` its count and wear too. Items
    /// made up for an example have no `key` and are drawn by their id.
    fn item(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        stack: &Stack,
        at: (f32, f32),
        size: f32,
        marks: bool,
    );
    /// The player standing in `rect` (GUI pixels). False when there is none to draw.
    fn player(&mut self, batch: &mut HudBatch, atlas: &HudAtlas, rect: Rect, turn: Turn) -> bool;
    /// Plays one of the game's sounds.
    fn sound(&mut self, event: &str, volume: f32, pitch: f32);
}

/// How the player preview stands. Degrees; 180 is facing out of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    pub body: f32,
    pub head: f32,
    /// How far the head looks down.
    pub pitch: f32,
    /// How far the whole player leans back.
    pub tilt: f32,
    /// Pixels to a block: the widget's own, and GUI pixels for the host.
    pub size: f32,
    /// Blocks down from the middle of the box.
    pub down: f32,
}

pub struct Paper<'a> {
    pub canvas: Canvas<'a>,
    pub look: &'a Look,
    pub host: &'a mut dyn Host,
}

impl Paper<'_> {
    /// One line in the widget's font with its top at `y`, in its case and with its shadow.
    /// Its width.
    pub fn text(&mut self, text: &str, at: (f32, f32), align: Align, ink: u32) -> f32 {
        self.text_by(text, at, align, 1.0, ink)
    }

    /// The same at `by` times the widget's text size.
    pub fn text_by(
        &mut self,
        text: &str,
        (x, y): (f32, f32),
        align: Align,
        by: f32,
        ink: u32,
    ) -> f32 {
        let text = self.look.cased(text);
        let cut = self.look.cut_by(by);
        let middle = y + self.look.middle() * by;
        let width = self.canvas.width(&text, cut);
        let x = match align {
            Align::Left => x,
            Align::Centre => x - width / 2.0,
            Align::Right => x - width,
        };
        self.inked(&text, (x, middle), cut, by, ink, width);
        width
    }

    /// Where what isn't its shadow starts.
    fn inked(
        &mut self,
        text: &str,
        at: (f32, f32),
        cut: Type,
        by: f32,
        ink: u32,
        width: f32,
    ) -> usize {
        let step = self.look.text_scale * by;
        if let Some((shade, away, around)) = self.look.shadow {
            let pixel = self.look.pixel();
            let mut under = |dx: f32, dy: f32, shade: u32| {
                self.one(text, (at.0 + dx, at.1 + dy), cut, shade, width);
            };
            if around {
                for (dx, dy) in [-1.0, 0.0, 1.0]
                    .into_iter()
                    .flat_map(|x| [-1.0, 0.0, 1.0].map(|y| (x, y)))
                {
                    if (dx, dy) != (0.0, 0.0) {
                        under(dx * step, dy * step, shade);
                    }
                }
            } else if pixel {
                // The game's own shadow: a pixel down and right, a quarter as bright.
                let dark = ink & 0xFF00_0000 | (ink >> 2 & 0x003F_3F3F);
                under(step, step, dark);
            } else {
                under(away.0 * step / 2.0, away.1 * step / 2.0, shade);
            }
        }
        let start = self.canvas.mark();
        self.one(text, at, cut, ink, width);
        start
    }

    fn one(&mut self, text: &str, (x, y): (f32, f32), cut: Type, ink: u32, width: f32) {
        self.canvas.text(text, (x, y), cut, Align::Left, ink);
        if self.look.underline {
            let thick = (cut.size / 12.0).max(0.5);
            self.canvas
                .rect([x, y + cut.size * 0.45, width, thick], 0.0, ink);
        }
    }

    /// The same, with `sung` over it up to `edge` of its width, blending into `ink` there.
    pub fn text_wiped(
        &mut self,
        text: &str,
        (x, y): (f32, f32),
        by: f32,
        (ink, sung): (u32, u32),
        edge: f32,
    ) {
        let text = self.look.cased(text);
        let cut = self.look.cut_by(by);
        let width = self.canvas.width(&text, cut);
        let last = self.inked(&text, (x, y + self.look.middle() * by), cut, by, ink, width);
        self.canvas.wipe(last, x + edge, sung);
    }

    /// Draws `what` with nothing outside `rect` showing.
    pub fn clip<T>(&mut self, rect: Rect, what: impl FnOnce(&mut Self) -> T) -> T {
        let start = self.canvas.mark();
        let out = what(self);
        self.canvas.clip_since(start, rect);
        out
    }

    /// Lets `draw` write in another look.
    pub fn dressed<T>(&mut self, look: &Look, draw: impl FnOnce(&mut Paper) -> T) -> T {
        let canvas = Canvas {
            batch: &mut *self.canvas.batch,
            slant: look.slant(),
            ..self.canvas
        };
        draw(&mut Paper {
            canvas,
            look,
            host: &mut *self.host,
        })
    }

    /// Text in several colours, its left edge at `x`.
    pub fn runs(&mut self, line: &Line, (mut x, y): (f32, f32)) {
        for run in line {
            let ink = run.colour.unwrap_or(self.look.ink);
            x += self.text(&run.text, (x, y), Align::Left, ink);
        }
    }

    pub fn item(&mut self, stack: &Stack, (x, y): (f32, f32), size: f32, marks: bool) {
        let place = self.canvas.place;
        let snap = |v: f32| (v * place.gui).round() / place.gui;
        let (gx, gy) = place.to_gui((x, y));
        let size = size * place.scale;
        let at = (snap(gx), snap(gy));
        self.host
            .item(self.canvas.batch, self.canvas.atlas, stack, at, size, marks);
    }

    pub fn player(&mut self, [x, y, w, h]: Rect, mut turn: Turn) -> bool {
        let place = self.canvas.place;
        let (gx, gy) = place.to_gui((x, y));
        let rect = [gx, gy, w * place.scale, h * place.scale];
        turn.size *= place.scale;
        self.host
            .player(self.canvas.batch, self.canvas.atlas, rect, turn)
    }
}
