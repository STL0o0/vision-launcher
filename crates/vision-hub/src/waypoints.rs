//! The waypoints page: the places of this world or server, and everything about the one that is
//! picked. A new one starts where the player stands.
use crate::{
    canvas::{Align, BODY, LABEL, Rect, SMALL},
    pick::{self, Picker},
    shell::{GUTTER, Hub},
    theme::{MD, fade},
    ui::{Sound, Ui, id},
    widgets::{Field, Look, SMALL_H},
};
use vision_config::Colour;
use vision_mods::waypoints::{self, Waypoint};

const ROW: f32 = 58.0;
const SIDE: f32 = pick::WIDTH + 24.0;

/// What the page keeps.
#[derive(Default)]
pub(crate) struct Places {
    picked: Option<u32>,
    picker: Option<Picker>,
}

impl Places {
    fn pick(&mut self, id: u32, colour: u32) {
        self.picked = Some(id);
        self.picker = Some(Picker::new(Colour::new(colour)));
    }
}

fn dimension(id: &str) -> String {
    match id.strip_prefix("minecraft:").unwrap_or(id) {
        "overworld" => "Overworld".into(),
        "the_nether" => "Nether".into(),
        "the_end" => "End".into(),
        other => other.replace('_', " "),
    }
}

fn spot(one: &Waypoint) -> String {
    match one.y {
        Some(y) => format!("{}, {y}, {}", one.x, one.z),
        None => format!("{}, {}", one.x, one.z),
    }
}

impl Hub {
    /// Opens the page with a new waypoint where the player stands.
    pub fn new_waypoint(&mut self) {
        let id = waypoints::add_here();
        self.go(crate::Page::Waypoints);
        let all = waypoints::all();
        if let Some(one) = all.iter().find(|w| w.id == id) {
            self.places.pick(id, one.colour);
        }
    }

    pub(crate) fn waypoints(&mut self, ui: &mut Ui, area: Rect) {
        let here = waypoints::here();
        let (x, y) = (area[0] + GUTTER, area[1]);
        let w = area[2] - GUTTER * 2.0;
        if here.world.is_empty() {
            ui.empty([x, y, w, area[3]], "globe", "Join a world or a server to see its waypoints.");
            return;
        }
        let all = waypoints::all();
        let wide = ui.button_width("Create waypoint", true);
        let add = [x + w - wide, y, wide, SMALL_H];
        if ui.button(id("waypoint new"), add, "Create waypoint", Some("plus"), Look::Primary, true) {
            self.new_waypoint();
            return;
        }
        let many = format!("{} in this {}", all.len(), if here.world.starts_with("world-") { "world" } else { "server" });
        ui.text(&many, (x, y + SMALL_H / 2.0), SMALL, Align::Left, ui.t.muted);
        let top = y + 46.0;
        let high = area[1] + area[3] - top;
        if all.is_empty() {
            ui.empty([x, top, w, high - 30.0], "globe", "No waypoints yet. Press the key for a new one, or the button above.");
            return;
        }
        let picked = self.places.picked.and_then(|id| all.iter().find(|w| w.id == id)).cloned();
        let list_w = if picked.is_some() { w - SIDE - 16.0 } else { w };
        let mut wanted = None;
        ui.scroll(id("waypoints"), [x - 6.0, top, list_w + 12.0, high], |ui, top| {
            for (i, one) in all.iter().enumerate() {
                let rect = [x, top + 2.0 + i as f32 * (ROW + 8.0), list_w, ROW];
                if ui.seen(rect) && row(ui, rect, one, here.at, here.dimension == one.dimension, self.places.picked == Some(one.id)) {
                    wanted = Some((one.id, one.colour));
                }
            }
            top + all.len() as f32 * (ROW + 8.0) + 20.0
        });
        if let Some((id, colour)) = wanted {
            ui.mem.sound(Sound::Click);
            if self.places.picked == Some(id) {
                self.places.picked = None;
            } else {
                self.places.pick(id, colour);
            }
        }
        if let Some(one) = picked {
            self.edit_waypoint(ui, [x + w - SIDE, top, SIDE, high - 16.0], &one);
        }
    }

    /// Everything about one of them.
    fn edit_waypoint(&mut self, ui: &mut Ui, rect: Rect, one: &Waypoint) {
        let [x, _, w, h] = rect;
        ui.c.rect(rect, MD, ui.t.card);
        ui.c.border(rect, MD, ui.t.border);
        ui.scroll(id(("waypoint edit", one.id)), rect, |ui, top| {
            let (left, room) = (x + 12.0, w - 24.0);
            let mut at = top + 14.0;
            let (out, text) = ui.field(id(("waypoint name", one.id)), [left, at, room, 36.0], &one.name, "Name", Field::default(), true);
            if out.changed {
                waypoints::change(one.id, |w| w.name = text.chars().take(40).collect());
            }
            at += 46.0;
            let third = (room - 16.0) / 3.0;
            let values = [Some(one.x), one.y, Some(one.z)];
            for (i, (label, value)) in ["X", "Y", "Z"].into_iter().zip(values).enumerate() {
                let fx = left + i as f32 * (third + 8.0);
                ui.text(label, (fx, at + 7.0), SMALL, Align::Left, ui.t.muted);
                let shown = value.map_or_else(String::new, |v| v.to_string());
                let hint = if i == 1 { "Any" } else { "0" };
                let look = Field { keeps: true, ..Field::default() };
                let (out, text) = ui.field(id(("waypoint at", one.id, i)), [fx, at + 18.0, third, 34.0], &shown, hint, look, true);
                let typed = text.trim().parse::<i32>().ok().map(|v| v.clamp(-30_000_000, 30_000_000));
                if out.changed && (typed.is_some() || i == 1 && text.trim().is_empty()) {
                    waypoints::change(one.id, |w| match i {
                        0 => w.x = typed.unwrap_or(w.x),
                        1 => w.y = typed,
                        _ => w.z = typed.unwrap_or(w.z),
                    });
                }
            }
            at += 64.0;
            ui.text("Show in the world", (left, at + 11.0), BODY, Align::Left, ui.t.text);
            if let Some(on) = ui.switch(id(("waypoint shown", one.id)), (left + room - 42.0, at), one.shown, true) {
                waypoints::change(one.id, |w| w.shown = on);
            }
            at += 34.0;
            let picker = self.places.picker.get_or_insert_with(|| Picker::new(Colour::new(one.colour)));
            if let Some(new) = pick::plain(ui, picker, (x + (w - pick::WIDTH) / 2.0, at), Colour::new(one.colour)) {
                waypoints::change(one.id, |w| w.colour = new.argb | 0xFF00_0000);
            }
            at += pick::plain_height() + 6.0;
            if ui.button(id(("waypoint delete", one.id)), [left, at, room, SMALL_H], "Delete", Some("trash"), Look::Plain, true) {
                waypoints::delete(one.id);
                self.places.picked = None;
            }
            (at + SMALL_H + 14.0).max(top + h)
        });
    }
}

fn row(ui: &mut Ui, rect: Rect, one: &Waypoint, at: [f64; 3], same: bool, on: bool) -> bool {
    let of = id(("waypoint", one.id));
    let touch = ui.touch(of, rect);
    let lit = ui.flag(id((of, "lit")), touch.over);
    let t = ui.flag(id((of, "on")), on);
    let [x, y, w, h] = rect;
    ui.c.rect(rect, MD, ui.t.card);
    ui.c.rect(rect, MD, fade(ui.t.text, 0.05 * lit));
    ui.c.border(rect, MD, ui.t.border);
    ui.c.border(rect, MD, fade(ui.t.accent, t));
    let seen = if one.shown { 1.0 } else { 0.4 };
    ui.c.circle((x + 24.0, y + h / 2.0), 8.0, fade(one.colour, seen));
    let far = if same { format!("{:.0} m", waypoints::far(one, at)) } else { dimension(&one.dimension) };
    let end = ui.c.width(&far, BODY);
    ui.text(&far, (x + w - 18.0, y + h / 2.0), BODY, Align::Right, ui.t.muted);
    let name = ui.c.fit(&one.name, w - 76.0 - end, LABEL);
    ui.text(&name, (x + 46.0, y + 21.0), LABEL, Align::Left, fade(ui.t.text, seen));
    let about = if one.shown { spot(one) } else { format!("{}, hidden", spot(one)) };
    ui.text(&about, (x + 46.0, y + 39.0), SMALL, Align::Left, ui.t.muted);
    touch.clicked
}
