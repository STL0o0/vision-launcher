//! The HUD editor, over the running game: what is picked, the keys, undo and the clipboard.
//! It works as OneConfig's design studio does (`THIRD_PARTY_NOTICES.md`).
mod board;
mod library;
mod panel;
mod snap;
#[cfg(test)]
mod tests;

use crate::{
    HEIGHT, PREFS, WIDTH,
    canvas::{Canvas, Place, Rect, Slant},
    popups::{Act, Item, Popup},
    shell::{Frame, GUTTER, Hub},
    ui::{Mouse, QUICK, Request, SLOW, Sound, Ui, id},
};
use board::Doing;
use serde_json::Value as Json;
use std::hash::{DefaultHasher, Hash, Hasher};
use vision_config::{
    Module,
    keybind::{ALT, CTRL, SHIFT},
};
use vision_hud::{Facts, LAYER, Piece, Shown, Stage};

/// What the editor needs besides what the menu does.
pub struct Bench<'a> {
    /// The HUD, drawn just now with [`Facts::editing`].
    pub stage: &'a mut Stage,
    pub host: &'a mut dyn vision_hud::Host,
    pub facts: &'a Facts,
}

/// What a menu entry, a button or a key does to the HUDs picked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Settings,
    Copy,
    Cut,
    /// With the middle of what is pasted there, in GUI pixels.
    Paste(Option<(f32, f32)>),
    Duplicate,
    Delete,
    Hide,
    Lock,
    ResetPlace,
    Group,
    Ungroup,
    Attach,
    Detach,
    Front,
    Back,
    All,
    Undo,
    Redo,
    Add,
    Style,
    Shortcuts,
    Tour,
}

/// What the settings panel is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum About {
    Picked,
    Style,
}

#[derive(Default)]
pub struct Editor {
    pub open: bool,
    /// Their ids, the last one picked last.
    picked: Vec<u32>,
    /// The group whose HUDs are picked one by one.
    entered: Option<u32>,
    doing: Doing,
    panel: Option<About>,
    /// Where the player dragged the panel and the bar to, in design pixels.
    panel_at: Option<(f32, f32)>,
    bar_at: Option<(f32, f32)>,
    pub(crate) tab: String,
    library: Option<library::Library>,
    /// The next click says what to attach to.
    attaching: bool,
    shortcuts: bool,
    grid: bool,
    /// Leaves out the parts of the game's own HUD.
    bare: bool,
    undo: Vec<Json>,
    redo: Vec<Json>,
    now: Option<Json>,
    stamp: u64,
    /// When something last changed that is not in the history yet.
    touched: Option<f64>,
    clip: Vec<Json>,
    /// The last click, to know a double one.
    clicked: (f64, u32),
    shown: Vec<Shown>,
    /// The screen in GUI pixels.
    screen: (f32, f32),
}

/// Whether it is one the player added, and no part of the game's HUD.
fn own(shown: &Shown) -> bool {
    shown.piece.kind.native.is_none()
}

const HISTORY: usize = 100;

fn stamp() -> u64 {
    let mut hasher = DefaultHasher::new();
    LAYER.version().hash(&mut hasher);
    for piece in LAYER.everything() {
        (piece.id, piece.version()).hash(&mut hasher);
    }
    hasher.finish()
}

impl Editor {
    fn rect(&self, id: u32) -> Option<Rect> {
        self.shown.iter().find(|s| s.piece.id == id).map(|s| s.rect)
    }

    fn pieces(&self) -> Vec<&'static Piece> {
        self.picked
            .iter()
            .filter_map(|id| LAYER.find(*id))
            .collect()
    }

    /// The HUDs that are picked and moved together with `id`.
    fn unit(&self, id: u32) -> Vec<u32> {
        let pieces = LAYER.everything();
        let group = pieces
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.state().group);
        match group.filter(|g| self.entered != Some(*g)) {
            Some(group) => {
                let same = pieces.iter().filter(|p| p.state().group == Some(group));
                same.map(|p| p.id).collect()
            }
            None => vec![id],
        }
    }

    fn pick(&mut self, ids: impl IntoIterator<Item = u32>) {
        for id in ids {
            self.picked.retain(|p| *p != id);
            self.picked.push(id);
        }
    }

    /// Puts what has changed into the history once the player is done changing it.
    fn remember(&mut self, now: f64, busy: bool) {
        if self.now.is_none() {
            self.now = Some(LAYER.snapshot());
            self.stamp = stamp();
        }
        let is = stamp();
        if is != self.stamp {
            self.stamp = is;
            self.touched = Some(now);
        }
        if !busy && self.touched.is_some_and(|at| now - at > 0.3) {
            self.settle();
        }
    }

    fn settle(&mut self) {
        if self.touched.take().is_none() {
            return;
        }
        let new = LAYER.snapshot();
        if let Some(old) = self.now.replace(new.clone())
            && old != new
        {
            self.undo.push(old);
            self.redo.clear();
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
        }
    }

    fn step(&mut self, back: bool) -> bool {
        if stamp() != self.stamp {
            self.stamp = stamp();
            self.touched = Some(0.0);
        }
        self.settle();
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(json) = from.pop() else {
            return false;
        };
        LAYER.restore(&json);
        to.extend(self.now.replace(json));
        self.stamp = stamp();
        self.picked.retain(|id| LAYER.find(*id).is_some());
        true
    }

    fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.touched.is_some()
    }
}

impl Hub {
    /// Opens the editor in the menu's place.
    pub fn open_editor(&mut self) {
        self.open();
        let kept = std::mem::take(&mut self.editor);
        self.editor = Editor {
            open: true,
            // Off only while the player has it off.
            bare: kept.bare,
            panel_at: kept.panel_at,
            bar_at: kept.bar_at,
            grid: kept.grid,
            clip: kept.clip,
            ..Editor::default()
        };
        self.filter.clear();
        self.gutter = 14.0;
        self.guide.first("editor");
    }

    pub fn close_editor(&mut self) {
        self.editor.settle();
        self.editor.open = false;
        self.gutter = GUTTER;
        self.filter.clear();
        self.popup = None;
        self.confirm = None;
        self.guide.gone();
        self.mem.leave_edit();
    }

    pub fn is_editing(&self) -> bool {
        self.editor.open
    }

    /// One frame of the editor, over the HUD drawn just before.
    pub fn draw_editor(&mut self, frame: Frame, mut bench: Bench) {
        let prefs = PREFS.get();
        let place = Place::centred(frame.screen, frame.gui, (WIDTH, HEIGHT), prefs.size);
        self.clock = frame.now;
        self.editor.screen = frame.screen;
        let bare = self.editor.bare;
        let shown = bench.stage.shown().iter();
        let shown = shown.filter(|s| !bare || s.piece.kind.native.is_none());
        self.editor.shown = shown.copied().collect();
        let theme = prefs.theme();
        let canvas = Canvas {
            batch: frame.batch,
            atlas: frame.atlas,
            place,
            alpha: 1.0,
            round: theme.round,
            slant: Slant::default(),
        };
        let mut events = frame.events;
        self.record(&mut events);
        self.guide.keys(&mut events, self.clock);
        let mut mem = std::mem::take(&mut self.mem);
        let mut ui = Ui::new(
            canvas,
            frame.host,
            frame.store,
            frame.modules,
            theme,
            &mut mem,
            events,
            place.to_design(frame.mouse),
            frame.now,
            prefs.motion,
        );
        let ui = &mut ui;
        ui.modifiers = frame.modifiers;
        let (left, top) = place.to_design((0.0, 0.0));
        let (right, bottom) = place.to_design(frame.screen);
        ui.bounds = [left, top, right - left, bottom - top];
        self.take_bind(ui);
        let shown = ui.ease_from(id("open"), 0.0, 1.0, SLOW);
        ui.faded(shown, |ui| {
            self.board(ui);
            self.bar(ui);
            if self.editor.library.is_some() {
                self.library(ui, &mut bench);
            } else if self.editor.panel.is_some() {
                self.panel(ui);
            }
            self.shortcut_sheet(ui);
        });
        self.popups(ui);
        self.toasts.draw(ui, self.recording.is_some());
        self.editor_keys(ui);
        self.guide.draw(ui);
        let busy = !matches!(self.editor.doing, Doing::Nothing) || ui.mem.held.is_some();
        self.editor.remember(ui.now, busy);
        ui.finish();
        let asked = std::mem::replace(&mut self.mem, mem);
        self.mem.join(asked);
    }

    fn editor_keys(&mut self, ui: &mut Ui) {
        if ui.mem.edit.is_some() || self.recording.is_some() {
            return;
        }
        if ui.take_key("key.keyboard.escape", 0) {
            self.back_out(ui);
            return;
        }
        if self.popup.is_some() || self.confirm.is_some() || self.editor.library.is_some() {
            return;
        }
        const KEYS: [(&str, u8, Do); 22] = [
            ("c", CTRL, Do::Copy),
            ("x", CTRL, Do::Cut),
            ("v", CTRL, Do::Paste(None)),
            ("d", CTRL, Do::Duplicate),
            ("a", CTRL, Do::All),
            ("z", CTRL, Do::Undo),
            ("y", CTRL, Do::Redo),
            ("z", CTRL | SHIFT, Do::Redo),
            ("g", CTRL, Do::Group),
            ("g", CTRL | SHIFT, Do::Ungroup),
            ("delete", 0, Do::Delete),
            ("backspace", 0, Do::Delete),
            ("h", 0, Do::Hide),
            ("l", 0, Do::Lock),
            ("r", 0, Do::ResetPlace),
            ("e", 0, Do::Settings),
            ("enter", 0, Do::Settings),
            ("n", 0, Do::Add),
            ("t", 0, Do::Attach),
            ("s", 0, Do::Style),
            ("f1", 0, Do::Shortcuts),
            ("slash", SHIFT, Do::Shortcuts),
        ];
        for (key, modifiers, what) in KEYS {
            if ui.take_key(&format!("key.keyboard.{key}"), modifiers) {
                self.edit(ui, what);
            }
        }
        if ui.take_key("key.keyboard.g", 0) {
            self.editor.grid = !self.editor.grid;
        }
        if ui.take_key("key.keyboard.v", 0) {
            self.editor.bare = !self.editor.bare;
        }
        for (key, x, y) in [
            ("left", -1.0, 0.0),
            ("right", 1.0, 0.0),
            ("up", 0.0, -1.0),
            ("down", 0.0, 1.0),
        ] {
            for (modifiers, far) in [(0, 1.0), (SHIFT, 10.0), (ALT, 1.0)] {
                if ui.take_key(&format!("key.keyboard.{key}"), modifiers) {
                    self.nudge((x * far, y * far));
                }
            }
        }
        for (modifiers, back) in [(0, false), (SHIFT, true)] {
            if ui.take_key("key.keyboard.tab", modifiers) {
                self.next(back);
            }
        }
    }

    /// Escape leaves what was opened last, and the editor in the end.
    fn back_out(&mut self, ui: &mut Ui) {
        let editor = &mut self.editor;
        if self.confirm.take().is_some() || self.popup.take().is_some() {
        } else if !matches!(editor.doing, Doing::Nothing) {
            editor.cancel();
        } else if editor.attaching {
            editor.attaching = false;
        } else if editor.shortcuts {
            editor.shortcuts = false;
        } else if editor.library.take().is_some() || editor.panel.take().is_some() {
        } else if editor.entered.take().is_some() {
            let last = editor.picked.last().copied();
            editor.picked = last.map_or_else(Vec::new, |id| editor.unit(id));
        } else if !editor.picked.is_empty() {
            editor.picked.clear();
        } else {
            ui.mem.sound(Sound::Close);
            ui.mem.requests.push(Request::Close);
        }
    }

    /// Picks the next HUD on the screen.
    fn next(&mut self, back: bool) {
        let editor = &mut self.editor;
        let count = editor.shown.len();
        if count == 0 {
            return;
        }
        let at = editor.picked.last().and_then(|id| {
            let mut shown = editor.shown.iter();
            shown.position(|s| s.piece.id == *id)
        });
        let to = match (at, back) {
            (None, _) => 0,
            (Some(i), true) => (i + count - 1) % count,
            (Some(i), false) => (i + 1) % count,
        };
        editor.picked = editor.unit(editor.shown[to].piece.id);
    }

    pub(crate) fn edit(&mut self, ui: &mut Ui, what: Do) {
        let pieces = self.editor.pieces();
        if pieces.is_empty()
            && !matches!(
                what,
                Do::Paste(_)
                    | Do::All
                    | Do::Undo
                    | Do::Redo
                    | Do::Add
                    | Do::Style
                    | Do::Shortcuts
                    | Do::Tour
            )
        {
            return;
        }
        let editor = &mut self.editor;
        let sound = match what {
            Do::Delete | Do::Cut => Sound::Off,
            _ => Sound::Click,
        };
        ui.mem.sound(sound);
        match what {
            Do::Settings => {
                editor.library = None;
                editor.panel = if editor.panel == Some(About::Picked) {
                    None
                } else {
                    Some(About::Picked)
                };
            }
            Do::Copy | Do::Cut => {
                let ids = &editor.picked;
                editor.clip = saved(ids);
                if what == Do::Cut {
                    editor.delete();
                }
            }
            Do::Paste(at) => {
                let clip = editor.clip.clone();
                editor.paste(&clip, at);
            }
            Do::Duplicate => {
                let copies = saved(&editor.picked);
                editor.paste(&copies, None);
            }
            Do::Delete => editor.delete(),
            Do::Hide => {
                let hide = pieces.iter().any(|p| !p.state().hidden);
                pieces.iter().for_each(|p| p.change(|s| s.hidden = hide));
            }
            Do::Lock => {
                let lock = pieces.iter().any(|p| !p.state().locked);
                pieces.iter().for_each(|p| p.change(|s| s.locked = lock));
            }
            Do::ResetPlace => {
                for piece in pieces.iter().filter(|p| !p.state().locked) {
                    if piece.kind.native.is_some() {
                        piece.change(|s| s.place = vision_hud::Place::HOME);
                        continue;
                    }
                    let Some([_, _, w, h]) = editor.rect(piece.id) else {
                        continue;
                    };
                    let (sw, sh) = editor.screen;
                    let to = ((sw - w) / 2.0, (sh - h) / 2.0);
                    piece.change(|s| {
                        s.place = vision_hud::Place::at(to, (w, h), (sw, sh));
                    });
                }
            }
            Do::Group => {
                if pieces.len() > 1 {
                    let all = LAYER.everything();
                    let next = all.iter().filter_map(|p| p.state().group).max();
                    let group = next.map_or(1, |g| g.wrapping_add(1));
                    let into = |p: &&Piece| p.change(|s| s.group = Some(group));
                    pieces.iter().for_each(into);
                    editor.entered = None;
                }
            }
            Do::Ungroup => {
                pieces.iter().for_each(|p| p.change(|s| s.group = None));
                editor.entered = None;
            }
            Do::Attach => {
                if editor.shown.len() > pieces.len() {
                    editor.attaching = true;
                    editor.panel = None;
                } else {
                    self.toasts
                        .say("Nothing to attach to", "Add another HUD first.");
                }
            }
            Do::Detach => pieces.iter().for_each(|p| {
                let rect = editor.rect(p.id);
                p.change(|s| {
                    s.place.tie = None;
                    if let Some([x, y, w, h]) = rect {
                        s.place.put((x, y), (w, h), editor.screen);
                    }
                });
            }),
            Do::Front | Do::Back => {
                let all = LAYER.pieces();
                let orders = || all.iter().map(|p| p.state().order);
                let front = what == Do::Front;
                let to = if front {
                    orders().max().map_or(0, |o| o + 1)
                } else {
                    orders().min().map_or(0, |o| o - 1)
                };
                pieces.iter().for_each(|p| p.change(|s| s.order = to));
            }
            Do::All => {
                let free = editor
                    .shown
                    .iter()
                    .filter(|s| own(s) && !s.piece.state().locked);
                editor.picked = free.map(|s| s.piece.id).collect();
            }
            Do::Undo | Do::Redo => _ = editor.step(what == Do::Undo),
            Do::Add => {
                editor.library = match editor.library {
                    None => Some(library::Library::default()),
                    Some(_) => None,
                };
                ui.mem.restart(id("library in"));
            }
            Do::Style => {
                editor.library = None;
                editor.panel = if editor.panel == Some(About::Style) {
                    None
                } else {
                    Some(About::Style)
                };
            }
            Do::Shortcuts => editor.shortcuts = !editor.shortcuts,
            Do::Tour => self.guide.start("editor"),
        }
    }

    /// The menu over `hit`, or over the empty screen.
    fn hud_menu(&mut self, ui: &mut Ui, hit: bool) {
        let editor = &self.editor;
        let item = |icon, label: &str, what| Item::new(icon, label, Act::Hud(what));
        let at = ui.c.place.to_gui(ui.mouse);
        let mut items = Vec::new();
        if hit {
            let pieces = editor.pieces();
            let any =
                |test: fn(&vision_hud::State) -> bool| pieces.iter().any(|p| test(&p.state()));
            let (hide, lock) = (any(|s| !s.hidden), any(|s| !s.locked));
            let native = pieces.iter().all(|p| p.kind.native.is_some());
            items = vec![
                item("cog", "Settings", Do::Settings),
                item("copy", "Copy", Do::Copy),
                item("scissors", "Cut", Do::Cut),
                item("copy-plus", "Duplicate", Do::Duplicate),
                item(
                    if hide { "eye-off" } else { "eye" },
                    if hide { "Hide in game" } else { "Show in game" },
                    Do::Hide,
                ),
                item(
                    if lock { "lock" } else { "unlock" },
                    if lock { "Lock" } else { "Unlock" },
                    Do::Lock,
                ),
                item("layers", "Bring to front", Do::Front),
                item("layers", "Send to back", Do::Back),
                item(
                    "refresh",
                    if native {
                        "Back to its place"
                    } else {
                        "Back to the middle"
                    },
                    Do::ResetPlace,
                ),
            ];
            if native {
                let never = [
                    Do::Copy,
                    Do::Cut,
                    Do::Duplicate,
                    Do::Front,
                    Do::Back,
                    Do::Delete,
                ];
                items.retain(|i| !matches!(&i.act, Act::Hud(what) if never.contains(what)));
            }
            if any(|s| s.place.tie.is_some()) {
                items.push(item("x-circle", "Detach", Do::Detach));
            } else {
                items.push(item("move", "Attach to another HUD", Do::Attach));
            }
            if any(|s| s.group.is_some()) {
                items.push(item("ungroup", "Ungroup", Do::Ungroup));
            } else if pieces.len() > 1 {
                items.push(item("group", "Group", Do::Group));
            }
            if !native {
                items.push(item("trash", "Delete", Do::Delete));
            }
        } else {
            items.push(item("plus", "Add a HUD", Do::Add));
            items.push(item("select-all", "Select all", Do::All).on(!editor.shown.is_empty()));
            items.push(item("paintbrush", "HUD style", Do::Style));
        }
        let paste = item("clipboard", "Paste", Do::Paste(Some(at)));
        items.push(paste.on(!editor.clip.is_empty()));
        items.push(item("undo", "Undo", Do::Undo).on(editor.can_undo()));
        items.push(item("redo", "Redo", Do::Redo).on(!editor.redo.is_empty()));
        if !hit {
            items.push(item("keyboard", "Keyboard shortcuts", Do::Shortcuts));
            items.push(item("info", "Take the tour", Do::Tour));
        }
        self.popup = Some(Popup::Menu {
            at: ui.mouse,
            items,
        });
    }

    fn shortcut_sheet(&mut self, ui: &mut Ui) {
        use crate::canvas::{Align, BODY, TITLE_SMALL};
        if !self.editor.shortcuts {
            ui.mem.restart(id("shortcuts in"));
            return;
        }
        const SHEET: [(&str, &[(&str, &str)]); 3] = [
            (
                "Moving",
                &[
                    ("Move without snapping", "Alt + Drag"),
                    ("Move by 1 pixel", "Arrow keys"),
                    ("Move by 10 pixels", "Shift + Arrow keys"),
                    ("Change the size", "Drag a corner"),
                    ("Change width and height", "Shift + Drag a corner"),
                    ("Grid", "G"),
                    ("The parts of Minecraft's own HUD", "V"),
                    ("Back to the middle", "R"),
                    ("Attach to another HUD", "T"),
                ],
            ),
            (
                "Selecting",
                &[
                    ("Select several", "Drag empty space"),
                    ("Add to the selection", "Shift + Click"),
                    ("Add or remove one", "Ctrl + Click"),
                    ("Measure to another HUD", "Alt + Hover"),
                    ("Next HUD", "Tab"),
                    ("Select all", "Ctrl + A"),
                    ("One HUD of a group", "Double click"),
                    ("Group", "Ctrl + G"),
                    ("Ungroup", "Ctrl + Shift + G"),
                ],
            ),
            (
                "Editing",
                &[
                    ("Add a HUD", "N"),
                    ("Settings", "E"),
                    ("Style of every HUD", "S"),
                    ("Hide or show in game", "H"),
                    ("Lock or unlock", "L"),
                    ("Copy, cut, paste", "Ctrl + C, X, V"),
                    ("Duplicate", "Ctrl + D"),
                    ("Delete", "Delete"),
                    ("Undo, redo", "Ctrl + Z, Y"),
                ],
            ),
        ];
        let t = ui.ease_from(id("shortcuts in"), 0.0, 1.0, QUICK);
        let [bx, by, bw, bh] = ui.bounds;
        let (w, h) = (1080.0, 400.0);
        let rect = [bx + (bw - w) / 2.0, by + (bh - h) / 2.0, w, h];
        ui.above(ui.bounds, |ui| {
            ui.faded(t, |ui| {
                ui.c.rect(ui.bounds, 0.0, 0x8C00_0000);
                ui.sheet(rect);
                let [x, y, ..] = rect;
                for (i, (title, rows)) in SHEET.iter().enumerate() {
                    let x = x + 28.0 + i as f32 * 346.0;
                    let ink = ui.t.text;
                    ui.text(title, (x, y + 36.0), TITLE_SMALL, Align::Left, ink);
                    for (j, (what, keys)) in rows.iter().enumerate() {
                        let mid = y + 76.0 + j as f32 * 34.0;
                        let ink = ui.t.muted;
                        ui.text(what, (x, mid), BODY, Align::Left, ink);
                        ui.key_hint(keys, (x + 326.0, mid), Align::Right);
                    }
                }
            });
        });
        if ui.pressed(Mouse::Left) && !crate::canvas::inside(rect, ui.mouse) {
            self.editor.shortcuts = false;
        }
    }
}

/// What a copy of these is made from. Ties and groups among them stay among the copies.
fn saved(ids: &[u32]) -> Vec<Json> {
    let all = LAYER.snapshot();
    let huds = all["huds"].as_array().into_iter().flatten();
    let one = |json: &&Json| {
        let id = json["id"].as_u64().and_then(|id| u32::try_from(id).ok());
        id.is_some_and(|id| ids.contains(&id))
    };
    huds.filter(one).cloned().collect()
}

impl Editor {
    fn delete(&mut self) {
        for id in std::mem::take(&mut self.picked) {
            let piece = LAYER.find(id).filter(|p| !p.state().locked);
            if let Some(part) = piece.filter(|p| p.kind.native.is_some()) {
                // The game's own can only be hidden.
                part.change(|s| s.hidden = true);
                self.picked.push(id);
            } else if piece.is_some() {
                LAYER.remove(id);
            } else {
                self.picked.push(id);
            }
        }
        if self.picked.is_empty() && self.panel == Some(About::Picked) {
            self.panel = None;
        }
    }

    /// Adds copies of `clip`, a little aside or with their middle at `at`, and picks them.
    fn paste(&mut self, clip: &[Json], at: Option<(f32, f32)>) {
        let copy = |json: &Json| Some((json["id"].as_u64()?, LAYER.paste(json)?));
        let made: Vec<(u64, &'static Piece)> = clip.iter().filter_map(copy).collect();
        let next = LAYER.pieces().iter().filter_map(|p| p.state().group).max();
        let next = next.map_or(1, |g| g.wrapping_add(1));
        let mut groups: Vec<u64> = Vec::new();
        for (old, piece) in &made {
            let json = clip.iter().find(|json| json["id"].as_u64() == Some(*old));
            let group = json.and_then(|json| json["group"].as_u64()).map(|group| {
                let known = groups.iter().position(|g| *g == group);
                let i = known.unwrap_or_else(|| {
                    groups.push(group);
                    groups.len() - 1
                });
                next.wrapping_add(i as u32)
            });
            piece.change(|state| {
                state.group = group;
                state.locked = false;
                state.place.held = (None, None);
                let to = state.place.tie.map(|tie| tie.to);
                let twin = to.and_then(|to| made.iter().find(|(old, _)| *old == u64::from(to)));
                match (&mut state.place.tie, twin) {
                    (Some(tie), Some((_, twin))) => tie.to = twin.id,
                    (tie, _) => *tie = None,
                }
                if state.place.tie.is_none() && at.is_none() {
                    // Right and down, whichever edge it is measured from.
                    let aside = |third| if third == 2 { -8.0 } else { 8.0 };
                    state.place.away.0 += aside(state.place.third.0);
                    state.place.away.1 += aside(state.place.third.1);
                }
            });
        }
        if let Some(at) = at {
            self.gather(&made, at);
        }
        self.entered = None;
        self.picked = made.iter().map(|(_, piece)| piece.id).collect();
    }

    /// Moves the copies so that their middle is at `at`. Their sizes are the originals'.
    fn gather(&self, made: &[(u64, &'static Piece)], at: (f32, f32)) {
        let old = |id: u64| u32::try_from(id).ok().and_then(|id| self.rect(id));
        let boxes: Vec<_> = made
            .iter()
            .map(|(id, piece)| {
                // One that was cut is not on the screen any more.
                let size = old(*id).map_or((60.0, 20.0), |r| (r[2], r[3]));
                let (x, y) = piece.state().place.corner(size, self.screen, None);
                (*piece, [x, y, size.0, size.1])
            })
            .collect();
        let Some([x, y, w, h]) = snap::union(boxes.iter().map(|b| b.1)) else {
            return;
        };
        let by = (at.0 - x - w / 2.0, at.1 - y - h / 2.0);
        for (piece, rect) in boxes {
            let [x, y, w, h] = snap::moved(rect, by);
            piece.change(|s| s.place.put((x, y), (w, h), self.screen));
        }
    }
}
