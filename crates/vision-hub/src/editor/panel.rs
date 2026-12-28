//! The settings of what is picked, or the style of every HUD.
use super::{About, Do, board::Doing};
use crate::{
    canvas::{HEADING, Rect, SMALL},
    shell::Hub,
    ui::{Mouse, QUICK, Ui, id},
    widgets::Field,
};
use serde_json::{Map, Value as Json};
use std::sync::RwLock;
use vision_config::{About as Card, Category, Document, Module, Opt, Value, option::Shown};
use vision_hud::{Piece, look::STYLE};

/// Several HUDs as one: the options all of them have, set on all of them.
struct Many(RwLock<Vec<&'static Piece>>);
static MANY: Many = Many(RwLock::new(Vec::new()));

impl Many {
    fn all(&self) -> Vec<&'static Piece> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Document for Many {
    fn id(&self) -> &'static str {
        "huds"
    }
    fn to_json(&self) -> Map<String, Json> {
        Map::new()
    }
    fn load(&self, _: &Map<String, Json>) -> Vec<&'static str> {
        Vec::new()
    }
    fn take_unsaved(&self) -> bool {
        false
    }
    fn mark_unsaved(&self) {}
}

impl Module for Many {
    fn about(&self) -> Card {
        Card {
            id: "huds",
            name: "HUDs",
            text: "",
            category: Category::Hud,
            toggle: None,
            icon: Some("hud"),
        }
    }
    fn options(&self) -> &'static [Opt] {
        self.all().first().map_or(&[], |p| p.options())
    }
    fn value(&self, key: &str) -> Option<Value> {
        self.all().first()?.value(key)
    }
    fn default_value(&self, key: &str) -> Option<Value> {
        self.all().first()?.default_value(key)
    }
    fn element(&self, key: &str) -> Value {
        self.all().first().map_or(Value::None, |p| p.element(key))
    }
    fn set(&self, key: &str, value: Value) -> bool {
        let all = self.all();
        let set = all.iter().map(|p| p.set(key, value.clone()));
        set.fold(false, |any, done| any | done)
    }
    fn reset_all(&self) {
        self.all().iter().for_each(|p| p.reset_all());
    }
    fn version(&self) -> u64 {
        self.all().iter().map(|p| p.version()).sum()
    }
    fn is_default(&self, key: &str) -> bool {
        self.all().iter().all(|p| p.is_default(key))
    }
    fn reset(&self, key: &str) -> bool {
        let all = self.all();
        all.iter()
            .map(|p| p.reset(key))
            .fold(false, |any, done| any | done)
    }
    fn shown(&self, option: &Opt) -> Shown {
        let all = self.all();
        let shared = all.iter().all(|p| {
            let theirs = p.option(option.key);
            theirs.is_some_and(|o| o.title == option.title && o.category == option.category)
        });
        match all.first() {
            Some(first) if shared => first.shown(option),
            _ => Shown::Hidden,
        }
    }
}

const WIDE: f32 = 380.0;

impl Hub {
    pub(super) fn panel(&mut self, ui: &mut Ui) {
        let Some(about) = self.editor.panel else {
            return;
        };
        let pieces = self.editor.pieces();
        let (module, title): (&'static dyn Module, String) = match (about, &pieces[..]) {
            (About::Style, _) => (&STYLE, "Style of every HUD".into()),
            (_, []) => {
                ui.mem.restart(id("panel in"));
                return;
            }
            (_, [one]) => (*one, one.kind.name.into()),
            (_, many) => {
                *MANY.0.write().unwrap_or_else(|e| e.into_inner()) = many.to_vec();
                (&MANY, format!("{} HUDs", many.len()))
            }
        };
        let rect = self.panel_rect(ui, about);
        let [x, y, w, h] = rect;
        ui.mark("panel", rect);
        let t = ui.ease_from(id("panel in"), 0.0, 1.0, QUICK);
        let mut open = true;
        let mut what = None;
        ui.above(rect, |ui| {
            ui.faded(t, |ui| {
                ui.sheet(rect);
                let head = [x, y, w - 84.0, 50.0];
                if ui.over(head) && ui.pressed(Mouse::Left) {
                    self.editor.doing = Doing::Panel((ui.mouse.0 - x, ui.mouse.1 - y));
                }
                let icon = module.about().icon.unwrap_or("hud");
                ui.c.icon(icon, (x + 26.0, y + 26.0), 18.0, ui.t.text);
                ui.text_in(&title, (x + 44.0, y + 26.0), w - 140.0, HEADING, ui.t.text);
                let button = |i: f32| [x + w - 44.0 - i * 32.0, y + 11.0, 30.0, 30.0];
                open &=
                    !ui.icon_button(id("panel close"), button(0.0), "close", 16.0, "Close", true);
                if ui.icon_button(
                    id("panel reset"),
                    button(1.0),
                    "undo",
                    16.0,
                    "Reset all of these",
                    true,
                ) {
                    module.reset_all();
                }
                let mut top = y + 52.0;
                if about == About::Picked {
                    top = self.place_row(ui, [x, top, w, 40.0], &pieces, &mut what);
                }
                let field = [x + 14.0, top, w - 28.0, 32.0];
                let look = Field {
                    icon: Some("filter"),
                    stays: true,
                    ..Field::default()
                };
                let hint = "Filter these settings";
                let (out, text) = ui.field(id("filter"), field, &self.filter, hint, look, true);
                if out.changed {
                    self.filter = text;
                }
                if out.left {
                    self.filter.clear();
                }
                top += 44.0;
                let area = [x, top, w, y + h - top - 6.0];
                let tab = self.editor.tab.clone();
                self.options(ui, area, module, &tab);
            });
        });
        if let Doing::Panel((dx, dy)) = self.editor.doing {
            self.editor.panel_at = Some((ui.mouse.0 - dx, ui.mouse.1 - dy));
            if ui.released(Mouse::Left) {
                self.editor.doing = Doing::Nothing;
            }
        }
        if !open {
            self.editor.panel = None;
            ui.mem.edit = None;
        }
        if let Some(what) = what {
            self.edit(ui, what);
        }
    }

    /// Where the player put it, or on the side the HUDs picked are not on.
    fn panel_rect(&self, ui: &mut Ui, about: About) -> Rect {
        let [bx, by, bw, bh] = ui.bounds;
        let h = 560.0f32.min(bh - 24.0);
        let (x, y) = self.editor.panel_at.unwrap_or_else(|| {
            let picked = self.editor.pieces();
            let middle = |p: &&Piece| self.editor.rect(p.id).map(|r| r[0] + r[2] / 2.0);
            let last = picked.last().and_then(middle).unwrap_or(0.0);
            let left = about == About::Picked && last > self.editor.screen.0 / 2.0;
            let to = f32::from(!left);
            let at = ui.ease(id("panel side"), to, crate::ui::SLOW);
            (bx + 12.0 + at * (bw - WIDE - 24.0), by + (bh - h) / 2.0)
        });
        let x = x.clamp(bx + 4.0, (bx + bw - WIDE - 4.0).max(bx + 4.0));
        let y = y.clamp(by + 4.0, (by + bh - h - 4.0).max(by + 4.0));
        [x, y, WIDE, h]
    }

    /// Buttons that line the HUDs up, and what they are attached to; where the row ends.
    fn place_row(
        &mut self,
        ui: &mut Ui,
        [x, y, w, _]: Rect,
        pieces: &[&'static Piece],
        what: &mut Option<Do>,
    ) -> f32 {
        const SIDES: [(&str, &str, usize, f32); 6] = [
            ("align-left", "To the left", 0, 0.0),
            ("align-center", "To the middle", 0, 0.5),
            ("align-right", "To the right", 0, 1.0),
            ("align-top", "To the top", 1, 0.0),
            ("align-middle", "To the middle of the height", 1, 0.5),
            ("align-bottom", "To the bottom", 1, 1.0),
        ];
        let each = (w - 28.0 - 6.0) / 6.0;
        let row = [x + 14.0, y, w - 28.0, 34.0];
        ui.c.rect(row, 8.0, ui.t.control);
        ui.c.border(row, 8.0, ui.t.border);
        for (i, (icon, tip, axis, share)) in SIDES.into_iter().enumerate() {
            let cell = [x + 17.0 + i as f32 * each, y + 3.0, each, 28.0];
            if ui.icon_button(id(("align", i)), cell, icon, 16.0, tip, true) {
                self.align(axis, share);
            }
        }
        let mut y = y + 44.0;
        if let [one] = pieces
            && let Some(tie) = one.state().place.tie
            && let Some(to) = vision_hud::LAYER.find(tie.to)
        {
            let text = format!("Attached to {}", to.kind.name);
            ui.text_in(&text, (x + 20.0, y + 13.0), w - 140.0, SMALL, ui.t.muted);
            let button = [x + w - 104.0, y, 90.0, 28.0];
            let look = crate::widgets::Look::Plain;
            if ui.button(id("detach"), button, "Detach", None, look, true) {
                *what = Some(Do::Detach);
            }
            y += 38.0;
        }
        y
    }
}
