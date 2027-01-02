//! The mod list: a card for every mod.
use crate::{
    canvas::{Align, LABEL, Rect, blend, inside},
    popups::{Act, Item, Popup, ProfileAct},
    prefs::{PREFS, Prefs, Sort},
    shell::{GUTTER, Hub, Page},
    theme::{MD, SM, fade},
    ui::{Mouse, Request, SLOW, Sound, Ui, id},
    widgets::SMALL_H,
};
use vision_config::{Category, Module, Value};

const COLUMNS: usize = 4;
const GAP: f32 = 19.0;
const CARD_H: f32 = 140.0;
pub(crate) const FOOT: f32 = 36.0;

/// The mods of Horizon's list that do what one of Vision's does already: Vision's id, and theirs.
const SAME: [(&str, &[&str]); 7] = [
    ("apple_skin", &["appleskin_hzn", "appleskin_plus", "fluxxy_pvp"]),
    ("zoom", &["zoom", "navis_camera"]),
    ("views", &["navis_camera"]),
    ("full_bright", &["gamma"]),
    ("skin_layers", &["skins_3d"]),
    ("fps_limiter", &["dynamicfps"]),
    ("schematics", &["rustematica", "horizonmatica", "blazematica"]),
];

/// The mods from Horizon's list that run in this game: their ids and names.
static OTHERS: std::sync::RwLock<Vec<(String, String)>> = std::sync::RwLock::new(Vec::new());

pub fn others(mods: Vec<(String, String)>) {
    *OTHERS.write().unwrap_or_else(|e| e.into_inner()) = mods;
}

/// The name of an installed mod that does the same as this one of Vision's.
fn double(m: &dyn Module) -> Option<String> {
    let others = OTHERS.read().unwrap_or_else(|e| e.into_inner());
    if others.is_empty() {
        return None;
    }
    // Vision's mods are there one by one too, for Horizon's own launcher.
    let own = format!("vision_{}", m.about().name.to_lowercase().replace(' ', "_"));
    let known = SAME.iter().find(|(id, _)| *id == m.id()).map_or(&[][..], |(_, all)| all);
    let same = |id: &str| id == own || known.contains(&id);
    others.iter().find(|(id, _)| same(id)).map(|(_, name)| name.clone())
}

/// The icon of a mod's card.
pub fn icon(m: &dyn Module) -> &'static str {
    let about = m.about();
    about.icon.unwrap_or(match about.category {
        Category::Combat => "combat",
        Category::Hud => "hud",
        Category::Render => "eye",
        Category::World => "cloud",
        Category::Chat => "text",
        Category::Server => "list",
        Category::Performance => "lightning-01",
        Category::Utility => "spanner",
    })
}

fn sorted(modules: &[&'static dyn Module], prefs: &Prefs) -> Vec<&'static dyn Module> {
    let mut all = modules.to_vec();
    let name = |m: &&dyn Module| m.about().name.to_lowercase();
    match prefs.sort {
        Sort::Custom => {
            let place = |m: &&dyn Module| {
                prefs
                    .order
                    .iter()
                    .position(|o| o == m.id())
                    .unwrap_or(usize::MAX)
            };
            all.sort_by_key(|m| place(&(*m as &dyn Module)));
        }
        Sort::Name => all.sort_by_key(|m| name(&(*m as &dyn Module))),
        Sort::On => all.sort_by_key(|m| (!m.enabled(), name(&(*m as &dyn Module)))),
        Sort::Off => all.sort_by_key(|m| (m.enabled(), name(&(*m as &dyn Module)))),
    }
    // Favourites stand first in any order.
    all.sort_by_key(|m| !prefs.favourites.iter().any(|f| f == m.id()));
    all
}

/// What a tab of the list shows.
#[derive(Clone, Copy)]
enum Tab {
    All,
    Kind(Category),
    /// The mods from Horizon's list.
    Horizon,
    Hidden,
}

/// Why a mod can't be switched on.
pub(crate) const NOT_HERE: &str = "Not allowed on Hypixel. Your choice is back when you leave.";

impl Hub {
    pub(crate) fn mods(&mut self, ui: &mut Ui, area: Rect) {
        let prefs = PREFS.get();
        let hidden = |m: &&'static dyn Module| prefs.hidden.iter().any(|h| h == m.id());
        let all = sorted(ui.modules, &prefs);
        let mut tabs: Vec<(&str, usize)> = vec![("All", all.iter().filter(|m| !hidden(m)).count())];
        let mut kinds = vec![Tab::All];
        for kind in Category::ALL {
            let n = all
                .iter()
                .filter(|m| m.about().category == kind && !hidden(m))
                .count();
            if n > 0 {
                tabs.push((kind.label(), n));
                kinds.push(Tab::Kind(kind));
            }
        }
        if !self.added.is_empty() {
            tabs[0].1 += self.added.len();
            tabs.push(("Horizon", self.added.len()));
            kinds.push(Tab::Horizon);
        }
        let away = all.iter().filter(|m| hidden(m)).count();
        if away > 0 {
            tabs.push(("Hidden", away));
            kinds.push(Tab::Hidden);
        }
        self.mods_tab = self.mods_tab.min(tabs.len() - 1);
        let at = (area[0] + GUTTER, area[1]);
        let labels = tabs.iter().map(|(name, n)| (*name, Some(*n)));
        if let Some(tab) = ui.tabs(id("mod tabs"), at, labels, self.mods_tab) {
            self.mods_tab = tab;
        }
        let words = self.filter.to_lowercase();
        let tab = kinds[self.mods_tab];
        let shown: Vec<&'static dyn Module> = all
            .iter()
            .filter(|m| match tab {
                Tab::All => !hidden(m),
                Tab::Kind(kind) => !hidden(m) && m.about().category == kind,
                Tab::Horizon => false,
                Tab::Hidden => hidden(m),
            })
            .filter(|m| {
                let about = m.about();
                let text = format!("{} {} {}", about.name, about.text, about.category.label())
                    .to_lowercase();
                words.split_whitespace().all(|w| text.contains(w))
            })
            .copied()
            .collect();
        let added: Vec<usize> = (0..self.added.len())
            .filter(|i| matches!(tab, Tab::All | Tab::Horizon) && self.added[*i].fits(&words))
            .collect();
        let list = [area[0], area[1] + 46.0, area[2], area[3] - 46.0];
        if shown.is_empty() && added.is_empty() {
            let text = format!("No mods match “{}”.", self.filter);
            ui.empty(list, "search", &text);
            return;
        }
        let w = (area[2] - 2.0 * GUTTER - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
        ui.scroll(id(("mods", self.mods_tab)), list, |ui, top| {
            let slot = |i: usize| {
                let (col, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
                [
                    area[0] + GUTTER + col * (w + GAP),
                    top + 2.0 + row * (CARD_H + GAP),
                    w,
                    CARD_H,
                ]
            };
            // While one is carried the others make room where it would go.
            let mut order: Vec<&'static dyn Module> = shown.clone();
            if let Some(id) = self.carried {
                let from = order.iter().position(|m| m.id() == id);
                let to = (0..order.len()).find(|i| inside(slot(*i), ui.mouse));
                if let (Some(from), Some(to)) = (from, to) {
                    let m = order.remove(from);
                    order.insert(to, m);
                    if !ui.released(Mouse::Left) && from != to {
                        self.reorder(&all, &order);
                    }
                }
                if ui.mem.held.is_none() || ui.released(Mouse::Left) {
                    self.carried = None;
                }
            }
            let mut last = None;
            for (i, m) in order.iter().enumerate() {
                let [x, y, w, h] = slot(i);
                // Cards glide to a new place; the page's scroll moves them at once.
                let gx = ui.ease(id((m.id(), "x")), x, SLOW);
                let gy = ui.ease(id((m.id(), "y")), y - top, SLOW) + top;
                let rect = [gx, gy, w, h];
                if self.carried == Some(m.id()) {
                    let lift = [ui.mouse.0 - w / 2.0, ui.mouse.1 - h / 2.0, w, h];
                    last = Some((*m, lift));
                } else if ui.seen(rect) {
                    self.mod_card(ui, *m, rect, &prefs);
                }
            }
            // The ones that aren't Vision's come after them.
            for (i, which) in added.iter().enumerate() {
                let rect = slot(order.len() + i);
                if ui.seen(rect) {
                    self.added_card(ui, *which, rect);
                }
            }
            if let Some((m, rect)) = last {
                ui.faded(0.85, |ui| self.mod_card(ui, m, rect, &prefs));
            }
            top + (order.len() + added.len()).div_ceil(COLUMNS) as f32 * (CARD_H + GAP) + 6.0
        });
    }

    fn reorder(&self, all: &[&'static dyn Module], shown: &[&'static dyn Module]) {
        // The ones not shown keep their places; the shown ones fill theirs in the new order.
        let mut next = shown.iter();
        let order: Vec<String> = all
            .iter()
            .filter_map(|m| {
                let here = shown.iter().any(|s| s.id() == m.id());
                let m = if here { next.next()? } else { m };
                Some(m.id().to_owned())
            })
            .collect();
        PREFS.change(|p| p.order = order);
    }

    fn mod_card(&mut self, ui: &mut Ui, m: &'static dyn Module, rect: Rect, prefs: &Prefs) {
        let [x, y, w, h] = rect;
        let about = m.about();
        let of = id(("card", about.id));
        let has = about.toggle.is_some();
        let on = m.enabled();
        let barred = vision_config::refused(about.id);
        let foot = [x, y + h - FOOT, w, FOOT];
        let over = ui.over(rect);
        let hover = ui.flag(id((of, "over")), over);
        let t = ui.flag(id((of, "on")), on && has);
        let favourite = prefs.favourites.iter().any(|f| f == about.id);
        let hidden = prefs.hidden.iter().any(|f| f == about.id);

        ui.c.rect(rect, MD, ui.t.card);
        ui.c.rect(rect, MD, fade(ui.t.text, 0.05 * hover));
        // The footer: the card's lower corners, cut from a rectangle of the card's own shape.
        let fill = blend(ui.t.chip, ui.t.accent, t);
        ui.clip(foot, |ui| {
            ui.c.rect([x, y + h - 2.0 * MD - FOOT, w, FOOT + 2.0 * MD], MD, fill)
        });
        ui.c.border(rect, MD, blend(ui.t.border, fade(ui.t.accent, 0.8), t));
        let glow = fade(ui.t.accent, 0.28 * t.max(hover * 0.5));
        let mid = (x + w / 2.0, y + (h - FOOT) / 2.0 + 2.0);
        ui.c.glow(mid, 46.0, glow);
        ui.c.icon(
            icon(m),
            mid,
            44.0,
            blend(ui.t.muted, ui.t.text, t.max(hover)),
        );

        if barred {
            ui.c.rect(rect, MD, fade(ui.t.page, 0.55));
            ui.c.icon("lock", (x + w - 20.0, y + 20.0), 16.0, ui.t.muted);
            ui.tip(rect, NOT_HERE);
        }

        if vision_config::risky(about.id) {
            ui.c.icon("alert-circle", (x + w - 40.0, y + 18.0), 16.0, ui.t.warning);
            ui.tip(rect, vision_mods::WARNING);
        }

        // The corners' buttons come before the card itself, which they lie on.
        let star = [x + 8.0, y + 8.0, 24.0, 24.0];
        let hide = [x + 32.0, y + 8.0, 24.0, 24.0];
        let on_star = ui.over(star);
        let on_hide = ui.over(hide);
        if favourite || hover > 0.0 {
            let (name, ink) = if favourite {
                ("star-filled", ui.t.star)
            } else {
                ("star", ui.t.muted)
            };
            let ink = if on_star && !favourite {
                ui.t.star
            } else {
                ink
            };
            let a = if favourite { 1.0 } else { hover };
            ui.c.icon(name, (star[0] + 12.0, star[1] + 12.0), 16.0, fade(ink, a));
            ui.tip(
                star,
                if favourite {
                    "Take out of favourites"
                } else {
                    "Add to favourites"
                },
            );
        }
        if hover > 0.0 {
            let name = if hidden { "eye" } else { "eye-off" };
            let ink = if on_hide { ui.t.text } else { ui.t.muted };
            ui.c.icon(
                name,
                (hide[0] + 12.0, hide[1] + 12.0),
                16.0,
                fade(ink, hover),
            );
            ui.tip(
                hide,
                if hidden {
                    "Show again"
                } else {
                    "Hide from the list"
                },
            );
        }
        if has && !barred {
            let ink = blend(ui.t.track, ui.t.accent, t);
            ui.c.dot((x + w - 18.0, y + 18.0), 4.0, ink);
        }
        if let Some(other) = double(m).filter(|_| on) {
            let mark = [x + w - 52.0, y + 6.0, 24.0, 24.0];
            ui.c.icon("warning", (mark[0] + 12.0, mark[1] + 12.0), 16.0, ui.t.warning);
            let says = format!("“{other}” does the same. Turn this one off, or take that mod out.");
            ui.tip(mark, &says);
        }
        let ink = blend(ui.t.text, ui.t.on_accent, t);
        let name = ui.c.fit(about.name, w - 24.0, LABEL);
        ui.text(
            &name,
            (x + w / 2.0, y + h - FOOT / 2.0),
            LABEL,
            Align::Centre,
            ink,
        );
        if ui.over(foot) && has {
            ui.tip(
                foot,
                if on {
                    "Click to turn off"
                } else {
                    "Click to turn on"
                },
            );
        } else if over
            && !on_star
            && !on_hide
            && inside([x, y + 36.0, w, h - FOOT - 36.0], ui.mouse)
        {
            ui.tip([x, y, w, h - FOOT], about.text);
        }

        let touch = ui.touch(of, rect);
        if touch.menu {
            self.popup = Some(Popup::Menu {
                at: ui.mouse,
                items: card_menu(m, favourite, hidden),
            });
        }
        if touch.clicked {
            if on_star {
                self.act(ui, Act::Favourite(about.id));
                ui.mem.sound(Sound::Click);
            } else if on_hide {
                self.act(ui, Act::Hide(about.id));
                ui.mem.sound(Sound::Click);
            } else if about.id == "voice_chat" && on && !ui.over(foot) {
                // Its own menu is where everything is; the right mouse button has the page.
                ui.mem.sound(Sound::Click);
                ui.mem.requests.push(Request::Action { module: "voice_chat", key: "open" });
            } else if let Some(key) = about.toggle.filter(|_| ui.over(foot)) {
                if m.set(key, Value::Bool(!on)) {
                    ui.mem.sound(if on { Sound::Off } else { Sound::On });
                    if !on && vision_config::risky(about.id) {
                        self.toasts.say(about.name, vision_mods::WARNING);
                    }
                } else {
                    self.toasts.say(about.name, NOT_HERE);
                }
            } else {
                ui.mem.sound(Sound::Click);
                self.go(Page::Options {
                    module: about.id,
                    tab: String::new(),
                });
            }
        } else if touch.held && prefs.sort == Sort::Custom && self.carried.is_none() {
            let (dx, dy) = (ui.mouse.0 - ui.mem.held_at.0, ui.mouse.1 - ui.mem.held_at.1);
            if dx.hypot(dy) > 10.0 && !ui.released(Mouse::Left) {
                self.carried = Some(about.id);
                ui.mem.dragged = true;
            }
        }
    }

    /// What stands left of the header's filter.
    pub(crate) fn page_tools(&mut self, ui: &mut Ui, page: &Page, right: f32, mid: f32) {
        match page {
            Page::Mods => {
                let sort = PREFS.get().sort;
                let rect = [right - 170.0, mid - 16.0, 170.0, SMALL_H];
                let touch = ui.touch(id("sort"), rect);
                let lit = ui.flag(id("sort lit"), touch.over);
                ui.face(rect, SM, ui.t.control, lit);
                ui.c.icon("sort", (rect[0] + 18.0, mid), 16.0, ui.t.muted);
                ui.text(
                    sort.label(),
                    (rect[0] + 34.0, mid),
                    LABEL,
                    Align::Left,
                    ui.t.text,
                );
                if touch.clicked {
                    ui.mem.sound(Sound::Click);
                    let icons = ["dots-grid", "capitalized", "check-circle", "x-circle"];
                    let items = Sort::ALL.iter().zip(icons);
                    let items = items
                        .map(|(s, i)| Item::new(i, s.label(), Act::Sort(*s)).ticked(*s == sort));
                    self.popup = Some(Popup::Menu {
                        at: (rect[0], rect[1] + 38.0),
                        items: items.collect(),
                    });
                }
            }
            Page::Options { module, .. } => {
                let Some(m) = ui.modules.iter().find(|m| m.id() == *module).copied() else {
                    return;
                };
                if m.about().toggle.is_some()
                    && ui
                        .switch(
                            id(("header", m.id())),
                            (right - 54.0, mid - 10.5),
                            m.enabled(),
                            true,
                        )
                        .is_some()
                {
                    let id = m.id();
                    if let Some(key) = m.about().toggle
                        && !m.set(key, Value::Bool(!m.enabled()))
                    {
                        self.toasts.say(m.about().name, NOT_HERE);
                    }
                    ui.mem.restart(crate::ui::id(("card", id)));
                }
            }
            _ => {}
        }
    }

    /// The entries behind the header's three dots.
    pub(crate) fn page_menu(&self, ui: &Ui, page: &Page) -> Option<Vec<Item>> {
        Some(match page {
            Page::Options { module, .. } => {
                let m = ui.modules.iter().find(|m| m.id() == *module).copied()?;
                vec![
                    Item::new("copy", "Copy settings as a code", Act::CopyCode(m.id())),
                    Item::new("clipboard", "Paste settings", Act::PasteCode(m.id())),
                    Item::new("undo", "Reset to defaults", Act::AskReset(m.id())),
                ]
            }
            Page::Profiles => vec![
                Item::new(
                    "down",
                    "Import a profile…",
                    Act::Profile(ProfileAct::AskImport),
                ),
                Item::new("folder", "Open the profile's folder", Act::OpenFolder),
            ],
            Page::Mods => vec![
                Item::new("hud", "Edit HUD", Act::EditHud),
                Item::new("folder", "Open the settings folder", Act::OpenFolder),
            ],
            Page::Preferences => vec![Item::new(
                "undo",
                "Reset to defaults",
                Act::AskReset("vision"),
            )],
            _ => return None,
        })
    }
}

fn card_menu(m: &'static dyn Module, favourite: bool, hidden: bool) -> Vec<Item> {
    let id = m.id();
    let mut items = vec![
        Item::new("settings", "Open settings", Act::Open(id)),
        Item::new(
            if favourite { "star-filled" } else { "star" },
            if favourite {
                "Take out of favourites"
            } else {
                "Add to favourites"
            },
            Act::Favourite(id),
        ),
        Item::new(
            if hidden { "eye" } else { "eye-off" },
            if hidden { "Show again" } else { "Hide" },
            Act::Hide(id),
        ),
    ];
    if m.about().toggle.is_some() {
        let (icon, label) = if m.enabled() {
            ("x-circle", "Turn off")
        } else {
            ("check-circle", "Turn on")
        };
        items.push(Item::new(icon, label, Act::Toggle(id)));
    }
    if m.about().category == Category::Hud {
        items.push(Item::new("hud", "Open in the HUD editor", Act::EditHud));
    }
    items.push(Item::new(
        "copy",
        "Copy settings as a code",
        Act::CopyCode(id),
    ));
    items.push(Item::new("undo", "Reset to defaults", Act::AskReset(id)));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_that_is_there_twice_is_told() {
        let zoom: &dyn Module = &vision_mods::zoom::ZOOM;
        let bright: &dyn Module = &vision_mods::fullbright::FULL_BRIGHT;
        let mods = |all: &[(&str, &str)]| all.iter().map(|(id, name)| ((*id).into(), (*name).into())).collect();
        assert_eq!(double(zoom), None);
        others(mods(&[("vision_zoom", "Zoom by Vision"), ("gamma", "Gamma"), ("farmersdelight", "Farmer's Delight")]));
        assert_eq!(double(zoom).as_deref(), Some("Zoom by Vision"));
        assert_eq!(double(bright).as_deref(), Some("Gamma"));
        assert_eq!(double(&vision_mods::trails::TRAILS), None);
        others(Vec::new());
    }
}
