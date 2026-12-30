//! The window: background, sidebar, header, the page and what lies over it.
use crate::{
    HEIGHT, PREFS, WIDTH,
    canvas::{
        Align, BODY, CAPTION, Canvas, LABEL, Place, Rect, SMALL, Slant, TITLE, TITLE_SMALL, blend,
        inset,
    },
    editor::Editor,
    options::Target,
    popups::Popup,
    prefs::flip,
    theme::{LG, SM, fade},
    toasts::Toasts,
    tour::Guide,
    ui::{Event, Host, Memory, Mouse, Request, SLOW, Sound, Ui, id},
    widgets::{Field, SMALL_H},
};
use horizon_client_render::hud::{HudAtlas, HudBatch};
use std::collections::HashSet;
use vision_config::{Keybind, Module, Store, Value, keybind::CTRL};

pub const SIDEBAR: f32 = 264.0;
/// Between a page's content and the window's edge.
pub const GUTTER: f32 = 25.0;
/// Where a page starts, under the header.
const TOP: f32 = 86.0;

/// Where in the menu the player is.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Mods,
    /// One mod's settings, open at a tab.
    Options {
        module: &'static str,
        tab: String,
    },
    Profiles,
    Keybinds,
    Wardrobe,
    Packs,
    Themes,
    Fonts,
    Preferences,
    Credits,
}

struct Entry {
    page: Page,
    icon: &'static str,
    label: &'static str,
}

const SECTIONS: [(&str, &[Entry]); 2] = [
    (
        "Mods & options",
        &[
            Entry {
                page: Page::Mods,
                icon: "settings",
                label: "Mods",
            },
            Entry {
                page: Page::Profiles,
                icon: "profiles",
                label: "Profiles",
            },
            Entry {
                page: Page::Keybinds,
                icon: "keyboard",
                label: "Keybinds",
            },
        ],
    ),
    (
        "Personalisation",
        &[
            Entry {
                page: Page::Wardrobe,
                icon: "person",
                label: "Wardrobe",
            },
            Entry {
                page: Page::Packs,
                icon: "image",
                label: "Packs",
            },
            Entry {
                page: Page::Themes,
                icon: "paintbrush",
                label: "Themes",
            },
            Entry {
                page: Page::Fonts,
                icon: "text",
                label: "Fonts",
            },
            Entry {
                page: Page::Preferences,
                icon: "cog",
                label: "Preferences",
            },
        ],
    ),
];

impl Page {
    pub fn title(&self) -> &'static str {
        match self {
            Page::Mods | Page::Options { .. } => "Mods",
            Page::Profiles => "Profiles",
            Page::Keybinds => "Keybinds",
            Page::Wardrobe => "Wardrobe",
            Page::Packs => "Packs",
            Page::Themes => "Themes",
            Page::Fonts => "Fonts",
            Page::Preferences => "Preferences",
            Page::Credits => "Credits",
        }
    }
}

/// What a bind being recorded is for.
#[derive(Clone, Debug, PartialEq)]
pub enum KeysFor {
    Option(Target),
    Game(String),
}

pub struct Recording {
    pub of: KeysFor,
    keys: Vec<String>,
    modifiers: u8,
}

/// The menu, kept from one opening to the next.
pub struct Hub {
    pub(crate) mem: Memory,
    history: Vec<Page>,
    at: usize,
    pub(crate) filter: String,
    pub(crate) popup: Option<Popup>,
    /// Asked over another popup, or over the page.
    pub(crate) confirm: Option<Popup>,
    pub(crate) recording: Option<Recording>,
    bound: Option<(KeysFor, Keybind)>,
    /// Folds of options that are open.
    pub(crate) unfolded: HashSet<u64>,
    /// The mod list's tab, and a card being dragged.
    pub(crate) mods_tab: usize,
    pub(crate) carried: Option<&'static str>,
    pub(crate) profiles_tab: usize,
    pub(crate) prefs_tab: String,
    /// The key picked on the keyboard map.
    pub(crate) picked_key: Option<String>,
    pub toasts: Toasts,
    /// Between the cards of options and the edges of what they are on.
    pub(crate) gutter: f32,
    pub(crate) editor: Editor,
    pub(crate) drawing: crate::drawing::Drawing,
    pub(crate) snow: vision_mods::snow::Fall,
    /// The mouse button that is down on the snow's preview, the right one or the left.
    pub(crate) stirred: Option<bool>,
    pub(crate) sounds: crate::sounds::Sounds,
    pub(crate) guide: Guide,
    pub(crate) finder: crate::search::Finder,
    pub(crate) closet: crate::wardrobe::Closet,
    pub(crate) shop: crate::packs::Shop,
    pub(crate) shelf: crate::fonts::Shelf,
    opened: f64,
    pub(crate) clock: f64,
}

/// One frame of the menu.
pub struct Frame<'a> {
    pub batch: &'a mut HudBatch,
    pub atlas: &'a HudAtlas,
    /// The screen in GUI pixels, and window pixels to a GUI pixel.
    pub screen: (f32, f32),
    pub gui: f32,
    /// In GUI pixels.
    pub mouse: (f32, f32),
    pub events: Vec<Event>,
    /// The modifiers held (`vision_config::keybind`).
    pub modifiers: u8,
    /// Seconds, on any clock that only goes forward.
    pub now: f64,
    pub host: &'a mut dyn Host,
    pub store: &'a mut Store,
    pub modules: &'a [&'static dyn Module],
    /// Whether the menu shows, or only what it has to say.
    pub open: bool,
}

impl Frame<'_> {
    /// The frame for something else to draw in first. What happened in it goes along.
    pub fn first(&mut self) -> Frame<'_> {
        Frame {
            batch: &mut *self.batch,
            host: &mut *self.host,
            store: &mut *self.store,
            events: std::mem::take(&mut self.events),
            ..*self
        }
    }
}

impl Default for Hub {
    fn default() -> Self {
        Self::new()
    }
}

impl Hub {
    pub fn new() -> Self {
        Self {
            mem: Memory::default(),
            history: vec![Page::Mods],
            at: 0,
            filter: String::new(),
            popup: None,
            confirm: None,
            recording: None,
            bound: None,
            unfolded: HashSet::new(),
            mods_tab: 0,
            carried: None,
            profiles_tab: 0,
            prefs_tab: String::new(),
            picked_key: None,
            toasts: Toasts::default(),
            gutter: GUTTER,
            editor: Editor::default(),
            drawing: crate::drawing::Drawing::default(),
            snow: Default::default(),
            stirred: None,
            sounds: crate::sounds::Sounds::default(),
            guide: Guide::default(),
            finder: Default::default(),
            closet: Default::default(),
            shop: Default::default(),
            shelf: Default::default(),
            opened: f64::MIN,
            clock: 0.0,
        }
    }

    pub fn page(&self) -> &Page {
        &self.history[self.at]
    }

    /// Goes to `page`, forgetting where forward led.
    pub fn go(&mut self, page: Page) {
        if *self.page() == page {
            return;
        }
        self.history.truncate(self.at + 1);
        self.history.push(page);
        self.at = self.history.len() - 1;
        self.arrive();
    }

    fn step(&mut self, by: isize) {
        if let Some(at) = self
            .at
            .checked_add_signed(by)
            .filter(|&at| at < self.history.len())
        {
            self.at = at;
            self.arrive();
        }
    }

    fn arrive(&mut self) {
        self.filter.clear();
        self.popup = None;
        self.mem.leave_edit();
        self.picked_key = None;
        self.mem.restart(id("page in"));
        self.guide.gone();
        let of = self.page().tour();
        self.guide.first(of);
    }

    /// The menu was opened: plays it in, at the last page when the player wants that.
    pub fn open(&mut self) {
        self.opened = f64::MIN;
        self.finder = Default::default();
        self.popup = None;
        self.confirm = None;
        self.recording = None;
        self.mem.leave_edit();
        self.mem.held = None;
        self.mem.restart(id("open"));
        if !PREFS.get().remember {
            (self.history, self.at) = (vec![Page::Mods], 0);
            self.arrive();
        } else if !self.editor.open {
            let of = self.page().tour();
            self.guide.first(of);
        }
        self.mem.sound(Sound::Open);
    }

    /// Asks to be closed, as Escape does.
    pub fn close(&mut self) {
        self.mem.sound(Sound::Close);
        self.mem.requests.push(Request::Close);
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        let mut requests = std::mem::take(&mut self.mem.requests);
        requests.retain(|request| {
            let again = matches!(
                request,
                Request::Action {
                    module: "vision",
                    key: "again"
                }
            );
            if again {
                PREFS.change(|p| (p.first_tours, p.tours) = (true, Vec::new()));
                self.toasts.say(
                    "Tours are back",
                    "Each menu shows you round the next time you open it.",
                );
            }
            !again
        });
        requests
    }

    /// Whether typed keys belong to a field or a bind here rather than to the game's own keys.
    pub fn wants_keys(&self) -> bool {
        self.mem.edit.is_some() || self.recording.is_some()
    }

    pub fn draw(&mut self, frame: Frame) {
        let prefs = PREFS.get();
        let place = Place::centred(frame.screen, frame.gui, (WIDTH, HEIGHT), prefs.size);
        let mouse = place.to_design(frame.mouse);
        self.clock = frame.now;
        if self.opened == f64::MIN {
            self.opened = frame.now;
        }
        let theme = prefs.theme();
        let canvas = Canvas {
            batch: frame.batch,
            atlas: frame.atlas,
            place,
            alpha: 1.0,
            round: theme.round,
            slant: Slant::default(),
        };
        let mut events = frame.events;
        if frame.open {
            self.record(&mut events);
            self.guide.keys(&mut events, self.clock);
        }
        let mut mem = std::mem::take(&mut self.mem);
        let mut ui = Ui::new(
            canvas,
            frame.host,
            frame.store,
            frame.modules,
            theme,
            &mut mem,
            events,
            mouse,
            frame.now,
            prefs.motion,
        );
        let ui = &mut ui;
        ui.modifiers = frame.modifiers;
        if !frame.open {
            self.toasts.draw(ui, false);
            ui.finish();
            let asked = std::mem::replace(&mut self.mem, mem);
            self.mem.join(asked);
            return;
        }
        self.take_bind(ui);
        self.teach(ui);
        if prefs.blur > 0.0 {
            let (sx, sy) = place.to_design((0.0, 0.0));
            let (ex, ey) = place.to_design(frame.screen);
            ui.c.blur([sx, sy, ex - sx, ey - sy], 0.0, prefs.blur);
            ui.c.rect([sx, sy, ex - sx, ey - sy], 0.0, 0x5900_0000);
        }
        let shown = ui.ease_from(id("open"), 0.0, 1.0, SLOW);
        ui.faded(shown, |ui| {
            self.background(ui, prefs.glows);
            self.sidebar(ui);
            self.header(ui);
            self.body(ui);
        });
        self.popups(ui);
        self.toasts.draw(ui, self.recording.is_some());
        self.shortcuts(ui);
        self.guide.draw(ui);
        ui.finish();
        // What was asked of the menu while its memory was lent out.
        let asked = std::mem::replace(&mut self.mem, mem);
        self.mem.join(asked);
    }

    /// Gives the keys that were recorded to what they were recorded for.
    pub(crate) fn take_bind(&mut self, ui: &mut Ui) {
        match self.bound.take() {
            Some((KeysFor::Option(target), bind)) => _ = target.set(Value::Keys(bind)),
            Some((KeysFor::Game(key), bind)) => ui.host.set_game_key(&key, Some(bind)),
            None => {}
        }
    }

    fn background(&self, ui: &mut Ui, glows: bool) {
        let all = [0.0, 0.0, WIDTH, HEIGHT];
        ui.c.rect(all, LG, ui.t.page);
        if glows {
            let drift = |speed: f64, phase: f64| {
                if ui.motion {
                    ((ui.now * speed + phase).sin() * 46.0) as f32
                } else {
                    0.0
                }
            };
            let lean = if ui.motion {
                (
                    (ui.mouse.0 / WIDTH - 0.5).clamp(-1.0, 1.0) * 26.0,
                    (ui.mouse.1 / HEIGHT - 0.5).clamp(-1.0, 1.0) * 18.0,
                )
            } else {
                (0.0, 0.0)
            };
            let strength = if ui.t.light { 0.16 } else { 0.2 };
            let spots = [
                (147.0 + drift(0.13, 0.0), -199.0 + drift(0.11, 1.4)),
                (893.0 + drift(0.09, 2.1), 736.0 + drift(0.12, 0.3)),
                (1330.0 + drift(0.1, 4.0), 110.0 + drift(0.08, 3.2)),
            ];
            let accent = fade(ui.t.accent, strength);
            let draw = |ui: &mut Ui| {
                for (i, (x, y)) in spots.into_iter().enumerate() {
                    let deep = 0.6 + 0.4 * i as f32;
                    ui.c.glow((x + lean.0 * deep, y + lean.1 * deep), 560.0, accent);
                }
            };
            // The panel's corners are round: line by line there.
            ui.clip([0.0, LG, WIDTH, HEIGHT - 2.0 * LG], draw);
            for line in 0..LG as usize {
                let down = line as f32;
                let up = LG - down - 0.5;
                let x = LG - (LG * LG - up * up).sqrt();
                for y in [down, HEIGHT - 1.0 - down] {
                    ui.clip([x, y, WIDTH - 2.0 * x, 1.0], draw);
                }
            }
        }
        ui.c.rect([0.0, 0.0, SIDEBAR, HEIGHT], LG, ui.t.sidebar);
        ui.c.border(all, LG, ui.t.border);
        ui.c.rect([SIDEBAR, 1.0, 1.0, HEIGHT - 2.0], 0.0, ui.t.border);
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.c.logo((26.0, 38.0), 24.0, ui.t.text);
        ui.mark("sidebar", [10.0, 116.0, SIDEBAR - 20.0, 419.0]);

        // The search field opens the search over the whole menu.
        let rect = [20.0, 70.0, SIDEBAR - 40.0, 36.0];
        ui.mark("search", rect);
        let touch = ui.touch(id("search all"), rect);
        let lit = ui.flag(id("search all lit"), touch.over);
        ui.face(rect, SM, ui.t.control, lit);
        ui.c.icon("search", (38.0, 88.0), 16.0, ui.t.muted);
        ui.text(
            "Search everything",
            (54.0, 88.0),
            BODY,
            Align::Left,
            ui.t.muted,
        );
        ui.key_hint("Ctrl K", (SIDEBAR - 28.0, 88.0), Align::Right);
        if touch.clicked {
            self.search(ui);
        }

        let mut y = 128.0;
        let here = self.page().title();
        for (title, entries) in SECTIONS {
            let folded = PREFS.get().folded.iter().any(|f| f == title);
            let rect = [20.0, y - 10.0, SIDEBAR - 40.0, 22.0];
            let touch = ui.touch(id(("section", title)), rect);
            if touch.clicked {
                PREFS.change(|p| flip(&mut p.folded, title));
            }
            let ink = if touch.over { ui.t.text } else { ui.t.muted };
            ui.text(title, (28.0, y), SMALL, Align::Left, ink);
            let icon = if folded { "right-arrow" } else { "down" };
            ui.c.icon(icon, (SIDEBAR - 36.0, y), 12.0, ink);
            y += 18.0;
            let open = ui.ease(id(("section open", title)), f32::from(!folded), SLOW);
            let full = entries.len() as f32 * 41.0 + 6.0;
            if open > 0.0 {
                let area = [0.0, y - 2.0, SIDEBAR, full * open + 2.0];
                let mut to = None;
                ui.clip(area, |ui| {
                    for (i, entry) in entries.iter().enumerate() {
                        let rect = [19.0, y + i as f32 * 41.0, 225.0, 33.0];
                        if side_entry(ui, rect, entry.icon, entry.label, entry.label == here) {
                            to = Some(entry.page.clone());
                        }
                    }
                });
                if let Some(page) = to {
                    self.go(page);
                }
            }
            y += full * open + 14.0;
        }

        // Under everything: the HUD editor and the player.
        let bar = HEIGHT - 73.0;
        let rect = [19.0, bar - 47.0, 225.0, 37.0];
        ui.mark("edit hud", rect);
        if side_entry(ui, rect, "hud", "Edit HUD", false) {
            ui.mem.requests.push(Request::EditHud);
        }
        let key = PREFS.get().edit_key.clone();
        if key.is_bound() {
            let label = key.label(|k| ui.host.key_name(k));
            ui.key_hint(&label, (236.0, bar - 28.5), Align::Right);
        }
        ui.c.rect([0.0, bar, SIDEBAR, 1.0], 0.0, ui.t.border);
        let mid = bar + 37.0;
        let face = [20.0, mid - 16.0, 32.0, 32.0];
        let (gx, gy) = ui.c.place.to_gui((face[0], face[1]));
        let side = 32.0 * ui.c.place.scale;
        let drawn = ui
            .host
            .draw_face(ui.c.batch, [gx, gy, side, side], ui.c.alpha);
        let name = ui.host.player();
        if !drawn {
            ui.c.rect(face, SM, ui.t.accent);
            let first: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
            ui.text(&first, (36.0, mid), LABEL, Align::Centre, ui.t.on_accent);
        }
        ui.text_in(&name, (62.0, mid - 8.0), 118.0, LABEL, ui.t.text);
        let version = ui.host.version();
        ui.text_in(&version, (62.0, mid + 9.0), 118.0, CAPTION, ui.t.muted);
        if ui.icon_button(
            id("credits"),
            [184.0, mid - 14.0, 28.0, 28.0],
            "info",
            18.0,
            "Credits",
            true,
        ) {
            self.go(Page::Credits);
        }
        let bell = [214.0, mid - 14.0, 28.0, 28.0];
        if ui.icon_button(id("bell"), bell, "bell", 18.0, "Notifications", true) {
            self.popup = Some(Popup::Notices);
        }
        if self.toasts.unread() {
            ui.c.dot((236.0, mid - 9.0), 4.0, ui.t.accent);
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let mid = 19.0 + 18.0;
        let left = SIDEBAR + GUTTER;
        let button = |x: f32| [x, mid - 16.0, 32.0, 32.0];
        if ui.icon_button(
            id("back"),
            button(left - 6.0),
            "left-arrow",
            18.0,
            "Back",
            self.at > 0,
        ) {
            self.step(-1);
        }
        let ahead = self.at + 1 < self.history.len();
        if ui.icon_button(
            id("forward"),
            button(left + 28.0),
            "right-arrow",
            18.0,
            "Forward",
            ahead,
        ) {
            self.step(1);
        }
        let mut x = left + 74.0;
        let page = self.page().clone();
        if let Page::Options { module, .. } = &page {
            let w = ui.c.width("Mods", TITLE);
            let rect = [x - 4.0, mid - 16.0, w + 8.0, 32.0];
            let touch = ui.touch(id("crumb"), rect);
            let ink = blend(ui.t.muted, ui.t.text, ui.flag(id("crumb lit"), touch.over));
            ui.text("Mods", (x, mid), TITLE, Align::Left, ink);
            if touch.clicked {
                self.go(Page::Mods);
            }
            ui.c.icon("right-arrow", (x + w + 18.0, mid), 14.0, ui.t.muted);
            x += w + 36.0;
            if let Some(m) = ui.modules.iter().find(|m| m.id() == *module) {
                let name = m.about().name;
                ui.text_in(name, (x, mid), 420.0, TITLE, ui.t.text);
            }
        } else {
            ui.text(page.title(), (x, mid), TITLE, Align::Left, ui.t.text);
        }

        let close = button(WIDTH - GUTTER - 26.0);
        if ui.icon_button(id("close"), close, "close", 18.0, "Close", true) {
            ui.mem.requests.push(Request::Close);
        }
        ui.mark("close", close);
        let mut right = close[0] - 8.0;
        let of = page.tour();
        if !of.is_empty() {
            let rect = [right - 32.0, mid - 16.0, 32.0, 32.0];
            if ui.icon_button(id("tour"), rect, "info", 18.0, "Take the tour", true) {
                self.guide.start(of);
            }
            right = rect[0] - 8.0;
        }
        if let Some(items) = self.page_menu(ui, &page) {
            let rect = [right - 32.0, mid - 16.0, 32.0, 32.0];
            ui.mark("page menu", rect);
            if ui.icon_button(id("page menu"), rect, "dots-vertical", 18.0, "More", true) {
                self.popup = Some(Popup::Menu {
                    at: (rect[0] + 32.0 - 230.0, rect[1] + 38.0),
                    items,
                });
            }
            right = rect[0] - 8.0;
        }
        if !matches!(page, Page::Credits | Page::Themes | Page::Fonts | Page::Wardrobe | Page::Packs) {
            let rect = [right - 220.0, mid - 16.0, 220.0, SMALL_H];
            let hint = match page {
                Page::Options { .. } => "Filter this mod",
                Page::Mods => "Filter mods",
                Page::Profiles => "Filter profiles",
                Page::Keybinds => "Filter keybinds",
                _ => "Filter preferences",
            };
            let of = id("filter");
            ui.mark("filter", rect);
            let look = Field {
                icon: Some("filter"),
                stays: true,
                ..Field::default()
            };
            let (out, text) = ui.field(of, rect, &self.filter, hint, look, true);
            if out.changed {
                self.filter = text;
            }
            if out.left {
                self.filter.clear();
            }
            right = rect[0] - 8.0;
        }
        if matches!(page, Page::Profiles | Page::Keybinds) {
            ui.mark("page tools", [right - 260.0, mid - 18.0, 260.0, 36.0]);
        }
        self.page_tools(ui, &page, right, mid);
    }

    fn body(&mut self, ui: &mut Ui) {
        let t = ui.ease_from(id("page in"), 0.0, 1.0, SLOW);
        let area = [
            SIDEBAR + 1.0,
            TOP,
            WIDTH - SIDEBAR - 1.0,
            HEIGHT - TOP - 1.0,
        ];
        let page = inset(area, 10.0);
        // A page's own top row starts right at the edge.
        ui.mark("page", [page[0], page[1] - 9.0, page[2], page[3] + 9.0]);
        ui.mark("mods", [page[0], page[1], page[2], 330.0]);
        let moved = [area[0], area[1] + 10.0 * (1.0 - t), area[2], area[3]];
        ui.faded(t, |ui| match self.page().clone() {
            Page::Mods => self.mods(ui, moved),
            Page::Options { module, tab } => {
                let found = ui.modules.iter().find(|m| m.id() == module).copied();
                match found {
                    Some(m) => self.options(ui, moved, m, &tab),
                    None => ui.empty(moved, "settings", "This mod is not here any more."),
                }
            }
            Page::Profiles => self.profiles(ui, moved),
            Page::Keybinds => self.keybinds(ui, moved),
            Page::Wardrobe => self.wardrobe(ui, moved),
            Page::Packs => self.packs(ui, moved),
            Page::Themes => self.themes(ui, moved),
            Page::Fonts => self.fonts(ui, moved),
            Page::Preferences => self.preferences(ui, moved),
            Page::Credits => self.credits(ui, moved),
        });
    }

    /// Opens another tab of the mod shown, without a step in the history.
    pub(crate) fn retab(&mut self, tab: &str) {
        if self.editor.open {
            self.editor.tab = tab.into();
            return;
        }
        match &mut self.history[self.at] {
            Page::Options { tab: open, .. } => *open = tab.into(),
            _ => self.prefs_tab = tab.into(),
        }
        self.mem.restart(id("page in"));
    }

    fn shortcuts(&mut self, ui: &mut Ui) {
        if ui.take_key("key.keyboard.k", CTRL) || ui.take_key("key.keyboard.p", CTRL) {
            self.search(ui);
        }
        if ui.take_key("key.keyboard.f", CTRL) {
            let filter = self.filter.clone();
            ui.focus(id("filter"), &filter);
        }
        if ui.pressed(Mouse::Other(4)) {
            self.step(-1);
        }
        if ui.pressed(Mouse::Other(5)) {
            self.step(1);
        }
        if ui.take_key("key.keyboard.escape", 0) {
            if self.confirm.take().is_some() || self.popup.take().is_some() {
            } else if self.picked_key.take().is_none() {
                ui.mem.requests.push(Request::Close);
            }
        }
    }

    pub(crate) fn listen(&mut self, of: KeysFor) {
        self.recording = Some(Recording {
            of,
            keys: Vec::new(),
            modifiers: 0,
        });
    }

    pub(crate) fn listens_for(&self, of: &KeysFor) -> bool {
        self.recording.as_ref().is_some_and(|r| r.of == *of)
    }

    /// What is held so far, for the button being recorded into.
    pub(crate) fn recorded(&self, host: &dyn Host) -> String {
        let keys = self.recording.as_ref().map_or(&[][..], |r| &r.keys);
        if keys.is_empty() {
            return "Press keys…".into();
        }
        let names: Vec<String> = keys.iter().map(|k| host.key_name(k)).collect();
        names.join(" + ") + "…"
    }

    /// Gives every key to the bind being recorded: it is what was held when the first key is let
    /// go. Escape unbinds, as in the game's controls.
    pub(crate) fn record(&mut self, events: &mut Vec<Event>) {
        let Some(recording) = &mut self.recording else {
            return;
        };
        let mut done = None;
        for event in events.iter() {
            match event {
                Event::Key { name, .. } if name == "key.keyboard.escape" => {
                    done = Some(Keybind::none());
                }
                Event::Key { name, modifiers } => {
                    if !recording.keys.contains(name) {
                        recording.keys.push(name.clone());
                    }
                    recording.modifiers = *modifiers;
                }
                // The press that started it is over by now: another one elsewhere gives up.
                Event::Press(Mouse::Left) if matches!(recording.of, KeysFor::Option(_)) => {
                    self.recording = None;
                    return;
                }
                Event::Press(button) => {
                    recording.keys.push(mouse_name(*button));
                    done = Some(finished(recording));
                }
                Event::KeyUp(_) if !recording.keys.is_empty() => done = Some(finished(recording)),
                _ => {}
            }
        }
        events.retain(|e| matches!(e, Event::Release(_) | Event::Scroll(_)));
        if let Some(bind) = done
            && let Some(Recording { of, .. }) = self.recording.take()
        {
            self.bound = Some((of, bind));
        }
    }
}

fn mouse_name(button: Mouse) -> String {
    match button {
        Mouse::Left => "key.mouse.left".into(),
        Mouse::Right => "key.mouse.right".into(),
        Mouse::Middle => "key.mouse.middle".into(),
        Mouse::Other(n) => format!("key.mouse.{n}"),
    }
}

/// The modifier bit of a key that is one.
fn modifier(key: &str) -> u8 {
    use vision_config::keybind::{ALT, META, SHIFT};
    match key
        .trim_start_matches("key.keyboard.")
        .split_once('.')
        .map(|k| k.1)
    {
        Some("control") => CTRL,
        Some("shift") => SHIFT,
        Some("alt") => ALT,
        Some("win") => META,
        _ => 0,
    }
}

/// Modifiers count as such next to another key, and as keys on their own.
fn finished(recording: &Recording) -> Keybind {
    let plain: Vec<String> = recording
        .keys
        .iter()
        .filter(|k| modifier(k) == 0)
        .cloned()
        .collect();
    if plain.is_empty() {
        return Keybind {
            keys: recording.keys.clone(),
            modifiers: 0,
        };
    }
    let modifiers = recording.keys.iter().fold(0, |bits, k| bits | modifier(k));
    Keybind {
        keys: plain,
        modifiers: modifiers | recording.modifiers,
    }
}

fn side_entry(ui: &mut Ui, rect: Rect, icon: &str, label: &str, here: bool) -> bool {
    let of = id(("side", label));
    let touch = ui.touch(of, rect);
    let on = ui.flag(id((of, "on")), here);
    let lit = ui.flag(id((of, "lit")), touch.over);
    ui.c.rect(rect, SM, fade(ui.t.text, 0.07 * lit * (1.0 - on)));
    ui.c.rect(rect, SM, fade(ui.t.accent, on));
    let ink = blend(blend(ui.t.muted, ui.t.text, lit), ui.t.on_accent, on);
    let mid = rect[1] + rect[3] / 2.0;
    ui.c.icon(icon, (rect[0] + 21.0, mid), 18.0, ink);
    ui.text(label, (rect[0] + 46.0, mid), LABEL, Align::Left, ink);
    if touch.clicked && !here {
        ui.mem.sound(Sound::Click);
    }
    touch.clicked
}

/// A heading over a group of cards; its height.
pub fn heading(ui: &mut Ui, text: &str, at: (f32, f32)) -> f32 {
    ui.text(
        text,
        (at.0, at.1 + 11.0),
        TITLE_SMALL,
        Align::Left,
        ui.t.text,
    );
    30.0
}
