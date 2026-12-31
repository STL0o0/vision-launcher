//! The chat's emoji picker, the watermark, how long the game took to load and an old sensitivity
//! brought over (`vision_mods::{emoji, watermark, sensitivity}`).
use super::{Game, Screen, chat::chat_commands, vision_hub::with};
use horizon_client::{
    hud::HudBatch,
    hud_layout::{self, GuiDraw},
    screen_draw::Measure,
    text::{Style, Text},
    vision::{self, emoji as pictures},
    widgets,
};
use std::{cell::Cell, sync::OnceLock, time::Duration};
use vision_client::{
    PREFERENCES,
    mods::{
        chat::BETTER_CHAT,
        emoji::{self, ACROSS, CHAT_EMOJI},
        sensitivity,
        watermark::WATERMARK,
    },
};

/// How long the game took to load, for the notice.
pub(in crate::game) static LOADED: OnceLock<Duration> = OnceLock::new();

/// The picker's rows in view, the size of a cell and the room round them.
const ROWS: usize = 7;
const CELL: i32 = 12;
const EDGE: i32 = 3;
const BACK: u32 = 0xF014_161B;
const OVER: u32 = 0x40FF_FFFF;

#[derive(Default)]
pub(in crate::game) struct VisionExtras {
    picking: bool,
    /// The picker's first row in view.
    row: usize,
    /// Where the watermark is and the screen it is on, in GUI pixels.
    mark: Cell<Option<([f32; 4], [f32; 2])>>,
    /// Where in the watermark the mouse holds it.
    grab: Option<[f32; 2]>,
    /// It was said how long the game took to load.
    told: bool,
}

/// The button in the chat box, on a screen of `w` by `h`.
fn button(w: i32, h: i32) -> [i32; 4] {
    [w - 14, h - 13, 11, 10]
}

fn panel(w: i32, h: i32) -> [i32; 4] {
    let wide = ACROSS as i32 * CELL + 2 * EDGE;
    let tall = ROWS as i32 * CELL + 2 * EDGE;
    let foot = if BETTER_CHAT.get().enabled { 28 } else { 16 };
    [w - 2 - wide, h - foot - tall, wide, tall]
}

fn inside((x, y): (i32, i32), [left, top, w, h]: [i32; 4]) -> bool {
    (left..left + w).contains(&x) && (top..top + h).contains(&y)
}

/// Which cell of the picker `mouse` is on, from its first row in view.
fn cell(mouse: (i32, i32), [left, top, w, h]: [i32; 4]) -> Option<usize> {
    let inner = [left + EDGE, top + EDGE, w - 2 * EDGE, h - 2 * EDGE];
    inside(mouse, inner).then(|| {
        let (x, y) = (mouse.0 - inner[0], mouse.1 - inner[1]);
        (y / CELL) as usize * ACROSS + (x / CELL) as usize
    })
}

fn letter(which: char, x: i32, y: i32) -> GuiDraw {
    GuiDraw::Text {
        text: Text::from_spans(vec![pictures::picture(which, &Style::default())]),
        x,
        y,
        color: u32::MAX,
        shadow: false,
    }
}

impl Game<'_> {
    pub(super) fn vision_extras_frame(&mut self) {
        if self.screen != Screen::Chat {
            self.vision_extras.picking = false;
        }
        let on = pictures::on();
        self.ui.chat.set_emoji(&self.gui.atlas, on);
        let first = !std::mem::replace(&mut self.vision_extras.told, true);
        if first {
            let mods = mod_api::__private::loaded_mods();
            let one = |m: &mod_api::PackageInfo| (m.id().to_owned(), m.name().to_owned());
            vision_client::other_mods(mods.iter().map(one).collect());
        }
        if first
            && PREFERENCES.get().load_time
            && let Some(time) = LOADED.get()
        {
            let says = format!("Game loaded in {:.1}s", time.as_secs_f32());
            with(|v| v.tell("Vision", &says));
        }
        self.vision_watermark_drag();
    }

    /// What the picker shows, or `None` while it is closed.
    fn vision_emoji(&self) -> Option<Vec<Option<char>>> {
        let open = self.vision_extras.picking && self.vision_emoji_button();
        open.then(|| emoji::shown(self.ui.chat_screen.as_ref().map_or("", |s| s.word())))
    }

    fn vision_emoji_button(&self) -> bool {
        let set = CHAT_EMOJI.get();
        set.enabled && set.picker && self.screen == Screen::Chat && !self.prompt_open()
    }

    pub(super) fn vision_emoji_over(&self, batch: &mut HudBatch) {
        if !self.vision_emoji_button() {
            return;
        }
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width as i32, batch.height as i32);
        let mouse = self.cursor.pixel_i32();
        let mut draws = Vec::new();
        let [x, y, wide, tall] = button(w, h);
        if inside(mouse, [x, y, wide, tall]) {
            draws.push(hud_layout::fill(x, y, x + wide, y + tall, OVER));
            widgets::request_cursor(widgets::Cursor::PointingHand);
        }
        let face = pictures::named("smile").expect("one of the emoji");
        draws.push(letter(face, x + 1, y + 1));
        let mut says = None;
        if let Some(all) = self.vision_emoji() {
            let rect = panel(w, h);
            let [x, y, wide, tall] = rect;
            draws.push(hud_layout::fill(x, y, x + wide, y + tall, BACK));
            let row = self.vision_extras.row.min(last_row(all.len()));
            let over = cell(mouse, rect);
            for (i, which) in all
                .iter()
                .skip(row * ACROSS)
                .take(ROWS * ACROSS)
                .enumerate()
            {
                let Some(which) = *which else { continue };
                let left = x + EDGE + (i % ACROSS) as i32 * CELL;
                let top = y + EDGE + (i / ACROSS) as i32 * CELL;
                if over == Some(i) {
                    draws.push(hud_layout::fill(left, top, left + CELL, top + CELL, OVER));
                    widgets::request_cursor(widgets::Cursor::PointingHand);
                    says = pictures::name(which);
                }
                draws.push(letter(which, left + 1, top + 2));
            }
            let last = last_row(all.len()) as i32;
            if last > 0 {
                let long = (tall * ROWS as i32 / (last + ROWS as i32)).max(6);
                let top = y + (tall - long) * row as i32 / last;
                let right = x + wide;
                draws.push(hud_layout::fill(
                    right - 1,
                    top,
                    right,
                    top + long,
                    0x80FF_FFFF,
                ));
            }
            if all.is_empty() {
                draws.push(GuiDraw::Text {
                    text: Text::literal("No emoji of that name"),
                    x: x + EDGE,
                    y: y + EDGE + 1,
                    color: 0xFFA0_A0A0,
                    shadow: false,
                });
            }
        }
        hud_layout::paint(batch, atlas, &draws);
        if let Some(name) = says {
            let (x, y) = self.cursor.pixel();
            let line = (Text::literal(format!(":{name}:")), u32::MAX);
            self.draw_tooltip_lines(batch, &[line], x, y);
        }
    }

    /// A left click on the open chat. Whether it was the picker's.
    pub(super) fn vision_emoji_click(&mut self) -> bool {
        if !self.vision_emoji_button() {
            return false;
        }
        let (w, h) = self.gui_size();
        let (w, h) = (w as i32, h as i32);
        let mouse = self.cursor.pixel_i32();
        if inside(mouse, button(w, h)) {
            self.vision_extras.picking ^= true;
            self.vision_extras.row = 0;
            return true;
        }
        let Some(all) = self.vision_emoji() else {
            return false;
        };
        let rect = panel(w, h);
        if !inside(mouse, rect) {
            self.vision_extras.picking = false;
            return false;
        }
        let row = self.vision_extras.row.min(last_row(all.len()));
        let at = cell(mouse, rect).map(|i| i + row * ACROSS);
        let picked = at.and_then(|i| *all.get(i)?);
        if let Some(which) = picked
            && let Some(name) = pictures::name(which)
        {
            let m = Measure(&self.gui.atlas.font);
            let c = chat_commands(&self.remote, &self.ui.registries);
            if let Some(screen) = self.ui.chat_screen.as_mut() {
                screen.put_emoji(&m, &c, &format!(":{name}: "));
            }
            emoji::used(which);
            self.vision_extras.picking = self.has_shift_down();
        }
        true
    }

    /// The wheel over the open chat. Whether the picker took it.
    pub(super) fn vision_emoji_scroll(&mut self, amount: f32) -> bool {
        let Some(all) = self.vision_emoji() else {
            return false;
        };
        let (w, h) = self.gui_size();
        if !inside(self.cursor.pixel_i32(), panel(w as i32, h as i32)) {
            return false;
        }
        let last = last_row(all.len());
        let row = self.vision_extras.row.min(last);
        self.vision_extras.row = match amount > 0.0 {
            true => row.saturating_sub(1),
            false => (row + 1).min(last),
        };
        true
    }

    /// The watermark on an inventory. The options have the logo already.
    pub(super) fn vision_watermark(&self, batch: &mut HudBatch) {
        let set = WATERMARK.get();
        if !set.enabled {
            return;
        }
        let atlas = &self.gui.atlas;
        let wide = vision::logo_width(batch, atlas, set.letters());
        let screen = [batch.width, batch.height];
        let place @ [x, y, _, tall] = set.place(screen, wide);
        self.vision_extras.mark.set(Some((place, screen)));
        let ink = match set.themed {
            true => PREFERENCES.get().theme().accent,
            false => set.colour.now(),
        };
        let shade = ((ink >> 24) / 5) << 24;
        let middle = y + tall / 2.0;
        let down = set.size / 200.0;
        vision::logo_at(batch, atlas, (x, middle + down), set.letters(), shade);
        vision::logo_at(batch, atlas, (x, middle), set.letters(), ink);
    }

    /// A left press on an inventory. Whether it took hold of the watermark.
    pub(super) fn vision_watermark_grabs(&mut self) -> bool {
        let Some(([x, y, w, h], _)) = self.vision_extras.mark.get() else {
            return false;
        };
        let at = self.cursor.pixel();
        let over = (x..x + w).contains(&at.0) && (y..y + h).contains(&at.1);
        self.vision_extras.grab = over.then_some([at.0 - x, at.1 - y]);
        over
    }

    fn vision_watermark_drag(&mut self) {
        // Only what the last frame drew can be held.
        let mark = self.vision_extras.mark.take();
        let Some(grab) = self.vision_extras.grab else {
            return;
        };
        // Let go since the last frame, it still moves to where that was.
        if mark.is_none() || !with(|v| v.holds("key.mouse.left")) {
            self.vision_extras.grab = None;
        }
        let Some(([_, _, wide, _], screen)) = mark else {
            return;
        };
        let at = self.cursor.pixel();
        let to = [at.0 - grab[0], at.1 - grab[1]];
        WATERMARK.change(|set| set.moved(screen, to, wide));
    }

    /// Sets the sensitivity to what an old one without Raw Input felt like.
    pub(super) fn vision_convert_sensitivity(&mut self) {
        let Some((speed, precise)) = sensitivity::pointer() else {
            with(|v| v.tell("Sensitivity", "Windows didn't say how fast its pointer is."));
            return;
        };
        let old = f64::from(PREFERENCES.get().old_sensitivity);
        let percent = sensitivity::convert(old, speed).max(0.0);
        self.settings.sensitivity = (percent / 200.0) as f32;
        self.settings.save(&Self::options_path());
        let mut says = format!("Your sensitivity is {percent:.0}% now.");
        if precise {
            says += " Enhance pointer precision is on in Windows, so it is only about the same.";
        }
        with(|v| v.tell("Sensitivity", &says));
    }
}

/// The last row the picker scrolls to.
fn last_row(cells: usize) -> usize {
    cells.div_ceil(ACROSS).saturating_sub(ROWS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cells_are_where_they_are_drawn() {
        let rect @ [x, y, w, h] = panel(640, 360);
        assert_eq!(cell((x + EDGE, y + EDGE), rect), Some(0));
        assert_eq!(
            cell((x + EDGE + CELL, y + EDGE + CELL), rect),
            Some(ACROSS + 1)
        );
        assert_eq!(
            cell((x + w - EDGE - 1, y + h - EDGE - 1), rect),
            Some(ROWS * ACROSS - 1)
        );
        assert_eq!(cell((x, y), rect), None);
        assert_eq!((last_row(10), last_row(ROWS * ACROSS + 1)), (0, 1));
    }
}
