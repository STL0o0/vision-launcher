//! Puts every widget on the screen, each time the HUD is drawn.
use crate::{
    Facts, LAYER, Piece,
    canvas::{Align, Canvas, Place as Spot, Rect, Ruler},
    kind::{Content, Kind, Pen, Set, Widget},
    look::{Look, Press, STYLE, Style},
    paper::{Host, Paper},
    piece::State,
    text::{Line, Run, run},
};
use horizon_client_render::hud::{HudAtlas, HudBatch};
use std::{collections::HashMap, sync::Arc};
use vision_config::Keybind;

/// What else is on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct When {
    pub debug: bool,
    pub tab: bool,
    pub screen: bool,
    pub chat: bool,
}

/// Where a widget was drawn, in GUI pixels.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub piece: &'static Piece,
    pub rect: Rect,
    pub scale: f32,
    /// It has nothing to show now, so the editor shows it with made-up facts.
    pub example: bool,
}

struct Live {
    kind: &'static Kind,
    widget: Box<dyn Widget>,
    /// Drawn with made-up facts, so that they don't get into the real one.
    sample: Option<Box<dyn Widget>>,
    /// Whether its key turns its being there around, and since when that key is held.
    turned: bool,
    down: Option<f64>,
}

impl Live {
    fn new(kind: &'static Kind) -> Self {
        Self {
            kind,
            widget: kind.widget(),
            sample: None,
            turned: false,
            down: None,
        }
    }
}

/// A widget's content and its size in its own pixels.
struct Laid {
    look: Look,
    content: Content,
    /// Without padding.
    inner: (f32, f32),
    size: (f32, f32),
    scale: f32,
}

/// A press shorter than this is a tap.
const TAP: f64 = 0.3;

#[derive(Default)]
pub struct Stage {
    live: HashMap<u32, Live>,
    shown: Vec<Shown>,
    style: Option<(u64, Arc<Style>)>,
    samples: HashMap<&'static str, Box<dyn Widget>>,
    /// The game's own HUD, which is drawn before all of this.
    pub parts: crate::vanilla::Parts,
}

impl Stage {
    pub fn new() -> Self {
        Self::default()
    }

    /// Where a part of the game's HUD goes ([`crate::vanilla::Parts::fix`]).
    pub fn fix(
        &mut self,
        part: &crate::vanilla::Part,
        own: Rect,
        screen: ((f32, f32), f32),
        how: (f32, bool),
    ) -> crate::vanilla::Fix {
        self.parts.fix(part, own, screen, &self.shown, how)
    }

    /// What was drawn last, the lowest first.
    pub fn shown(&self) -> &[Shown] {
        &self.shown
    }

    /// Whether any widget reads the FPS lows, which take a while to work out.
    pub fn wants_lows(&self) -> bool {
        LAYER
            .pieces()
            .iter()
            .any(|p| p.kind.id == "fps" && Set(&p.state().values).text("format").contains("#low"))
    }

    /// Whether some widget is of the kind `id`, so that its facts are worth collecting.
    pub fn wants(id: &str) -> bool {
        LAYER
            .pieces()
            .iter()
            .any(|p| p.kind.id == id && !p.state().hidden)
    }

    /// Whether a widget stands in for the effect icons the game shows by itself.
    pub fn hides_effects() -> bool {
        LAYER.pieces().iter().any(|p| {
            let state = p.state();
            p.kind.id == "effects" && !state.hidden && Set(&state.values).on("instead")
        })
    }

    /// A key or button went down or up.
    pub fn key(
        &mut self,
        key: &str,
        modifiers: u8,
        held: impl Fn(&str) -> bool,
        down: bool,
        now: f64,
    ) {
        for piece in LAYER.pieces().iter() {
            let bind = piece.key();
            if !bind.is_bound() {
                continue;
            }
            let state = piece.state();
            let press = Set(&state.values).text("press");
            let live = self
                .live
                .entry(piece.id)
                .or_insert_with(|| Live::new(piece.kind));
            if down && bind.pressed_by(key, modifiers, &held) {
                live.turned = press == Press::Hold.id() || !live.turned;
                live.down = Some(now);
            } else if !down
                && bind.keys.iter().any(|k| k == key)
                && let Some(since) = live.down.take()
            {
                let peek = press == Press::Both.id() && now - since >= TAP;
                if press == Press::Hold.id() || peek {
                    live.turned = false;
                }
            }
        }
        if !down {
            return;
        }
        for piece in LAYER.pieces().iter() {
            if let Some(live) = self.live.get_mut(&piece.id) {
                let pressed = |bind: &Keybind| bind.pressed_by(key, modifiers, &held);
                live.widget.pressed(Set(&piece.state().values), &pressed);
            }
        }
    }

    /// A click at `at` (GUI pixels) while a menu is open. Whether a widget took it.
    pub fn press(&mut self, at: (f32, f32)) -> bool {
        let own = |s: &&Shown| !s.example && s.piece.kind.native.is_none();
        for shown in self.shown.iter().rev().filter(own) {
            let [x, y, w, h] = shown.rect;
            if !(x..x + w).contains(&at.0) || !(y..y + h).contains(&at.1) {
                continue;
            }
            let state = shown.piece.state();
            let set = Set(&state.values);
            let look = Look::read(shown.piece.kind, set);
            let [left, top, ..] = look.around();
            let own = (
                (at.0 - x) / shown.scale - left,
                (at.1 - y) / shown.scale - top,
            );
            if let Some(live) = self.live.get_mut(&shown.piece.id)
                && live.widget.press(set, own)
            {
                return true;
            }
        }
        false
    }

    /// Draws every widget that is to be seen.
    pub fn draw(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        facts: &Facts,
        host: &mut dyn Host,
        when: When,
    ) {
        self.follow_style();
        let player = self.shown.iter().find(|s| s.piece.kind.id == "media");
        let player = player.map(|s| s.rect[2]);
        self.shown.clear();
        self.shown.extend(self.parts.shown());
        let natives: HashMap<u32, Rect> = self.shown.iter().map(|s| (s.piece.id, s.rect)).collect();
        let pieces = LAYER.pieces();
        self.live
            .retain(|id, live| pieces.iter().any(|p| p.id == *id && p.kind == live.kind));
        let mut states: Vec<(&'static Piece, Arc<State>)> =
            pieces.iter().map(|p| (*p, p.state())).collect();
        states.sort_by_key(|(_, state)| state.order);
        let mut example = None;
        let mut laid = Vec::with_capacity(states.len());
        for (piece, state) in states {
            let live = self
                .live
                .entry(piece.id)
                .or_insert_with(|| Live::new(piece.kind));
            let set = Set(&state.values);
            live.widget.hear(set, facts);
            let away = state.hidden != live.turned
                || when.debug && !set.on("in_f3")
                || when.tab && !set.on("in_tab")
                || when.chat && !set.on("in_chat")
                || when.screen && !when.chat && !set.on("in_screens");
            if away && !facts.editing {
                continue;
            }
            let at = (batch.scale, state.place.pivot(), player);
            let mut one = lay(piece.kind, set, facts, live.widget.as_mut(), atlas, at);
            let made_up = one.is_none() && facts.editing;
            if made_up {
                let facts = example.get_or_insert_with(|| facts.example());
                let sample = live.sample.get_or_insert_with(|| piece.kind.widget());
                one = lay(piece.kind, set, facts, sample.as_mut(), atlas, at);
            }
            if let Some(one) = one {
                laid.push((piece, state, one, made_up));
            }
        }
        let screen = (batch.width, batch.height);
        let rects: HashMap<u32, Rect> = laid
            .iter()
            .map(|(piece, ..)| (piece.id, whole(piece.id, &laid, &natives, screen, 0)))
            .collect();
        for (piece, state, one, made_up) in &laid {
            let rect = rects[&piece.id];
            let joined = corners(piece.id, rect, &laid, &rects);
            let Some(live) = self.live.get_mut(&piece.id) else {
                continue;
            };
            let (facts, widget) = match (&example, &mut live.sample) {
                (Some(example), Some(sample)) if *made_up => (example, sample),
                _ => (facts, &mut live.widget),
            };
            let faint = if facts.editing && state.hidden {
                0.35
            } else {
                1.0
            };
            let widget = widget.as_mut();
            paint(
                batch,
                atlas,
                host,
                (rect, faint),
                joined,
                one,
                (widget, Set(&state.values), facts),
            );
            widget.after(host);
            self.shown.push(Shown {
                piece,
                rect,
                scale: one.scale,
                example: *made_up,
            });
        }
    }

    /// Draws an example of `kind` as large as fits in the middle of `rect` (GUI pixels), at
    /// most `most` times its size.
    pub fn sample(
        &mut self,
        (batch, atlas, host): (&mut HudBatch, &HudAtlas, &mut dyn Host),
        kind: &'static Kind,
        facts: &Facts,
        [x, y, w, h]: Rect,
        most: f32,
    ) {
        let widget = self.samples.entry(kind.id).or_insert_with(|| kind.widget());
        let set = Set(kind.start());
        let Some(mut one) = lay(
            kind,
            set,
            facts,
            widget.as_mut(),
            atlas,
            (batch.scale, (0.0, 0.0), None),
        ) else {
            return;
        };
        one.scale = (w / one.size.0).min(h / one.size.1).min(most);
        let (iw, ih) = (one.size.0 * one.scale, one.size.1 * one.scale);
        let rect = [x + (w - iw) / 2.0, y + (h - ih) / 2.0, iw, ih];
        let radii = [one.look.radius; 4];
        paint(
            batch,
            atlas,
            host,
            (rect, 1.0),
            radii,
            &one,
            (widget.as_mut(), set, facts),
        );
    }

    fn follow_style(&mut self) {
        let version = STYLE.version();
        match &self.style {
            Some((seen, _)) if *seen == version => return,
            Some((_, before)) => LAYER.restyle(before),
            None => {}
        }
        self.style = Some((version, STYLE.get()));
    }
}

/// How big `kind` is when it is added, in GUI pixels; none when it would show nothing.
pub fn natural(
    kind: &'static Kind,
    facts: &Facts,
    atlas: &HudAtlas,
    gui: f32,
) -> Option<(f32, f32)> {
    let one = lay(
        kind,
        Set(kind.start()),
        facts,
        kind.widget().as_mut(),
        atlas,
        (gui, (0.0, 0.0), None),
    )?;
    Some((one.size.0 * one.scale, one.size.1 * one.scale))
}

type Set4 = (&'static Piece, Arc<State>, Laid, bool);

/// A widget's box, on the point of the one it is tied to when there is one.
fn whole(
    id: u32,
    laid: &[Set4],
    natives: &HashMap<u32, Rect>,
    screen: (f32, f32),
    depth: u8,
) -> Rect {
    if let Some(rect) = natives.get(&id) {
        return *rect;
    }
    let Some((_, state, one, _)) = laid.iter().find(|(p, ..)| p.id == id) else {
        return [0.0; 4];
    };
    let size = (one.size.0 * one.scale, one.size.1 * one.scale);
    let tied = state.place.tie.and_then(|tie| {
        // Two tied to each other would go on for ever.
        let there = natives.contains_key(&tie.to) || laid.iter().any(|(p, ..)| p.id == tie.to);
        (there && depth < 16).then(|| whole(tie.to, laid, natives, screen, depth + 1))
    });
    let (x, y) = state.place.corner(size, screen, tied);
    [x, y, size.0, size.1]
}

/// The radius of each corner: none where the background goes on in another widget's.
fn corners(id: u32, rect: Rect, laid: &[Set4], rects: &HashMap<u32, Rect>) -> [f32; 4] {
    let Some((.., one, _)) = laid.iter().find(|(p, ..)| p.id == id) else {
        return [0.0; 4];
    };
    let radius = one.look.radius;
    let ([x, y, w, h], Some(back)) = (rect, one.look.back.filter(|_| !one.look.tiled)) else {
        return [radius; 4];
    };
    const NEAR: f32 = 0.6;
    let joins = |px: f32, py: f32| {
        laid.iter().any(|(p, _, other, _)| {
            let [ox, oy, ow, oh] = rects[&p.id];
            p.id != id
                && !other.look.tiled
                && other.look.back == Some(back)
                && px >= ox - NEAR
                && px <= ox + ow + NEAR
                && py >= oy - NEAR
                && py <= oy + oh + NEAR
        })
    };
    [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
        .map(|(px, py)| if joins(px, py) { 0.0 } else { radius })
}

/// What a widget shows now and how big that is; none when it is nothing.
fn lay(
    kind: &'static Kind,
    set: Set,
    facts: &Facts,
    widget: &mut dyn Widget,
    atlas: &HudAtlas,
    (gui, pivot, player): (f32, (f32, f32), Option<f32>),
) -> Option<Laid> {
    let mut look = Look::read(kind, set);
    look.pivot = pivot;
    let scale = look.scale * if look.gui_scale { 1.0 } else { 2.0 / gui };
    look.player = player.map(|wide| wide / scale);
    let pen = Pen {
        ruler: ruler(atlas, &look, scale, gui),
        look: &look,
    };
    let content = match widget.content(set, facts, &pen) {
        Content::Nothing => return None,
        Content::Value(value, colour) => Content::Lines(affixed(kind, set, &value, colour)),
        other => other,
    };
    let line = |line: &Line| line.iter().map(|run| pen.width(&run.text)).sum::<f32>();
    let high = |lines: usize| look.line() + look.spacing() * (lines.max(1) - 1) as f32;
    let inner = match &content {
        Content::Lines(lines) => (
            lines.iter().map(line).fold(0.0, f32::max),
            high(lines.len()),
        ),
        Content::Cells(lines, true) => (columns(lines, line).iter().sum(), high(lines.len())),
        Content::Cells(lines, false) => {
            let widths = lines.iter().map(|cells| cells.iter().map(line).sum());
            (widths.fold(0.0, f32::max), high(lines.len()))
        }
        Content::Own(w, h) => (*w, *h),
        Content::Nothing | Content::Value(..) => (0.0, 0.0),
    };
    let [left, top, right, bottom] = look.around();
    let size = look
        .fixed
        .unwrap_or((inner.0 + left + right, inner.1 + top + bottom));
    let size = (size.0.max(1.0), size.1.max(1.0));
    Some(Laid {
        look,
        content,
        inner,
        size,
        scale,
    })
}

fn ruler<'a>(atlas: &'a HudAtlas, look: &Look, scale: f32, gui: f32) -> Ruler<'a> {
    Ruler {
        atlas,
        place: Spot {
            origin: (0.0, 0.0),
            scale,
            gui,
        },
        slant: look.slant(),
    }
}

/// The player's prefix, suffix and brackets round every line of `value`.
fn affixed(kind: &Kind, set: Set, value: &str, colour: Option<u32>) -> Vec<Line> {
    let (prefix, suffix, brackets) = if kind.affix.is_some() {
        (set.text("prefix"), set.text("suffix"), set.on("brackets"))
    } else {
        ("", "", false)
    };
    let line = |text: &str| {
        let own = Run {
            text: text.into(),
            colour,
        };
        let mut line = vec![run(prefix), own, run(suffix)];
        line.retain(|run| !run.text.is_empty());
        if brackets && !line.is_empty() {
            line.insert(0, run("["));
            line.push(run("]"));
        }
        line
    };
    value.split('\n').map(line).collect()
}

/// How wide each column of cells is.
fn columns(lines: &[Vec<Line>], width: impl Fn(&Line) -> f32) -> Vec<f32> {
    let count = lines.iter().map(Vec::len).max().unwrap_or(0);
    (0..count)
        .map(|i| {
            let cells = lines.iter().filter_map(|line| line.get(i));
            cells.map(&width).fold(0.0, f32::max)
        })
        .collect()
}

/// Draws one widget in `rect`.
fn paint(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    host: &mut dyn Host,
    (rect, alpha): (Rect, f32),
    radii: [f32; 4],
    one: &Laid,
    (widget, set, facts): (&mut dyn Widget, Set, &Facts),
) {
    let (gui, look) = (batch.scale, &one.look);
    let (first, entered) = (batch.vertices.len(), widget.entered());
    let snap = |v: f32| (v * gui).round() / gui;
    let mut paper = Paper {
        canvas: Canvas {
            batch,
            atlas,
            place: Spot {
                origin: (snap(rect[0]), snap(rect[1])),
                scale: one.scale,
                gui,
            },
            alpha: alpha * entered,
            round: horizon_client_render::vision::corner(1.0),
            slant: look.slant(),
        },
        look,
        host,
    };
    let (w, h) = one.size;
    let whole = paper.canvas.place;
    widget.under(set, facts, &mut paper, (w, h), radii);
    if let Some(back) = look.back.filter(|_| !look.tiled) {
        paper.canvas.corners([0.0, 0.0, w, h], radii, None, back);
    }
    if let Some((ink, line)) = look.border.filter(|_| !look.tiled) {
        let radii = radii.map(|r| if look.back.is_some() { r } else { look.radius });
        paper
            .canvas
            .corners([0.0, 0.0, w, h], radii, Some(line), ink);
    }
    let [left, top, right, bottom] = look.around();
    let room = ((w - left - right).max(0.0), (h - top - bottom).max(0.0));
    // In a box bigger than what it says, the text is in the middle of its height.
    let y = top + ((room.1 - one.inner.1) / 2.0).max(0.0);
    let start = |width: f32| left + (room.0 - width) * look.side;
    let width = |paper: &Paper, line: &Line| -> f32 {
        let widths = line
            .iter()
            .map(|run| paper.canvas.width(&look.cased(&run.text), look.cut()));
        widths.sum()
    };
    let down = |i: usize| y + look.spacing() * i as f32;
    match &one.content {
        Content::Lines(lines) => {
            for (i, line) in lines.iter().enumerate() {
                let x = start(width(&paper, line));
                paper.runs(line, (x, down(i)));
            }
        }
        Content::Cells(lines, aligned) => {
            let columns = columns(lines, |line| width(&paper, line));
            for (i, cells) in lines.iter().enumerate() {
                let wide = if *aligned {
                    columns.iter().sum()
                } else {
                    cells.iter().map(|cell| width(&paper, cell)).sum()
                };
                let mut x = start(wide);
                for (cell, column) in cells.iter().zip(&columns) {
                    paper.runs(cell, (x, down(i)));
                    x += if *aligned {
                        *column
                    } else {
                        width(&paper, cell)
                    };
                }
            }
        }
        Content::Own(iw, ih) => {
            let fits = if look.fixed.is_some() {
                room
            } else {
                (*iw, *ih)
            };
            let mut place = paper.canvas.place;
            place.origin = place.to_gui((left, top));
            paper.canvas.place = place;
            widget.draw(set, facts, &mut paper, fits);
        }
        Content::Nothing | Content::Value(..) => {}
    }
    if entered < 1.0 {
        paper.canvas.place = whole;
        let by = 0.9 + 0.1 * entered;
        paper.canvas.grow(first, (w / 2.0, h / 2.0), by, (0.0, 0.0));
    }
}

/// Whichever side a line of text is told to keep to.
pub fn align(side: f32) -> Align {
    if side < 0.25 {
        Align::Left
    } else if side > 0.75 {
        Align::Right
    } else {
        Align::Centre
    }
}
