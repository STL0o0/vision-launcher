//! The credits: whose work the menu and the mods stand on.
use crate::{
    canvas::{Align, BODY, HEADING, Rect, SMALL},
    shell::{GUTTER, Hub, heading},
    theme::{MD, fade},
    ui::{Request, Ui, id},
    widgets::{Look, SMALL_H},
};

const CREDITS: [(&str, &str, &str); 10] = [
    (
        "Horizon",
        "The engine Vision is a fork of: the game itself, written in Rust.",
        "LGPL-3.0 or later",
    ),
    (
        "OneConfig, by Polyfrost and contributors",
        "This menu's layout and behaviour, the options model, profiles and share codes follow theirs.",
        "LGPL-3.0 with additional terms",
    ),
    (
        "Polyfrost's mods and their authors",
        "Many of Vision's mods are Rust versions of theirs. The notices list each one.",
        "GPL-3.0, LGPL-3.0 and AGPL-3.0",
    ),
    (
        "Rustematica, by Unknownday",
        "Schematics are theirs, built in: a Rust version of Litematica, which is by masa.",
        "LGPL-3.0",
    ),
    (
        "Dreams Menu, by MrDmCreeepeR, and kwent's port",
        "The idea of worlds as planets. What you see here is drawn and written by Vision.",
        "Idea only",
    ),
    ("polyfrost-design-system", "The icons.", "LGPL-3.0"),
    (
        "Poppins, by Indian Type Foundry",
        "The typeface.",
        "SIL Open Font License 1.1",
    ),
    (
        "Geist, Pixelify Sans and Bricolage Grotesque",
        "Fonts to choose from, by Vercel, Stefie Justprince and Mathieu Triay.",
        "SIL Open Font License 1.1",
    ),
    ("Catppuccin", "Four of the themes.", "MIT"),
    ("Nord, by Sven Greb", "Two of the themes.", "MIT"),
];

impl Hub {
    pub(crate) fn credits(&mut self, ui: &mut Ui, area: Rect) {
        let (x, w) = (area[0] + GUTTER, area[2] - 2.0 * GUTTER);
        ui.scroll(id("credits page"), area, |ui, top| {
            let mut y = top;
            let ask = "Ask for help on Discord";
            let wide = ui.button_width(ask, false);
            ui.text("Something doesn't work, or you have an idea?", (x, y + SMALL_H / 2.0), BODY, Align::Left, ui.t.text);
            if ui.button(id("ask discord"), [x + w - wide, y, wide, SMALL_H], ask, None, Look::Primary, true) {
                ui.mem.requests.push(Request::OpenLink(vision_config::DISCORD.into()));
            }
            y += SMALL_H + 18.0;
            y += heading(ui, "Whose work this stands on", (x, y));
            for (name, text, licence) in CREDITS {
                let rect = [x, y, w, 66.0];
                ui.c.rect(rect, MD, ui.t.card);
                ui.c.border(rect, MD, ui.t.border);
                ui.text(name, (x + 16.0, y + 23.0), HEADING, Align::Left, ui.t.text);
                ui.text_in(text, (x + 16.0, y + 45.0), w - 260.0, SMALL, ui.t.muted);
                ui.text(licence, (x + w - 16.0, y + 33.0), SMALL, Align::Right, fade(ui.t.text, 0.8));
                y += 74.0;
            }
            for line in [
                "Vision is free software under the GNU GPL, version 3. Its source comes with it.",
                "The full notices are in THIRD_PARTY_NOTICES.md. Not affiliated with Mojang, Microsoft or Polyfrost.",
            ] {
                ui.text(line, (x, y + 14.0), BODY, Align::Left, ui.t.muted);
                y += 22.0;
            }
            y + 16.0
        });
    }
}
