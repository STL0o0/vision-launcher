//! Every HUD there is, each drawn as it will look.
use super::Bench;
use crate::{
    canvas::{Align, LABEL, Rect, SMALL, TITLE_SMALL, inset},
    search::score,
    shell::Hub,
    theme::{MD, SM, fade},
    ui::{Mouse, QUICK, Sound, Ui, id},
    widgets::Field,
};
use vision_hud::{Facts, Kind, LAYER, Place, kind::Group, widgets};

#[derive(Default)]
pub struct Library {
    text: String,
    /// 0 is all of them.
    group: usize,
    /// The card held, and where it was taken.
    held: Option<(&'static Kind, (f32, f32))>,
}

const COLUMNS: usize = 4;
const CARD_H: f32 = 132.0;

fn rank(kind: &Kind, text: &str) -> u32 {
    let tags = kind.tags.iter().map(|tag| score(tag, text));
    let best = tags.max().unwrap_or(0);
    // Its name counts before its other words.
    (score(kind.name, text) * 2)
        .max(best)
        .max(score(kind.about, text) / 2)
}

impl Hub {
    pub(super) fn library(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let Some(mut library) = self.editor.library.take() else {
            return;
        };
        // Values as they are while playing, whatever the game has now.
        let example = bench.facts.example();
        let [bx, by, bw, bh] = ui.bounds;
        let (w, h) = (900.0, 580.0f32.min(bh - 40.0));
        let rect = [bx + (bw - w) / 2.0, by + (bh - h) / 2.0, w, h];
        let t = ui.ease_from(id("library in"), 0.0, 1.0, QUICK);
        ui.mark("library", rect);
        let mut open = true;
        let mut chosen = None;
        ui.above(ui.bounds, |ui| {
            ui.faded(t, |ui| {
                ui.c.rect(ui.bounds, 0.0, 0x5900_0000);
                ui.sheet(rect);
                let [x, y, w, h] = rect;
                let ink = ui.t.text;
                ui.text(
                    "Add a HUD",
                    (x + 24.0, y + 34.0),
                    TITLE_SMALL,
                    Align::Left,
                    ink,
                );
                let field = [x + w - 340.0, y + 16.0, 280.0, 36.0];
                let look = Field {
                    icon: Some("search"),
                    stays: true,
                    ..Field::default()
                };
                let hint = "Search HUDs";
                let (out, text) = ui.field(id("huds"), field, &library.text, hint, look, true);
                if out.changed {
                    library.text = text;
                }
                let close = [x + w - 50.0, y + 18.0, 32.0, 32.0];
                open &= !ui.icon_button(id("huds close"), close, "close", 18.0, "Close", true);
                let count = |group: Option<Group>| {
                    let of = |k: &&Kind| group.is_none_or(|g| k.group == g);
                    widgets::every().filter(of).count()
                };
                let mut tabs = vec![("All", Some(count(None)))];
                tabs.extend(Group::ALL.map(|g| (g.label(), Some(count(Some(g))))));
                let at = (x + 24.0, y + 66.0);
                if let Some(i) = ui.tabs(id("hud groups"), at, tabs, library.group) {
                    library.group = i;
                    ui.mem.scroll_to(id("huds list"), 0.0);
                }
                let group = library.group.checked_sub(1).map(|i| Group::ALL[i]);
                let mut kinds: Vec<&'static Kind> = widgets::every().collect();
                kinds.retain(|k| group.is_none_or(|g| k.group == g));
                let words = library.text.trim().to_lowercase();
                if !words.is_empty() {
                    kinds.retain(|k| rank(k, &words) > 0);
                    kinds.sort_by_key(|k| std::cmp::Reverse(rank(k, &words)));
                }
                let area = [x + 14.0, y + 110.0, w - 28.0, h - 124.0];
                if kinds.is_empty() {
                    return ui.empty(area, "search", &format!("No HUD matches “{words}”."));
                }
                let each = (area[2] - 20.0 - 12.0 * (COLUMNS - 1) as f32) / COLUMNS as f32;
                ui.scroll(id("huds list"), area, |ui, top| {
                    for (i, kind) in kinds.iter().enumerate() {
                        let card = [
                            area[0] + 10.0 + (i % COLUMNS) as f32 * (each + 12.0),
                            top + (i / COLUMNS) as f32 * (CARD_H + 12.0),
                            each,
                            CARD_H,
                        ];
                        if ui.seen(card) && card_of(ui, bench, &example, kind, card, &mut library) {
                            chosen = Some(*kind);
                        }
                    }
                    top + kinds.len().div_ceil(COLUMNS) as f32 * (CARD_H + 12.0)
                });
            });
        });
        if out_of(ui, rect) {
            open = false;
        }
        // Carried off its card: it is on the screen from here on.
        if let Some((kind, at)) = library.held {
            let far = (ui.mouse.0 - at.0).hypot(ui.mouse.1 - at.1);
            if far > 8.0 {
                self.bring(ui, bench, kind, true);
                return;
            }
            if ui.released(Mouse::Left) {
                library.held = None;
            }
        }
        if let Some(kind) = chosen {
            self.bring(ui, bench, kind, false);
            return;
        }
        if open {
            self.editor.library = Some(library);
        } else {
            ui.mem.edit = None;
        }
    }

    /// Adds a HUD, in the player's hand or in the middle of the screen.
    fn bring(&mut self, ui: &mut Ui, bench: &mut Bench, kind: &'static Kind, carried: bool) {
        ui.mem.sound(Sound::On);
        ui.mem.edit = None;
        let (sw, sh) = self.editor.screen;
        let gui = ui.c.place.gui;
        let example = bench.facts.example();
        let size = vision_hud::natural(kind, &example, ui.c.atlas, gui).unwrap_or((60.0, 20.0));
        let piece = LAYER.add(kind);
        let mouse = ui.c.place.to_gui(ui.mouse);
        let mut rect = if carried {
            [
                mouse.0 - size.0 / 2.0,
                mouse.1 - size.1 / 2.0,
                size.0,
                size.1,
            ]
        } else {
            [(sw - size.0) / 2.0, sh * 0.4 - size.1 / 2.0, size.0, size.1]
        };
        // Under the ones that are in the middle already.
        while !carried
            && rect[1] + rect[3] < sh * 0.8
            && self.editor.shown.iter().any(|s| {
                let part = crate::canvas::overlap(s.rect, rect);
                part[2] > 0.0 && part[3] > 0.0
            })
        {
            rect[1] += 4.0;
        }
        piece.change(|s| s.place = Place::at((rect[0], rect[1]), size, (sw, sh)));
        let player = self
            .editor
            .shown
            .iter()
            .find(|s| s.piece.kind.id == "media");
        if let Some(player) = player.filter(|_| kind.id == "lyrics" && !carried) {
            // The words belong to the song: under it, or over it at the bottom of the screen.
            let [_, y, _, h] = player.rect;
            let low = y + h + 4.0 + size.1 > sh;
            let (own, theirs, away) = if low {
                (1.0, 0.0, -4.0)
            } else {
                (0.0, 1.0, 4.0)
            };
            let tie = vision_hud::place::Tie {
                to: player.piece.id,
                own: (0.5, own),
                theirs: (0.5, theirs),
                away: (0.0, away),
            };
            piece.change(|s| s.place.tie = Some(tie));
        }
        self.editor.picked = vec![piece.id];
        self.editor.entered = None;
        if carried {
            self.carry(piece, rect, mouse);
        }
    }
}

fn out_of(ui: &Ui, rect: Rect) -> bool {
    ui.pressed(Mouse::Left) && !crate::canvas::inside(rect, ui.mouse)
}

/// One HUD's card; whether it was clicked.
fn card_of(
    ui: &mut Ui,
    bench: &mut Bench,
    facts: &Facts,
    kind: &'static Kind,
    card: Rect,
    library: &mut Library,
) -> bool {
    let of = id(("hud card", kind.id));
    let touch = ui.touch(of, card);
    if touch.over && ui.pressed(Mouse::Left) {
        library.held = Some((kind, ui.mouse));
    }
    let lit = ui.flag(id((of, "lit")), touch.over);
    ui.face(card, MD, ui.t.card, lit);
    let [x, y, w, h] = card;
    let window = inset([x, y, w, h - 34.0], 6.0);
    ui.c.rect(window, SM, 0x3300_0000);
    let (gx, gy) = ui.c.place.to_gui((window[0] + 6.0, window[1] + 6.0));
    let scale = ui.c.place.scale;
    let room = [
        gx,
        gy,
        (window[2] - 12.0) * scale,
        (window[3] - 12.0) * scale,
    ];
    let host: &mut dyn vision_hud::Host = &mut *bench.host;
    let to = (&mut *ui.c.batch, ui.c.atlas, host);
    bench.stage.sample(to, kind, facts, room, 1.5);
    let mid = y + h - 19.0;
    ui.c.icon(kind.icon, (x + 20.0, mid), 16.0, ui.t.muted);
    ui.text_in(kind.name, (x + 36.0, mid), w - 66.0, LABEL, ui.t.text);
    let there = LAYER.pieces().iter().filter(|p| p.kind == kind).count();
    if there > 0 {
        let ink = ui.t.accent;
        ui.text(
            &there.to_string(),
            (x + w - 14.0, mid),
            SMALL,
            Align::Right,
            ink,
        );
    } else {
        ui.c.icon(
            "plus",
            (x + w - 18.0, mid),
            14.0,
            fade(ui.t.text, 0.3 + 0.7 * lit),
        );
    }
    ui.tip(card, kind.about);
    touch.clicked
}
