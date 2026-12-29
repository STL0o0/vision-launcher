//! Where a crosshair is drawn: the canvas, its tools, what is saved and what to start from; and
//! the strips that show how it looks on different ground.
use crate::{
    canvas::{Align, Rect, SMALL},
    options::Target,
    shell::Hub,
    theme::{SM, fade},
    ui::{Id, Mouse, Sound, Ui, id},
    widgets::{Look, SMALL_H},
};
use std::f32::consts::FRAC_PI_4;
use vision_config::{Module, colour, keybind::SHIFT};
use vision_mods::crosshair::{
    self, CROSSHAIR, Grid, View, Which, paint,
    pixels::Pixels,
    presets::PRESETS,
    shapes::{Form, Shape, Shapes},
};
use vision_mods::snow::Cursor;

const CANVAS: f32 = 304.0;
const PAD: f32 = 16.0;
const GAP: f32 = 8.0;
const BUTTONS: f32 = 168.0;
const SAVED: f32 = 88.0;
const PRESET: f32 = 48.0;
/// The strip a crosshair is shown on.
const STRIP: f32 = 132.0;
/// The snow's preview's height.
const SNOW: f32 = 240.0;
/// The steps one can go back.
const STEPS: usize = 128;
const THICKNESSES: [f32; 5] = [0.5, 1.0, 1.5, 2.0, 3.0];
/// A shape smaller than this many cells was only a click.
const SMALLEST: f32 = 0.25;
/// How long the word on a code is there, in seconds.
const SAID: f64 = 1.5;
/// The blocks of the strip, with the colour some are drawn in.
const GROUND: [(&str, u32); 5] = [
    ("obsidian", u32::MAX),
    ("netherrack", u32::MAX),
    ("stone", u32::MAX),
    ("grass_block_top", 0xFF91_BD59),
    ("snow", u32::MAX),
];

const HELP: [(&str, &str); 11] = [
    ("Left click", "Draw"),
    ("Right click", "Erase, or remove a shape"),
    ("Shift", "Keep to one direction, or to 45°"),
    ("Drag", "A circle from its middle, or a line"),
    ("Delete", "Clear the canvas"),
    ("S", "Show or hide the guides"),
    ("Z", "Undo"),
    ("Y", "Redo"),
    ("W", "Next mirror"),
    ("C", "Next tool"),
    ("Save", "Keeps it on the right"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tool {
    #[default]
    Pen,
    Circle,
    Line,
}

/// Across, down, or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mirror(bool, bool);

const MIRRORS: [Mirror; 4] = [
    Mirror(false, false),
    Mirror(true, false),
    Mirror(false, true),
    Mirror(true, true),
];

impl Mirror {
    /// The ways something is drawn: as it is, and each way it is seen in the mirror.
    fn ways(self) -> impl Iterator<Item = Mirror> {
        MIRRORS
            .into_iter()
            .filter(move |m| (self.0 || !m.0) && (self.1 || !m.1))
    }
    fn shapes(self, shape: Shape, size: usize) -> Vec<Shape> {
        let mut out: Vec<Shape> = Vec::new();
        for way in self.ways() {
            let new = shape.flipped(way.0, way.1, size);
            if !out.iter().any(|s| s.same(&new)) {
                out.push(new);
            }
        }
        out
    }
}

/// What a press on the canvas began.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stroke {
    Pen {
        erase: bool,
        first: (i32, i32),
        last: (i32, i32),
        /// Something was drawn: it is saved when the button is let go.
        drew: bool,
    },
    Shape {
        from: [f32; 2],
        shape: Option<Shape>,
    },
    /// Nothing more until the button is let go.
    Done,
}

type Step = (Vec<u32>, Vec<Shape>);

/// The canvas as it is, for the crosshair that is open.
pub(crate) struct Drawing {
    of: Option<Which>,
    /// What the profile had when this was read from or written to it.
    from: (String, String, Grid, bool),
    pixels: Pixels,
    shapes: Shapes,
    back: Vec<Step>,
    forth: Vec<Step>,
    stroke: Option<Stroke>,
    tool: Tool,
    mirror: Mirror,
    thickness: f32,
    no_guides: bool,
    help: bool,
    said: Option<(bool, f64)>,
    /// What is saved, read.
    saved: Vec<(String, Pixels, Shapes)>,
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            of: None,
            from: (String::new(), String::new(), Grid::One, true),
            pixels: Pixels::new(1),
            shapes: Shapes::new(1),
            back: Vec::new(),
            forth: Vec::new(),
            stroke: None,
            tool: Tool::Pen,
            mirror: Mirror::default(),
            thickness: 1.0,
            no_guides: false,
            help: false,
            said: None,
            saved: Vec::new(),
        }
    }
}

impl Drawing {
    fn read(&mut self, which: Which) {
        let all = CROSSHAIR.get();
        let p = all.profile(which);
        let now = (&p.image, &p.circles, p.grid, p.stretch);
        let from = (&self.from.0, &self.from.1, self.from.2, self.from.3);
        if self.of != Some(which) || now != from {
            self.of = Some(which);
            self.from = (p.image.clone(), p.circles.clone(), p.grid, p.stretch);
            (self.pixels, self.shapes) = (p.pixels(), p.shapes());
            self.back.clear();
            self.forth.clear();
            self.stroke = None;
        }
        if !all.general.saved.iter().eq(self.saved.iter().map(|s| &s.0)) {
            self.saved = all.general.saved.iter().map(|s| read_saved(s)).collect();
        }
    }

    fn write(&mut self) {
        let Some(which) = self.of else { return };
        CROSSHAIR.change(|all| all.profile_mut(which).write(&self.pixels, &self.shapes));
        let all = CROSSHAIR.get();
        let p = all.profile(which);
        (self.from.0, self.from.1) = (p.image.clone(), p.circles.clone());
    }

    fn now(&self) -> Step {
        (self.pixels.argb.clone(), self.shapes.list.clone())
    }
    /// Before something changes.
    fn step(&mut self) {
        self.back.push(self.now());
        if self.back.len() > STEPS {
            self.back.remove(0);
        }
        self.forth.clear();
    }
    fn go(&mut self, back: bool) {
        let now = self.now();
        let (from, to) = match back {
            true => (&mut self.back, &mut self.forth),
            false => (&mut self.forth, &mut self.back),
        };
        if let Some((argb, list)) = from.pop() {
            to.push(now);
            (self.pixels.argb, self.shapes.list) = (argb, list);
            self.write();
        }
    }
    fn clear(&mut self) {
        self.step();
        self.pixels.argb.fill(0);
        self.shapes.list.clear();
        self.write();
    }
    /// Another drawing in this one's place, on this canvas.
    fn replace(&mut self, pixels: &Pixels, shapes: &Shapes) {
        self.step();
        let (size, stretch) = (self.pixels.size, self.from.3);
        self.pixels = pixels.resized(size, stretch);
        self.shapes = shapes.resized(size, stretch);
        self.write();
    }
    fn is_empty(&self) -> bool {
        self.pixels.is_empty() && self.shapes.list.is_empty()
    }

    /// The cells from `a` to `b`, so that a quick hand leaves no gaps.
    fn paint(&mut self, a: (i32, i32), b: (i32, i32), argb: u32) {
        let last = self.pixels.size as i32 - 1;
        let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        for i in 0..=steps {
            let at = |a: i32, b: i32| a + ((b - a) as f32 * i as f32 / steps as f32).round() as i32;
            let (x, y) = (at(a.0, b.0), at(a.1, b.1));
            for Mirror(across, down) in self.mirror.ways() {
                let x = if across { last - x } else { x };
                let y = if down { last - y } else { y };
                self.pixels.set(x, y, argb);
            }
        }
    }

    /// The button went down at `at`, in cells.
    fn begin(&mut self, at: [f32; 2], erase: bool) {
        let cell = (at[0].floor() as i32, at[1].floor() as i32);
        self.stroke = Some(if self.tool == Tool::Pen {
            self.step();
            Stroke::Pen {
                erase,
                first: cell,
                last: cell,
                drew: false,
            }
        } else if erase {
            let near = |s: &&Shape| s.distance(at) <= s.thickness / 2.0 + 0.5;
            if let Some(hit) = self.shapes.list.iter().rev().find(near).copied() {
                self.step();
                let gone = self.mirror.shapes(hit, self.shapes.size);
                self.shapes.list.retain(|s| !gone.iter().any(|g| g.same(s)));
                self.write();
            }
            Stroke::Done
        } else {
            Stroke::Shape {
                from: at.map(half),
                shape: None,
            }
        });
    }

    /// It is still down, and the mouse at `at`.
    fn drag(&mut self, at: [f32; 2], pen: u32, straight: bool) {
        match &mut self.stroke {
            Some(Stroke::Pen {
                erase,
                first,
                last,
                drew,
            }) => {
                let mut cell = (at[0].floor() as i32, at[1].floor() as i32);
                if straight {
                    if (cell.0 - first.0).abs() >= (cell.1 - first.1).abs() {
                        cell.1 = first.1;
                    } else {
                        cell.0 = first.0;
                    }
                }
                let from = if straight { *first } else { *last };
                (*last, *drew) = (cell, true);
                let argb = if *erase { 0 } else { pen };
                self.paint(from, cell, argb);
            }
            Some(Stroke::Shape { from, shape }) => {
                let (dx, dy) = (at[0] - from[0], at[1] - from[1]);
                let (mut dx, mut dy, long) = (dx, dy, dx.hypot(dy));
                let form = if self.tool == Tool::Circle {
                    Form::Circle {
                        at: *from,
                        radius: long,
                    }
                } else {
                    if straight {
                        let turn = (dy.atan2(dx) / FRAC_PI_4).round() * FRAC_PI_4;
                        (dy, dx) = turn.sin_cos();
                        (dx, dy) = (dx * long, dy * long);
                    }
                    Form::Line {
                        from: *from,
                        to: [half(from[0] + dx), half(from[1] + dy)],
                    }
                };
                *shape = Some(Shape {
                    form,
                    thickness: self.thickness,
                    argb: pen,
                });
            }
            Some(Stroke::Done) | None => {}
        }
    }

    fn end(&mut self) {
        match self.stroke.take() {
            Some(Stroke::Pen { drew: true, .. }) => self.write(),
            Some(Stroke::Shape {
                shape: Some(shape), ..
            }) if shape.extent() >= SMALLEST => {
                self.step();
                let all = self.mirror.shapes(shape, self.shapes.size);
                self.shapes.list.extend(all);
                self.write();
            }
            _ => {}
        }
    }

    fn saved_as(&self) -> String {
        let image = self.pixels.to_base64();
        match self.shapes.list.is_empty() {
            true => image,
            false => format!("{image}|{}", self.shapes.encode()),
        }
    }
}

/// The nearest corner or middle of a cell.
fn half(v: f32) -> f32 {
    (v * 2.0).round() / 2.0
}

fn read_saved(text: &str) -> (String, Pixels, Shapes) {
    let (image, shapes) = text.split_once('|').unwrap_or((text, ""));
    let pixels = Pixels::from_base64(image).unwrap_or_else(|| Pixels::new(15));
    let shapes = Shapes::decode(shapes).unwrap_or_else(|| Shapes::new(pixels.size));
    (text.to_owned(), pixels, shapes)
}

/// The rows a `width` takes `count` squares in, and how many are in each.
fn rows(count: usize, side: f32, gap: f32, width: f32) -> (usize, usize) {
    let each = (((width + gap) / (side + gap)) as usize).max(1);
    (count.div_ceil(each), each)
}

fn fitting(cells: usize) -> usize {
    PRESETS.iter().filter(|p| p.size() <= cells).count()
}

fn draw_pixels(ui: &mut Ui, pixels: &Pixels, [x, y, w, _]: Rect) {
    let cell = w / pixels.size as f32;
    for (i, row) in pixels.argb.chunks_exact(pixels.size).enumerate() {
        let mut at = 0;
        for run in row.chunk_by(|a, b| a == b) {
            let left = x + at as f32 * cell;
            at += run.len();
            if run[0] >> 24 != 0 {
                let rect = [left, y + i as f32 * cell, run.len() as f32 * cell, cell];
                ui.c.rect(rect, 0.0, run[0]);
            }
        }
    }
}

fn draw_shapes(ui: &mut Ui, shapes: &[Shape], (x, y): (f32, f32), cell: f32) {
    let on = |[a, b]: [f32; 2]| (x + a * cell, y + b * cell);
    for shape in shapes {
        let width = shape.thickness * cell;
        match shape.form {
            Form::Circle { at, radius } => {
                let outer = radius * cell + width / 2.0;
                if radius * cell <= width / 2.0 {
                    ui.c.circle(on(at), outer, shape.argb);
                } else {
                    ui.c.arc(on(at), (outer, outer), (0.0, 360.0), width, shape.argb);
                }
            }
            Form::Line { from, to } => ui.c.stroke(on(from), on(to), width, shape.argb),
        }
    }
}

/// What the editor or strip `name` takes, `w` wide.
pub(crate) fn height(module: &dyn Module, name: &str, key: &str, w: f32) -> f32 {
    match name {
        "crosshair" => {}
        "snow" => return SNOW + 2.0 * PAD,
        _ => return STRIP + 2.0 * PAD,
    }
    let grid = Which::of(key).map_or(Grid::One, |w| CROSSHAIR.get().profile(w).grid);
    debug_assert_eq!(module.id(), CROSSHAIR.about().id);
    let (rows, _) = rows(fitting(grid.cells()), PRESET, 6.0, w - 2.0 * PAD);
    PAD + CANVAS + 2.0 * (SMALL_H + GAP) + GAP + 24.0 + rows as f32 * (PRESET + 6.0) + PAD
}

impl Hub {
    /// The canvas's left and top and the side of a cell, once it was drawn.
    pub fn canvas_at(&self) -> [f32; 3] {
        let [x, y, w, _] = self.mem.marks.get("canvas").copied().unwrap_or_default();
        [x, y, w / self.drawing.pixels.size as f32]
    }

    pub(crate) fn drawn(
        &mut self,
        ui: &mut Ui,
        target: Target,
        name: &'static str,
        rect: Rect,
        enabled: bool,
    ) {
        let [x, y, w, h] = rect;
        let inner = [x + PAD, y + PAD, w - 2.0 * PAD, h - 2.0 * PAD];
        match (name, Which::of(target.key)) {
            ("crosshair", Some(which)) => self.crosshair(ui, target, which, inner, enabled),
            ("snow", _) => self.snowing(ui, inner),
            _ => strip(ui, name, None, inner),
        }
    }

    /// The middle of the screen as a menu with the snow behind it has it.
    fn snowing(&mut self, ui: &mut Ui, rect: Rect) {
        for (button, right) in [(Mouse::Left, false), (Mouse::Right, true)] {
            if ui.pressed(button) && ui.over(rect) {
                self.stirred = Some(right);
            }
            if ui.released(button) && self.stirred == Some(right) {
                self.stirred = None;
            }
        }
        let stirred = self.stirred;
        ui.clip(rect, |ui| {
            let at = |p: (f32, f32)| <[f32; 2]>::from(ui.c.place.to_gui(p));
            let [x, y, w, h] = rect;
            let middle = at((x + w / 2.0, y + h / 2.0));
            let mouse = at(ui.mouse);
            let from = [
                middle[0] - ui.c.batch.width / 2.0,
                middle[1] - ui.c.batch.height / 2.0,
            ];
            ui.c.rect(rect, 0.0, 0xC810_1010);
            let cursor = Cursor {
                at: [mouse[0] - from[0], mouse[1] - from[1]],
                left: stirred == Some(false),
                right: stirred == Some(true),
            };
            self.snow.preview(ui.c.batch, ui.c.atlas, from, cursor);
        });
    }

    fn crosshair(&mut self, ui: &mut Ui, target: Target, which: Which, rect: Rect, enabled: bool) {
        self.drawing.read(which);
        let of = target.id();
        let [x, y, w, _] = rect;
        self.canvas(ui, of, [x, y, CANVAS, CANVAS], enabled);
        let side = x + CANVAS + 12.0;
        self.beside(ui, of, which, [side, y, BUTTONS, CANVAS], enabled);
        let right = side + BUTTONS + 12.0;
        let room = x + w - right;
        if room >= SAVED {
            strip(ui, "crosshair", Some(which), [right, y, room, STRIP]);
            let below = y + STRIP + 12.0;
            self.saved(ui, of, [right, below, room, y + CANVAS - below], enabled);
        }

        let mut y = y + CANVAS + GAP;
        let label = |ui: &mut Ui, text: &str, y: f32| {
            let mid = (x, y + SMALL_H / 2.0);
            ui.text(text, mid, SMALL, Align::Left, ui.t.muted);
        };
        label(ui, "Tool", y);
        let d = &mut self.drawing;
        let tools = [Tool::Pen, Tool::Circle, Tool::Line];
        let bar = [x + 52.0, y, 240.0, SMALL_H];
        let names = ["Pen", "Circle", "Line"];
        if let Some(i) = ui.segments(id((of, "tool")), bar, &names, d.tool as usize, enabled) {
            d.tool = tools[i];
        }
        if d.tool != Tool::Pen {
            let left = x + 316.0;
            ui.text(
                "Thickness",
                (left, y + SMALL_H / 2.0),
                SMALL,
                Align::Left,
                ui.t.muted,
            );
            let names = THICKNESSES.map(|t| t.to_string());
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let at = THICKNESSES.iter().position(|t| *t == d.thickness);
            let bar = [left + 72.0, y, 240.0, SMALL_H];
            let of = id((of, "thickness"));
            if let Some(i) = ui.segments(of, bar, &names, at.unwrap_or(1), enabled) {
                d.thickness = THICKNESSES[i];
            }
        }
        y += SMALL_H + GAP;
        label(ui, "Mirror", y);
        let at = MIRRORS.iter().position(|m| *m == d.mirror).unwrap_or(0);
        let names = ["None", "Horizontal", "Vertical", "Quadrant"];
        let bar = [x + 52.0, y, 400.0, SMALL_H];
        if let Some(i) = ui.segments(id((of, "mirror")), bar, &names, at, enabled) {
            d.mirror = MIRRORS[i];
        }
        y += SMALL_H + GAP;
        ui.text("Presets", (x, y + 10.0), SMALL, Align::Left, ui.t.muted);
        y += 24.0;
        let cells = d.pixels.size;
        let (_, each) = rows(fitting(cells), PRESET, 6.0, w);
        for (i, preset) in PRESETS.iter().filter(|p| p.size() <= cells).enumerate() {
            let step = PRESET + 6.0;
            let at = [
                x + (i % each) as f32 * step,
                y + (i / each) as f32 * step,
                PRESET,
                PRESET,
            ];
            if !ui.seen(at) {
                continue;
            }
            let pixels = preset.pixels(cells);
            if tile(ui, id((of, "preset", i)), at, preset.name, enabled) {
                d.replace(&pixels, &Shapes::new(pixels.size));
            }
            draw_pixels(ui, &pixels, [at[0] + 4.0, at[1] + 4.0, 40.0, 40.0]);
        }
    }

    fn canvas(&mut self, ui: &mut Ui, of: Id, rect: Rect, enabled: bool) {
        let d = &mut self.drawing;
        let pen = CROSSHAIR.get().general.pen.now();
        let of = id((of, "canvas"));
        ui.mark("canvas", rect);
        let [x, y, w, _] = rect;
        let cells = d.pixels.size;
        let cell = w / cells as f32;
        let over = enabled && ui.over(rect);
        let at = [(ui.mouse.0 - x) / cell, (ui.mouse.1 - y) / cell];
        let erase = ui.pressed(Mouse::Right);
        if over && (ui.pressed(Mouse::Left) || erase) {
            ui.mem.held = Some(of);
            d.begin(at, erase);
        }
        if ui.mem.held == Some(of) {
            d.drag(at, pen, ui.modifiers & SHIFT != 0);
        }
        if d.stroke.is_some()
            && (ui.mem.held != Some(of) || ui.released(Mouse::Left) || ui.released(Mouse::Right))
        {
            d.end();
        }
        if over && ui.mem.edit.is_none() && d.stroke.is_none() {
            let mut key = |name: &str| ui.take_key(&format!("key.keyboard.{name}"), 0);
            if key("delete") {
                d.clear();
            }
            if key("s") {
                d.no_guides ^= true;
            }
            if key("z") {
                d.go(true);
            }
            if key("y") {
                d.go(false);
            }
            if key("w") {
                let at = MIRRORS.iter().position(|m| *m == d.mirror).unwrap_or(0);
                d.mirror = MIRRORS[(at + 1) % 4];
            }
            if key("c") {
                d.tool = match d.tool {
                    Tool::Pen => Tool::Circle,
                    Tool::Circle => Tool::Line,
                    Tool::Line => Tool::Pen,
                };
            }
        }

        ui.c.rect(rect, 0.0, 0xFF3A_3A3E);
        // Two cells to a square where they would be too small to see.
        let squares = if cells > 32 { cells.div_ceil(2) } else { cells };
        let square = cell * if cells > 32 { 2.0 } else { 1.0 };
        ui.clip(rect, |ui| {
            for i in (0..squares * squares).filter(|i| (i / squares + i % squares) % 2 == 1) {
                let (left, top) = ((i % squares) as f32 * square, (i / squares) as f32 * square);
                ui.c.rect([x + left, y + top, square, square], 0.0, 0xFF48_484D);
            }
            draw_pixels(ui, &d.pixels, rect);
            draw_shapes(ui, &d.shapes.list, (x, y), cell);
            if let Some(Stroke::Shape {
                shape: Some(shape), ..
            }) = d.stroke
            {
                draw_shapes(ui, &d.mirror.shapes(shape, cells), (x, y), cell);
            }
            let (right, bottom) = (x + w, y + w);
            if cells <= 32 {
                let ink = fade(ui.t.text, 0.08);
                for i in 1..cells {
                    let by = i as f32 * cell;
                    ui.c.stroke((x + by, y), (x + by, bottom), 1.0, ink);
                    ui.c.stroke((x, y + by), (right, y + by), 1.0, ink);
                }
            }
            if !d.no_guides {
                let (ink, mid) = (fade(ui.t.accent, 0.35), w / 2.0);
                ui.c.stroke((x + mid, y), (x + mid, bottom), 1.5, ink);
                ui.c.stroke((x, y + mid), (right, y + mid), 1.5, ink);
                ui.c.stroke((x, y), (right, bottom), 1.0, ink);
                ui.c.stroke((right, y), (x, bottom), 1.0, ink);
            }
        });
        ui.c.border(rect, 0.0, ui.t.border);
        if d.help {
            let sheet = [x + 8.0, y + 8.0, w - 16.0, w - 16.0];
            ui.sheet(sheet);
            for (i, (key, does)) in HELP.iter().enumerate() {
                let mid = y + 27.0 + i as f32 * 25.0;
                ui.key_hint(key, (x + 18.0, mid), Align::Left);
                ui.text(does, (x + 100.0, mid), SMALL, Align::Left, ui.t.text);
            }
        }
    }

    /// The buttons right of the canvas.
    fn beside(&mut self, ui: &mut Ui, of: Id, which: Which, rect: Rect, enabled: bool) {
        let [x, y, w, h] = rect;
        let step = SMALL_H + GAP;
        let half = (w - GAP) / 2.0;
        let cell = |row: usize, right: bool| {
            let left = if right { x + half + GAP } else { x };
            [left, y + row as f32 * step, half, SMALL_H]
        };
        let whole = |row: usize| [x, y + row as f32 * step, w, SMALL_H];
        let button = |ui: &mut Ui, rect: Rect, label: &'static str, on: bool| {
            ui.button(
                id((of, label)),
                rect,
                label,
                None,
                Look::Plain,
                on && enabled,
            )
        };
        let d = &mut self.drawing;
        if button(ui, cell(0, false), "Undo", !d.back.is_empty()) {
            d.go(true);
        }
        if button(ui, cell(0, true), "Redo", !d.forth.is_empty()) {
            d.go(false);
        }
        if button(ui, cell(1, false), "Clear", !d.is_empty()) {
            d.clear();
        }
        if button(ui, cell(1, true), "Reset", true) {
            let first = Pixels::load(which.first(), 15, false);
            d.replace(&first, &Shapes::new(15));
        }
        if button(ui, whole(3), "Save", !d.is_empty()) {
            let new = d.saved_as();
            CROSSHAIR.change(|all| {
                if !all.general.saved.contains(&new) {
                    all.general.saved.push(new);
                }
            });
        }
        if button(ui, cell(4, false), "Copy", true) {
            let code = crosshair::export(CROSSHAIR.get().profile(which));
            ui.host.clipboard().set(&code);
            d.said = Some((true, ui.now));
        }
        if button(ui, cell(4, true), "Paste", true) {
            let code = ui.host.clipboard().get();
            let known = crosshair::import(&code, which);
            d.said = (!known).then_some((false, ui.now));
            if !known {
                ui.mem.sound(Sound::Error);
            }
        }
        let info = [x, y + h - 28.0, 28.0, 28.0];
        if ui.icon_button(id((of, "help")), info, "info", 18.0, "The keys", enabled) {
            d.help ^= true;
        }
        if let Some((fine, _)) = d.said.filter(|(_, at)| ui.now - at < SAID) {
            let (text, ink) = match fine {
                true => ("Copied", ui.t.text),
                false => ("That is no crosshair code", ui.t.muted),
            };
            ui.text(text, (x + 36.0, y + h - 14.0), SMALL, Align::Left, ink);
        }
        self.colour_button(ui, Target::new(&CROSSHAIR, "pen"), whole(2), enabled);
    }

    fn saved(&mut self, ui: &mut Ui, of: Id, rect: Rect, enabled: bool) {
        let [x, y, w, h] = rect;
        let d = &mut self.drawing;
        if d.saved.is_empty() {
            let text = "Crosshairs you save are kept here.";
            ui.text(text, (x, y + 10.0), SMALL, Align::Left, ui.t.muted);
            return;
        }
        let (count, each) = rows(d.saved.len(), SAVED, GAP, w);
        let (mut load, mut remove) = (None, None);
        let list = |ui: &mut Ui, top: f32| {
            for (i, (_, pixels, shapes)) in d.saved.iter().enumerate() {
                let step = SAVED + GAP;
                let at = [
                    x + (i % each) as f32 * step,
                    top + (i / each) as f32 * step,
                    SAVED,
                    SAVED,
                ];
                if !ui.seen(at) {
                    continue;
                }
                // Before the tile, so that the bin takes the click.
                let bin = [at[0] + SAVED - 26.0, at[1] + 2.0, 24.0, 24.0];
                let on_bin = ui.over(bin);
                if tile(ui, id((of, "saved", i)), at, "", enabled && !on_bin) {
                    load = Some((pixels.clone(), shapes.clone()));
                }
                let art = [at[0] + 14.0, at[1] + 14.0, SAVED - 28.0, SAVED - 28.0];
                draw_pixels(ui, pixels, art);
                draw_shapes(
                    ui,
                    &shapes.list,
                    (art[0], art[1]),
                    art[2] / shapes.size as f32,
                );
                let of = id((of, "remove", i));
                if (ui.over(at) || on_bin)
                    && ui.icon_button(of, bin, "trash", 14.0, "Remove", enabled)
                {
                    remove = Some(i);
                }
            }
            top + count as f32 * (SAVED + GAP)
        };
        ui.scroll(id((of, "saved")), [x, y, w, h], list);
        if let Some((pixels, shapes)) = load {
            d.replace(&pixels, &shapes);
        }
        if let Some(i) = remove {
            CROSSHAIR.change(|all| {
                all.general.saved.remove(i);
            });
        }
    }
}

/// A small box to press, with something drawn in it after.
fn tile(ui: &mut Ui, of: Id, rect: Rect, tip: &str, enabled: bool) -> bool {
    let clicked = enabled && ui.touch(of, rect).clicked;
    let lit = ui.flag(id((of, "lit")), enabled && ui.over(rect));
    ui.c.rect(rect, SM, ui.t.control);
    let line = colour::mix(ui.t.border, ui.t.accent, lit);
    ui.c.border(rect, SM, line);
    if !tip.is_empty() {
        ui.tip(rect, tip);
    }
    if clicked {
        ui.mem.sound(Sound::Click);
    }
    clicked
}

/// A crosshair over dark to light and over a few blocks; it follows the mouse.
fn strip(ui: &mut Ui, name: &str, which: Option<Which>, rect: Rect) {
    let [x, y, w, h] = rect;
    let all = CROSSHAIR.get();
    let side = (w / GROUND.len() as f32).min(h * 0.5);
    let ground = y + h - side;
    ui.clip(rect, |ui| {
        ui.c.sweep([x, y, w, h - side], 0xFF00_0000, 0xFFFF_FFFF);
        let each = w / GROUND.len() as f32;
        for (i, (block, tint)) in GROUND.iter().enumerate() {
            let tiles = (each / side).ceil() as usize;
            for t in 0..tiles {
                let left = x + each * i as f32 + side * t as f32;
                let part = ((x + each * (i + 1) as f32 - left) / side).min(1.0);
                let at = [left, ground, side * part, side];
                let name = format!("block/{block}");
                if !ui.c.picture(&name, [0.0, 0.0, part, 1.0], at, *tint) {
                    ui.c.rect(at, 0.0, fade(ui.t.text, 0.1 + 0.15 * i as f32));
                }
            }
        }
        let at = match ui.over(rect) {
            true => ui.mouse,
            false => (x + w / 2.0, ground),
        };
        let place = ui.c.place;
        let (gx, gy) = place.to_gui(at);
        let gui = place.gui;
        let centre = [gx * gui, gy * gui];
        // As large as it is in the game at this window's size.
        let view = View {
            screen: [1920.0, 1080.0].map(|v| v * place.scale * gui),
            gui: gui.round().max(1.0),
        };
        let (batch, atlas) = (&mut *ui.c.batch, ui.c.atlas);
        match (name, which) {
            (_, Some(which)) => {
                let quads = crosshair::preview(which, view, centre);
                paint::quads(batch, atlas, gui, &quads);
            }
            ("indicator", _) => {
                let filled = (ui.now % 1.5) as f32;
                let bars = all.indicator.preview(centre, view, filled);
                paint::bars(batch, atlas, gui, &bars);
            }
            ("axes", _) => {
                let quads = all.axes.preview(centre, view.screen[1], view.gui);
                paint::quads(batch, atlas, gui, &quads);
            }
            _ => {
                let own = crosshair::preview_vanilla(view, centre);
                paint::sprite(batch, atlas, gui, &own);
            }
        }
    });
    ui.c.border(rect, 0.0, ui.t.border);
}
