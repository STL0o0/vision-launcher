//! The settings of one mod: tabs, headings, and a row for every option.
use crate::{
    PREFS,
    canvas::{Align, BODY, HEADING, LABEL, Rect, SMALL},
    pick::Picker,
    popups::{Act, Item, Popup},
    shell::{Hub, KeysFor, heading},
    theme::{MD, SM, fade},
    ui::{Id, Mouse, Request, SLOW, Sound, Touch, Ui, id},
    widgets::{Field, Look, SMALL_H},
};
use std::fmt;
use vision_config::{
    Kind, Module, Opt, Value,
    option::{Cell, Choices, Level, Shown},
};

/// One option of one mod, or one entry of its list.
#[derive(Clone, Copy)]
pub struct Target {
    pub module: &'static dyn Module,
    pub key: &'static str,
    pub index: Option<usize>,
    /// The control in a row of several.
    pub part: Option<usize>,
}

impl PartialEq for Target {
    fn eq(&self, other: &Self) -> bool {
        self.module.id() == other.module.id()
            && (self.key, self.index, self.part) == (other.key, other.index, other.part)
    }
}
impl fmt::Debug for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}", self.module.id(), self.key)
    }
}

impl Target {
    pub fn new(module: &'static dyn Module, key: &'static str) -> Self {
        Self {
            module,
            key,
            index: None,
            part: None,
        }
    }
    pub fn at(self, index: usize) -> Self {
        Self {
            index: Some(index),
            ..self
        }
    }
    pub fn part(self, part: usize) -> Self {
        Self {
            part: Some(part),
            ..self
        }
    }
    pub fn get(&self) -> Option<Value> {
        let value = self.module.value(self.key)?;
        match self.index {
            Some(i) => {
                let entry = value.as_list()?.get(i)?;
                match self.part {
                    Some(part) => entry.as_list()?.get(part).cloned(),
                    None => Some(entry.clone()),
                }
            }
            None => Some(value),
        }
    }
    pub fn set(&self, value: Value) -> bool {
        let Some(i) = self.index else {
            return self.module.set(self.key, value);
        };
        let Some(Value::List(mut list)) = self.module.value(self.key) else {
            return false;
        };
        let Some(slot) = list.get_mut(i) else {
            return false;
        };
        match (self.part, slot) {
            (None, slot) => *slot = value,
            (Some(part), Value::List(row)) if part < row.len() => row[part] = value,
            _ => return false,
        }
        self.module.set(self.key, Value::List(list))
    }
    pub fn id(&self) -> Id {
        id((self.module.id(), self.key, self.index, self.part))
    }
}

const CONTROL: f32 = 300.0;
const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 12.0;
const LINE: f32 = 17.0;

/// The rows a list option adds under its title.
fn entries(kind: &Kind, value: Option<&Value>) -> Option<usize> {
    match kind {
        Kind::TextList
        | Kind::Pairs(_)
        | Kind::Rows(..)
        | Kind::ItemList
        | Kind::EffectList
        | Kind::NumberList(_)
        | Kind::SliderList(_)
        | Kind::ColourList { .. }
        | Kind::FileList { .. }
        | Kind::Order { .. } => Some(value.and_then(Value::as_list).map_or(0, <[Value]>::len)),
        _ => None,
    }
}

fn control_width(ui: &Ui, option: &Opt) -> f32 {
    match &option.kind {
        Kind::Switch => 42.0,
        Kind::Checkbox => 24.0,
        Kind::Button(text) => ui.button_width(text, false).max(120.0),
        Kind::Colour { .. } => 150.0,
        Kind::Number(_) => 130.0,
        Kind::RangeNumber(_) => 220.0,
        Kind::Keys => 190.0,
        Kind::Info(_) => 0.0,
        k if entries(k, None).is_some() => 0.0,
        // Wide enough that no choice's name is cut.
        Kind::Radio(choices) if choices.len() <= 5 => {
            let widest = choices.iter().map(|c| ui.c.width(c.1, SMALL));
            let each = widest.fold(0.0, f32::max) + 18.0;
            (each * choices.len() as f32 + 6.0).max(CONTROL)
        }
        _ => CONTROL,
    }
}

/// Whether a card this narrow has the control under the title and not beside it.
fn goes_under(ui: &Ui, option: &Opt, w: f32) -> bool {
    let side = control_width(ui, option);
    (w < 480.0 || side > CONTROL)
        && side > 60.0
        && ui.c.width(option.title, HEADING) + 60.0 + side > w - 2.0 * PAD_X
}

fn found(option: &Opt, words: &str) -> bool {
    let words = words.to_lowercase();
    let mut texts = vec![option.title, option.about, option.group, option.category];
    texts.extend(option.keywords);
    let all = texts.join(" ").to_lowercase();
    words.split_whitespace().all(|w| all.contains(w))
}

impl Hub {
    pub(crate) fn preferences(&mut self, ui: &mut Ui, area: Rect) {
        let tab = self.prefs_tab.clone();
        self.tabbed(ui, area, &PREFS, &tab, |o| o.category != "Theme");
    }

    pub(crate) fn options(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        module: &'static dyn Module,
        tab: &str,
    ) {
        self.tabbed(ui, area, module, tab, |_| true);
    }

    fn tabbed(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        module: &'static dyn Module,
        tab: &str,
        keep: impl Fn(&Opt) -> bool,
    ) {
        let mut tabs: Vec<&'static str> = Vec::new();
        for o in module.options() {
            if !tabs.contains(&o.category) && module.shown(o) != Shown::Hidden && keep(o) {
                tabs.push(o.category);
            }
        }
        let open = tabs.iter().position(|t| *t == tab).unwrap_or(0);
        let mut area = area;
        if tabs.len() > 1 && self.filter.is_empty() {
            let at = (area[0] + self.gutter, area[1]);
            let labels = tabs.iter().map(|t| (*t, None));
            if let Some(i) = ui.tabs(id(("tabs", module.id())), at, labels, open) {
                self.retab(tabs[i]);
            }
            area[1] += 46.0;
            area[3] -= 46.0;
        }
        let category = if self.filter.is_empty() {
            tabs.get(open).copied()
        } else {
            None
        };
        self.sheet_of(ui, area, module, category, keep);
    }

    /// The options of `category` (or every one that the filter finds) in a page that scrolls.
    pub(crate) fn sheet_of(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        module: &'static dyn Module,
        category: Option<&str>,
        keep: impl Fn(&Opt) -> bool,
    ) {
        let filter = self.filter.clone();
        let options: Vec<&'static Opt> = module
            .options()
            .iter()
            .filter(|o| module.shown(o) != Shown::Hidden && keep(o))
            .filter(|o| category.is_none_or(|c| o.category == c))
            .filter(|o| filter.is_empty() || found(o, &filter) || o.kind.is_sounds())
            .collect();
        if options.is_empty() {
            let text = if filter.is_empty() {
                "Nothing to set here.".to_owned()
            } else {
                format!("Nothing matches “{filter}”.")
            };
            ui.empty(
                area,
                if filter.is_empty() {
                    "settings"
                } else {
                    "search"
                },
                &text,
            );
            return;
        }
        let of = id(("options", module.id(), category));
        ui.scroll(of, area, |ui, top| {
            let y = self.groups(
                ui,
                [area[0], top, area[2], area[3]],
                module,
                &options,
                category.is_none(),
            );
            y + 20.0
        });
    }

    /// Draws `options` under their headings from the top of `area`; where they end.
    pub(crate) fn groups(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        module: &'static dyn Module,
        options: &[&'static Opt],
        name_tab: bool,
    ) -> f32 {
        let (x, w) = (area[0] + self.gutter, area[2] - 2.0 * self.gutter);
        if options.iter().any(|o| o.kind.is_sounds()) {
            self.sounds.find(ui, w, &self.filter);
        }
        let mut y = area[1];
        let mut at = 0;
        while at < options.len() {
            let first = options[at];
            let same = |o: &&Opt| o.group == first.group && o.category == first.category;
            let group: Vec<&'static Opt> = options[at..]
                .iter()
                .take_while(|o| same(o))
                .copied()
                .collect();
            at += group.len();
            let title = match (first.group, name_tab) {
                ("", true) => first.category.to_owned(),
                (group, true) if group != first.category => format!("{} · {group}", first.category),
                (group, _) => group.to_owned(),
            };
            if !title.is_empty() {
                y += heading(ui, &title, (x, y));
            }
            // A note stands on its own; what is between two shares a card.
            let mut rows: Vec<&'static Opt> = Vec::new();
            for option in group {
                if let Kind::Info(level) = option.kind {
                    y = self.card(ui, module, &std::mem::take(&mut rows), x, y, w);
                    y = note(ui, level, option.title, x, y, w) + 8.0;
                } else {
                    rows.push(option);
                }
            }
            y = self.card(ui, module, &rows, x, y, w) + 6.0;
        }
        y
    }

    fn card(
        &mut self,
        ui: &mut Ui,
        module: &'static dyn Module,
        rows: &[&'static Opt],
        x: f32,
        y: f32,
        w: f32,
    ) -> f32 {
        if rows.is_empty() {
            return y;
        }
        // What is drawn, folds first: a fold's header, then its rows as far as it is open.
        let mut parts: Vec<(Option<&'static str>, Vec<&'static Opt>)> = Vec::new();
        let mut heads: Vec<&'static Opt> = Vec::new();
        for row in rows {
            if row.heads.is_some() {
                heads.push(row);
                parts.push((row.fold, Vec::new()));
                continue;
            }
            match parts.last_mut() {
                Some((fold, list)) if *fold == row.fold => list.push(row),
                _ => parts.push((row.fold, vec![row])),
            }
        }
        let head_of = |fold: &Option<&str>| heads.iter().find(|o| o.fold == *fold).copied();
        let mut open = Vec::with_capacity(parts.len());
        let mut total = 0.0;
        for (fold, list) in &parts {
            let t = match fold {
                Some(name) => {
                    let of = id(("fold", module.id(), *name));
                    let starts = head_of(fold).and_then(|o| o.heads) == Some(true);
                    let on = self.unfolded.contains(&of) != starts || !self.filter.is_empty();
                    ui.ease(of, f32::from(on), SLOW)
                }
                None => 1.0,
            };
            // A page can have a hundred folds: only the open ones are measured.
            let full = if t > 0.0 {
                list.iter().map(|o| self.height(ui, module, o, w)).sum()
            } else {
                0.0
            };
            open.push((full, t));
            total += full * t + if fold.is_some() { 48.0 } else { 0.0 };
        }
        let card = [x, y, w, total + 8.0];
        ui.c.rect(card, MD, ui.t.card);
        ui.c.border(card, MD, ui.t.border);
        let mut at = y + 4.0;
        for ((fold, list), (full, t)) in parts.iter().zip(open) {
            if let Some(name) = fold {
                let row = [x, at, w, 48.0];
                if ui.seen(row) {
                    self.fold_row(ui, module, name, head_of(fold), row, t);
                }
                at += 48.0;
            }
            if t <= 0.0 {
                continue;
            }
            let area = [x, at, w, full * t];
            let draw = |hub: &mut Self, ui: &mut Ui| {
                let mut row = at;
                for option in list {
                    let h = hub.height(ui, module, option, w);
                    if ui.seen([x, row, w, h]) {
                        hub.row(ui, module, option, [x, row, w, h]);
                    }
                    row += h;
                }
            };
            if t < 1.0 {
                ui.clip(area, |ui| draw(self, ui));
            } else {
                draw(self, ui);
            }
            at += full * t;
        }
        y + card[3] + 8.0
    }

    fn fold_row(
        &mut self,
        ui: &mut Ui,
        module: &'static dyn Module,
        name: &str,
        head: Option<&'static Opt>,
        rect: Rect,
        t: f32,
    ) {
        let of = id(("fold", module.id(), name));
        // The switch on it is no part of the row.
        let mut row = rect;
        let mut after = Touch::default();
        if head.is_some() {
            row[2] -= 104.0;
            after = ui.touch(
                id((of, "after")),
                [rect[0] + rect[2] - 50.0, rect[1], 50.0, rect[3]],
            );
        }
        let touch = ui.touch(id((of, "row")), row);
        let lit = ui.flag(id((of, "lit")), touch.over || after.over);
        ui.c.rect(
            [rect[0] + 4.0, rect[1], rect[2] - 8.0, rect[3]],
            SM,
            fade(ui.t.text, 0.05 * lit),
        );
        let mid = rect[1] + 24.0;
        ui.text(
            name,
            (rect[0] + PAD_X, mid),
            HEADING,
            Align::Left,
            ui.t.text,
        );
        let icon = if t > 0.5 { "up" } else { "down" };
        ui.c.icon(icon, (rect[0] + rect[2] - 26.0, mid), 16.0, ui.t.muted);
        if let Some(head) = head {
            let target = Target::new(module, head.key);
            let enabled = module.shown(head) == Shown::Yes;
            let on = target.get().and_then(|v| v.as_bool()) == Some(true);
            let at = (rect[0] + rect[2] - 98.0, mid - 10.5);
            ui.faded(if enabled { 1.0 } else { 0.5 }, |ui| {
                if let Some(on) = ui.switch(target.id(), at, on, enabled) {
                    target.set(Value::Bool(on));
                }
            });
        }
        if touch.clicked || after.clicked {
            ui.mem.sound(Sound::Click);
            if !self.unfolded.remove(&of) {
                self.unfolded.insert(of);
            }
        }
    }

    fn height(&self, ui: &Ui, module: &dyn Module, option: &Opt, w: f32) -> f32 {
        if option.kind.is_sounds() {
            return self.sounds.height();
        }
        if let Kind::Drawing(name) = option.kind {
            return crate::drawing::height(module, name, option.key, w);
        }
        let under = goes_under(ui, option, w);
        let room = if under {
            w - 2.0 * PAD_X
        } else {
            w - 2.0 * PAD_X - control_width(ui, option) - 24.0
        };
        let lines = if option.about.is_empty() {
            0
        } else {
            ui.c.wrap(option.about, room, SMALL).len()
        };
        let text = 20.0 + lines as f32 * LINE;
        let value = module.value(option.key);
        let extra = match entries(&option.kind, value.as_ref()) {
            Some(n) => {
                let add = if matches!(option.kind, Kind::Order { .. }) {
                    0.0
                } else {
                    40.0
                };
                return text + 2.0 * PAD_Y + 6.0 + n as f32 * 40.0 + add;
            }
            None => match &option.kind {
                Kind::Switch => 21.0,
                Kind::Checkbox => 24.0,
                Kind::Text { .. } | Kind::File { .. } => 38.0,
                Kind::Radio(choices) if choices.len() > 5 => 0.0,
                _ => SMALL_H,
            },
        };
        if under {
            return text + 6.0 + extra.max(SMALL_H) + 2.0 * PAD_Y;
        }
        text.max(extra) + 2.0 * PAD_Y
    }

    fn row(&mut self, ui: &mut Ui, module: &'static dyn Module, option: &'static Opt, rect: Rect) {
        let target = Target::new(module, option.key);
        let enabled = module.shown(option) == Shown::Yes;
        if option.kind.is_sounds() {
            ui.faded(if enabled { 1.0 } else { 0.5 }, |ui| {
                self.sound_page(ui, rect, enabled);
            });
            return;
        }
        if let Kind::Drawing(name) = option.kind {
            ui.faded(if enabled { 1.0 } else { 0.5 }, |ui| {
                self.drawn(ui, target, name, rect, enabled);
            });
            return;
        }
        let [x, y, w, h] = rect;
        let list = entries(&option.kind, None).is_some();
        if ui.over(rect) && ui.pressed(Mouse::Right) {
            self.popup = Some(option_menu(target, ui.mouse));
        }
        ui.faded(if enabled { 1.0 } else { 0.5 }, |ui| {
            let under = goes_under(ui, option, w);
            let side = if under {
                0.0
            } else {
                control_width(ui, option)
            };
            let room = w - 2.0 * PAD_X - side - if under { 0.0 } else { 24.0 };
            let about = if option.about.is_empty() {
                Vec::new()
            } else {
                ui.c.wrap(option.about, room, SMALL)
            };
            let block = 20.0 + about.len() as f32 * LINE;
            let mut ty = if list || under {
                y + PAD_Y
            } else {
                y + (h - block) / 2.0
            };
            let width = ui.text_in(
                option.title,
                (x + PAD_X, ty + 9.0),
                room - 30.0,
                HEADING,
                ui.t.text,
            );
            // Back to what it was, once it isn't.
            let changed = !module.is_default(option.key) && !matches!(option.kind, Kind::Button(_));
            let t = ui.flag(id((target.id(), "changed")), changed);
            if t > 0.0 {
                ui.faded(t, |ui| {
                    let rect = [x + PAD_X + width + 8.0, ty - 1.0, 24.0, 20.0];
                    if ui.icon_button(
                        id((target.id(), "reset")),
                        rect,
                        "undo",
                        14.0,
                        "Reset",
                        enabled && changed,
                    ) {
                        module.reset(option.key);
                    }
                });
            }
            ty += 20.0;
            for line in &about {
                ui.text(line, (x + PAD_X, ty + 7.5), SMALL, Align::Left, ui.t.muted);
                ty += LINE;
            }
            let control = if under {
                let top = ty + 6.0;
                [x + PAD_X, top, w - 2.0 * PAD_X, y + h - PAD_Y - top]
            } else {
                [x + w - PAD_X - side, y, side, h]
            };
            if list {
                self.list(
                    ui,
                    target,
                    option,
                    [x + PAD_X, ty + 6.0, w - 2.0 * PAD_X, h],
                    enabled,
                );
            } else {
                self.control(ui, target, option, control, enabled);
            }
        });
    }

    /// The control of `option` against the right of `rect`, in the middle of its height.
    pub(crate) fn control(
        &mut self,
        ui: &mut Ui,
        target: Target,
        option: &'static Opt,
        rect: Rect,
        enabled: bool,
    ) {
        let [x, y, w, h] = rect;
        let of = target.id();
        let mid = y + h / 2.0;
        let line = |height: f32| [x, mid - height / 2.0, w, height];
        let Some(value) = target.get() else {
            return;
        };
        match &option.kind {
            Kind::Switch => {
                let on = value.as_bool() == Some(true);
                if let Some(on) = ui.switch(of, (x, mid - 10.5), on, enabled) {
                    target.set(Value::Bool(on));
                }
            }
            Kind::Checkbox => {
                let on = value.as_bool() == Some(true);
                if let Some(on) = ui.checkbox(of, (x, mid - 12.0), on, enabled) {
                    target.set(Value::Bool(on));
                }
            }
            Kind::Button(text) => {
                if ui.button(of, line(SMALL_H), text, None, Look::Plain, enabled) {
                    let (module, key) = (target.module.id(), target.key);
                    ui.mem.requests.push(Request::Action { module, key });
                }
            }
            Kind::Colour { .. } => self.colour_button(ui, target, line(SMALL_H), enabled),
            Kind::Text {
                placeholder,
                secret,
                ..
            } => {
                let look = Field {
                    secret: *secret,
                    ..Field::default()
                };
                self.text_field(ui, target, line(38.0), placeholder, look, enabled);
            }
            Kind::File { .. } => {
                let look = Field {
                    icon: Some("folder"),
                    ..Field::default()
                };
                self.text_field(ui, target, line(38.0), "Path of a file", look, enabled);
            }
            Kind::Slider(range) | Kind::RangeSlider(range) => {
                let values: Vec<f64> = match &value {
                    Value::List(list) => list.iter().filter_map(Value::as_number).collect(),
                    v => v.as_number().into_iter().collect(),
                };
                let words: Vec<String> = values.iter().map(|v| range.label(*v)).collect();
                let words = words.join(" – ");
                let rail = [x, mid - 12.0, w - 84.0, 24.0];
                if let Some((i, new)) = ui.slider(of, rail, &values, range, enabled) {
                    if values.len() == 1 {
                        target.set(Value::Number(new));
                    } else {
                        let mut values = values.clone();
                        values[i] = new;
                        target.set(Value::List(values.into_iter().map(Value::Number).collect()));
                    }
                }
                // The number is a field too.
                let field = [x + w - 72.0, mid - 14.0, 72.0, 28.0];
                if values.len() == 1 {
                    self.number(ui, target, field, range, values[0], enabled);
                } else {
                    ui.text(&words, (x + w, mid), SMALL, Align::Right, ui.t.muted);
                }
            }
            Kind::Number(range) => {
                let v = value.as_number().unwrap_or_default();
                self.stepper(ui, target, line(SMALL_H), range, v, enabled);
            }
            Kind::RangeNumber(range) => {
                let values: Vec<f64> = value
                    .as_list()
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Value::as_number)
                    .collect();
                for (i, v) in values.iter().take(2).enumerate() {
                    let cell = [
                        x + i as f32 * (w / 2.0 + 4.0),
                        mid - 16.0,
                        w / 2.0 - 4.0,
                        SMALL_H,
                    ];
                    self.number(ui, target.at(i), cell, range, *v, enabled);
                }
            }
            Kind::Keys => {
                let bind = value.as_keys().cloned().unwrap_or_default();
                let label = bind.label(|k| ui.host.key_name(k));
                self.key_button(
                    ui,
                    KeysFor::Option(target),
                    line(SMALL_H),
                    &label,
                    bind.is_bound(),
                    false,
                    enabled,
                );
            }
            Kind::Radio(choices) if choices.len() <= 5 => {
                let labels: Vec<&str> = choices.iter().map(|c| c.1).collect();
                let picked = place_of(choices, &value).unwrap_or(0);
                if let Some(i) = ui.segments(of, line(SMALL_H), &labels, picked, enabled) {
                    target.set(Value::Text(choices[i].0.into()));
                }
            }
            Kind::Dropdown(choices) | Kind::Radio(choices) => {
                let label = place_of(choices, &value).map_or("", |i| choices[i].1);
                self.select(ui, target, line(SMALL_H), label, enabled);
            }
            Kind::Multi(choices) => {
                let list = value.as_list().unwrap_or_default();
                let names: Vec<&str> = list
                    .iter()
                    .filter_map(|v| place_of(choices, v))
                    .map(|i| choices[i].1)
                    .collect();
                let label = if names.is_empty() {
                    "None".into()
                } else {
                    names.join(", ")
                };
                self.select(ui, target, line(SMALL_H), &label, enabled);
            }
            _ => {}
        }
    }

    /// A box that opens a list of choices.
    fn select(&mut self, ui: &mut Ui, target: Target, rect: Rect, label: &str, enabled: bool) {
        let of = target.id();
        let touch = if enabled {
            ui.touch(of, rect)
        } else {
            Touch::default()
        };
        let open = matches!(&self.popup, Some(Popup::Choices { target: t, .. }) if *t == target);
        let lit = ui.flag(id((of, "lit")), touch.over || open);
        ui.face(rect, SM, ui.t.control, lit);
        let mid = rect[1] + rect[3] / 2.0;
        let label = ui.c.fit(label, rect[2] - 44.0, BODY);
        ui.text(&label, (rect[0] + 12.0, mid), BODY, Align::Left, ui.t.text);
        let icon = if open { "up" } else { "down" };
        ui.c.icon(icon, (rect[0] + rect[2] - 18.0, mid), 14.0, ui.t.muted);
        if touch.clicked {
            ui.mem.sound(Sound::Click);
            self.popup = Some(Popup::Choices {
                target,
                anchor: rect,
            });
        }
    }

    fn text_field(
        &mut self,
        ui: &mut Ui,
        target: Target,
        rect: Rect,
        hint: &str,
        look: Field,
        enabled: bool,
    ) {
        let value = target
            .get()
            .and_then(|v| v.as_text().map(str::to_owned))
            .unwrap_or_default();
        let (out, text) = ui.field(target.id(), rect, &value, hint, look, enabled);
        if out.changed {
            target.set(Value::Text(text));
        }
    }

    /// A number typed in; what isn't one is let go of.
    fn number(
        &mut self,
        ui: &mut Ui,
        target: Target,
        rect: Rect,
        range: &vision_config::option::Range,
        v: f64,
        enabled: bool,
    ) {
        let of = id((target.id(), "number"));
        let typing = ui
            .mem
            .edit
            .as_ref()
            .filter(|e| e.id == of)
            .map(|e| e.text.clone());
        let bad = typing
            .as_ref()
            .is_some_and(|t| read_number(t, range).is_none());
        let look = Field {
            keeps: true,
            bad,
            ..Field::default()
        };
        let (out, text) = ui.field(of, rect, &range.label(v), "", look, enabled);
        if out.changed
            && let Some(new) = read_number(&text, range)
        {
            target.set(Value::Number(range.clamp(new)));
        }
    }

    fn stepper(
        &mut self,
        ui: &mut Ui,
        target: Target,
        rect: Rect,
        range: &vision_config::option::Range,
        v: f64,
        enabled: bool,
    ) {
        let [x, y, w, h] = rect;
        let of = target.id();
        self.number(ui, target, [x, y, w - 60.0, h], range, v, enabled);
        let step = if range.step > 0.0 { range.step } else { 1.0 };
        for (i, (icon, by)) in [("minus", -step), ("plus", step)].into_iter().enumerate() {
            let cell = [x + w - 56.0 + i as f32 * 28.0, y + 2.0, 28.0, h - 4.0];
            let can = enabled && range.clamp(v + by) != v;
            if ui.icon_button(id((of, icon)), cell, icon, 14.0, "", can) {
                target.set(Value::Number(range.snap(v + by)));
            }
        }
    }

    pub(crate) fn colour_button(&mut self, ui: &mut Ui, target: Target, rect: Rect, enabled: bool) {
        let Some(colour) = target.get().and_then(|v| v.as_colour()) else {
            return;
        };
        let of = target.id();
        let touch = if enabled {
            ui.touch(of, rect)
        } else {
            Touch::default()
        };
        let lit = ui.flag(id((of, "lit")), touch.over);
        ui.face(rect, SM, ui.t.control, lit);
        let swatch = [rect[0] + 6.0, rect[1] + 6.0, 34.0, rect[3] - 12.0];
        crate::pick::swatch(ui, swatch, colour);
        let words = match (colour.chroma, colour.gradient) {
            (true, _) => "Chroma".to_owned(),
            (_, true) => "Gradient".to_owned(),
            _ if colour.alpha() < 255 => format!(
                "#{:06X} {:.0}%",
                colour.argb & 0xFF_FFFF,
                f32::from(colour.alpha() as u8) / 2.55
            ),
            _ => format!("#{:06X}", colour.argb & 0xFF_FFFF),
        };
        let mid = rect[1] + rect[3] / 2.0;
        ui.text(&words, (rect[0] + 50.0, mid), BODY, Align::Left, ui.t.text);
        if touch.clicked {
            ui.mem.sound(Sound::Click);
            self.popup = Some(Popup::Colour {
                target,
                anchor: rect,
                picker: Picker::new(colour),
            });
        }
    }

    /// A bind: press it, then the keys. `clash` marks it as used twice.
    pub(crate) fn key_button(
        &mut self,
        ui: &mut Ui,
        of: KeysFor,
        rect: Rect,
        label: &str,
        bound: bool,
        clash: bool,
        enabled: bool,
    ) {
        let recording = self.listens_for(&of);
        let key = match &of {
            KeysFor::Option(t) => t.id(),
            KeysFor::Game(name) => id(("game key", name)),
        };
        let touch = if enabled {
            ui.touch(key, rect)
        } else {
            Touch::default()
        };
        let lit = ui.flag(id((key, "lit")), touch.over);
        ui.face(rect, SM, ui.t.control, lit);
        let on = ui.flag(id((key, "on")), recording);
        ui.c.outline(rect, SM, 1.5, fade(ui.t.accent, on));
        if clash {
            ui.c.border(rect, SM, ui.t.danger);
        }
        let words = if recording {
            self.recorded(ui.host)
        } else {
            label.to_owned()
        };
        let ink = if recording {
            ui.t.accent
        } else if clash {
            ui.t.danger
        } else if bound {
            ui.t.text
        } else {
            ui.t.muted
        };
        let words = ui.c.fit(&words, rect[2] - 20.0, LABEL);
        ui.text(
            &words,
            (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0),
            LABEL,
            Align::Centre,
            ink,
        );
        ui.tip(rect, "Click, then press the keys. Escape unbinds.");
        if touch.clicked {
            ui.mem.sound(Sound::Click);
            self.listen(of);
        }
    }

    /// The controls of row `i` of `list`, up to the four buttons at its end.
    #[allow(clippy::too_many_arguments)]
    fn cells(
        &mut self,
        ui: &mut Ui,
        entry: Target,
        cells: &[Cell],
        list: &[Value],
        i: usize,
        [mut x, y, w, h]: Rect,
        enabled: bool,
    ) {
        let row = list[i].as_list().unwrap_or_default();
        let on = |row: &[Value]| {
            let switch = cells.iter().position(|c| matches!(c, Cell::Switch));
            switch.and_then(|at| row.get(at)?.as_bool()) != Some(false)
        };
        let wide = |cell: &Cell| match cell {
            Cell::Switch => 42.0,
            Cell::Pick(_) => 140.0,
            Cell::Keys => 150.0,
            Cell::Text(_) => 0.0,
        };
        let texts = cells.iter().filter(|c| matches!(c, Cell::Text(_))).count();
        let fixed: f32 = cells.iter().map(|c| wide(c) + 10.0).sum();
        let rest = ((w - 120.0 - fixed) / texts.max(1) as f32).max(60.0);
        for (part, (cell, value)) in cells.iter().zip(row).enumerate() {
            let target = entry.part(part);
            let mut size = wide(cell);
            let live = if on(row) { 1.0 } else { 0.55 };
            match cell {
                Cell::Switch => {
                    let now = value.as_bool() == Some(true);
                    let at = (x, y + h / 2.0 - 10.5);
                    if let Some(now) = ui.switch(target.id(), at, now, enabled) {
                        target.set(Value::Bool(now));
                    }
                }
                Cell::Text(hint) => {
                    size = rest;
                    let rect = [x, y, size, h];
                    ui.faded(live, |ui| {
                        self.text_field(ui, target, rect, hint, Field::default(), enabled)
                    });
                }
                Cell::Pick(choices) => {
                    let label = place_of(choices, value).map_or("", |c| choices[c].1);
                    let rect = [x, y + 1.0, size, SMALL_H];
                    ui.faded(live, |ui| self.select(ui, target, rect, label, enabled));
                }
                Cell::Keys => {
                    let bind = value.as_keys().cloned().unwrap_or_default();
                    let label = bind.label(|k| ui.host.key_name(k));
                    let same = |other: &Value| {
                        let other = other.as_list().unwrap_or_default();
                        let keys = other.get(part).and_then(Value::as_keys);
                        on(other) && keys.is_some_and(|k| k.conflicts_with(&bind))
                    };
                    let clash = on(row) && list.iter().filter(|o| same(o)).count() > 1;
                    let rect = [x, y + 1.0, size, SMALL_H];
                    let of = KeysFor::Option(target);
                    ui.faded(live, |ui| {
                        self.key_button(ui, of, rect, &label, bind.is_bound(), clash, enabled)
                    });
                }
            }
            x += size + 10.0;
        }
    }

    /// The entries of a list option, each with its control and a button that takes it out.
    fn list(
        &mut self,
        ui: &mut Ui,
        target: Target,
        option: &'static Opt,
        area: Rect,
        enabled: bool,
    ) {
        let Some(Value::List(list)) = target.get() else {
            return;
        };
        let [x, mut y, w, _] = area;
        let of = target.id();
        let mut change: Option<Vec<Value>> = None;
        for i in 0..list.len() {
            let entry = target.at(i);
            let row = [x, y, w - 72.0, 34.0];
            match &option.kind {
                Kind::ColourList { .. } => {
                    self.colour_button(ui, entry, [x, y + 1.0, 150.0, SMALL_H], enabled)
                }
                Kind::NumberList(range) => {
                    let v = list[i].as_number().unwrap_or_default();
                    self.stepper(ui, entry, [x, y + 1.0, 180.0, SMALL_H], range, v, enabled);
                }
                Kind::SliderList(range) => {
                    let v = list[i].as_number().unwrap_or_default();
                    let rail = [x, y + 5.0, w - 160.0, 24.0];
                    if let Some((_, new)) = ui.slider(entry.id(), rail, &[v], range, enabled) {
                        entry.set(Value::Number(new));
                    }
                    let at = (x + w - 84.0, y + 17.0);
                    ui.text(&range.label(v), at, SMALL, Align::Right, ui.t.muted);
                }
                Kind::Order { choices, .. } => {
                    ui.c.rect(row, SM, ui.t.control);
                    ui.c.icon("dots-grid", (x + 16.0, y + 17.0), 14.0, ui.t.muted);
                    let label = place_of(choices, &list[i]).map_or("", |c| choices[c].1);
                    ui.text(label, (x + 34.0, y + 17.0), BODY, Align::Left, ui.t.text);
                }
                Kind::Pairs(hints) => {
                    let mut pair = list[i].as_list().unwrap_or_default().to_vec();
                    let half = (row[2] - 34.0) / 2.0;
                    let mut typed = false;
                    for (side, hint) in hints.iter().enumerate() {
                        let cell = [x + side as f32 * (half + 34.0), y, half, row[3]];
                        let now = pair.get(side).and_then(Value::as_text).unwrap_or_default();
                        let now = now.to_owned();
                        let of = id((entry.id(), side));
                        let (out, text) = ui.field(of, cell, &now, hint, Field::default(), enabled);
                        if out.changed && side < pair.len() {
                            pair[side] = Value::Text(text);
                            typed = true;
                        }
                    }
                    ui.c.icon("right-arrow", (x + half + 17.0, y + 17.0), 14.0, ui.t.muted);
                    if typed {
                        entry.set(Value::List(pair));
                    }
                }
                Kind::Rows(cells, _) => {
                    self.cells(ui, entry, cells, &list, i, [x, y, w, 34.0], enabled)
                }
                kind => {
                    let hint = match kind {
                        Kind::ItemList => "minecraft:diamond",
                        Kind::EffectList => "minecraft:speed",
                        _ => "",
                    };
                    self.text_field(ui, entry, row, hint, Field::default(), enabled);
                }
            }
            let slot = |ui: &mut Ui, n: f32, icon: &str, tip: &str, on: bool| {
                let cell = [x + w - 30.0 * n, y + 3.0, 28.0, 28.0];
                ui.icon_button(id((of, i, icon)), cell, icon, 14.0, tip, on && enabled)
            };
            let sorts = match option.kind {
                Kind::Order { .. } => Some(1.0),
                Kind::Rows(..) => Some(3.0),
                _ => None,
            };
            if let Some(at) = sorts {
                for (n, icon, to) in [
                    (at + 1.0, "up", i.checked_sub(1)),
                    (at, "down", Some(i + 1)),
                ] {
                    let to = to.filter(|t| *t < list.len());
                    if slot(ui, n, icon, "", to.is_some())
                        && let Some(to) = to
                    {
                        let mut new = list.clone();
                        new.swap(i, to);
                        change = Some(new);
                    }
                }
            }
            if let Kind::Rows(_, most) = option.kind
                && slot(ui, 2.0, "copy", "Make another like it", list.len() < most)
            {
                let mut new = list.clone();
                new.insert(i + 1, list[i].clone());
                change = Some(new);
            }
            if !matches!(option.kind, Kind::Order { .. }) && slot(ui, 1.0, "trash", "Remove", true)
            {
                let mut new = list.clone();
                new.remove(i);
                change = Some(new);
            }
            y += 40.0;
        }
        let mut room = true;
        if let Kind::Rows(_, most) = option.kind {
            room = list.len() < most;
            let words = format!("{} of {most}", list.len());
            ui.text(
                &words,
                (x + 114.0, y + 17.0),
                SMALL,
                Align::Left,
                ui.t.muted,
            );
        }
        if !matches!(option.kind, Kind::Order { .. })
            && ui.button(
                id((of, "add")),
                [x, y + 1.0, 100.0, SMALL_H],
                "Add",
                Some("plus"),
                Look::Plain,
                enabled && room,
            )
        {
            let mut new = list.clone();
            new.push(match &option.kind {
                Kind::NumberList(r) | Kind::SliderList(r) => Value::Number(r.clamp(0.0)),
                Kind::ColourList { .. } => Value::Colour(vision_config::Colour::WHITE),
                _ => target.module.element(target.key),
            });
            change = Some(new);
        }
        if let Some(new) = change {
            // A field open in an entry that moved would write into another.
            ui.mem.leave_edit();
            target.set(Value::List(new));
        }
    }
}

/// `text` as a number, without the unit it may still have.
pub fn read_number(text: &str, range: &vision_config::option::Range) -> Option<f64> {
    let text = text.trim();
    // A value written as 80% of 0..1 is typed the same way.
    let percent = text.ends_with('%') && range.unit != "%";
    let bare = text
        .trim_end_matches(range.unit.trim())
        .trim_end_matches('%')
        .trim();
    let v: f64 = bare.replace(',', ".").parse().ok()?;
    let v = if percent || range.format.is_some_and(|f| f(range.max).ends_with('%')) {
        v / 100.0
    } else {
        v
    };
    v.is_finite().then_some(v)
}

pub fn place_of(choices: Choices, value: &Value) -> Option<usize> {
    match value {
        Value::Number(n) => Some(*n as usize).filter(|i| *i < choices.len()),
        v => {
            let name = v.as_text()?;
            choices.iter().position(|c| c.0.eq_ignore_ascii_case(name))
        }
    }
}

/// A note between options, in the colour of what it says.
fn note(ui: &mut Ui, level: Level, text: &str, x: f32, y: f32, w: f32) -> f32 {
    let (icon, ink) = match level {
        Level::Info => ("info", ui.t.info),
        Level::Success => ("check-circle", ui.t.success),
        Level::Warning => ("warning", ui.t.warning),
        Level::Error => ("alert-circle", ui.t.danger),
    };
    let lines = ui.c.wrap(text, w - 60.0, BODY);
    let h = lines.len() as f32 * 19.0 + 21.0;
    ui.c.rect([x, y, w, h], SM, fade(ink, 0.14));
    ui.c.border([x, y, w, h], SM, fade(ink, 0.4));
    ui.c.icon(icon, (x + 22.0, y + 20.0), 18.0, ink);
    for (i, line) in lines.iter().enumerate() {
        ui.text(
            line,
            (x + 42.0, y + 20.0 + i as f32 * 19.0),
            BODY,
            Align::Left,
            ui.t.text,
        );
    }
    y + h
}

fn option_menu(target: Target, at: (f32, f32)) -> Popup {
    let changed = !target.module.is_default(target.key);
    let place = format!("{}.{}", target.module.id(), target.key);
    Popup::Menu {
        at,
        items: vec![
            Item::new("undo", "Reset to default", Act::ResetOption(target)).on(changed),
            Item::new("copy", "Copy value", Act::CopyValue(target)),
            Item::new("clipboard", "Paste value", Act::PasteValue(target)),
            Item::new("text", "Copy its name", Act::Copy(place)),
        ],
    }
}
