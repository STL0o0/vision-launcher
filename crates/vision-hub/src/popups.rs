//! What opens over the page: lists of choices, menus, the colour picker, questions.
use crate::{
    HEIGHT,
    canvas::{Align, BODY, LABEL, Rect, SMALL, TITLE_SMALL, inside},
    options::{Target, place_of},
    pick::{self, Picker},
    prefs::{PREFS, flip},
    shell::{Hub, Page},
    theme::{LG, SM, fade},
    ui::{Mouse, QUICK, Request, Sound, Ui, id},
    widgets::{Field, Look},
};
use vision_config::{Kind, Value, option::Cell, share};

/// What a menu entry or an answer does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open(&'static str),
    Favourite(&'static str),
    Hide(&'static str),
    Toggle(&'static str),
    AskReset(&'static str),
    ResetMod(&'static str),
    CopyCode(&'static str),
    PasteCode(&'static str),
    ResetOption(Target),
    CopyValue(Target),
    PasteValue(Target),
    Copy(String),
    EditHud,
    Sort(crate::prefs::Sort),
    Profile(ProfileAct),
    OpenFolder,
    Hud(crate::editor::Do),
    Wardrobe(crate::wardrobe::Do),
    Packs(crate::packs::Do),
}

/// What is done to a profile, by its name ("" for the default one).
#[derive(Clone, Debug, PartialEq)]
pub enum ProfileAct {
    Open(String),
    Favourite(String),
    AskName { of: String, copy: bool },
    AskNew,
    AskIcon(String),
    AskDelete(String),
    Delete(String),
    Export(String),
    AskImport,
    Controls(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub icon: &'static str,
    pub label: String,
    pub act: Act,
    pub enabled: bool,
    pub ticked: bool,
}

impl Item {
    pub fn new(icon: &'static str, label: impl Into<String>, act: Act) -> Self {
        Self {
            icon,
            label: label.into(),
            act,
            enabled: true,
            ticked: false,
        }
    }
    pub fn on(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn ticked(mut self, ticked: bool) -> Self {
        self.ticked = ticked;
        self
    }
}

/// What a typed name is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Naming {
    New,
    Copy(String),
    Rename(String),
    Import,
    /// A cape or a skin of the wardrobe's.
    Piece(vision_wardrobe::What, String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Popup {
    Choices {
        target: Target,
        anchor: Rect,
    },
    Colour {
        target: Target,
        anchor: Rect,
        picker: Picker,
    },
    Menu {
        at: (f32, f32),
        items: Vec<Item>,
    },
    Ask {
        title: String,
        text: String,
        button: &'static str,
        act: Act,
    },
    Name {
        title: &'static str,
        button: &'static str,
        text: String,
        error: Option<String>,
        of: Naming,
    },
    Icon {
        profile: String,
    },
    Search {
        text: String,
        at: usize,
    },
    /// Picks what the key does, for the keyboard map.
    Assign {
        key: String,
        text: String,
        at: usize,
    },
    Notices,
}

pub const PROFILE_ICONS: [&str; 10] = [
    "profiles",
    "star",
    "settings",
    "cog",
    "paintbrush",
    "keyboard",
    "hud",
    "combat",
    "qol",
    "cloud",
];

impl Hub {
    pub(crate) fn popups(&mut self, ui: &mut Ui) {
        // What is done in one may ask for another in its place.
        if let Some(popup) = self.popup.take() {
            match self.popup(ui, popup) {
                Some(open) => self.popup = Some(open),
                None => ui.mem.restart(id("popup in")),
            }
        }
        if let Some(confirm) = self.confirm.take() {
            match self.popup(ui, confirm) {
                Some(open) => self.confirm = Some(open),
                None => ui.mem.restart(id("popup in")),
            }
        }
    }

    /// Draws one and answers it: itself while it stays open.
    fn popup(&mut self, ui: &mut Ui, mut popup: Popup) -> Option<Popup> {
        let t = ui.ease_from(id("popup in"), 0.0, 1.0, QUICK);
        let all = [-4000.0, -4000.0, 10_000.0, 10_000.0];
        let rect = self.place(ui, &popup);
        let dim = matches!(
            popup,
            Popup::Ask { .. }
                | Popup::Name { .. }
                | Popup::Search { .. }
                | Popup::Assign { .. }
                | Popup::Icon { .. }
        );
        let away = (ui.pressed(Mouse::Left) || ui.pressed(Mouse::Right)) && !inside(rect, ui.mouse);
        let kept = ui.above(all, |ui| {
            if dim {
                ui.faded(t, |ui| {
                    let radius = if self.editor.open { 0.0 } else { LG };
                    ui.c.rect(ui.bounds, radius, 0x8C00_0000);
                });
            }
            ui.faded(t, |ui| {
                ui.sheet(rect);
                match &mut popup {
                    Popup::Choices { target, .. } => choices(ui, *target, rect),
                    Popup::Colour { target, picker, .. } => {
                        if let Some(colour) = target.get().and_then(|v| v.as_colour()) {
                            let alpha = has_alpha(target);
                            if let Some(new) =
                                pick::draw(ui, picker, (rect[0], rect[1]), colour, alpha)
                            {
                                target.set(Value::Colour(new));
                            }
                        }
                        true
                    }
                    Popup::Menu { items, .. } => self.menu(ui, items, rect),
                    Popup::Ask {
                        title,
                        text,
                        button,
                        act,
                    } => {
                        let (title, text, act) = (title.clone(), text.clone(), act.clone());
                        self.ask(ui, rect, &title, &text, button, act)
                    }
                    Popup::Name {
                        title,
                        button,
                        text,
                        error,
                        of,
                    } => self.name(ui, rect, title, button, text, error, of),
                    Popup::Icon { profile } => icons(ui, rect, profile),
                    Popup::Search { text, at } => self.search_box(ui, rect, text, at, None),
                    Popup::Assign { key, text, at } => {
                        let key = key.clone();
                        self.search_box(ui, rect, text, at, Some(&key))
                    }
                    Popup::Notices => {
                        self.toasts.list(ui, rect);
                        true
                    }
                }
            })
        });
        (kept && !away).then_some(popup)
    }

    fn place(&self, ui: &Ui, popup: &Popup) -> Rect {
        let [left, top, bw, bh] = ui.bounds;
        let (right, bottom) = (left + bw, top + bh);
        let under = |[x, y, w, h]: Rect, wide: f32, high: f32| {
            let most = (right - wide - 8.0).max(left + 8.0);
            let x = (x + w - wide).clamp(left + 8.0, most);
            let below = y + h + 6.0;
            if bottom - below > high + 8.0 {
                [x, below, wide, high]
            } else if y - high - 6.0 > top + 8.0 {
                [x, y - high - 6.0, wide, high]
            } else {
                [x, (bottom - high - 8.0).max(top + 8.0), wide, high]
            }
        };
        let middle = |w: f32, h: f32| [left + (bw - w) / 2.0, top + (bh - h) / 2.0, w, h];
        match popup {
            Popup::Choices { target, anchor } => {
                let n = choices_of(target).map_or(0, <[_]>::len) as f32;
                under(*anchor, anchor[2].max(180.0), (n * 34.0 + 12.0).min(330.0))
            }
            Popup::Colour { target, anchor, .. } => {
                let colour = target.get().and_then(|v| v.as_colour()).unwrap_or_default();
                under(
                    *anchor,
                    pick::WIDTH,
                    pick::height(has_alpha(target), colour),
                )
            }
            Popup::Menu { at, items } => {
                let widest = items
                    .iter()
                    .map(|i| ui.c.width(&i.label, BODY))
                    .fold(0.0, f32::max);
                let (w, h) = ((widest + 86.0).max(200.0), items.len() as f32 * 34.0 + 12.0);
                [at.0.min(right - w - 8.0), at.1.min(bottom - h - 8.0), w, h]
            }
            Popup::Ask { text, .. } => {
                let lines = ui.c.wrap(text, 372.0, BODY).len() as f32;
                middle(420.0, 134.0 + lines * 19.0)
            }
            Popup::Name { error, .. } => middle(420.0, if error.is_some() { 196.0 } else { 172.0 }),
            Popup::Icon { .. } => middle(300.0, 178.0),
            Popup::Search { .. } | Popup::Assign { .. } => {
                [left + (bw - 640.0) / 2.0, top + 90.0, 640.0, 470.0]
            }
            Popup::Notices => [20.0, HEIGHT - 73.0 - 380.0, 340.0, 370.0],
        }
    }

    fn menu(&mut self, ui: &mut Ui, items: &[Item], rect: Rect) -> bool {
        for (i, item) in items.iter().enumerate() {
            let row = [
                rect[0] + 6.0,
                rect[1] + 6.0 + i as f32 * 34.0,
                rect[2] - 12.0,
                34.0,
            ];
            if entry(
                ui,
                row,
                i,
                Some(item.icon),
                &item.label,
                item.ticked,
                item.enabled,
            ) {
                self.act(ui, item.act.clone());
                return false;
            }
        }
        true
    }

    fn ask(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        title: &str,
        text: &str,
        button: &str,
        act: Act,
    ) -> bool {
        let [x, y, w, h] = rect;
        ui.text(
            title,
            (x + 24.0, y + 33.0),
            TITLE_SMALL,
            Align::Left,
            ui.t.text,
        );
        for (i, line) in ui.c.wrap(text, w - 48.0, BODY).iter().enumerate() {
            let at = (x + 24.0, y + 62.0 + i as f32 * 19.0);
            ui.text(line, at, BODY, Align::Left, ui.t.muted);
        }
        let wide = ui.button_width(button, false).max(110.0);
        let yes = [x + w - 24.0 - wide, y + h - 54.0, wide, 34.0];
        let no = [yes[0] - 112.0, yes[1], 104.0, 34.0];
        let entered = ui.take_key("key.keyboard.enter", 0);
        if ui.button(id("ask yes"), yes, button, None, Look::Danger, true) || entered {
            self.act(ui, act);
            return false;
        }
        !ui.button(id("ask no"), no, "Cancel", None, Look::Plain, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn name(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        title: &str,
        button: &str,
        text: &mut String,
        error: &mut Option<String>,
        of: &Naming,
    ) -> bool {
        let [x, y, w, h] = rect;
        ui.text(
            title,
            (x + 24.0, y + 33.0),
            TITLE_SMALL,
            Align::Left,
            ui.t.text,
        );
        let field = id("name field");
        if ui.mem.edit.is_none() {
            ui.focus(field, text);
        }
        let hint = if *of == Naming::Import {
            "Path of the zip file"
        } else {
            "Name"
        };
        let look = Field {
            bad: error.is_some(),
            ..Field::default()
        };
        let (out, typed) = ui.field(
            field,
            [x + 24.0, y + 58.0, w - 48.0, 38.0],
            text,
            hint,
            look,
            true,
        );
        if out.changed {
            *text = typed;
            *error = None;
        }
        if let Some(error) = error {
            ui.text_in(error, (x + 24.0, y + 112.0), w - 48.0, SMALL, ui.t.danger);
        }
        let wide = ui.button_width(button, false).max(110.0);
        let yes = [x + w - 24.0 - wide, y + h - 54.0, wide, 34.0];
        let no = [yes[0] - 112.0, yes[1], 104.0, 34.0];
        if ui.button(id("name no"), no, "Cancel", None, Look::Plain, true) || out.left {
            ui.mem.edit = None;
            return false;
        }
        let ready = !text.trim().is_empty();
        if ui.button(id("name yes"), yes, button, None, Look::Primary, ready)
            || out.entered && ready
        {
            match self.named(ui, of, text) {
                Ok(()) => {
                    ui.mem.edit = None;
                    return false;
                }
                Err(why) => {
                    ui.mem.sound(Sound::Error);
                    *error = Some(why);
                }
            }
        }
        true
    }

    pub(crate) fn act(&mut self, ui: &mut Ui, act: Act) {
        let find = |ui: &Ui, id: &str| ui.modules.iter().find(|m| m.id() == id).copied();
        match act {
            Act::Open(module) => self.go(Page::Options {
                module,
                tab: String::new(),
            }),
            Act::Favourite(id) => PREFS.change(|p| flip(&mut p.favourites, id)),
            Act::Hide(id) => PREFS.change(|p| flip(&mut p.hidden, id)),
            Act::Toggle(id) => {
                if let Some(m) = find(ui, id)
                    && let Some(key) = m.about().toggle
                {
                    let on = m.enabled();
                    if m.set(key, Value::Bool(!on)) {
                        ui.mem.sound(if on { Sound::Off } else { Sound::On });
                    } else {
                        self.toasts.say(m.about().name, crate::mods::NOT_HERE);
                    }
                }
            }
            Act::AskReset(id) => {
                let name = find(ui, id).map_or(id, |m| m.about().name);
                self.confirm = Some(Popup::Ask {
                    title: format!("Reset {name}?"),
                    text: "Every setting of this mod goes back to its default.".into(),
                    button: "Reset",
                    act: Act::ResetMod(id),
                });
            }
            Act::ResetMod(id) => {
                if let Some(m) = find(ui, id) {
                    m.reset_all();
                }
            }
            Act::CopyCode(id) => {
                if let Some(m) = find(ui, id) {
                    let code = share::code(m);
                    ui.host.clipboard().set(&code);
                    self.toasts
                        .say("Copied", "Anyone with Vision can paste it into this mod.");
                }
            }
            Act::PasteCode(id) => {
                let code = ui.host.clipboard().get();
                let Some(m) = find(ui, id) else { return };
                match share::apply(m, code.trim()) {
                    Ok(_) => self.toasts.say("Settings pasted", m.about().name),
                    Err(why) => self.toasts.warn("Could not paste", &why.to_string()),
                }
            }
            Act::ResetOption(target) => _ = target.module.reset(target.key),
            Act::CopyValue(target) => {
                if let Some(json) = target.get().and_then(|v| v.to_json()) {
                    let text = json
                        .as_str()
                        .map_or_else(|| json.to_string(), str::to_owned);
                    ui.host.clipboard().set(&text);
                }
            }
            Act::PasteValue(target) => {
                let text = ui.host.clipboard().get();
                if !paste(target, text.trim()) {
                    self.toasts
                        .warn("Could not paste", "That is not a value for this option.");
                }
            }
            Act::Copy(text) => ui.host.clipboard().set(&text),
            Act::EditHud => ui.mem.requests.push(Request::EditHud),
            Act::Sort(sort) => PREFS.change(|p| p.sort = sort),
            Act::OpenFolder => {
                let folder = ui.store.folder();
                ui.mem.requests.push(Request::OpenFolder(folder));
            }
            Act::Profile(act) => self.profile_act(ui, act),
            Act::Hud(what) => self.edit(ui, what),
            Act::Wardrobe(what) => self.wardrobe_act(ui, what),
            Act::Packs(what) => self.packs_act(ui, what),
        }
    }
}

/// Reads `text` as the option's kind of value: JSON, or plain words for a text.
fn paste(target: Target, text: &str) -> bool {
    let Some(like) = target.get() else {
        return false;
    };
    let element = target.module.element(target.key);
    let read = |json: serde_json::Value| {
        Value::from_json(&json, &like, &element).is_some_and(|v| target.set(v))
    };
    serde_json::from_str(text).is_ok_and(read) || read(text.into())
}

fn has_alpha(target: &Target) -> bool {
    match target.module.option(target.key).map(|o| &o.kind) {
        Some(Kind::Colour { alpha } | Kind::ColourList { alpha }) => *alpha,
        _ => true,
    }
}

fn choices_of(target: &Target) -> Option<vision_config::option::Choices> {
    match target.module.option(target.key)?.kind {
        Kind::Dropdown(c) | Kind::Radio(c) | Kind::Multi(c) => Some(c),
        Kind::Rows(cells, _) => match cells.get(target.part?)? {
            Cell::Pick(c) => Some(c),
            _ => None,
        },
        _ => None,
    }
}

/// The list under a select. It closes once a single choice is made.
fn choices(ui: &mut Ui, target: Target, rect: Rect) -> bool {
    let (Some(all), Some(value)) = (choices_of(&target), target.get()) else {
        return false;
    };
    let many = value.as_list().map(<[Value]>::to_vec);
    let mut open = true;
    let area = [rect[0] + 6.0, rect[1] + 6.0, rect[2] - 12.0, rect[3] - 12.0];
    ui.scroll(id("choices"), area, |ui, top| {
        for (i, (name, label)) in all.iter().enumerate() {
            let row = [area[0], top + i as f32 * 34.0, area[2], 34.0];
            let ticked = match &many {
                Some(list) => list.iter().any(|v| place_of(all, v) == Some(i)),
                None => place_of(all, &value) == Some(i),
            };
            if !entry(ui, row, i, None, label, ticked, true) {
                continue;
            }
            ui.mem.sound(Sound::Click);
            let this = Value::Text((*name).into());
            if let Some(list) = &many {
                let mut list = list.clone();
                match list.iter().position(|v| place_of(all, v) == Some(i)) {
                    Some(at) => _ = list.remove(at),
                    None => list.push(this),
                }
                target.set(Value::List(list));
            } else {
                target.set(this);
                open = false;
            }
        }
        top + all.len() as f32 * 34.0
    });
    open
}

fn icons(ui: &mut Ui, rect: Rect, profile: &str) -> bool {
    let [x, y, _, _] = rect;
    ui.text(
        "Profile icon",
        (x + 24.0, y + 31.0),
        TITLE_SMALL,
        Align::Left,
        ui.t.text,
    );
    let mut open = true;
    for (i, icon) in PROFILE_ICONS.iter().enumerate() {
        let cell = [
            x + 24.0 + (i % 5) as f32 * 52.0,
            y + 58.0 + (i / 5) as f32 * 52.0,
            44.0,
            44.0,
        ];
        let touch = ui.touch(id(("profile icon", i)), cell);
        let on = ui.store.profile_icon(profile) == *icon;
        let lit = ui.flag(id(("profile icon lit", i)), touch.over);
        ui.face(cell, SM, if on { ui.t.accent } else { ui.t.control }, lit);
        let ink = if on { ui.t.on_accent } else { ui.t.text };
        ui.c.icon(icon, (cell[0] + 22.0, cell[1] + 22.0), 20.0, ink);
        if touch.clicked {
            _ = ui.store.set_profile_icon(profile, icon);
            ui.mem.sound(Sound::Click);
            open = false;
        }
    }
    open
}

/// One line of a menu or a list of choices; whether it was pressed.
pub fn entry(
    ui: &mut Ui,
    rect: Rect,
    i: usize,
    icon: Option<&str>,
    label: &str,
    ticked: bool,
    enabled: bool,
) -> bool {
    let of = id(("entry", i));
    let touch = if enabled {
        ui.touch(of, rect)
    } else {
        Default::default()
    };
    if touch.over {
        ui.c.rect(rect, SM, fade(ui.t.text, 0.08));
    }
    let ink = fade(ui.t.text, if enabled { 1.0 } else { 0.4 });
    let mid = rect[1] + rect[3] / 2.0;
    let mut x = rect[0] + 12.0;
    if let Some(icon) = icon {
        ui.c.icon(icon, (x + 8.0, mid), 16.0, ink);
        x += 28.0;
    }
    let ink = if ticked { ui.t.accent } else { ink };
    let room = rect[0] + rect[2] - x - 30.0;
    let label = ui.c.fit(label, room, LABEL);
    ui.text(
        &label,
        (x, mid),
        if ticked { LABEL } else { BODY },
        Align::Left,
        ink,
    );
    if ticked {
        ui.c.icon("tick", (rect[0] + rect[2] - 16.0, mid), 14.0, ink);
    }
    touch.clicked
}
