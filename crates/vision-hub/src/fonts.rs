//! The fonts page: every font there is, each written in itself. The one picked is the font of
//! every text (`horizon_client_render::vision::fonts`).
use crate::{
    canvas::{Align, CAPTION, Rect, SMALL, Type},
    prefs::PREFS,
    shell::{GUTTER, Hub},
    theme::{MD, fade},
    ui::{Request, Sound, Ui, id},
    widgets::{Field, Look, SMALL_H},
};
use horizon_client_render::vision::{
    Weight,
    fonts::{self, Source},
};

const GAP: f32 = 12.0;
const COLUMNS: usize = 2;
const CARD_H: f32 = 84.0;
const SAMPLE: &str = "The quick brown fox 0123";

/// What the page keeps.
#[derive(Default)]
pub(crate) struct Shelf {
    words: String,
    /// When it was last drawn: opened anew, it looks for fonts that were added.
    drawn: f64,
}

struct Row<'a> {
    /// What the setting says.
    key: &'a str,
    name: &'a str,
    from: &'static str,
    weight: Weight,
}

impl Hub {
    pub(crate) fn fonts(&mut self, ui: &mut Ui, area: Rect) {
        let shelf = &mut self.shelf;
        if !(0.0..1.0).contains(&(ui.now - shelf.drawn)) || shelf.drawn == 0.0 {
            fonts::refresh();
        }
        shelf.drawn = ui.now;
        let (x, y) = (area[0] + GUTTER, area[1]);
        let w = area[2] - GUTTER * 2.0;
        let wide = ui.button_width("Add your own", true);
        let add = [x + w - wide, y, wide, SMALL_H];
        let (of, icon) = (id("fonts folder"), Some("folder"));
        if ui.button(of, add, "Add your own", icon, Look::Plain, true)
            && let Some(at) = fonts::folder()
        {
            _ = std::fs::create_dir_all(&at);
            ui.mem.requests.push(Request::OpenFolder(at));
        }
        ui.tip(add, "Put a .ttf or .otf file in this folder, then open this page again");
        let field = [x, y, w - wide - 10.0, SMALL_H];
        ui.mark("fonts search", field);
        let look = Field {
            icon: Some("search"),
            stays: true,
            ..Field::default()
        };
        let of = id("fonts words");
        let (out, text) = ui.field(of, field, &shelf.words, "Search fonts", look, true);
        if out.changed {
            shelf.words = text;
        }
        if out.left {
            shelf.words.clear();
        }

        let families = fonts::families();
        let mut rows = vec![
            Row {
                key: fonts::VISION,
                name: "Vision",
                from: "Poppins, the one Vision comes with",
                weight: Weight::Own(1),
            },
            Row {
                key: fonts::MINECRAFT,
                name: "Minecraft",
                from: "The game's own pixels",
                weight: Weight::Pixel,
            },
        ];
        for source in [Source::Folder, Source::Shipped, Source::Computer] {
            let all = families.iter().enumerate().filter(|(_, f)| f.source == source);
            rows.extend(all.map(|(i, f)| Row {
                key: &f.name,
                name: &f.name,
                from: match source {
                    Source::Folder => "From your folder",
                    Source::Shipped => "Comes with Vision",
                    Source::Computer => "On this computer",
                },
                weight: Weight::Face(i as u16),
            }));
        }
        let words = shelf.words.trim().to_lowercase();
        rows.retain(|r| r.name.to_lowercase().contains(&words));
        let top = y + 44.0;
        let list = [x - 6.0, top, w + 12.0, area[1] + area[3] - top];
        if rows.is_empty() {
            ui.empty(list, "search", "No font of that name.");
            return;
        }
        let chosen = PREFS.get().font.clone();
        ui.scroll(id("fonts"), list, |ui, top| {
            let each = (w - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
            for (i, row) in rows.iter().enumerate() {
                let rect = [
                    x + (i % COLUMNS) as f32 * (each + GAP),
                    top + 2.0 + (i / COLUMNS) as f32 * (CARD_H + GAP),
                    each,
                    CARD_H,
                ];
                if ui.seen(rect) && card(ui, rect, row, *row.key == *chosen) {
                    ui.mem.sound(Sound::Click);
                    PREFS.change(|p| row.key.clone_into(&mut p.font));
                }
            }
            let end = top + rows.len().div_ceil(COLUMNS) as f32 * (CARD_H + GAP);
            if !fonts::is_ready() {
                let mid = (x + w / 2.0, end + 14.0);
                ui.text("Looking for your fonts…", mid, SMALL, Align::Centre, ui.t.muted);
            }
            end + 28.0
        });
    }
}

fn card(ui: &mut Ui, rect: Rect, row: &Row, on: bool) -> bool {
    let of = id(("font", row.key));
    let touch = ui.touch(of, rect);
    let lit = ui.flag(id((of, "lit")), touch.over);
    let t = ui.flag(id((of, "on")), on);
    let [x, y, w, h] = rect;
    ui.c.rect(rect, MD, ui.t.card);
    ui.c.rect(rect, MD, fade(ui.t.text, 0.05 * lit));
    ui.c.border(rect, MD, ui.t.border);
    ui.c.outline(rect, MD, 2.5, fade(ui.t.accent, t));
    let name = Type {
        size: 22.0,
        weight: row.weight,
    };
    let sample = Type { size: 14.0, ..name };
    let room = w - 32.0 - 24.0 * t;
    let shown = ui.c.fit(row.name, room, name);
    let left = x + 16.0;
    ui.text(&shown, (left, y + 25.0), name, Align::Left, ui.t.text);
    let shown = ui.c.fit(SAMPLE, room, sample);
    ui.text(&shown, (left, y + 48.0), sample, Align::Left, ui.t.muted);
    ui.text(row.from, (left, y + h - 15.0), CAPTION, Align::Left, fade(ui.t.muted, 0.7));
    if t > 0.0 {
        ui.c.icon("tick", (x + w - 20.0, y + 22.0), 18.0, fade(ui.t.accent, t));
    }
    touch.clicked && !on
}
