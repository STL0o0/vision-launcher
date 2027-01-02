//! The pause screen: the player, where they are, and what the game's own pause menu offers.
use super::{
    Ask, Facts, Kind, Menus, Row,
    kit::{GAP, HERO, LOGO, MARGIN, NAV, PANEL, Turn},
    lasted,
    lobby::elsewhere,
};
use crate::{
    canvas::{Align, LABEL, Rect, SMALL, Type},
    prefs::{PauseStyle, Prefs},
    theme::fade,
    ui::{Request, Sound, Touch, Ui, id},
    widgets::Look,
};

const COLUMN: f32 = 400.0;
const ROW: f32 = 44.0;
/// The compact menu's buttons.
const GRID: f32 = 408.0;
const BLOCK: f32 = 40.0;
const APART: f32 = 8.0;
/// The question before leaving.
const ASK: (f32, f32) = (340.0, 116.0);

pub(crate) struct Pause {
    turn: Turn,
    /// When the menu opened: they turn round from then on.
    since: Option<f64>,
    /// The button that leaves the world, once it was pressed and until that is confirmed.
    leaving: Option<u8>,
}

impl Default for Pause {
    fn default() -> Self {
        Self {
            turn: Turn::away(),
            since: None,
            leaving: None,
        }
    }
}

impl Menus {
    pub(super) fn draw_pause(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs, shown: f32) {
        if !self.accounts.is_open()
            && ui.take_key("key.keyboard.escape", 0)
            && self.pause.leaving.take().is_none()
        {
            ui.mem.requests.push(Request::Menu(Ask::Row(0)));
        }
        let all @ [_, _, w, h] = ui.bounds;
        let compact = prefs.pause_style == PauseStyle::Compact;
        let classic = prefs.pause_style == PauseStyle::Classic;
        if prefs.pause_style == PauseStyle::Spotlight {
            // The world is the picture: only the side with the menu is dark.
            let ink = ui.t.night();
            let dark = fade(ink, 0.85 * shown);
            ui.c.sweep([w * 0.45, 0.0, w * 0.55, h], fade(ink, 0.0), dark);
        } else {
            ui.c.blur(all, 0.0, 14.0 * shown);
            ui.c.rect(all, 0.0, fade(ui.t.night(), 0.45 * shown));
        }
        ui.faded(shown, |ui| {
            self.pause_nav(ui, facts);
            let side = 340.0f32.min(w * 0.3);
            if classic {
                Self::classic(ui, facts, (1.0 - shown) * 10.0);
            } else if compact {
                self.compact(ui, facts);
            } else {
                if prefs.pause_style == PauseStyle::Full {
                    let block = h * 0.27;
                    let feet = (w * 0.38, h * 0.82);
                    let body = [
                        feet.0 - block * 0.45,
                        feet.1 - block * 1.9,
                        block * 0.9,
                        block * 1.95,
                    ];
                    let since = *self.pause.since.get_or_insert(ui.now);
                    self.pause.turn.come(ui.now - since, ui.motion);
                    let lift = self.pause.turn.drag(ui, body);
                    ui.player(feet, block, &self.pause.turn, lift);
                }
                // It slides in from the side it is on.
                self.column(ui, facts, (1.0 - shown) * 28.0);
            }
            // Beside the compact menu only where that leaves room for them.
            if !(compact || classic) || (w - GRID) / 2.0 - side > 2.0 * MARGIN + PANEL {
                let room = [MARGIN, NAV + GAP, side, h - NAV - GAP - MARGIN];
                self.draw_cards(ui, facts, prefs, room, false, false);
            }
            self.account_card(ui, facts);
        });
        if vision_mods::confirm_disconnect::asks(facts.place.kind == "Singleplayer") {
            self.ask_to_leave(ui, facts);
        }
    }

    /// Holds back the button that leaves the world until the player says so twice.
    fn ask_to_leave(&mut self, ui: &mut Ui, facts: &Facts) {
        let quits = |id: u8| {
            facts
                .rows
                .iter()
                .any(|r| r.id == id && r.kind == Kind::Quit)
        };
        ui.mem.requests.retain(|request| match request {
            Request::Menu(Ask::Row(id)) if quits(*id) => {
                self.pause.leaving = Some(*id);
                false
            }
            _ => true,
        });
        let Some(row) = self.pause.leaving else {
            return;
        };
        let [_, _, w, h] = ui.bounds;
        let card = [(w - ASK.0) / 2.0, (h - ASK.1) / 2.0, ASK.0, ASK.1];
        let mut open = true;
        ui.above(ui.bounds, |ui| {
            ui.c.rect([0.0, 0.0, w, h], 0.0, 0x9900_0000);
            ui.sheet(card);
            let [x, y, w, _] = card;
            let (left, text) = (x + 22.0, ui.t.text);
            let title = format!("Leave {}?", facts.place.name);
            ui.text_in(&title, (left, y + 32.0), w - 44.0, LABEL, text);
            let half = (w - 54.0) / 2.0;
            let button = |i: f32| [left + i * (half + 10.0), y + 62.0, half, 34.0];
            if ui.button(
                id("stay here"),
                button(0.0),
                "Stay",
                None,
                Look::Plain,
                true,
            ) {
                open = false;
            }
            if ui.button(id("leave"), button(1.0), "Leave", None, Look::Danger, true) {
                ui.mem.requests.push(Request::Menu(Ask::Row(row)));
                open = false;
            }
            open &= !elsewhere(ui, card);
        });
        if !open {
            self.pause.leaving = None;
        }
    }

    fn pause_nav(&mut self, ui: &mut Ui, facts: &Facts) {
        ui.c.logo((MARGIN, NAV / 2.0), LOGO, ui.t.bright());
        match ui.nav(&[("Game", ""), ("Mods", ""), ("Edit HUD", "")], 0) {
            Some(1) => ui.mem.requests.push(Request::OpenMenu),
            Some(2) => ui.mem.requests.push(Request::EditHud),
            _ => {}
        }
        let mut right = ui.bounds[2] - MARGIN + 6.0;
        self.name_at(ui, facts, &mut right, 180.0);
        if ui.nav_icon(&mut right, "refresh", "Take the tour") {
            self.guide.start("pause");
        }
    }

    /// Where the player is: what kind of place, its name, and for how long.
    fn place(ui: &mut Ui, facts: &Facts, (x, y): (f32, f32), room: f32) {
        let place = facts.place;
        ui.eyebrow(&place.kind, (x, y));
        ui.hero_name(&place.name, (x, y + 24.0), room);
        let mut words = place.detail.clone();
        if place.since >= 60 {
            if !words.is_empty() {
                words.push_str("  ·  ");
            }
            words += &format!("Playing for {}", lasted(place.since));
        }
        ui.text_in(&words, (x, y + 47.0), room, SMALL, ui.t.soft());
    }

    fn column(&mut self, ui: &mut Ui, facts: &Facts, slide: f32) {
        let [_, _, w, h] = ui.bounds;
        let column = COLUMN.min(w - 2.0 * MARGIN);
        let (quit, rows): (Vec<&Row>, Vec<&Row>) =
            facts.rows.iter().partition(|r| r.kind == Kind::Quit);
        let foot = if quit.is_empty() {
            14.0
        } else {
            26.0 + quit.len() as f32 * ROW
        };
        let list = rows.len() as f32 * ROW;
        let most = h - NAV - GAP - MARGIN;
        let high = (100.0 + list + foot).min(most);
        let top = NAV + GAP + (most - high) / 2.0;
        let panel = [w - MARGIN - column + slide, top, column, high];
        ui.glass(panel, PANEL);
        ui.mark("rows", panel);
        let x = panel[0];
        Self::place(ui, facts, (x + 24.0, top + 26.0), column - 48.0);
        let at = [x + 12.0, top + 92.0, column - 24.0, high - 92.0 - foot];
        ui.scroll(id("pause rows"), at, |ui, y| {
            for (i, row) in rows.iter().enumerate() {
                let rect = [at[0], y + i as f32 * ROW, at[2], ROW - 2.0];
                Self::press(ui, row, rect, false);
            }
            y + list
        });
        if quit.is_empty() {
            return;
        }
        let line = top + high - foot + 6.0;
        ui.c.rect(
            [x + 24.0, line, column - 48.0, 1.0],
            0.0,
            fade(ui.t.bright(), 0.08),
        );
        for (i, row) in quit.iter().enumerate() {
            let rect = [at[0], line + 8.0 + i as f32 * ROW, at[2], ROW - 2.0];
            Self::press(ui, row, rect, true);
        }
    }

    fn press(ui: &mut Ui, row: &Row, rect: Rect, danger: bool) {
        if !ui.seen(rect) {
            return;
        }
        if ui.row(
            id(("pause", row.id)),
            rect,
            row.icon,
            &row.label,
            danger,
            row.on,
        ) {
            ui.mem.requests.push(Request::Menu(Ask::Row(row.id)));
        }
        if !row.tip.is_empty() {
            ui.tip(rect, &row.tip);
        }
    }

    /// Minecraft's buttons where Minecraft has them, `drop` lower while they come in.
    fn classic(ui: &mut Ui, facts: &Facts, drop: f32) {
        let place = ui.c.place;
        let to = |[x, y, w, h]: Rect| {
            let (left, top) = place.to_design((x, y));
            [left, top + drop, w / place.scale, h / place.scale]
        };
        let mut all: Vec<(&Row, Rect)> = Vec::new();
        all.extend(facts.rows.iter().filter_map(|row| Some((row, to(row.at?)))));
        let edges = |rects: &[(&Row, Rect)]| {
            let first = rects.first()?.1;
            let start = [first[0], first[1], first[0] + first[2], first[1] + first[3]];
            Some(rects.iter().fold(start, |a, (_, r)| {
                [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[0] + r[2]), a[3].max(r[1] + r[3])]
            }))
        };
        let Some([left, top, right, bottom]) = edges(&all) else {
            return;
        };
        // What Vision adds, like the recording's buttons, goes under them two by two.
        let more: Vec<&Row> = facts.rows.iter().filter(|r| r.at.is_none()).collect();
        let (high, apart) = (20.0 / place.scale, 4.0 / place.scale);
        let half = (right - left - 2.0 * apart) / 2.0;
        for (i, row) in more.iter().enumerate() {
            let alone = i % 2 == 0 && i + 1 == more.len();
            let x = left + (i % 2) as f32 * (half + 2.0 * apart);
            let y = bottom + 2.0 * apart + (i / 2) as f32 * (high + apart);
            let wide = if alone { right - left } else { half };
            all.push((row, [x, y, wide, high]));
        }
        ui.mark("rows", [left, top, right - left, bottom - top]);
        // The place's name stands where Minecraft writes "Game Menu".
        let middle = (left + right) / 2.0;
        let name = ui.c.fit(&facts.place.name, (right - left) * 1.4, HERO);
        ui.text(&name, (middle, top - 34.0), HERO, Align::Centre, ui.t.bright());
        let mut words = facts.place.kind.clone();
        if !facts.place.detail.is_empty() {
            words += &format!("  ·  {}", facts.place.detail);
        }
        ui.text(&words, (middle, top - 66.0), SMALL, Align::Centre, ui.t.soft());
        for (row, rect) in all {
            Self::tile(ui, row, rect);
        }
    }

    /// One of its buttons: a picture and a name, or the picture alone where there is no room.
    fn tile(ui: &mut Ui, row: &Row, rect: Rect) {
        const ROUND: f32 = 9.0;
        let [x, y, w, h] = rect;
        let of = id(("tile", row.id));
        let touch = if row.on { ui.touch(of, rect) } else { Touch::default() };
        let lit = ui.flag(id((of, "lit")), touch.over);
        let (main, quit) = (row.kind == Kind::Resume, row.kind == Kind::Quit);
        let seen = if row.on { 1.0 } else { 0.4 };
        ui.c.blur(rect, ROUND, 12.0);
        let (glass, edge) = ui.t.glass();
        ui.c.rect(rect, ROUND, if main { fade(ui.t.accent, 0.92 + 0.08 * lit) } else { glass });
        let ink = match () {
            () if main => ui.t.on_accent,
            () if quit => ui.t.danger,
            () => ui.t.bright(),
        };
        ui.c.rect(rect, ROUND, fade(ink, 0.1 * lit));
        let edge = if main || quit || lit > 0.0 { fade(if quit { ink } else { ui.t.accent }, 0.25 + 0.6 * lit) } else { edge };
        ui.c.border(rect, ROUND, edge);
        let ink = fade(ink, seen);
        let mid = y + h / 2.0;
        if w < h * 2.0 {
            ui.c.icon(row.icon, (x + w / 2.0, mid), h * 0.45, ink);
        } else {
            // As big for its button as Minecraft's own letters are.
            let kind = Type { size: (h * 0.27).clamp(13.0, 30.0), ..LABEL };
            let icon = h * 0.36;
            let gap = h * 0.15;
            let label = ui.c.fit(&row.label, w - icon - gap - 24.0, kind);
            let wide = ui.c.width(&label, kind);
            let from = x + (w - icon - gap - wide) / 2.0;
            ui.c.icon(row.icon, (from + icon / 2.0, mid), icon, ink);
            ui.text(&label, (from + icon + gap, mid), kind, Align::Left, ink);
        }
        let tip = if !row.tip.is_empty() {
            row.tip.as_str()
        } else if w < h * 2.0 {
            row.label.as_str()
        } else {
            ""
        };
        if !tip.is_empty() {
            ui.tip(rect, tip);
        }
        if touch.clicked {
            ui.mem.sound(Sound::Click);
            ui.mem.requests.push(Request::Menu(Ask::Row(row.id)));
        }
    }

    fn compact(&mut self, ui: &mut Ui, facts: &Facts) {
        let [_, _, w, h] = ui.bounds;
        let places = grid(facts.rows);
        let lines = places.iter().map(|p| p.1).max().map_or(0, |l| l + 1);
        let list = lines as f32 * (BLOCK + APART) - APART;
        let most = h - NAV - GAP - MARGIN;
        let high = (100.0 + list + 20.0).min(most);
        let panel = [
            (w - GRID) / 2.0 - 20.0,
            NAV + GAP + (most - high) / 2.0,
            GRID + 40.0,
            high,
        ];
        ui.glass(panel, PANEL);
        ui.mark("rows", panel);
        let (x, top) = (panel[0] + 20.0, panel[1]);
        Self::place(ui, facts, (x, top + 24.0), GRID);
        let at = [x, top + 92.0, GRID, high - 92.0 - 12.0];
        let half = (GRID - APART) / 2.0;
        ui.scroll(id("pause grid"), at, |ui, y| {
            for (row, line, cell) in &places {
                let row = &facts.rows[*row];
                let (left, wide) = match cell {
                    None => (x, GRID),
                    Some(right) => (x + f32::from(u8::from(*right)) * (half + APART), half),
                };
                let rect = [left, y + *line as f32 * (BLOCK + APART), wide, BLOCK];
                if !ui.seen(rect) {
                    continue;
                }
                let danger = row.kind == Kind::Quit;
                if ui.block(id(("block", row.id)), rect, &row.label, danger, row.on) {
                    ui.mem.requests.push(Request::Menu(Ask::Row(row.id)));
                }
                if !row.tip.is_empty() {
                    ui.tip(rect, &row.tip);
                }
            }
            y + list
        });
        let hint = (w / 2.0, panel[1] + high + 20.0);
        if hint.1 < h - 16.0 {
            ui.text(
                "Escape to go back to the game",
                hint,
                LABEL,
                Align::Centre,
                fade(ui.t.bright(), 0.6),
            );
        }
    }
}

/// Each row's line in the compact menu, and which half of it: `None` is the whole line.
fn grid(rows: &[Row]) -> Vec<(usize, usize, Option<bool>)> {
    let mut out = Vec::new();
    let (mut line, mut half) = (0, false);
    let small = rows
        .iter()
        .filter(|r| matches!(r.kind, Kind::Plain | Kind::More))
        .count();
    let mut seen = 0;
    for (i, row) in rows.iter().enumerate() {
        if matches!(row.kind, Kind::Plain | Kind::More) {
            seen += 1;
            // The last of an odd number has the line for itself.
            if seen == small && !half {
                out.push((i, line, None));
                line += 1;
                continue;
            }
            out.push((i, line, Some(half)));
            line += usize::from(half);
            half = !half;
        } else {
            line += usize::from(std::mem::take(&mut half));
            out.push((i, line, None));
            line += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(kinds: &[Kind]) -> Vec<Row> {
        let row = |(i, kind): (usize, &Kind)| Row {
            id: i as u8,
            label: format!("Row {i}"),
            icon: "cog",
            on: true,
            tip: String::new(),
            kind: *kind,
            at: None,
        };
        kinds.iter().enumerate().map(row).collect()
    }

    #[test]
    fn the_grid_has_no_holes() {
        use Kind::{Plain, Quit, Resume};
        let places = grid(&rows(&[Resume, Plain, Plain, Plain, Quit]));
        let want = [
            (0, 0, None),
            (1, 1, Some(false)),
            (2, 1, Some(true)),
            (3, 2, None),
            (4, 3, None),
        ];
        assert_eq!(places, want);
        let places = grid(&rows(&[Resume, Plain, Plain, Quit]));
        assert_eq!(places.last(), Some(&(3, 2, None)));
    }
}
