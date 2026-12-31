//! The panel at the lobby's side: its scenes, how it looks and what is in it.
use super::{
    Facts, Menus,
    kit::{MARGIN, NAV, PANEL},
    lobby::{elsewhere, scene_words},
    scenes::{Scene, size},
    widgets::CARDS,
};
use crate::{
    PREFS,
    canvas::{Align, HEADING, LABEL, Rect, SMALL},
    prefs::{Every, Main, Prefs, Reveal, flip},
    theme::fade,
    ui::{Request, SLOW, Sound, Ui, id},
    widgets::{Field, Look},
};

const WIDE: f32 = 372.0;
const ROW: f32 = 76.0;

/// What is done to the scenes themselves; the game looks at them again after it.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Like(String),
    Rename(String, String),
    Delete(String),
}

impl Menus {
    pub(super) fn customize(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs) {
        let open = ui.ease(id("customize in"), f32::from(self.lobby.customize), SLOW);
        if open <= 0.0 {
            return;
        }
        let [_, _, w, h] = ui.bounds;
        let slide = (1.0 - open) * (WIDE + MARGIN);
        let panel = [
            w - MARGIN - WIDE + slide,
            NAV + 8.0,
            WIDE,
            h - NAV - 8.0 - MARGIN,
        ];
        ui.faded(open, |ui| {
            ui.glass(panel, PANEL);
            let [x, y, pw, ph] = panel;
            ui.text(
                "Your lobby",
                (x + 20.0, y + 30.0),
                HEADING,
                Align::Left,
                ui.t.bright(),
            );
            let close = [x + pw - 48.0, y + 14.0, 32.0, 32.0];
            if ui.icon_button(id("customize close"), close, "close", 17.0, "Close", true) {
                self.lobby.customize = false;
            }
            let inner = [x + 4.0, y + 56.0, pw - 8.0, ph - 64.0];
            ui.scroll(id("customize"), inner, |ui, top| {
                self.customize_body(ui, facts, prefs, [x + 20.0, top, pw - 40.0, 0.0])
            });
        });
        if let Some(of) = self.lobby.deleting.clone() {
            self.confirm_delete(ui, facts, &of);
        }
    }

    fn customize_body(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs, at: Rect) -> f32 {
        let [x, mut y, w, _] = at;
        let head = |ui: &mut Ui, y: &mut f32, text: &str| {
            ui.eyebrow(text, (x, *y + 10.0));
            *y += 28.0;
        };
        head(ui, &mut y, "Main menu");
        const MENUS: [Main; 3] = [Main::Lobby, Main::Classic, Main::Minecraft];
        let picked = MENUS.iter().position(|m| *m == prefs.main).unwrap_or(0);
        let rect = [x, y, w, 34.0];
        let labels = ["Lobby", "Classic", "Minecraft"];
        if let Some(to) = ui.segments(id("main menu"), rect, &labels, picked, true) {
            PREFS.change(|p| p.main = MENUS[to]);
        }
        y += 52.0;

        head(ui, &mut y, "Scene");
        let kinds = [
            ("", "The camp"),
            ("newest", "Newest"),
            ("random", "Random"),
            ("game", "Minecraft's"),
        ];
        let own = facts.scenes.iter().any(|s| s.id == prefs.scene);
        let picked = kinds.iter().position(|k| k.0 == prefs.scene);
        let picked = if own { kinds.len() } else { picked.unwrap_or(0) };
        let each = (w - 6.0) / 2.0;
        for (i, (key, label)) in kinds.into_iter().enumerate() {
            let rect = [
                x + (i % 2) as f32 * (each + 6.0),
                y + (i / 2) as f32 * 38.0,
                each,
                32.0,
            ];
            let look = if i == picked {
                Look::Primary
            } else {
                Look::Plain
            };
            if ui.button(id(("scene kind", i)), rect, label, None, look, true) {
                PREFS.change(|p| p.scene = key.into());
            }
        }
        y += 82.0;
        if facts.scenes.is_empty() {
            let text = "No places of your own yet. While you play, open the pause menu and press \
                        “Save this place for the lobby”.";
            y = ui.note(text, (x, y + 4.0), w) + 8.0;
        }
        for scene in facts.scenes {
            let shows = facts.scene == Some(scene.id.as_str());
            self.scene_row(ui, scene, [x, y, w, ROW - 8.0], shows);
            y += ROW;
        }
        if !facts.scenes.is_empty() {
            let bytes = facts.scenes.iter().map(|s| s.bytes).sum();
            let count = facts.scenes.len();
            let words = format!(
                "{count} scene{}, {}",
                if count == 1 { "" } else { "s" },
                size(bytes)
            );
            ui.text(&words, (x, y + 6.0), SMALL, Align::Left, ui.t.muted);
            y += 28.0;
        }

        head(ui, &mut y, "Save places by itself");
        let labels: Vec<&str> = Every::CHOICES.iter().map(|c| c.1).collect();
        let picked = Every::CHOICES
            .iter()
            .position(|c| c.0 == prefs.scene_every.id());
        let rect = [x, y, w, 34.0];
        if let Some(to) = ui.segments(id("scene every"), rect, &labels, picked.unwrap_or(0), true) {
            PREFS.change(|p| p.scene_every = Every::ALL[to]);
        }
        y += 44.0;
        y = ui.note(
            "When you open the pause menu, so you never feel it while you play.",
            (x, y),
            w,
        ) + 14.0;

        head(ui, &mut y, "How a scene comes in");
        let labels: Vec<&str> = Reveal::CHOICES.iter().map(|c| c.1).collect();
        let picked = Reveal::CHOICES
            .iter()
            .position(|c| c.0 == prefs.reveal.id());
        let rect = [x, y, w, 34.0];
        if let Some(to) = ui.segments(id("reveal"), rect, &labels, picked.unwrap_or(0), true) {
            PREFS.change(|p| p.reveal = Reveal::ALL[to]);
            self.lobby.arrive();
        }
        y += 52.0;

        head(ui, &mut y, "On the menu");
        let mut toggle = |ui: &mut Ui, label: &str, on: bool| {
            ui.text(label, (x, y + 10.0), LABEL, Align::Left, ui.t.bright());
            let changed = ui.switch(id(("lobby", label)), (x + w - 42.0, y), on, true);
            y += 34.0;
            changed.is_some()
        };
        if toggle(ui, "Darken the edges", prefs.lobby_vignette) {
            PREFS.change(|p| p.lobby_vignette = !p.lobby_vignette);
        }
        if toggle(ui, "Worlds as planets", prefs.planets) {
            PREFS.change(|p| p.planets = !p.planets);
        }
        if toggle(ui, "Ask before quitting", prefs.quit_asks) {
            PREFS.change(|p| p.quit_asks = !p.quit_asks);
        }
        for (card, name, _) in CARDS {
            if matches!(card, "scene" | "speed" | "time") {
                continue;
            }
            if toggle(ui, name, prefs.lobby_cards.iter().any(|c| c == card)) {
                PREFS.change(|p| flip(&mut p.lobby_cards, card));
            }
        }
        y + 12.0
    }

    fn scene_row(&mut self, ui: &mut Ui, scene: &Scene, rect: Rect, shows: bool) {
        if !ui.seen(rect) {
            return;
        }
        let [x, y, w, h] = rect;
        let of = |what: &str| id(("scene", scene.id.as_str(), what));
        let tools = [
            ("star", "Favourite"),
            ("text-input", "Rename"),
            ("trash", "Delete"),
        ];
        let first = x + w - tools.len() as f32 * 30.0 - 4.0;
        let touch = ui.touch(of("row"), [x, y, first - x - 4.0, h]);
        let lit = ui.flag(of("lit"), touch.over);
        ui.c.rect(rect, 12.0, fade(ui.t.bright(), 0.05 + 0.05 * lit));
        if shows {
            ui.c.outline(rect, 12.0, 1.5, ui.t.accent);
        }
        let thumb = [x + 8.0, y + 8.0, (h - 16.0) * 16.0 / 9.0, h - 16.0];
        ui.icon_box(thumb, scene.small.as_ref(), "image");
        let left = thumb[0] + thumb[2] + 12.0;
        if self.lobby.renaming.as_deref() == Some(&scene.id) {
            let field = [left, y + 17.0, x + w - left - 10.0, 34.0];
            let look = Field {
                icon: None,
                secret: false,
                bad: false,
                keeps: true,
                stays: false,
            };
            let (out, text) = ui.field(of("name"), field, &scene.name, "Name", look, true);
            if out.entered {
                let change = Change::Rename(scene.id.clone(), text);
                self.change(ui, change);
            }
            if out.entered || out.left || ui.mem.edit.is_none() {
                self.lobby.renaming = None;
            }
            return;
        }
        let room = first - left - 8.0;
        ui.text_in(
            &scene.name,
            (left, y + h / 2.0 - 9.0),
            room,
            LABEL,
            ui.t.bright(),
        );
        ui.text_in(
            &scene_words(scene),
            (left, y + h / 2.0 + 10.0),
            room,
            SMALL,
            ui.t.muted,
        );
        if touch.clicked && !shows {
            ui.mem.sound(Sound::On);
            PREFS.change(|p| p.scene = scene.id.clone());
        }
        for (i, (icon, tip)) in tools.into_iter().enumerate() {
            let rect = [first + i as f32 * 30.0, y + h / 2.0 - 14.0, 28.0, 28.0];
            let icon = if i == 0 && scene.favourite {
                "star-filled"
            } else {
                icon
            };
            if ui.icon_button(of(tip), rect, icon, 16.0, tip, true) {
                match i {
                    0 => self.change(ui, Change::Like(scene.id.clone())),
                    1 => {
                        self.lobby.renaming = Some(scene.id.clone());
                        ui.focus(of("name"), &scene.name);
                    }
                    _ => self.lobby.deleting = Some(scene.id.clone()),
                }
            }
        }
    }

    fn change(&mut self, ui: &mut Ui, change: Change) {
        ui.mem.requests.push(Request::Scene(change));
    }

    fn confirm_delete(&mut self, ui: &mut Ui, facts: &Facts, of: &str) {
        let Some(scene) = facts.scenes.iter().find(|s| s.id == of) else {
            self.lobby.deleting = None;
            return;
        };
        let [_, _, w, h] = ui.bounds;
        let card = [w / 2.0 - 180.0, h / 2.0 - 70.0, 360.0, 140.0];
        let mut done = false;
        ui.above([0.0, 0.0, w, h], |ui| {
            ui.c.rect([0.0, 0.0, w, h], 0.0, 0x8800_0000);
            ui.sheet(card);
            let [x, y, cw, _] = card;
            let title =
                ui.c.fit(&format!("Delete {}?", scene.name), cw - 40.0, HEADING);
            ui.text(
                &title,
                (x + 20.0, y + 28.0),
                HEADING,
                Align::Left,
                ui.t.text,
            );
            ui.note(
                "The scene is gone for good.",
                (x + 20.0, y + 56.0),
                cw - 40.0,
            );
            let button = [x + cw - 200.0, y + 90.0, 84.0, 32.0];
            done |= ui.button(id("keep scene"), button, "Keep", None, Look::Plain, true);
            let button = [x + cw - 106.0, y + 90.0, 86.0, 32.0];
            if ui.button(
                id("delete scene"),
                button,
                "Delete",
                None,
                Look::Danger,
                true,
            ) {
                done = true;
                self.change(ui, Change::Delete(of.to_owned()));
            }
            done |= elsewhere(ui, card);
        });
        if done {
            self.lobby.deleting = None;
        }
    }
}
