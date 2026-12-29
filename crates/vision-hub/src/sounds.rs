//! A volume for each sound: the groups of them, and a row for every one with its slider and a
//! button to hear it.
use crate::{
    canvas::{Align, BODY, HEADING, LABEL, Rect, SMALL},
    options::read_number,
    shell::Hub,
    ui::{Sound, Ui, id},
    widgets::{Field, Look, SMALL_H},
};
use std::sync::Arc;
use vision_mods::sounds::{self, Known};

const PAD: f32 = 16.0;
const ROW: f32 = 48.0;
const TITLE: f32 = 34.0;
const CHIP: f32 = SMALL_H + 8.0;
/// After this long without the page, the game is asked for its sounds again.
const LEFT: f64 = 0.5;

enum Row {
    /// Whose sounds follow.
    Owner(String),
    Sound(usize),
}

/// The page as it is open.
#[derive(Default)]
pub(crate) struct Sounds {
    known: Arc<Vec<Known>>,
    group: String,
    groups: Vec<(String, Rect)>,
    rows: Vec<Row>,
    /// What the rows were found for.
    found: Option<(String, String, u32)>,
    /// When it was last drawn.
    drawn: f64,
    height: f32,
}

impl Sounds {
    /// Finds what the page shows in a card `w` wide, with `filter` typed.
    pub fn find(&mut self, ui: &Ui, w: f32, filter: &str) {
        if ui.now - self.drawn > LEFT {
            sounds::ask();
        }
        self.drawn = ui.now;
        let known = sounds::known();
        if !Arc::ptr_eq(&known, &self.known) {
            self.known = known;
            self.found = None;
        }
        let of = (self.group.clone(), filter.to_owned(), w.to_bits());
        if self.found.as_ref() == Some(&of) {
            return;
        }
        let mut names: Vec<&str> = self.known.iter().map(|k| k.group.as_str()).collect();
        names.dedup();
        if !names.contains(&self.group.as_str()) {
            self.group = names.first().copied().unwrap_or_default().to_owned();
        }
        let (mut x, mut y) = (PAD, PAD);
        self.groups = names
            .into_iter()
            .map(|name| {
                let wide = ui.c.width(name, LABEL).ceil() + 24.0;
                if x > PAD && x + wide > w - PAD {
                    (x, y) = (PAD, y + CHIP);
                }
                let at = [x, y, wide, SMALL_H];
                x += wide + 8.0;
                (name.to_owned(), at)
            })
            .collect();
        let words = filter.to_lowercase();
        let hit = |k: &Known| {
            if words.is_empty() {
                return k.group == self.group;
            }
            let text = format!("{} {} {}", k.title, k.id, k.group).to_lowercase();
            words.split_whitespace().all(|word| text.contains(word))
        };
        self.rows.clear();
        let mut owner = "Minecraft";
        for (i, k) in self.known.iter().enumerate().filter(|(_, k)| hit(k)) {
            if k.owner != owner {
                owner = &k.owner;
                self.rows.push(Row::Owner(k.owner.clone()));
            }
            self.rows.push(Row::Sound(i));
        }
        let rows: f32 = self.rows.iter().map(Row::height).sum();
        self.height = y + CHIP + rows.max(ROW) + PAD;
        self.found = Some((self.group.clone(), of.1, of.2));
    }

    pub fn height(&self) -> f32 {
        self.height
    }
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Owner(_) => TITLE,
            Row::Sound(_) => ROW,
        }
    }
}

impl Hub {
    pub(crate) fn sound_page(&mut self, ui: &mut Ui, rect: Rect, enabled: bool) {
        let [x, y, w, _] = rect;
        let filtered = !self.filter.is_empty();
        let mut picked = None;
        for (name, [cx, cy, cw, ch]) in &self.sounds.groups {
            let at = [x + cx, y + cy, *cw, *ch];
            let look = if !filtered && *name == self.sounds.group {
                Look::Primary
            } else {
                Look::Plain
            };
            if ui.button(id(("sound group", name)), at, name, None, look, enabled) {
                picked = Some(name.clone());
            }
        }
        if let Some(name) = picked {
            self.sounds.group = name;
            self.filter.clear();
        }
        let chips = self.sounds.groups.last().map_or(PAD, |(_, r)| r[1]) + CHIP;
        let mut at = y + chips;
        if self.sounds.rows.is_empty() {
            let text = if self.sounds.known.is_empty() {
                "The sounds are listed once the game has loaded them."
            } else {
                "No sound is called that."
            };
            ui.text(
                text,
                (x + PAD, at + ROW / 2.0),
                BODY,
                Align::Left,
                ui.t.muted,
            );
            return;
        }
        for row in &self.sounds.rows {
            let line = [x, at, w, row.height()];
            at += row.height();
            if !ui.seen(line) {
                continue;
            }
            match row {
                Row::Owner(name) => {
                    let at = (x + PAD, line[1] + TITLE / 2.0 + 4.0);
                    ui.text(name, at, LABEL, Align::Left, ui.t.muted);
                }
                Row::Sound(i) => sound_row(ui, &self.sounds.known[*i], line, enabled),
            }
        }
    }
}

fn sound_row(ui: &mut Ui, known: &Known, [x, y, w, h]: Rect, enabled: bool) {
    let of = id(("sound", &known.id));
    let range = sounds::range();
    let mid = y + h / 2.0;
    let now = sounds::volume(&known.id);
    let right = x + w - PAD;
    let hear = [right - 84.0, mid - SMALL_H / 2.0, 84.0, SMALL_H];
    if ui.button(
        id((of, "hear")),
        hear,
        "Preview",
        None,
        Look::Plain,
        enabled,
    ) {
        sounds::preview(&known.id);
    }
    let field = [hear[0] - 76.0, mid - 14.0, 64.0, 28.0];
    let rail_w = (w * 0.26).clamp(90.0, 220.0);
    let rail = [field[0] - rail_w - 12.0, mid - 12.0, rail_w, 24.0];
    if let Some((_, new)) = ui.slider(of, rail, &[now], &range, enabled) {
        sounds::set_volume(&known.id, new.round());
    }
    let typed = id((of, "number"));
    let typing = ui.mem.edit.as_ref().filter(|e| e.id == typed);
    let bad = typing.is_some_and(|e| read_number(&e.text, &range).is_none());
    let look = Field {
        keeps: true,
        bad,
        ..Field::default()
    };
    let (out, text) = ui.field(typed, field, &range.label(now), "", look, enabled);
    if out.changed
        && let Some(new) = read_number(&text, &range)
    {
        sounds::set_volume(&known.id, range.clamp(new));
    }
    let mut end = rail[0] - 12.0;
    if now != sounds::FULL {
        let back = [end - 28.0, mid - 14.0, 28.0, 28.0];
        end = back[0] - 6.0;
        if ui.icon_button(
            id((of, "back")),
            back,
            "undo",
            14.0,
            "Back to 100%",
            enabled,
        ) {
            ui.mem.sound(Sound::Click);
            sounds::set_volume(&known.id, sounds::FULL);
        }
    }
    let room = end - x - PAD;
    let name = ui.c.fit(&known.title, room, HEADING);
    ui.text(&name, (x + PAD, mid - 8.0), HEADING, Align::Left, ui.t.text);
    let path = ui.c.fit(&known.id, room, SMALL);
    ui.text(&path, (x + PAD, mid + 10.0), SMALL, Align::Left, ui.t.muted);
}
