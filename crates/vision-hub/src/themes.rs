//! The themes page: a card for each palette, the accents, and the player's own colours.
use crate::{
    canvas::{Align, Canvas, LABEL, Rect},
    options::Target,
    prefs::PREFS,
    shell::{GUTTER, Hub, heading},
    theme::{MD, Palette, SM, Theme, fade},
    ui::{Sound, Ui, id},
};
use horizon_client_render::vision::fonts;
use vision_config::{Colour, Module, Opt, Value, option::Shown};

const COLUMNS: usize = 4;
const GAP: f32 = 16.0;
const CARD_H: f32 = 164.0;

/// Accents to pick from: Vision's blue, then a round of the colour wheel.
const ACCENTS: [u32; 12] = [
    0xFF40_5DFF,
    0xFF5A_B4FF,
    0xFF14_B8A6,
    0xFF22_C55E,
    0xFF84_CC16,
    0xFFEA_B308,
    0xFFF9_7316,
    0xFFEF_4444,
    0xFFEC_4899,
    0xFFA8_55F7,
    0xFF8B_5CF6,
    0xFF94_A3B8,
];

impl Hub {
    pub(crate) fn themes(&mut self, ui: &mut Ui, area: Rect) {
        let (x, w) = (area[0] + GUTTER, area[2] - 2.0 * GUTTER);
        let each = (w - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
        ui.scroll(id("themes"), area, |ui, top| {
            let mut y = top + 2.0;
            let prefs = PREFS.get();
            for (i, palette) in Palette::ALL.iter().enumerate() {
                let (col, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
                let rect = [
                    x + col * (each + GAP),
                    y + row * (CARD_H + GAP),
                    each,
                    CARD_H,
                ];
                let theme = if *palette == Palette::Custom {
                    crate::Prefs {
                        palette: *palette,
                        ..(*prefs).clone()
                    }
                    .theme()
                } else {
                    palette.theme()
                };
                if card(ui, rect, palette.label(), &theme, prefs.palette == *palette) {
                    pick(*palette);
                    ui.mem.sound(Sound::Click);
                }
            }
            y += Palette::ALL.len().div_ceil(COLUMNS) as f32 * (CARD_H + GAP) + 4.0;

            y += heading(ui, "Accent", (x, y));
            let row = [x, y, w, 52.0];
            ui.c.rect(row, MD, ui.t.card);
            ui.c.border(row, MD, ui.t.border);
            for (i, accent) in ACCENTS.iter().enumerate() {
                let mid = (x + 30.0 + i as f32 * 38.0, y + 26.0);
                let cell = [mid.0 - 14.0, mid.1 - 14.0, 28.0, 28.0];
                let touch = ui.touch(id(("accent", i)), cell);
                let on = prefs.own_accent && prefs.accent.argb == *accent;
                let grow = ui.flag(id(("accent on", i)), on || touch.over);
                ui.c.dot(mid, 11.0 + 2.0 * grow, *accent);
                if on {
                    ui.c.icon("tick", mid, 13.0, crate::theme::ink_on(*accent));
                }
                if touch.clicked {
                    ui.mem.sound(Sound::Click);
                    PREFS.change(|p| (p.own_accent, p.accent) = (true, Colour::new(*accent)));
                }
            }
            y += 66.0;
            let module: &'static dyn Module = &PREFS;
            let options: Vec<&'static Opt> = module
                .options()
                .iter()
                .filter(|o| o.category == "Theme" && module.shown(o) != Shown::Hidden)
                .collect();
            self.groups(ui, [area[0], y, area[2], area[3]], module, &options, false) + 16.0
        });
    }
}

/// A palette as a small picture of the menu in it, with its name.
fn card(ui: &mut Ui, rect: Rect, name: &str, theme: &Theme, on: bool) -> bool {
    let of = id(("theme", name));
    let touch = ui.touch(of, rect);
    let lit = ui.flag(id((of, "lit")), touch.over);
    let t = ui.flag(id((of, "on")), on);
    let [x, y, w, h] = rect;
    ui.c.rect(rect, MD, ui.t.card);
    ui.c.rect(rect, MD, fade(ui.t.text, 0.05 * lit));
    ui.c.border(rect, MD, ui.t.border);
    ui.c.outline(rect, MD, 2.5, fade(ui.t.accent, t));
    small(&mut ui.c, [x + 12.0, y + 12.0, w - 24.0, h - 48.0], theme);
    let at = (x + w / 2.0, y + h - 18.0);
    ui.text(name, at, LABEL, Align::Centre, ui.t.text);
    touch.clicked && !on
}

/// The menu in `rect` as it looks with `t`, its corners `t`'s own.
fn small(c: &mut Canvas, rect: Rect, t: &Theme) {
    let round = std::mem::replace(&mut c.round, t.round);
    let [x, y, w, h] = rect;
    let (side, line) = (w * 0.25, h / 14.0);
    c.rect(rect, SM, if t.light { 0xFFB9_C4E0 } else { 0xFF1B_2436 });
    c.rect(rect, SM, t.page);
    c.corners([x, y, side, h], [SM, 0.0, 0.0, SM], None, t.sidebar);
    let bar = |c: &mut Canvas, x: f32, row: f32, w: f32, argb: u32| {
        c.rect([x, y + row * line, w, line * 0.7], line, argb);
    };
    // The logo, two groups of pages with the open one among them, and the player.
    let (in_x, in_w) = (x + side * 0.16, side * 0.68);
    bar(c, in_x, 1.0, in_w * 0.36, t.accent);
    bar(c, in_x + in_w * 0.42, 1.0, in_w * 0.58, t.accent);
    for (row, wide, ink) in [
        (2.7, 0.6, t.muted),
        (3.7, 1.0, t.accent),
        (4.7, 1.0, t.text),
        (5.7, 1.0, t.text),
        (7.0, 0.6, t.muted),
        (8.0, 1.0, t.text),
        (9.0, 1.0, t.text),
    ] {
        bar(c, in_x, row, in_w * wide, ink);
    }
    bar(c, in_x, 12.4, line * 0.7, t.accent);
    bar(c, in_x + line * 1.2, 12.4, in_w - line * 1.2, t.text);
    let (left, room) = (x + side + 10.0, w - side - 20.0);
    bar(c, left, 1.0, room * 0.36, t.text);
    bar(c, left + room - line * 0.7, 1.0, line * 0.7, t.text);
    let (wide, high) = ((room - 12.0) / 3.0, (h - line * 2.6 - 18.0) / 3.0);
    for i in 0..9 {
        let (col, row) = ((i % 3) as f32, (i / 3) as f32);
        let cell = [
            left + col * (wide + 6.0),
            y + line * 2.6 + row * (high + 5.0),
            wide,
            high,
        ];
        c.rect(cell, 4.0, t.card);
        c.rect(cell, 4.0, t.chip);
        let foot = [cell[0], cell[1] + high * 0.7, wide, high * 0.3];
        c.corners(foot, [0.0, 0.0, 4.0, 4.0], None, t.accent);
    }
    c.border(rect, SM, t.border);
    c.round = round;
}

/// Sets the palette from a menu or a search result.
pub fn pick(palette: Palette) {
    let target = Target::new(&PREFS, "palette");
    target.set(Value::Text(palette.id().into()));
    // A Minecraft theme comes with the game's font. The one before comes back with the others.
    PREFS.change(|p| {
        let game = p.font == fonts::MINECRAFT;
        if palette.theme().pixel && !game {
            p.font_before = std::mem::replace(&mut p.font, fonts::MINECRAFT.into());
        } else if !palette.theme().pixel && !p.font_before.is_empty() {
            let before = std::mem::take(&mut p.font_before);
            if game {
                p.font = before;
            }
        }
    });
}
