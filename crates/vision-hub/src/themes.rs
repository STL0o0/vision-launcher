//! The themes page: a card for each palette, the accents, and the player's own colours.
use crate::{
    canvas::{Align, Canvas, LABEL, Rect, SMALL},
    options::Target,
    prefs::PREFS,
    shell::{GUTTER, Hub, heading},
    theme::{MD, Palette, SM, Theme, fade},
    ui::{Sound, Ui, id},
};
use vision_config::{Colour, Module, Opt, Value, option::Shown};

const COLUMNS: usize = 3;
const GAP: f32 = 20.0;
const CARD_H: f32 = 96.0;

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
                    PREFS.change(|p| p.palette = *palette);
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
                ui.c.circle(mid, 11.0 + 2.0 * grow, *accent);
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
    let picture = [x + 12.0, y + 12.0, 112.0, h - 24.0];
    small(&mut ui.c, picture, theme);
    let left = x + 138.0;
    ui.text_in(name, (left, y + 28.0), w - 150.0, LABEL, ui.t.text);
    let line = if name == "My theme" {
        "Every colour is yours"
    } else if theme.page >> 24 < 0xB0 {
        "See-through glass"
    } else if theme.light {
        "Light"
    } else {
        "Dark"
    };
    ui.text(line, (left, y + 47.0), SMALL, Align::Left, ui.t.muted);
    for (i, c) in [theme.accent, theme.text, theme.control, theme.star]
        .into_iter()
        .enumerate()
    {
        let mid = (left + 7.0 + i as f32 * 18.0, y + 70.0);
        ui.c.circle(mid, 6.5, c | 0xFF00_0000);
        ui.c.border([mid.0 - 6.5, mid.1 - 6.5, 13.0, 13.0], 6.5, ui.t.border);
    }
    touch.clicked && !on
}

fn small(c: &mut Canvas, rect: Rect, t: &Theme) {
    let [x, y, _, h] = rect;
    c.rect(rect, SM, if t.light { 0xFFB9_C4E0 } else { 0xFF2A_3550 });
    c.rect(rect, SM, t.page);
    c.rect([x, y, 30.0, h], SM, t.sidebar);
    c.rect([x + 5.0, y + 7.0, 14.0, 4.0], 2.0, t.text);
    c.rect([x + 5.0, y + 18.0, 20.0, 6.0], 3.0, t.accent);
    for i in 0..3 {
        c.rect(
            [x + 5.0, y + 29.0 + i as f32 * 9.0, 16.0, 3.0],
            1.5,
            t.muted,
        );
    }
    for i in 0..4 {
        let cell = [
            x + 36.0 + (i % 2) as f32 * 37.0,
            y + 8.0 + (i / 2) as f32 * 31.0,
            32.0,
            26.0,
        ];
        c.rect(cell, 5.0, t.card);
        c.rect(cell, 5.0, t.chip);
        c.rect(
            [cell[0], cell[1] + 18.0, 32.0, 8.0],
            4.0,
            if i == 0 { t.accent } else { t.control },
        );
    }
    c.border(rect, SM, t.border);
}

/// Sets the palette from a menu or a search result.
pub fn pick(palette: Palette) {
    let target = Target::new(&PREFS, "palette");
    target.set(Value::Text(palette.id().into()));
}
