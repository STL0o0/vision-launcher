//! The options pages that are lists of buttons and sliders (Sound, Controls, Chat, ...) in the
//! settings' window (`settings_shell::Columns::window`): the pages down its side, each option a
//! card with its name on the left and a switch, a value or a slider on it, and what the option
//! under the pointer does in the strip at the foot. The rows are `layout`'s, moved here, so the
//! clicks, the keys and the narrator work as they do on vanilla's surfaces, which keep vanilla's
//! layout, as a window too small for this one does.
use super::*;
use crate::{graphics_style as style, settings_shell as shell, vision};

/// The window's parts, where the pages are drawn in one at this GUI size.
pub(super) fn columns(w: f32, h: f32) -> Option<shell::Columns> {
    (w >= 520.0 && h >= 290.0 && !style::vanilla_surfaces()).then(|| shell::Columns::of(w, h))
}

/// Buttons in the heading's line, from its right: their width, and between them.
const HEAD_W: f32 = 104.0;
const HEAD_GAP: f32 = 6.0;
const HEAD_Y: f32 = 7.0;

/// The pages down the side: their names' keys, and the page (`None`: the first).
const PAGES: [(&str, Page, &str); 13] = [
    ("General", Page::Main, "home"),
    ("options.video", Page::Graphics, "maximise"),
    ("options.sounds", Page::Sound, "volume"),
    ("options.controls", Page::Controls, "keyboard"),
    ("options.accessibility", Page::Accessibility, "eye"),
    ("options.language", Page::Language, "globe"),
    ("options.chat", Page::Chat, "chat"),
    ("options.skinCustomisation", Page::Skin, "person"),
    ("options.online", Page::Online, "group"),
    ("options.resourcepack", Page::Packs, "layers"),
    ("horizon.pages.open.horizon_settings", Page::Horizon, "settings"),
    ("horizon.pages.open.mods", Page::Mods, "cube"),
    ("options.credits_and_attribution", Page::Credits, "info"),
];

impl OptionsUi {
    /// Moves a page's built widgets into the window: the list's across its width and down by the
    /// move of its `top`, Done to the side's foot, the other buttons and the search to the
    /// heading's line, and the pages down the side.
    pub(super) fn frame_page(
        &mut self,
        out: &mut Vec<Widget>,
        cols: &shell::Columns,
        (top, h): (f32, f32),
    ) {
        let page = self.page();
        let half = match page {
            Page::KeyBinds => 170.0,
            Page::Language => 110.0,
            _ => 155.0,
        };
        // The rows were laid out about the middle of the screen.
        let left = (self.frame_middle - half).floor();
        let grow = cols.list_w / (2.0 * half);
        let down = cols.top - top;
        let mut right = cols.plate[0] + cols.plate[2] - 10.0;
        out.retain(|wd| wd.list || !matches!(wd.kind, WKind::Text { .. }));
        for wd in out.iter_mut() {
            if wd.list || page == Page::Credits && wd.y < h - 40.0 {
                if wd.x <= 0.0 {
                    (wd.x, wd.w) = (cols.list_x, cols.list_w);
                } else {
                    let end = cols.list_x + (wd.x + wd.w - left) * grow;
                    wd.x = (cols.list_x + (wd.x - left) * grow).round();
                    wd.w = end.round() - wd.x;
                }
                wd.y += if wd.list { down } else { cols.top - 63.0 };
            } else if matches!(wd.kind, WKind::Button { act: Act::Done, .. }) {
                [wd.x, wd.y, wd.w, wd.h] = cols.button(0);
            } else {
                right -= HEAD_W;
                [wd.x, wd.y, wd.w] = [right, cols.plate[1] + HEAD_Y, HEAD_W];
                right -= HEAD_GAP;
            }
        }
        let search_w = (right - cols.plate[0] - cols.plate[2] * 0.42).clamp(80.0, 170.0);
        for search in [&mut self.settings_search, &mut self.language_search] {
            search.x = right - search_w;
            // Lower than a button, so their middles are on one line.
            search.y = cols.plate[1] + HEAD_Y + 3.0;
            search.width = search_w;
        }
        // The pages, where this is their window and not a page opened by itself.
        if self.stack.first() != Some(&Page::Main) {
            return;
        }
        let shown = PAGES.iter().filter(|(_, page, _)| match page {
            Page::Language | Page::Packs => !self.split_guest,
            Page::Horizon | Page::Mods => horizon_extras(),
            _ => true,
        });
        // They start where the graphics page has its search.
        let up = cols.page(0)[1] - cols.search()[1];
        let open = self.stack.get(1).copied().unwrap_or(Page::Main);
        let shown: Vec<_> = shown.collect();
        let [x, first, w, h] = cols.page(0);
        let room = cols.button(0)[1] - 4.0 - (first - up);
        let step = (room / shown.len() as f32).floor().min(20.0);
        for (i, (name, page, _)) in shown.into_iter().enumerate() {
            let y = first + i as f32 * step;
            let label = tr(name).plain();
            let label = Text::literal(label.trim_end_matches(['.', '\u{2026}']).to_owned());
            let mut tab = super::widgets::button(x, y - up, w, label, Act::Nav(*page));
            tab.h = h.min(step);
            // Which one is open, for the drawing: a page's own entry takes no press.
            tab.row = usize::from(*page == open);
            out.push(tab);
        }
    }
}

/// The value's text of a card, and where its name has room to.
fn value_at(batch: &mut HudBatch, atlas: &HudAtlas, wd: &Widget, value: &str, lit: bool) -> f32 {
    let room = wd.w * 0.55;
    let shown = style::fit(atlas, value, room);
    let x = wd.x + wd.w - 8.0 - atlas.font.width(&shown);
    let color = if lit { style::WHITE } else { style::muted() };
    let y = wd.y + ((wd.h - 8.0) / 2.0).floor();
    batch.text_styled(atlas, &Text::literal(shown), x, y, color, false);
    x
}

/// A button by what it does: a page of the side, Done, a key's chip, or an option's card.
pub(super) fn button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    wd: &Widget,
    label: &Text,
    act: &Act,
    (lit, active): (bool, bool),
) {
    let rect = [wd.x, wd.y, wd.w, wd.h];
    let [x, y, w, h] = rect;
    let ty = y + ((h - 8.0) / 2.0).floor();
    match act {
        Act::Nav(page) => {
            let open = wd.row == 1;
            if open {
                vision::open_page(batch, atlas, rect);
            }
            let color = match (open, lit) {
                (true, _) => style::on_face(),
                (false, true) => style::WHITE,
                (false, false) => style::muted(),
            };
            if lit && !open {
                vision::wash(batch, atlas, rect);
            }
            if let Some((.., icon)) = PAGES.iter().find(|(_, p, _)| p == page) {
                vision::icon_at(batch, atlas, icon, (x + 10.5, y + h / 2.0), 9.0, color);
            }
            let name = Text::literal(style::fit(atlas, &label.plain(), w - 26.0));
            batch.text_styled(atlas, &name, x + 22.0, ty, color, false);
            return;
        }
        Act::Done => {
            return style::button(batch, atlas, rect, label, (lit, active, true));
        }
        Act::Key(_) | Act::ResetKey(_) | Act::ModKey(..) | Act::ResetModKey(..) => {
            let chip = [x - 2.0, y + 3.0, w - 2.0, h - 6.0];
            return style::button(batch, atlas, chip, label, (lit, active, false));
        }
        _ if !wd.list && !matches!(act, Act::Credits | Act::None) => {
            return style::button(batch, atlas, rect, label, (lit, active, false));
        }
        _ => {}
    }
    vision::setting(batch, atlas, rect, lit);
    let plain = label.plain();
    let is = |text: &str, key: &str| text == lang::get(key);
    let (name, value) = match shell::name_and_value(&plain) {
        (only, None) if is(&only, "options.on") || is(&only, "options.off") => {
            (String::new(), Some(only))
        }
        parts => parts,
    };
    let end = match &value {
        Some(v) if is(v, "options.on") || is(v, "options.off") => {
            let switch = [x + w - 29.0, y + (h - 10.5) / 2.0, 21.0, 10.5];
            vision::switch(batch, atlas, switch, is(v, "options.on"), (lit, active));
            switch[0]
        }
        Some(v) => value_at(batch, atlas, wd, v, lit),
        None => {
            style::action_mark(batch, atlas, x + w - 8.0, y + h / 2.0, lit);
            x + w - 14.0
        }
    };
    let color = if active { style::WHITE } else { style::muted() };
    let name = Text::literal(style::fit(atlas, &name, end - x - 14.0));
    batch.text_styled(atlas, &name, x + 8.0, ty, color, false);
}

/// A slider's card: its name and value, and its line along the foot, as wide as the track that
/// `ui::slider_value` reads.
pub(super) fn slider(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    wd: &Widget,
    label: &Text,
    position: f32,
    lit: bool,
) {
    let rect = [wd.x, wd.y, wd.w, wd.h];
    let [x, y, w, h] = rect;
    vision::setting(batch, atlas, rect, lit);
    let (name, value) = shell::name_and_value(&label.plain());
    let mut upper = wd.clone();
    upper.h = h - 4.0;
    let end = value.map_or(x + w, |v| value_at(batch, atlas, &upper, &v, lit));
    let name = Text::literal(style::fit(atlas, &name, end - x - 14.0));
    batch.text_styled(atlas, &name, x + 8.0, y + 4.0, style::WHITE, false);
    let at = x + 4.0 + position.clamp(0.0, 1.0) * (w - 8.0);
    let at = at.clamp(x + 7.0, x + w - 7.0);
    vision::track(batch, atlas, [x + 6.0, y + h - 4.0, w - 12.0], at, 6.0, (lit, true));
}

/// A line of text in the list: a note, or the name of the controls after it, on their card.
pub(super) fn line(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &shell::Columns,
    wd: &Widget,
    text: &Text,
    (color, note): (u32, bool),
) {
    if note {
        batch.text_styled(atlas, text, cols.list_x + 4.0, wd.y, color, false);
        return;
    }
    let shown = Text::literal(style::fit(atlas, &text.plain(), wd.w - 8.0));
    batch.text_styled(atlas, &shown, cols.list_x + 8.0, wd.y, color, false);
}

/// A section's name over its options.
pub(super) fn heading(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    text: &Text,
    (x, y): (f32, f32),
    lit: bool,
) {
    let color = if lit { style::WHITE } else { style::muted() };
    batch.text_styled(atlas, &Text::literal(text.plain()), x, y, color, false);
}

/// A language's row.
pub(super) fn language(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    (selected, lit): (bool, bool),
) {
    let rect = [x, y + 1.0, w, h - 2.0];
    if selected {
        vision::open_page(batch, atlas, rect);
    } else if lit {
        vision::setting(batch, atlas, rect, true);
    }
}

/// The strip at the window's foot, with as many of `lines` as it has room for.
pub(super) fn strip(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &shell::Columns,
    lines: &[Text],
) {
    let [x, y, _, h] = cols.dock;
    let room = ((h - 12.0) / 10.0) as usize;
    for (i, line) in lines.iter().take(room).enumerate() {
        let at = y + 9.0 + i as f32 * 10.0;
        batch.text_styled(atlas, line, x + 12.0, at, style::soft(), false);
    }
}
