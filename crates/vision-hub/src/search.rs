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
use std::time::{Duration, Instant};
use vision_config::{Keybind, Kind, Module, option::Shown};
use vision_mods::smart_search::{self, SMART_SEARCH};
use vision_search::{Doc, Index, Params, State};

#[derive(Clone)]
pub(crate) enum Hit {
    Page(Page),
    /// An option, by its mod, its tab and its title.
    Option {
        module: &'static str,
        tab: &'static str,
        title: &'static str,
    },
    Theme(Palette),
    EditHud,
    /// The Discord, for help.
    Discord,
    Bind(KeysFor),
}

/// The name of the menu's own settings among the mods'.
const PREFS_ID: &str = "vision";

struct Found {
    hit: Hit,
    icon: &'static str,
    title: String,
    text: String,
}

/// How many are listed before anything is typed.
const FIRST: usize = 60;
/// How long the list waits for the model.
const ANSWER: Duration = Duration::from_millis(100);

/// Everything there is to find, gathered when the search opens.
#[derive(Default)]
pub(crate) struct Finder {
    index: Index,
    all: Vec<Found>,
    /// What the list is for: the query, how it was ranked and what the model knew then.
    of: Option<(String, Params, u64)>,
    list: Vec<usize>,
    /// Since when the model is asked about the query.
    asked: Option<Instant>,
    /// The model was given all of it since the menu opened.
    told: bool,
}

impl Finder {
    /// Gathers everything, or only the binds.
    fn gather(ui: &Ui, binds: bool) -> Self {
        let (all, docs) = gather(ui, binds).into_iter().unzip();
        Self {
            index: Index::new(docs),
            all,
            ..Self::default()
        }
    }

    fn find(&mut self, query: &str) {
        let query = query.trim();
        let meaning = smart_search::meaning();
        let (set, version) = (smart_search::params(), meaning.version());
        let now = (query.to_owned(), set, version);
        if self.of.as_ref() == Some(&now) {
            return;
        }
        self.list = if query.is_empty() {
            (0..self.all.len().min(FIRST)).collect()
        } else {
            let like = meaning.like(&self.index.docs, query);
            let answers = matches!(meaning.state(), State::Learning | State::Ready);
            if like.is_none() && answers && !self.list.is_empty() {
                // The list as it was stays for the moment the model needs, or it would jump.
                if self.asked.get_or_insert_with(Instant::now).elapsed() < ANSWER {
                    return;
                }
            }
            self.index.rank(query, &set, like.as_deref())
        };
        self.of = Some(now);
        self.asked = None;
    }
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

/// Pages and mods, then options and themes, or only the binds.
fn gather(ui: &Ui, binds: bool) -> Vec<(Found, Doc)> {
    let mut out = Vec::new();
    let mut add = |hit: Hit, icon: &'static str, text: &str, doc: Doc| {
        let found = Found {
            hit,
            icon,
            title: doc.title.clone(),
            text: text.to_owned(),
        };
        out.push((found, doc));
    };
    if binds {
        for b in keybinds::all(ui) {
            let doc = Doc {
                title: b.title,
                place: vec![b.group.clone()],
                ..Doc::default()
            };
            add(Hit::Bind(b.of), b.icon, &b.group, doc);
        }
        return out;
    }
    let page = |title: &str, tags: &[&str]| Doc {
        title: title.into(),
        place: vec!["Page".into()],
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        first: true,
        ..Doc::default()
    };
    for (to, icon) in [
        (Page::Mods, "settings"),
        (Page::Profiles, "profiles"),
        (Page::Keybinds, "keyboard"),
        (Page::Waypoints, "globe"),
        (Page::LivePov, "eye"),
        (Page::Packs, "image"),
        (Page::Themes, "paintbrush"),
        (Page::Fonts, "text"),
        (Page::Preferences, "cog"),
        (Page::Credits, "info"),
    ] {
        let doc = page(to.title(), &[]);
        add(Hit::Page(to), icon, "Page", doc);
    }
    let doc = page("Edit HUD", &["huds", "overlay", "widgets"]);
    add(Hit::EditHud, "hud", "Page", doc);
    let doc = page("Ask for help on Discord", &["support", "help", "community", "problem", "bug"]);
    add(Hit::Discord, "chat", "Support", doc);
    for m in ui.modules {
        let about = m.about();
        let to = Page::Options {
            module: about.id,
            tab: String::new(),
        };
        let doc = Doc {
            title: about.name.into(),
            about: about.text.into(),
            place: vec![about.category.label().into()],
            first: true,
            ..Doc::default()
        };
        add(Hit::Page(to), crate::mods::icon(*m), about.text, doc);
    }
    let own: &'static dyn Module = &PREFS;
    for m in ui.modules.iter().copied().chain([own]) {
        let about = m.about();
        let icon = crate::mods::icon(m);
        for o in m.options() {
            if matches!(o.kind, Kind::Info(_)) || m.shown(o) == Shown::Hidden {
                continue;
            }
            let place = match o.group {
                "" => about.name.to_owned(),
                group => format!("{} · {group}", about.name),
            };
            let hit = Hit::Option {
                module: about.id,
                tab: o.category,
                title: o.title,
            };
            let doc = Doc {
                title: o.title.into(),
                about: o.about.into(),
                module: about.name.into(),
                module_about: about.text.into(),
                place: vec![o.category.into(), o.group.into()],
                tags: o.keywords.iter().map(|t| (*t).to_owned()).collect(),
                ..Doc::default()
            };
            add(hit, icon, &place, doc);
        }
    }
    for p in Palette::ALL {
        let doc = Doc {
            title: p.label().into(),
            place: vec!["Theme".into()],
            ..Doc::default()
        };
        add(Hit::Theme(*p), "paintbrush", "Theme", doc);
    }
    out
}

impl Hub {
    /// Lets the model read everything, once each time the menu opens.
    pub(crate) fn teach(&mut self, ui: &Ui) {
        let on = SMART_SEARCH.get().enabled;
        if on && (!self.finder.told || smart_search::meaning().is_blank()) {
            let finder = Finder::gather(ui, false);
            smart_search::meaning().learn(&finder.index.docs);
        }
        self.finder.told = on;
    }

    /// Forgets what the search went through: things may have changed when it opens again.
    pub(crate) fn search_anew(&mut self) {
        let told = self.finder.told;
        self.finder = Finder {
            told,
            ..Finder::default()
        };
    }

    pub(crate) fn search(&mut self, ui: &mut Ui) {
        self.search_anew();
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
        if self.finder.all.is_empty() {
            let told = self.finder.told;
            self.finder = Finder::gather(ui, key.is_some());
            self.finder.told = told;
        }
        self.finder.find(text);
        let found: Vec<&Found> = self
            .finder
            .list
            .iter()
            .map(|i| &self.finder.all[*i])
            .collect();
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
        let meaning = smart_search::meaning();
        let doing = match meaning.state() {
            State::Fetching => "Smart Search is loading…".into(),
            State::Learning => format!("Smart Search is reading: {:.0}%", meaning.done() * 100.0),
            State::Failed => "Smart Search could not load".into(),
            State::Off | State::Ready => String::new(),
        };
        if key.is_none() && !doing.is_empty() {
            let at = (x + w - 16.0, y + h - 16.0);
            ui.text(&doing, at, CAPTION, Align::Right, ui.t.muted);
        }
        let Some(hit) = go.and_then(|i| found.get(i)).map(|f| f.hit.clone()) else {
            return true;
        };
        ui.mem.sound(Sound::Click);
        ui.mem.edit = None;
        match (&hit, key) {
            (Hit::Bind(of), Some(key)) => keybinds::bind(ui, of, Some(Keybind::key(key))),
            (Hit::Bind(_), None) => {}
            (Hit::Page(page), _) => self.go(page.clone()),
            (Hit::EditHud, _) => ui.mem.requests.push(crate::Request::EditHud),
            (Hit::Discord, _) => ui.mem.requests.push(crate::Request::OpenLink(vision_config::DISCORD.into())),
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
