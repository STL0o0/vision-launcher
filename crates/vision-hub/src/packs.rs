//! The packs page: texture packs from Modrinth and shader packs from Horizon's registry, got and
//! turned on without leaving the game (`crates/vision-packs`).
use crate::{
    canvas::{Align, CAPTION, LABEL, Rect, SMALL, blend},
    popups::{Act, Item, Popup},
    shell::{GUTTER, Hub},
    theme::{MD, SM, fade},
    ui::{Request, Sound, Ui, id},
    widgets::{Field, Look, SMALL_H},
};
use vision_packs::{Found, Kind, Order, State, Wish, with};

const GAP: f32 = 14.0;
const COLUMNS: usize = 2;
const CARD_H: f32 = 104.0;
const ICON: f32 = 80.0;
const BUTTON_W: f32 = 84.0;

const KINDS: [Kind; 2] = [Kind::Textures, Kind::Shaders];

/// What is asked for in a card's menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Press(Found),
    Page(String),
}

/// What the page keeps.
#[derive(Default)]
pub(crate) struct Shop {
    tab: usize,
    order: Order,
    /// The look picked, of the textures and of the shaders.
    style: [usize; 2],
    words: String,
}

/// 1234567 as "1.2M".
fn short(n: u64) -> String {
    let part = |by: u64, unit: &str| {
        let tenths = n * 10 / by;
        if tenths >= 100 {
            format!("{}{unit}", tenths / 10)
        } else {
            format!("{}.{}{unit}", tenths / 10, tenths % 10)
        }
    };
    match n {
        0..1000 => n.to_string(),
        1000..1_000_000 => part(1000, "K"),
        _ => part(1_000_000, "M"),
    }
}

impl Hub {
    /// Shows the page at the texture packs or the shader packs.
    pub fn packs_of(&mut self, kind: Kind) {
        self.shop.tab = usize::from(kind == Kind::Shaders);
        self.shop.words.clear();
        self.go(crate::shell::Page::Packs);
    }

    pub(crate) fn packs(&mut self, ui: &mut Ui, area: Rect) {
        _ = with(|p| p.tick());
        for note in with(|p| p.take_notes()).unwrap_or_default() {
            if note.good {
                self.toasts.say(&note.title, &note.text);
            } else {
                ui.mem.sound(Sound::Error);
                self.toasts.warn(&note.title, &note.text);
            }
        }
        let (x, y) = (area[0] + GUTTER, area[1]);
        let w = area[2] - GUTTER * 2.0;
        let shop = &mut self.shop;

        let tabs = [("Texture packs", None), ("Shaders", None)];
        ui.mark("packs tabs", [x - 4.0, y - 4.0, 250.0, 40.0]);
        if let Some(tab) = ui.tabs(id("packs tabs"), (x, y), tabs, shop.tab) {
            shop.tab = tab;
            shop.words.clear();
            ui.mem.leave_edit();
        }
        let kind = KINDS[shop.tab];
        let wide = ui.button_width("Folder", true);
        let folder = [x + w - wide, y, wide, SMALL_H];
        if ui.button(
            id("packs folder"),
            folder,
            "Folder",
            Some("folder"),
            Look::Plain,
            true,
        ) && let Some(at) = with(|p| p.folder(kind))
        {
            _ = std::fs::create_dir_all(&at);
            ui.mem.requests.push(Request::OpenFolder(at));
        }
        let left = x + 262.0;
        let field = [left, y, folder[0] - 10.0 - left, SMALL_H];
        ui.mark("packs search", field);
        let look = Field {
            icon: Some("search"),
            stays: true,
            ..Field::default()
        };
        let hint = match kind {
            Kind::Textures => "Search texture packs",
            Kind::Shaders => "Search shaders",
        };
        let (out, text) = ui.field(id("packs words"), field, &shop.words, hint, look, true);
        if out.changed {
            shop.words = text;
        }
        if out.left {
            shop.words.clear();
        }

        let row = y + 44.0;
        let labels: Vec<&str> = kind.styles().iter().map(|s| s.0).collect();
        let rect = [x, row, w - 172.0, SMALL_H];
        let style = &mut shop.style[shop.tab];
        if let Some(to) = ui.segments(id(("packs style", shop.tab)), rect, &labels, *style, true) {
            *style = to;
        }
        let rect = [x + w - 160.0, row, 160.0, SMALL_H];
        let at = usize::from(shop.order == Order::Newest);
        if let Some(to) = ui.segments(id("packs order"), rect, &["Popular", "New"], at, true) {
            shop.order = [Order::Popular, Order::Newest][to];
        }

        let wish = Wish {
            kind,
            order: shop.order,
            style: shop.style[shop.tab],
            words: shop.words.clone(),
        };
        let rack = id(("packs rack", shop.tab));
        let Some((found, more, failed, busy)) = with(|p| {
            if p.look(&wish) {
                p.turned();
                ui.mem.scroll_to(rack, 0.0);
            }
            (p.found.clone(), p.more, p.failed, p.is_busy())
        }) else {
            return;
        };
        let foot = 24.0;
        let top = row + 44.0;
        let list = [x - 6.0, top, w + 12.0, area[1] + area[3] - top - foot];
        let credit = match kind {
            Kind::Textures => "From modrinth.com. Right click one for its page.",
            Kind::Shaders => "From Horizon's own list, playhorizon.dev. Right click one for its page.",
        };
        let under = (x, list[1] + list[3] + foot / 2.0);
        ui.text(credit, under, CAPTION, Align::Left, ui.t.muted);
        if found.is_empty() {
            let site = match kind {
                Kind::Textures => "Modrinth did not answer. Try again in a moment.",
                Kind::Shaders => "Horizon's list did not answer. Try again in a moment.",
            };
            let (icon, text) = if failed {
                ("warning", site)
            } else if busy {
                ("clock", "Looking…")
            } else {
                ("search", "Nothing found. Try another word.")
            };
            ui.empty(list, icon, text);
            if failed {
                let mid = (list[0] + list[2] / 2.0, list[1] + list[3] / 2.0);
                let rect = [mid.0 - 60.0, mid.1 + 44.0, 120.0, SMALL_H];
                let (of, again) = (id("packs again"), Some("refresh"));
                if ui.button(of, rect, "Try again", again, Look::Plain, true) {
                    _ = with(|p| p.next());
                }
            }
            return;
        }
        ui.scroll(rack, list, |ui, top| {
            let each = (w - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
            for (i, one) in found.iter().enumerate() {
                let rect = [
                    x + (i % COLUMNS) as f32 * (each + GAP),
                    top + 2.0 + (i / COLUMNS) as f32 * (CARD_H + GAP),
                    each,
                    CARD_H,
                ];
                if ui.seen(rect) && card(ui, rect, one) {
                    self.popup = Some(Popup::Menu {
                        at: ui.mouse,
                        items: menu(one),
                    });
                }
            }
            let end = top + found.len().div_ceil(COLUMNS) as f32 * (CARD_H + GAP);
            // More come when the end is in sight.
            if more && !busy && ui.seen([x, end, w, 40.0]) {
                _ = with(|p| p.next());
            }
            if more || busy {
                let mid = (x + w / 2.0, end + 16.0);
                ui.text("Looking for more…", mid, SMALL, Align::Centre, ui.t.muted);
            }
            end + 40.0
        });
    }

    pub(crate) fn packs_act(&mut self, ui: &mut Ui, act: Do) {
        match act {
            Do::Press(found) => _ = with(|p| p.press(&found)),
            Do::Page(page) => ui.mem.requests.push(Request::OpenLink(page)),
        }
    }
}

fn menu(one: &Found) -> Vec<Item> {
    let act = |icon, label: &str| Item::new(icon, label, Act::Packs(Do::Press(one.clone())));
    let mut items = match with(|p| p.state(one)) {
        Some(State::Away) => vec![act("down", "Get it")],
        Some(State::Here) => vec![act("tick", "Use it")],
        Some(State::Used) => vec![act("close", "Stop using it")],
        _ => Vec::new(),
    };
    items.push(Item::new(
        "external-link",
        "Open its page",
        Act::Packs(Do::Page(one.page.clone())),
    ));
    items
}

/// One pack. True when its menu is asked for.
fn card(ui: &mut Ui, rect: Rect, one: &Found) -> bool {
    let of = id(("pack", one.kind, &one.id));
    let [x, y, w, h] = rect;
    let state = with(|p| p.state(one)).unwrap_or(State::Away);
    let used = ui.flag(id((of, "used")), state == State::Used);
    let touch = ui.touch(of, rect);
    let lit = ui.flag(id((of, "lit")), touch.over);
    ui.c.rect(rect, MD, ui.t.card);
    ui.c.rect(rect, MD, fade(ui.t.text, 0.05 * lit));
    ui.c.border(rect, MD, blend(ui.t.border, ui.t.accent, used));

    let icon = [x + 12.0, y + (h - ICON) / 2.0, ICON, ICON];
    let mid = (icon[0] + ICON / 2.0, icon[1] + ICON / 2.0);
    match with(|p| p.picture(one).cloned()).flatten() {
        Some(Some(photo)) => ui.c.photo(&photo, [0.0, 0.0, 1.0, 1.0], icon, 0xFFFF_FFFF),
        none => {
            ui.c.rect(icon, SM, fade(ui.t.text, 0.06));
            if none.is_some() {
                ui.c.icon("image", mid, 30.0, fade(ui.t.muted, 0.6));
            }
        }
    }

    let left = icon[0] + ICON + 14.0;
    let button = [x + w - 12.0 - BUTTON_W, y + h - 10.0 - 27.0, BUTTON_W, 27.0];
    let room = x + w - 14.0 - left;
    ui.text_in(&one.name, (left, y + 21.0), room, LABEL, ui.t.text);
    let lines = ui.c.wrap(&one.about, room, SMALL);
    for (i, line) in lines.iter().take(2).enumerate() {
        let cut = i == 1 && lines.len() > 2;
        let line = if cut { format!("{line}…") } else { line.clone() };
        let at = (left, y + 41.0 + i as f32 * 16.0);
        // Beside the button there is less.
        ui.text_in(&line, at, room, SMALL, ui.t.muted);
    }
    let by = match (one.author.is_empty(), one.downloads) {
        (true, n) => format!("{} downloads", short(n)),
        (false, n) => format!("{} · {} downloads", one.author, short(n)),
    };
    let at = (left, y + h - 20.0);
    ui.text_in(&by, at, button[0] - 10.0 - left, CAPTION, ui.t.muted);

    let (label, look) = match state {
        State::Away => ("Get", Look::Primary),
        State::Here => ("Use", Look::Primary),
        State::Used => ("In use", Look::Plain),
        State::Coming(part) => {
            ui.c.rect(button, SM, ui.t.control);
            let filled = [button[0], button[1], (button[2] * part).max(8.0), button[3]];
            ui.c.rect(filled, SM, fade(ui.t.accent, 0.6));
            let mid = (button[0] + button[2] / 2.0, button[1] + button[3] / 2.0);
            let text = format!("{:.0}%", part * 100.0);
            ui.text(&text, mid, LABEL, Align::Centre, ui.t.text);
            return touch.menu;
        }
    };
    if ui.button(id((of, "button")), button, label, None, look, true) {
        _ = with(|p| p.press(one));
    }
    if state == State::Used {
        ui.tip(button, "Press to turn it off");
    }
    touch.menu
}

#[cfg(test)]
mod tests {
    use super::short;

    #[test]
    fn numbers_are_short() {
        let all = [7, 999, 1000, 67_379, 1_250_000, 123_000_000].map(short);
        assert_eq!(all, ["7", "999", "1.0K", "67K", "1.2M", "123M"]);
    }
}
