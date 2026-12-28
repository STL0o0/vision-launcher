//! The HUDs themselves: picking, moving and resizing them, and the lines that help with it.
use super::{Do, Editor, snap};
use crate::{
    PREFS,
    canvas::{Align, CAPTION, Rect, SMALL, inset, inside, overlap},
    shell::Hub,
    theme::{MD, SM, fade},
    ui::{Mouse, QUICK, Sound, Ui, id},
    widgets::Look,
};
use snap::{Feedback, Gap, Snapper};
use vision_config::{
    Module, Value,
    keybind::{ALT, CTRL, SHIFT},
};
use vision_hud::{LAYER, Piece};

/// What the mouse is in the middle of.
#[derive(Default)]
pub enum Doing {
    #[default]
    Nothing,
    /// Pressed on a HUD, which becomes a click or a move.
    Press {
        id: u32,
        at: (f32, f32),
    },
    Move(Box<Move>),
    Resize(Box<Resize>),
    Marquee {
        from: (f32, f32),
        had: Vec<u32>,
    },
    /// The bar or the panel is dragged, with the mouse this far into it.
    Bar((f32, f32)),
    Panel((f32, f32)),
}

pub struct Move {
    /// What is moved, where it was and what it was held by.
    from: Vec<(&'static Piece, Rect, vision_hud::Place)>,
    all: Rect,
    grabbed: Rect,
    at: (f32, f32),
    by: (f32, f32),
    snapper: Snapper,
    snapped: bool,
    feedback: Feedback,
}

pub struct Resize {
    piece: &'static Piece,
    before: vision_hud::State,
    rect: Rect,
    /// GUI pixels to one of the widget's.
    scale: f32,
    /// Whether the left and the top edge are the ones that move.
    left: bool,
    top: bool,
}

/// The game's own HUD on a screen this big, for the outlines.
pub fn vanilla((w, h): (f32, f32)) -> [(&'static str, Rect); 9] {
    let (mid, sidebar) = (w / 2.0, 96.0);
    [
        ("Hotbar", [mid - 91.0, h - 22.0, 182.0, 22.0]),
        ("Experience", [mid - 91.0, h - 29.0, 182.0, 5.0]),
        ("Health", [mid - 91.0, h - 39.0, 81.0, 9.0]),
        ("Hunger", [mid + 10.0, h - 39.0, 81.0, 9.0]),
        ("Armour", [mid - 91.0, h - 49.0, 81.0, 9.0]),
        ("Boss bar", [mid - 91.0, 3.0, 182.0, 14.0]),
        ("Effects", [w - 50.0, 1.0, 49.0, 24.0]),
        (
            "Scoreboard",
            [w - sidebar - 1.0, h / 2.0 - 60.0, sidebar, 90.0],
        ),
        ("Chat", [0.0, h - 130.0, 324.0, 90.0]),
    ]
}

fn pixels(length: f32) -> String {
    let tenths = (length.abs() * 10.0).round();
    if tenths % 10.0 == 0.0 {
        format!("{}", tenths / 10.0)
    } else {
        format!("{:.1}", tenths / 10.0)
    }
}

/// A rect of the screen in design pixels.
fn on_board(ui: &Ui, [x, y, w, h]: Rect) -> Rect {
    let (x, y) = ui.c.place.to_design((x, y));
    let scale = ui.c.place.scale;
    [x, y, w / scale, h / scale]
}

fn dashed(ui: &mut Ui, from: (f32, f32), to: (f32, f32), (on, off): (f32, f32), ink: u32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx.hypot(dy);
    if long < 0.5 {
        return;
    }
    let (dx, dy) = (dx / long, dy / long);
    let mut at = 0.0;
    while at < long {
        let end = (at + on).min(long);
        let point = |at: f32| (from.0 + dx * at, from.1 + dy * at);
        ui.c.stroke(point(at), point(end), 1.0, ink);
        at += on + off;
    }
}

fn dashed_box(ui: &mut Ui, [x, y, w, h]: Rect, dash: (f32, f32), ink: u32) {
    let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    for i in 0..4 {
        dashed(ui, corners[i], corners[(i + 1) % 4], dash, ink);
    }
}

/// A few words on a small plate with its middle at `at`.
fn badge(ui: &mut Ui, text: &str, at: (f32, f32), back: u32, ink: u32) {
    let w = ui.c.width(text, CAPTION) + 10.0;
    let [bx, by, bw, bh] = ui.bounds;
    let x = (at.0 - w / 2.0).clamp(bx, (bx + bw - w).max(bx));
    let y = (at.1 - 8.0).clamp(by, (by + bh - 16.0).max(by));
    ui.c.rect([x, y, w, 16.0], 3.0, back);
    ui.text(text, (x + w / 2.0, y + 8.0), CAPTION, Align::Centre, ink);
}

fn gap(ui: &mut Ui, gap: Gap, dash: bool, line: u32, back: u32, ink: u32) {
    let (a, b) = (ui.c.place.to_design(gap.from), ui.c.place.to_design(gap.to));
    if dash {
        dashed(ui, a, b, (3.0, 3.0), line);
    } else {
        ui.c.stroke(a, b, 1.0, line);
        ui.c.circle(a, 2.0, line);
        ui.c.circle(b, 2.0, line);
    }
    let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    badge(ui, &pixels(gap.length()), mid, back, ink);
}

const DASH: (f32, f32) = (4.0, 3.0);
/// How far from a corner the mouse takes it.
const HANDLE: f32 = 7.0;

impl Editor {
    /// The uppermost HUD at a point of the screen; one that is picked before any over it.
    fn at(&self, mouse: (f32, f32)) -> Option<u32> {
        let mut over = self
            .shown
            .iter()
            .rev()
            .filter(|s| inside(inset(s.rect, -1.0), mouse))
            .map(|s| s.piece.id);
        let first = over.next()?;
        if self.picked.contains(&first) {
            return Some(first);
        }
        Some(over.find(|id| self.picked.contains(id)).unwrap_or(first))
    }

    fn picked_box(&self) -> Option<Rect> {
        snap::union(self.picked.iter().filter_map(|id| self.rect(*id)))
    }

    /// Everything else on the screen, for a drag of `moved`.
    fn snapper(&self, moved: &[u32]) -> Snapper {
        let others = self.shown.iter().filter(|s| !moved.contains(&s.piece.id));
        let mut rects: Vec<Rect> = others.map(|s| s.rect).collect();
        if self.vanilla {
            rects.extend(vanilla(self.screen).map(|v| v.1));
        }
        Snapper::new(self.screen, rects)
    }

    /// The picked ones that can move on their own: one tied to another of them follows it.
    fn movers(&self) -> Vec<(&'static Piece, Rect, vision_hud::Place)> {
        let pieces = self.pieces().into_iter();
        pieces
            .filter_map(|piece| {
                let state = piece.state();
                let follows = state.place.tie.is_some_and(|t| self.picked.contains(&t.to));
                let rect = self.rect(piece.id)?;
                (!state.locked && !follows).then_some((piece, rect, state.place))
            })
            .collect()
    }

    fn put(&self, piece: &Piece, [x, y, w, h]: Rect) {
        let tied = piece.state().place.tie.and_then(|tie| self.rect(tie.to));
        piece.change(|state| {
            if let (Some(tie), Some([tx, ty, tw, th])) = (&mut state.place.tie, tied) {
                tie.away = (
                    (x + tie.own.0 * w - tx - tie.theirs.0 * tw).round(),
                    (y + tie.own.1 * h - ty - tie.theirs.1 * th).round(),
                );
            }
            state.place.put((x, y), (w, h), self.screen);
        });
    }

    fn begin_move(&mut self, grabbed: u32, at: (f32, f32)) {
        let from = self.movers();
        let Some(all) = snap::union(from.iter().map(|f| f.1)) else {
            self.doing = Doing::Nothing;
            return;
        };
        self.doing = Doing::Move(Box::new(Move {
            grabbed: self.rect(grabbed).unwrap_or(all),
            all,
            at,
            by: (0.0, 0.0),
            snapper: self.snapper(&self.picked),
            snapped: false,
            feedback: Feedback::default(),
            from,
        }));
    }

    fn go_on_moving(&self, drag: &mut Move, mouse: (f32, f32), free: bool) {
        let raw = (mouse.0 - drag.at.0, mouse.1 - drag.at.1);
        let reach = PREFS.get().snap;
        drag.snapped = !free;
        drag.by = if free {
            raw
        } else {
            let (all, grabbed) = (drag.all, drag.grabbed);
            drag.snapper.drag(all, grabbed, raw, reach, self.grid)
        };
        drag.feedback = drag.snapper.feedback(snap::moved(drag.all, drag.by), !free);
        for (piece, rect, _) in &drag.from {
            piece.change(|state| state.place.held = (None, None));
            self.put(piece, snap::moved(*rect, drag.by));
        }
    }

    /// Whatever a HUD lies on a line with now is what it is held by from here on.
    fn end_move(&self, drag: &Move) {
        for (piece, rect, before) in &drag.from {
            let to = snap::moved(*rect, drag.by);
            let held = |axis: usize, was: Option<f32>, by: f32| {
                let line = drag.snapped.then(|| drag.snapper.held(to, axis)).flatten();
                line.or(if by == 0.0 { was } else { None })
            };
            let held = (
                held(0, before.held.0, drag.by.0),
                held(1, before.held.1, drag.by.1),
            );
            piece.change(|state| state.place.held = held);
            self.put(piece, to);
        }
    }

    pub(super) fn cancel(&mut self) {
        match std::mem::take(&mut self.doing) {
            Doing::Move(drag) => {
                for (piece, _, before) in &drag.from {
                    piece.change(|state| state.place = *before);
                }
            }
            Doing::Resize(resize) => resize.piece.change(|state| *state = resize.before),
            _ => {}
        }
    }

    fn resize(&self, resize: &Resize, mouse: (f32, f32), free: bool) {
        let [x, y, w, h] = resize.rect;
        let fixed = (
            if resize.left { x + w } else { x },
            if resize.top { y + h } else { y },
        );
        let out = |at: f32, fixed: f32, back: bool| if back { fixed - at } else { at - fixed };
        let (tw, th) = (
            out(mouse.0, fixed.0, resize.left).max(1.0),
            out(mouse.1, fixed.1, resize.top).max(1.0),
        );
        let kind = resize.piece.kind;
        let number = |key: &str| {
            let value = resize.before.values.get(key).and_then(Value::as_number);
            value.unwrap_or(1.0) as f32
        };
        let size = if free {
            let (w, h) = (
                (tw / resize.scale).max(kind.least.0).round(),
                (th / resize.scale).max(kind.least.1).round(),
            );
            resize.piece.set("fixed", Value::Bool(true));
            resize.piece.set("width", Value::Number(w.into()));
            resize.piece.set("height", Value::Number(h.into()));
            (w * resize.scale, h * resize.scale)
        } else {
            // As far along the diagonal as the mouse is.
            let by = (tw * w + th * h) / (w * w + h * h);
            let was = number("scale");
            let scale = ((was * by).clamp(0.5, 4.0) * 20.0).round() / 20.0;
            for key in ["fixed", "width", "height"] {
                if let Some(value) = resize.before.values.get(key) {
                    resize.piece.set(key, value.clone());
                }
            }
            resize.piece.set("scale", Value::Number(scale.into()));
            (w * scale / was, h * scale / was)
        };
        let at = (
            if resize.left {
                fixed.0 - size.0
            } else {
                fixed.0
            },
            if resize.top {
                fixed.1 - size.1
            } else {
                fixed.1
            },
        );
        self.put(resize.piece, [at.0, at.1, size.0, size.1]);
    }
}

impl Hub {
    /// One more pixel this way, for every HUD picked.
    pub(super) fn nudge(&mut self, by: (f32, f32)) {
        for (piece, rect, _) in self.editor.movers() {
            piece.change(|state| state.place.held = (None, None));
            self.editor.put(piece, snap::moved(rect, by));
        }
    }

    pub(super) fn align(&mut self, axis: usize, share: f32) {
        // Each group moves as one.
        let mut units: Vec<Vec<u32>> = Vec::new();
        for id in &self.editor.picked {
            if !units.iter().any(|u| u.contains(id)) {
                units.push(self.editor.unit(*id));
            }
        }
        let editor = &self.editor;
        let boxes: Vec<(Vec<u32>, Rect)> = units
            .into_iter()
            .filter_map(|unit| {
                let rect = snap::union(unit.iter().filter_map(|id| editor.rect(*id)))?;
                Some((unit, rect))
            })
            .collect();
        let (w, h) = editor.screen;
        let to = match boxes.len() {
            0 => return,
            1 => [0.0, 0.0, w, h],
            _ => snap::union(boxes.iter().map(|b| b.1)).unwrap_or_default(),
        };
        for (unit, rect) in boxes {
            let mut by = [0.0; 2];
            by[axis] = to[axis] + share * (to[axis + 2] - rect[axis + 2]) - rect[axis];
            for (piece, from, _) in editor.movers() {
                if !unit.contains(&piece.id) {
                    continue;
                }
                piece.change(|state| {
                    let held = if unit.len() == 1 { Some(share) } else { None };
                    if axis == 0 {
                        state.place.held.0 = held;
                    } else {
                        state.place.held.1 = held;
                    }
                });
                editor.put(piece, snap::moved(from, (by[0], by[1])));
            }
        }
    }

    pub(super) fn board(&mut self, ui: &mut Ui) {
        self.editor.picked.retain(|id| LAYER.find(*id).is_some());
        let whole = ui.bounds;
        let mouse = ui.c.place.to_gui(ui.mouse);
        let (alt, ctrl, shift) = (
            ui.modifiers & ALT != 0,
            ui.modifiers & CTRL != 0,
            ui.modifiers & SHIFT != 0,
        );
        let over = ui.over(whole);
        let hover = over.then(|| self.editor.at(mouse)).flatten();
        self.lines(ui);

        // The mouse. What is drawn after this shows where it has got to.
        if over && ui.pressed(Mouse::Left) {
            self.press(ui, hover, mouse, ctrl, shift);
        }
        if over && ui.pressed(Mouse::Right) && matches!(self.editor.doing, Doing::Nothing) {
            self.editor.attaching = false;
            match hover {
                Some(id) if !self.editor.picked.contains(&id) => {
                    self.editor.picked = self.editor.unit(id);
                }
                _ => {}
            }
            self.hud_menu(ui, hover.is_some());
        }
        let mut doing = std::mem::take(&mut self.editor.doing);
        let let_go = ui.released(Mouse::Left);
        match &mut doing {
            Doing::Press { id: hud, at } => {
                let (hud, at) = (*hud, *at);
                let far = (mouse.0 - at.0).hypot(mouse.1 - at.1);
                if far * ui.c.place.gui > 3.0 {
                    self.editor.begin_move(hud, at);
                    doing = std::mem::take(&mut self.editor.doing);
                } else if let_go {
                    self.click(ui, hud, ctrl || shift);
                    doing = Doing::Nothing;
                }
            }
            Doing::Move(drag) => {
                self.editor.go_on_moving(drag, mouse, alt);
                if let_go {
                    self.editor.end_move(drag);
                    doing = Doing::Nothing;
                }
            }
            Doing::Resize(resize) => {
                self.editor.resize(resize, mouse, shift);
                if let_go {
                    doing = Doing::Nothing;
                }
            }
            Doing::Marquee { from, had } => {
                let area = [
                    from.0.min(mouse.0),
                    from.1.min(mouse.1),
                    (from.0 - mouse.0).abs(),
                    (from.1 - mouse.1).abs(),
                ];
                let mut picked = had.clone();
                for shown in &self.editor.shown {
                    let part = overlap(area, shown.rect);
                    if part[2] > 0.0 && part[3] > 0.0 && !shown.piece.state().locked {
                        for id in self.editor.unit(shown.piece.id) {
                            if !picked.contains(&id) {
                                picked.push(id);
                            }
                        }
                    }
                }
                self.editor.picked = picked;
                let area = on_board(ui, area);
                ui.c.rect(area, 0.0, fade(ui.t.accent, 0.15));
                ui.c.outline(area, 0.0, 1.0, ui.t.accent);
                if let_go {
                    doing = Doing::Nothing;
                }
            }
            _ => {}
        }
        self.editor.doing = doing;
        self.outlines(ui, hover, alt);
        self.actions(ui);
        self.hint(ui, hover);
    }

    fn press(
        &mut self,
        ui: &mut Ui,
        hover: Option<u32>,
        mouse: (f32, f32),
        ctrl: bool,
        shift: bool,
    ) {
        if self.editor.attaching {
            self.attach(ui, hover);
            return;
        }
        if let Some(resize) = self.corner(ui) {
            self.editor.doing = Doing::Resize(Box::new(resize));
            return;
        }
        let editor = &mut self.editor;
        let Some(hud) = hover else {
            if !(shift || ctrl) {
                editor.picked.clear();
                editor.entered = None;
            }
            editor.doing = Doing::Marquee {
                from: mouse,
                had: editor.picked.clone(),
            };
            return;
        };
        let unit = editor.unit(hud);
        if ctrl && editor.picked.contains(&hud) {
            editor.picked.retain(|id| !unit.contains(id));
            return;
        }
        if !editor.picked.contains(&hud) {
            if !(ctrl || shift) {
                editor.picked.clear();
            }
            editor.pick(unit);
        }
        editor.doing = Doing::Press { id: hud, at: mouse };
    }

    /// Pressed and let go in one place.
    fn click(&mut self, ui: &mut Ui, hud: u32, more: bool) {
        let editor = &mut self.editor;
        let (last, which) = std::mem::replace(&mut editor.clicked, (ui.now, hud));
        let double = which == hud && ui.now - last < 0.35;
        if double {
            editor.clicked.0 = 0.0;
            let group = LAYER.find(hud).and_then(|p| p.state().group);
            if group.is_some() && editor.entered != group {
                editor.entered = group;
                editor.picked = vec![hud];
            } else if editor.panel != Some(super::About::Picked) {
                self.edit(ui, Do::Settings);
            }
        } else if !more {
            editor.picked = editor.unit(hud);
            editor.pick([hud]);
        }
    }

    fn attach(&mut self, ui: &mut Ui, to: Option<u32>) {
        let editor = &mut self.editor;
        editor.attaching = false;
        let Some((to, theirs)) = to.and_then(|to| Some((to, editor.rect(to)?))) else {
            return;
        };
        // Going round in a circle would leave none of them a place.
        let leads_back = |id: u32| {
            let mut at = Some(to);
            for _ in 0..32 {
                match at {
                    Some(on) if on == id => return true,
                    Some(on) => {
                        let tie = LAYER.find(on).and_then(|p| p.state().place.tie);
                        at = tie.map(|t| t.to);
                    }
                    None => return false,
                }
            }
            true
        };
        let mut done = false;
        for piece in editor.pieces() {
            if let Some(own) = editor.rect(piece.id)
                && !leads_back(piece.id)
            {
                piece.change(|state| state.place.tie_to(to, own, theirs));
                done = true;
            }
        }
        ui.mem.sound(if done { Sound::On } else { Sound::Error });
        if !done {
            self.toasts
                .warn("Not attached", "That HUD is attached to this one already.");
        }
    }

    /// The corner of the HUD picked that the mouse is on.
    fn corner(&self, ui: &Ui) -> Option<Resize> {
        let [hud] = self.editor.picked[..] else {
            return None;
        };
        let shown = self.editor.shown.iter().find(|s| s.piece.id == hud)?;
        let state = shown.piece.state();
        if state.locked {
            return None;
        }
        let [x, y, w, h] = on_board(ui, shown.rect);
        for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
            let corner = (if left { x } else { x + w }, if top { y } else { y + h });
            let near = |a: f32, b: f32| (a - b).abs() <= HANDLE;
            if near(ui.mouse.0, corner.0) && near(ui.mouse.1, corner.1) {
                return Some(Resize {
                    piece: shown.piece,
                    before: (*state).clone(),
                    rect: shown.rect,
                    scale: shown.scale,
                    left,
                    top,
                });
            }
        }
        None
    }

    /// The grid and the game's own HUD, under everything.
    fn lines(&mut self, ui: &mut Ui) {
        let [x, y, w, h] = ui.bounds;
        let step = snap::GRID / ui.c.place.scale;
        if self.editor.grid && step * ui.c.place.scale * ui.c.place.gui >= 4.0 {
            let ink = 0x14FF_FFFF;
            for i in 1..(w / step) as i32 + 1 {
                ui.c.rect([x + i as f32 * step, y, 1.0, h], 0.0, ink);
            }
            for i in 1..(h / step) as i32 + 1 {
                ui.c.rect([x, y + i as f32 * step, w, 1.0], 0.0, ink);
            }
        }
        if self.editor.vanilla {
            for (name, rect) in vanilla(self.editor.screen) {
                let rect = on_board(ui, rect);
                dashed_box(ui, rect, DASH, 0x66FF_FFFF);
                let mid = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
                if rect[3] >= 14.0 {
                    ui.text(name, mid, CAPTION, Align::Centre, 0x99FF_FFFF);
                }
            }
        }
    }

    fn outlines(&mut self, ui: &mut Ui, hover: Option<u32>, alt: bool) {
        let editor = &self.editor;
        let (accent, on_accent) = (ui.t.accent, ui.t.on_accent);
        let hovered = hover.map(|id| editor.unit(id)).unwrap_or_default();
        for shown in &editor.shown {
            let state = shown.piece.state();
            let rect = on_board(ui, shown.rect);
            let picked = editor.picked.contains(&shown.piece.id);
            let over = hovered.contains(&shown.piece.id);
            let inked = |alpha: f32| fade(0xFFFF_FFFF, alpha);
            if state.locked {
                let ink = fade(ui.t.warning, if picked || over { 1.0 } else { 0.6 });
                dashed_box(ui, rect, (2.0, 4.0), ink);
            } else if picked {
                ui.c.outline(rect, 0.0, 1.0, accent);
            } else if state.hidden || shown.example {
                dashed_box(ui, rect, DASH, inked(if over { 0.8 } else { 0.4 }));
            } else {
                ui.c.outline(rect, 0.0, 1.0, inked(if over { 0.5 } else { 0.2 }));
            }
            // What it is attached to.
            if let Some(tie) = state.place.tie
                && (picked || over)
                && let Some(theirs) = editor.rect(tie.to)
            {
                let theirs = on_board(ui, theirs);
                let point = |r: Rect, (u, v): (f32, f32)| (r[0] + r[2] * u, r[1] + r[3] * v);
                let (a, b) = (point(rect, tie.own), point(theirs, tie.theirs));
                dashed(ui, a, b, DASH, accent);
                ui.c.circle(a, 3.0, accent);
                ui.c.circle(b, 3.0, accent);
            }
        }
        if editor.attaching
            && let Some(theirs) = hover.and_then(|id| editor.rect(id))
        {
            ui.c.outline(on_board(ui, theirs), 0.0, 2.0, accent);
        }
        if let [hud] = editor.picked[..]
            && let Some(rect) = editor.rect(hud)
            && !LAYER.find(hud).is_some_and(|p| p.state().locked)
        {
            let [x, y, w, h] = on_board(ui, rect);
            for corner in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
                ui.c.circle(corner, 4.5, accent);
                ui.c.circle(corner, 3.0, 0xFFFF_FFFF);
            }
        }
        let resizing = matches!(editor.doing, Doing::Resize(_));
        if let Doing::Move(drag) = &editor.doing {
            for guide in &drag.feedback.guides {
                let (a, b) = if guide.axis == 0 {
                    ((guide.at, guide.span.0), (guide.at, guide.span.1))
                } else {
                    ((guide.span.0, guide.at), (guide.span.1, guide.at))
                };
                let place = ui.c.place;
                ui.c.stroke(place.to_design(a), place.to_design(b), 1.0, accent);
            }
            let (back, ink) = (ui.t.popup, ui.t.text);
            for side in &drag.feedback.sides {
                gap(ui, *side, true, 0x73FF_FFFF, back, ink);
            }
            for equal in &drag.feedback.equal {
                gap(ui, *equal, false, accent, accent, on_accent);
            }
        } else if resizing && let Some(rect) = editor.picked_box() {
            let words = format!("{} × {}", pixels(rect[2]), pixels(rect[3]));
            let [x, y, w, h] = on_board(ui, rect);
            badge(ui, &words, (x + w / 2.0, y + h + 17.0), accent, on_accent);
        } else if alt
            && let Some(theirs) = hover.filter(|id| !editor.picked.contains(id))
            && let (Some(a), Some(b)) = (editor.picked_box(), editor.rect(theirs))
        {
            let (gaps, carried) = snap::measure(a, b);
            ui.c.outline(on_board(ui, b), 0.0, 1.0, accent);
            for line in carried {
                let place = ui.c.place;
                let (a, b) = (place.to_design(line.from), place.to_design(line.to));
                dashed(ui, a, b, (3.0, 3.0), accent);
            }
            for line in gaps {
                gap(ui, line, false, accent, accent, on_accent);
            }
        }
    }

    /// The little bar at what is picked.
    fn actions(&mut self, ui: &mut Ui) {
        let still = matches!(self.editor.doing, Doing::Nothing | Doing::Press { .. });
        let pieces = self.editor.pieces();
        let Some(rect) = self
            .editor
            .picked_box()
            .filter(|_| still && !self.editor.attaching)
        else {
            ui.mem.restart(id("actions in"));
            return;
        };
        let hidden = pieces.iter().all(|p| p.state().hidden);
        let locked = pieces.iter().all(|p| p.state().locked);
        let mut buttons = vec![
            ("cog", "Settings", Do::Settings),
            ("copy-plus", "Duplicate", Do::Duplicate),
            if hidden {
                ("eye-off", "Hidden in game", Do::Hide)
            } else {
                ("eye", "Shown in game", Do::Hide)
            },
            if locked {
                ("lock", "Locked", Do::Lock)
            } else {
                ("unlock", "Not locked", Do::Lock)
            },
        ];
        if pieces.iter().any(|p| p.state().group.is_some()) {
            buttons.push(("ungroup", "Ungroup", Do::Ungroup));
        } else if pieces.len() > 1 {
            buttons.push(("group", "Group", Do::Group));
        }
        buttons.push(("trash", "Delete", Do::Delete));
        let [x, y, w, h] = on_board(ui, rect);
        let (bw, bh) = (buttons.len() as f32 * 28.0 + 8.0, 34.0);
        let [sx, sy, sw, sh] = ui.bounds;
        let left = (x + w / 2.0 - bw / 2.0).clamp(sx + 4.0, (sx + sw - bw - 4.0).max(sx + 4.0));
        let top = if y - bh - 8.0 > sy {
            y - bh - 8.0
        } else {
            (y + h + 8.0).min(sy + sh - bh - 4.0)
        };
        let bar = [left, top, bw, bh];
        let t = ui.ease_from(id("actions in"), 0.0, 1.0, QUICK);
        ui.mark("actions", bar);
        let mut done = None;
        ui.above(bar, |ui| {
            ui.faded(t, |ui| {
                ui.c.rect(bar, SM, ui.t.popup);
                ui.c.border(bar, SM, ui.t.border);
                for (i, (icon, tip, what)) in buttons.into_iter().enumerate() {
                    let cell = [left + 4.0 + i as f32 * 28.0, top + 3.0, 28.0, 28.0];
                    if ui.icon_button(id(("action", i)), cell, icon, 16.0, tip, true) {
                        done = Some(what);
                    }
                }
            });
        });
        if let Some(what) = done {
            self.edit(ui, what);
        }
    }

    /// What can be done now, at the top.
    fn hint(&mut self, ui: &mut Ui, hover: Option<u32>) {
        let editor = &self.editor;
        let text = if editor.attaching {
            "Click the HUD to attach to  ·  Esc to stop"
        } else if !PREFS.get().hints {
            return;
        } else {
            match &editor.doing {
                Doing::Move(_) => "Hold Alt to move without snapping",
                Doing::Resize(_) => "Hold Shift to change width and height on their own",
                Doing::Nothing if editor.entered.is_some() => {
                    "Inside a group  ·  Esc to go back to all of it"
                }
                Doing::Nothing if editor.picked.len() > 1 => {
                    "Drag to move them together  ·  Ctrl + G to group"
                }
                Doing::Nothing if editor.picked.len() == 1 => {
                    "Arrow keys to nudge  ·  Double click for its settings  ·  Alt over another HUD to measure"
                }
                Doing::Nothing if hover.is_some() => "Click to select  ·  Drag to move",
                _ => "Right click for more  ·  F1 for every shortcut",
            }
        };
        let [x, y, w, _] = ui.bounds;
        let wide = ui.c.width(text, SMALL) + 28.0;
        let rect = [x + (w - wide) / 2.0, y + 12.0, wide, 28.0];
        ui.c.rect(rect, 14.0, fade(ui.t.popup, 0.85));
        ui.c.border(rect, 14.0, ui.t.border);
        let mid = (x + w / 2.0, y + 26.0);
        ui.text(text, mid, SMALL, Align::Centre, ui.t.muted);
    }

    /// The editor's own bar along the bottom.
    pub(super) fn bar(&mut self, ui: &mut Ui) {
        let [bx, by, bw, bh] = ui.bounds;
        let add = ui.button_width("Add HUD", true);
        let done = ui.button_width("Done", false);
        let (w, h) = (add + done + 24.0 + 7.0 * 34.0 + 36.0, 50.0);
        let (x, y) = self
            .editor
            .bar_at
            .unwrap_or((bx + (bw - w) / 2.0, by + bh - h - 90.0));
        let x = x.clamp(bx + 4.0, (bx + bw - w - 4.0).max(bx + 4.0));
        let y = y.clamp(by + 4.0, (by + bh - h - 4.0).max(by + 4.0));
        let rect = [x, y, w, h];
        ui.mark("bar", rect);
        let busy = matches!(
            self.editor.doing,
            Doing::Move(_) | Doing::Resize(_) | Doing::Marquee { .. }
        );
        // Out of the way of a HUD on its way under it.
        let shown = ui.ease(id("bar shown"), if busy { 0.15 } else { 1.0 }, QUICK);
        if self.editor.shown.is_empty() && self.editor.library.is_none() {
            let mid = (bx + bw / 2.0, by + bh / 2.0);
            let text = "No HUDs yet. Add your first one with the button below.";
            ui.text(
                text,
                mid,
                crate::canvas::HEADING,
                Align::Centre,
                0xFFFF_FFFF,
            );
        }
        let mut what = None;
        let cover = if busy { [0.0; 4] } else { rect };
        ui.above(cover, |ui| {
            ui.faded(shown, |ui| {
                ui.c.rect(rect, MD, ui.t.popup);
                ui.c.border(rect, MD, ui.t.border);
                let mid = y + h / 2.0;
                let grip = [x + 4.0, y, 24.0, h];
                ui.c.icon("dots-grid", (x + 17.0, mid), 14.0, ui.t.muted);
                ui.tip(grip, "Drag to move this bar");
                if ui.over(grip) && ui.pressed(Mouse::Left) {
                    self.editor.doing = Doing::Bar((ui.mouse.0 - x, ui.mouse.1 - y));
                }
                let mut left = x + 32.0;
                let button = [left, mid - 17.0, add, 34.0];
                ui.mark("add", button);
                let plus = Some("plus");
                if ui.button(id("bar add"), button, "Add HUD", plus, Look::Primary, true) {
                    what = Some(Do::Add);
                }
                left += add + 8.0;
                let (undo, redo) = (self.editor.can_undo(), !self.editor.redo.is_empty());
                let icons = [
                    (
                        "paintbrush",
                        "Style of every HUD",
                        Some(Do::Style),
                        true,
                        false,
                    ),
                    ("grid", "Grid", None, true, self.editor.grid),
                    (
                        "hud",
                        "Outlines of the game's HUD",
                        None,
                        true,
                        self.editor.vanilla,
                    ),
                    ("undo", "Undo", Some(Do::Undo), undo, false),
                    ("redo", "Redo", Some(Do::Redo), redo, false),
                    (
                        "keyboard",
                        "Keyboard shortcuts",
                        Some(Do::Shortcuts),
                        true,
                        false,
                    ),
                    ("info", "Take the tour", Some(Do::Tour), true, false),
                ];
                for (i, (icon, tip, does, on, lit)) in icons.into_iter().enumerate() {
                    let cell = [left, mid - 16.0, 32.0, 32.0];
                    if lit {
                        ui.c.rect(cell, 6.0, fade(ui.t.accent, 0.35));
                    }
                    if ui.icon_button(id(("bar", i)), cell, icon, 18.0, tip, on) {
                        match does {
                            Some(does) => what = Some(does),
                            None if icon == "grid" => self.editor.grid = !self.editor.grid,
                            None => self.editor.vanilla = !self.editor.vanilla,
                        }
                    }
                    if icon == "paintbrush" {
                        ui.mark("style", cell);
                    }
                    left += 34.0;
                }
                let button = [x + w - done - 10.0, mid - 17.0, done, 34.0];
                ui.mark("done", button);
                if ui.button(id("bar done"), button, "Done", None, Look::Plain, true) {
                    ui.mem.sound(Sound::Close);
                    ui.mem.requests.push(crate::Request::Close);
                }
            });
        });
        if let Doing::Bar((dx, dy)) = self.editor.doing {
            self.editor.bar_at = Some((ui.mouse.0 - dx, ui.mouse.1 - dy));
            if ui.released(Mouse::Left) {
                self.editor.doing = Doing::Nothing;
            }
        }
        if let Some(what) = what {
            self.edit(ui, what);
        }
    }

    /// Starts moving a HUD that was only just made, with the mouse on its middle.
    pub(super) fn carry(&mut self, piece: &'static Piece, rect: Rect, mouse: (f32, f32)) {
        self.editor.picked = vec![piece.id];
        let place = piece.state().place;
        self.editor.doing = Doing::Move(Box::new(Move {
            from: vec![(piece, rect, place)],
            all: rect,
            grabbed: rect,
            at: mouse,
            by: (0.0, 0.0),
            snapper: self.editor.snapper(&[piece.id]),
            snapped: false,
            feedback: Feedback::default(),
        }));
    }
}
