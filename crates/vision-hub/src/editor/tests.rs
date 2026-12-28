//! The editor used as a player would, without a window.
use super::{About, Do};
use crate::{
    Event, HEIGHT, Mouse, PREFS, Request, WIDTH,
    canvas::{Place, Rect},
    tests::Desk,
};
use vision_config::{
    Module, Value,
    keybind::{ALT, CTRL, SHIFT},
};
use vision_hud::{LAYER, Piece, widgets};

/// A screen of 1920 by 1080 at the GUI scale the tests have.
struct Table {
    desk: Desk,
    place: Place,
    gui: f32,
}

impl Table {
    fn new() -> Self {
        let mut desk = Desk::new();
        for piece in LAYER.pieces().iter() {
            LAYER.remove(piece.id);
        }
        desk.hub.open_editor();
        desk.frame(Vec::new());
        let (w, h) = desk.hub.editor.screen;
        let gui = 1920.0 / w;
        Self {
            desk,
            place: Place::centred((w, h), gui, (WIDTH, HEIGHT), PREFS.get().size),
            gui,
        }
    }

    fn add(&mut self, kind: &str, at: (f32, f32)) -> &'static Piece {
        let piece = LAYER.add(widgets::find(kind).unwrap());
        piece.change(|s| {
            s.place = vision_hud::Place::at(at, (10.0, 10.0), self.desk.hub.editor.screen)
        });
        self.desk.frame(Vec::new());
        // Its size is only known now.
        let [_, _, w, h] = self.rect(piece);
        let screen = self.desk.hub.editor.screen;
        piece.change(|s| s.place = vision_hud::Place::at(at, (w, h), screen));
        self.settle();
        piece
    }

    /// Long enough for a change to be in the history.
    fn settle(&mut self) {
        self.desk.frame(Vec::new());
        self.desk.now += 1.0;
        self.desk.frame(Vec::new());
    }

    fn rect(&self, piece: &Piece) -> Rect {
        let mut shown = self.desk.stage.shown().iter();
        shown.find(|s| s.piece.id == piece.id).unwrap().rect
    }

    /// The mouse, in GUI pixels.
    fn to(&mut self, at: (f32, f32), events: Vec<Event>) {
        self.desk.mouse = self.place.to_design(at);
        self.desk.frame(events);
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.to(from, vec![]);
        self.to(from, vec![Event::Press(Mouse::Left)]);
        let half = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.to(half, vec![]);
        self.to(to, vec![]);
        self.to(to, vec![Event::Release(Mouse::Left)]);
        self.settle();
    }

    fn click(&mut self, at: (f32, f32)) {
        self.to(at, vec![]);
        self.to(at, vec![Event::Press(Mouse::Left)]);
        self.to(at, vec![Event::Release(Mouse::Left)]);
    }

    fn key(&mut self, key: &str, modifiers: u8) {
        self.desk.frame(vec![Event::Key {
            name: format!("key.keyboard.{key}"),
            modifiers,
        }]);
    }

    fn picked(&self) -> Vec<u32> {
        self.desk.hub.editor.picked.clone()
    }
}

fn middle([x, y, w, h]: Rect) -> (f32, f32) {
    (x + w / 2.0, y + h / 2.0)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

#[test]
fn a_hud_is_dragged_and_snaps_to_the_edge() {
    let mut table = Table::new();
    let fps = table.add("fps", (200.0, 100.0));
    let from = table.rect(fps);
    let hold = middle(from);
    // 6 from the left edge, where the padding of 4 pulls it.
    table.drag(hold, (hold.0 - from[0] + 6.0, hold.1 + 60.0));
    let to = table.rect(fps);
    assert!(near(to[0], 4.0), "{to:?}");
    assert!(near(to[1], from[1] + 60.0), "{to:?}");
    assert_eq!(fps.state().place.held.0, Some(0.0));
    assert_eq!(table.picked(), [fps.id]);
    // With Alt it goes where it is put.
    table.desk.modifiers = ALT;
    let hold = middle(to);
    table.drag(hold, (hold.0 + 3.0, hold.1));
    assert!(near(table.rect(fps)[0], 7.0));
}

#[test]
fn undo_and_redo_go_through_every_change() {
    let mut table = Table::new();
    let fps = table.add("fps", (200.0, 100.0));
    table.click(middle(table.rect(fps)));
    table.key("right", SHIFT);
    table.settle();
    assert!(near(table.rect(fps)[0], 210.0));
    table.key("h", 0);
    assert!(fps.state().hidden);
    table.key("z", CTRL);
    table.desk.frame(vec![]);
    assert!(!fps.state().hidden);
    table.key("z", CTRL);
    table.desk.frame(vec![]);
    assert!(near(table.rect(fps)[0], 200.0));
    table.key("y", CTRL);
    table.key("z", CTRL | SHIFT);
    table.desk.frame(vec![]);
    assert!(fps.state().hidden && near(table.rect(fps)[0], 210.0));
    // Deleting comes back too, as the same HUD.
    table.key("delete", 0);
    assert!(LAYER.pieces().is_empty());
    table.key("z", CTRL);
    assert_eq!(LAYER.pieces().len(), 1);
    assert_eq!(LAYER.pieces()[0].id, fps.id);
}

#[test]
fn several_are_picked_grouped_copied_and_lined_up() {
    let mut table = Table::new();
    let a = table.add("fps", (100.0, 60.0));
    let b = table.add("cps", (180.0, 120.0));
    table.drag((60.0, 40.0), (300.0, 200.0));
    assert_eq!(table.picked().len(), 2);
    table.desk.hub.align(0, 0.0);
    table.settle();
    assert!(near(table.rect(a)[0], table.rect(b)[0]));
    table.key("g", CTRL);
    assert!(a.state().group.is_some() && a.state().group == b.state().group);
    // One of a group brings the other along.
    table.click((400.0, 250.0));
    assert!(table.picked().is_empty());
    let before = table.rect(b);
    let hold = middle(table.rect(a));
    table.desk.modifiers = ALT;
    table.drag(hold, (hold.0 + 50.0, hold.1 + 10.0));
    table.desk.modifiers = 0;
    assert!(near(table.rect(b)[0], before[0] + 50.0));
    // Copies are a group of their own.
    table.key("d", CTRL);
    table.settle();
    let all = LAYER.pieces();
    assert_eq!(all.len(), 4);
    assert_ne!(all[2].state().group, a.state().group);
    assert_eq!(all[2].state().group, all[3].state().group);
    assert_eq!(table.picked(), [all[2].id, all[3].id]);
}

#[test]
fn a_corner_changes_the_size_and_the_other_corner_stays() {
    let mut table = Table::new();
    let shape = table.add("shape", (100.0, 100.0));
    let from = table.rect(shape);
    table.click(middle(from));
    let corner = (from[0] + from[2], from[1] + from[3]);
    table.drag(corner, (corner.0 + from[2], corner.1 + from[3]));
    let to = table.rect(shape);
    assert_eq!(shape.value("scale"), Some(Value::Number(2.0)));
    assert!(near(to[0], from[0]) && near(to[2], from[2] * 2.0), "{to:?}");
    // With Shift the width and the height are on their own.
    table.desk.modifiers = SHIFT;
    let corner = (to[0], to[1]);
    table.drag(corner, (corner.0 + 20.0, corner.1));
    let last = table.rect(shape);
    assert!(
        near(last[2], to[2] - 20.0) && near(last[3], to[3]),
        "{last:?}"
    );
    assert!((last[0] + last[2] - to[0] - to[2]).abs() < 1.1, "{last:?}");
}

#[test]
fn an_attached_hud_follows_and_never_in_a_circle() {
    let mut table = Table::new();
    let a = table.add("fps", (100.0, 60.0));
    let b = table.add("cps", (100.0, 90.0));
    table.click(middle(table.rect(b)));
    table.key("t", 0);
    table.click(middle(table.rect(a)));
    assert_eq!(b.state().place.tie.unwrap().to, a.id);
    table.click(middle(table.rect(a)));
    table.key("t", 0);
    table.click(middle(table.rect(b)));
    assert!(a.state().place.tie.is_none());
    let before = table.rect(b);
    table.key("right", SHIFT);
    table.desk.frame(vec![]);
    assert!(near(table.rect(b)[0], before[0] + 10.0));
}

#[test]
fn a_hud_is_found_added_and_set() {
    let mut table = Table::new();
    table.key("n", 0);
    table.desk.frame(vec![]);
    assert!(table.desk.hub.editor.library.is_some());
    let [x, y, w, _] = table.desk.hub.mem.marks["library"];
    let field = table.place.to_gui((x + w - 200.0, y + 34.0));
    table.click(field);
    let typed = "fps".chars().map(Event::Text).collect();
    table.desk.frame(typed);
    table.click(table.place.to_gui((x + 100.0, y + 160.0)));
    table.desk.frame(vec![]);
    let all = LAYER.pieces();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].kind.id, "fps");
    assert_eq!(table.picked(), [all[0].id]);
    // Its settings, and the style of all of them.
    table.key("e", 0);
    table.desk.frame(vec![]);
    assert_eq!(table.desk.hub.editor.panel, Some(About::Picked));
    assert!(table.desk.hub.mem.marks.contains_key("panel"));
    table.key("s", 0);
    table.desk.frame(vec![]);
    assert_eq!(table.desk.hub.editor.panel, Some(About::Style));
    // Escape goes back one thing at a time.
    table.key("escape", 0);
    assert!(table.desk.hub.editor.panel.is_none());
    table.key("escape", 0);
    assert!(table.picked().is_empty());
    assert!(!table.desk.asked.contains(&Request::Close));
    table.key("escape", 0);
    assert!(table.desk.asked.contains(&Request::Close));
    _ = (Do::Add, table.gui);
}
