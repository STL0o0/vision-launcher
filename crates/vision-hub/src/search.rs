//! Search over everything: pages, mods, options and binds.
use crate::{
    canvas::{Align, CAPTION, LABEL, Rect, SMALL, inside},
    keybinds,
    popups::Popup,
    prefs::PREFS,
    shell::{Hub, KeysFor, Page},
    theme::{Palette, SM, fade},
    themes,
    ui::{Sound, Ui, id},
    widgets::Field,
};
use vision_config::{Keybind, Kind, Module, option::Shown};

#[derive(Clone)]
enum Hit {
    Page(Page),
    /// An option, by its mod, its tab and its title.
    Option {
        module: &'static str,
        tab: &'static str,
        title: &'static str,
    },
    Theme(Palette),
    EditHud,
    Bind(KeysFor),
}

/// The name of the menu's own settings among the mods'.
const PREFS_ID: &str = "vision";

struct Found {
    hit: Hit,
    icon: &'static str,
    title: String,
    text: String,
    score: u32,
}

/// How well `text` answers `query`, from 0 for not at all: the start of a word beats the middle
/// of one, and one letter off is forgiven in longer words.
pub fn score(text: &str, query: &str) -> u32 {
    let text = text.to_lowercase();
    if query.is_empty() {
        return 1;
    }
    if text == query {
        return 100;
    }
    if text.starts_with(query) {
        return 80;
    }
    let mut total = 0;
    let mut n = 0;
    for word in query.split_whitespace() {
        let best = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| {
                if w == word {
                    60
                } else if w.starts_with(word) {
                    50
                } else if w.contains(word) {
                    30
                } else if word.chars().count() > 3 && near(w, word) {
                    15
                } else {
                    0
                }
            })
            .max()
            .unwrap_or(0);
        if best == 0 {
            return 0;
        }
        total += best;
        n += 1;
    }
    total / n.max(1)
}

/// One letter added, left out, changed or swapped, `word` being all that was typed of `full`.
fn near(full: &str, word: &str) -> bool {
    let a: Vec<char> = full.chars().collect();
    let b: Vec<char> = word.chars().collect();
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same == b.len() {
        return true;
    }
    let (ra, rb) = (&a[same..], &b[same..]);
    let starts = |a: &[char], b: &[char]| a.len() >= b.len() && a[..b.len()] == *b;
    starts(ra, &rb[1..])
        || (!ra.is_empty() && (starts(&ra[1..], &rb[1..]) || starts(&ra[1..], rb)))
        || (ra.len() > 1
            && rb.len() > 1
            && ra[0] == rb[1]
            && ra[1] == rb[0]
            && starts(&ra[2..], &rb[2..]))
}

fn find(ui: &Ui, query: &str, key: Option<&str>) -> Vec<Found> {
    let query = query.trim().to_lowercase();
    let mut out = Vec::new();
    let mut add =
        |hit: Hit, icon: &'static str, title: &str, text: &str, more: &str, bonus: u32| {
            let own = score(title, &query);
            let rest = score(&format!("{title} {text} {more}"), &query) / 2;
            let best = own.max(rest);
            if best > 0 {
                let (title, text) = (title.to_owned(), text.to_owned());
                out.push(Found {
                    hit,
                    icon,
                    title,
                    text,
                    score: best * 4 + bonus,
                });
            }
        };
    if key.is_some() {
        for b in keybinds::all(ui) {
            add(Hit::Bind(b.of), b.icon, &b.title, &b.group, "", 0);
        }
    } else {
        for (page, icon) in [
            (Page::Mods, "settings"),
            (Page::Profiles, "profiles"),
            (Page::Keybinds, "keyboard"),
            (Page::Themes, "paintbrush"),
            (Page::Preferences, "cog"),
            (Page::Credits, "info"),
        ] {
            let title = page.title();
            add(Hit::Page(page), icon, title, "Page", "", 30);
        }
        add(
            Hit::EditHud,
            "hud",
            "Edit HUD",
            "Page",
            "huds overlay widgets",
            30,
        );
        let own: &'static dyn Module = &PREFS;
        for m in ui.modules.iter().copied().chain([own]) {
            let about = m.about();
            let icon = crate::mods::icon(m);
            let is_own = m.id() == own.id();
            if !is_own {
                let page = Page::Options {
                    module: about.id,
                    tab: String::new(),
                };
                add(
                    Hit::Page(page),
                    icon,
                    about.name,
                    about.text,
                    about.category.label(),
                    20,
                );
            }
            for o in m.options() {
                if matches!(o.kind, Kind::Info(_)) || m.shown(o) == Shown::Hidden {
                    continue;
                }
                let place = match (o.group, is_own) {
                    ("", _) => about.name.to_owned(),
                    (group, _) => format!("{} · {group}", about.name),
                };
                let hit = Hit::Option {
                    module: about.id,
                    tab: o.category,
                    title: o.title,
                };
                let more = format!("{} {}", o.about, o.keywords.join(" "));
                add(hit, icon, o.title, &place, &more, 0);
            }
        }
        if !query.is_empty() {
            for p in Palette::ALL {
                add(Hit::Theme(*p), "paintbrush", p.label(), "Theme", "", 0);
            }
        }
    }
    // Stable: what scores the same stays in the menu's order.
    out.sort_by_key(|f| std::cmp::Reverse(f.score));
    out.truncate(60);
    out
}

impl Hub {
    pub(crate) fn search(&mut self, ui: &mut Ui) {
        ui.mem.edit = None;
        self.mem.leave_edit();
        self.popup = Some(Popup::Search {
            text: String::new(),
            at: 0,
        });
    }

    /// The search box; with a `key`, only binds, and the one picked is put on it.
    pub(crate) fn search_box(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        text: &mut String,
        at: &mut usize,
        key: Option<&str>,
    ) -> bool {
        let [x, y, w, h] = rect;
        let of = id("search box");
        if ui.mem.edit.is_none() {
            ui.focus(of, text);
        }
        let down = ui.take_key("key.keyboard.down", 0);
        let up = ui.take_key("key.keyboard.up", 0);
        let hint = match key {
            Some(key) => format!("Put something on {}", ui.host.key_name(key)),
            None => "Search mods, options and pages".into(),
        };
        let look = Field {
            icon: Some("search"),
            stays: true,
            ..Field::default()
        };
        let (out, typed) = ui.field(
            of,
            [x + 14.0, y + 14.0, w - 28.0, 42.0],
            text,
            &hint,
            look,
            true,
        );
        if out.changed {
            *text = typed;
            *at = 0;
            ui.mem.scroll_to(id("search list"), 0.0);
        }
        if out.left {
            ui.mem.edit = None;
            return false;
        }
        let found = find(ui, text, key);
        let area = [x + 8.0, y + 66.0, w - 16.0, h - 100.0];
        if found.is_empty() {
            ui.empty(area, "search", &format!("Nothing matches “{text}”."));
            return true;
        }
        if down {
            *at = (*at + 1) % found.len();
        }
        if up {
            *at = (*at + found.len() - 1) % found.len();
        }
        *at = (*at).min(found.len() - 1);
        const ROW: f32 = 46.0;
        if down || up {
            let row = *at as f32 * ROW;
            ui.mem.scroll_to(
                id("search list"),
                (row - area[3] / 2.0 + ROW / 2.0).max(0.0),
            );
        }
        let mut go = out.entered.then_some(*at);
        let moved = ui.mouse != ui.mem.last_mouse;
        ui.scroll(id("search list"), area, |ui, top| {
            for (i, f) in found.iter().enumerate() {
                let row = [area[0], top + i as f32 * ROW, area[2], ROW - 2.0];
                if !ui.seen(row) {
                    continue;
                }
                let touch = ui.touch(id(("found", i)), row);
                if touch.over && moved && inside(row, ui.mouse) {
                    *at = i;
                }
                if touch.clicked {
                    go = Some(i);
                }
                if *at == i {
                    ui.c.rect(row, SM, fade(ui.t.accent, 0.22));
                }
                let mid = row[1] + row[3] / 2.0;
                ui.c.icon(f.icon, (row[0] + 22.0, mid), 20.0, ui.t.muted);
                ui.text_in(
                    &f.title,
                    (row[0] + 46.0, mid - 8.0),
                    area[2] - 80.0,
                    LABEL,
                    ui.t.text,
                );
                ui.text_in(
                    &f.text,
                    (row[0] + 46.0, mid + 10.0),
                    area[2] - 80.0,
                    SMALL,
                    ui.t.muted,
                );
            }
            top + found.len() as f32 * ROW
        });
        ui.c.rect([x + 1.0, y + h - 32.0, w - 2.0, 1.0], 0.0, ui.t.border);
        let mut hx = x + 16.0;
        for (key, does) in [("Up, Down", "Move"), ("Enter", "Open"), ("Esc", "Close")] {
            hx += ui.key_hint(key, (hx, y + h - 16.0), Align::Left) + 6.0;
            hx += ui.text(does, (hx, y + h - 16.0), CAPTION, Align::Left, ui.t.muted) + 16.0;
        }
        let Some(found) = go.and_then(|i| found.get(i)) else {
            return true;
        };
        ui.mem.sound(Sound::Click);
        ui.mem.edit = None;
        match (&found.hit, key) {
            (Hit::Bind(of), Some(key)) => keybinds::bind(ui, of, Some(Keybind::key(key))),
            (Hit::Bind(_), None) => {}
            (Hit::Page(page), _) => self.go(page.clone()),
            (Hit::EditHud, _) => ui.mem.requests.push(crate::Request::EditHud),
            (Hit::Theme(palette), _) => {
                themes::pick(*palette);
                self.go(Page::Themes);
            }
            (Hit::Option { module, tab, title }, _) => {
                let page = if *module != PREFS_ID {
                    Page::Options {
                        module,
                        tab: (*tab).into(),
                    }
                } else if *tab == "Theme" {
                    Page::Themes
                } else {
                    Page::Preferences
                };
                let filters = page != Page::Themes;
                self.go(page);
                // The filter shows just that option; clearing it shows the page.
                if filters {
                    self.filter = (*title).into();
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_of_a_word_beats_the_middle_and_a_slip_is_forgiven() {
        assert!(score("Zoom", "zoom") > score("Zoom key", "zoom"));
        assert!(score("Zoom key", "key") > score("Donkey", "key"));
        assert!(score("Crosshair", "croshair") > 0);
        assert!(score("Crosshair", "corsshair") > 0);
        assert!(score("Motion blur", "blur mot") > 0);
        assert_eq!(score("Crosshair", "blur"), 0);
        assert_eq!(score("Fog", "fxg"), 0);
    }
}
