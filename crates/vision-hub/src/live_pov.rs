//! The Live POV page: who is watched, who watches, and who can be asked (`crates/vision-pov`).
use crate::{
    Page,
    canvas::{Align, BODY, LABEL, Rect, SMALL},
    shell::{GUTTER, Hub},
    theme::MD,
    ui::{Ui, id},
    widgets::{Field, Look, SMALL_H},
};
use vision_config::{Module, Value};
use vision_pov::{self as pov, LIVE_POV};

const ROW: f32 = 48.0;

/// A box with what somebody does and a button to end it.
fn running(ui: &mut Ui, rect: Rect, title: &str, says: &str, of: &str) -> bool {
    let [x, y, w, h] = rect;
    ui.c.rect(rect, MD, ui.t.card);
    ui.c.border(rect, MD, ui.t.accent);
    ui.c.icon("eye", (x + 26.0, y + h / 2.0), 20.0, ui.t.accent);
    ui.text(title, (x + 50.0, y + 20.0), LABEL, Align::Left, ui.t.text);
    ui.text(says, (x + 50.0, y + 38.0), SMALL, Align::Left, ui.t.muted);
    let wide = ui.button_width("Stop", false);
    ui.button(id(("pov stop", of)), [x + w - wide - 12.0, y + (h - SMALL_H) / 2.0, wide, SMALL_H], "Stop", None, Look::Danger, true)
}

impl Hub {
    pub(crate) fn live_pov(&mut self, ui: &mut Ui, area: Rect) {
        let (x, mut y) = (area[0] + GUTTER, area[1]);
        let w = area[2] - GUTTER * 2.0;
        if !LIVE_POV.get().enabled {
            ui.empty([x, y, w, area[3] - 80.0], "eye", "Ask a friend to watch their game in a small picture. They have to say yes.");
            let wide = ui.button_width("Turn on Live POV", false);
            if ui.button(id("pov on"), [x + (w - wide) / 2.0, y + area[3] / 2.0 + 10.0, wide, SMALL_H], "Turn on Live POV", None, Look::Primary, true) {
                LIVE_POV.set("enabled", Value::Bool(true));
            }
            return;
        }
        let shown = pov::shown();
        if let Some((name, says)) = &shown.watches {
            if running(ui, [x, y, w, 58.0], &format!("You watch {name}"), says, "watch") {
                pov::stop_watching();
            }
            y += 68.0;
        }
        if let Some((name, says)) = &shown.watched_by {
            if running(ui, [x, y, w, 58.0], &format!("{name} watches you"), says, "share") {
                pov::stop_sharing();
            }
            y += 68.0;
        }
        let settings = ui.button_width("Settings", true);
        if ui.button(id("pov settings"), [x + w - settings, y, settings, SMALL_H], "Settings", Some("cog"), Look::Plain, true) {
            self.go(Page::Options { module: "live_pov", tab: String::new() });
            return;
        }
        let ask = ui.button_width("Ask to watch", false);
        let field = [x, y, (w - settings - ask - 20.0).min(320.0), SMALL_H];
        let (_, text) = ui.field(id("pov name"), field, &self.pov_name, "A player's name", Field { stays: true, ..Field::default() }, true);
        self.pov_name = text.chars().take(16).collect();
        let can = shown.ready && !self.pov_name.trim().is_empty();
        if ui.button(id("pov ask"), [field[0] + field[2] + 10.0, y, ask, SMALL_H], "Ask to watch", None, Look::Primary, can) {
            pov::ask_name(&self.pov_name);
            self.pov_name.clear();
        }
        y += 44.0;
        let note = match shown.down {
            Some(why) => why,
            None if !shown.ready => "Connecting to Vision's server...",
            None if LIVE_POV.get().hide => "Your pictures go through Vision's server, so nobody sees your IP address.",
            None => "Pictures go straight from player to player, so you two can see each other's IP address. The settings can hide yours.",
        };
        ui.text(note, (x, y), SMALL, Align::Left, if shown.down.is_some() { ui.t.warning } else { ui.t.muted });
        y += 24.0;
        let high = area[1] + area[3] - y;
        if shown.players.is_empty() {
            ui.empty([x, y, w, high - 30.0], "group", "Nobody else is on this server. Type a name above.");
            return;
        }
        let mut wanted = None;
        ui.scroll(id("pov players"), [x - 6.0, y, w + 12.0, high], |ui, top| {
            for (i, (who, name)) in shown.players.iter().enumerate() {
                let rect = [x, top + 2.0 + i as f32 * (ROW + 6.0), w, ROW];
                if !ui.seen(rect) {
                    continue;
                }
                ui.c.rect(rect, MD, ui.t.card);
                ui.c.border(rect, MD, ui.t.border);
                let name_in = ui.c.fit(name, w - ask - 60.0, BODY);
                ui.text(&name_in, (x + 18.0, rect[1] + ROW / 2.0), BODY, Align::Left, ui.t.text);
                let at = [x + w - ask - 10.0, rect[1] + (ROW - SMALL_H) / 2.0, ask, SMALL_H];
                if ui.button(id(("pov ask", *who)), at, "Ask to watch", None, Look::Plain, shown.ready) {
                    wanted = Some(i);
                }
            }
            top + shown.players.len() as f32 * (ROW + 6.0) + 20.0
        });
        if let Some((who, name)) = wanted.and_then(|i| shown.players.get(i)) {
            pov::ask(*who, name);
        }
    }
}
