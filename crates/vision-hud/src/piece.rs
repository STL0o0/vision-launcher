//! A widget the player has put on the screen.
use crate::{Place, kind::Kind, kind::Values, vanilla::Which};
use serde_json::{Map, Value as Json, json};
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use vision_config::{
    About, Category, Colour, Document, Keybind, Module, Opt, Value, option::Kind as Shape,
};

/// Everything about it that is kept in the file.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub values: Values,
    pub place: Place,
    pub hidden: bool,
    /// Can't be moved in the editor.
    pub locked: bool,
    /// Higher ones are drawn over lower ones.
    pub order: i32,
    /// Widgets of one group are moved together.
    pub group: Option<u32>,
}

/// Lives as long as the game: the settings screen holds on to it. A removed one is only
/// taken off the [`Layer`](crate::Layer).
#[derive(Debug)]
pub struct Piece {
    pub id: u32,
    pub kind: &'static Kind,
    state: RwLock<Arc<State>>,
    version: AtomicU64,
    /// A part of the game's HUD the player changed nothing about.
    plain: AtomicBool,
}

/// What an entry of a list option looks like.
fn element(opt: &Opt) -> Value {
    match opt.kind {
        Shape::TextList
        | Shape::ItemList
        | Shape::EffectList
        | Shape::FileList { .. }
        | Shape::Multi(_)
        | Shape::Order { .. } => Value::Text(String::new()),
        Shape::NumberList(_)
        | Shape::SliderList(_)
        | Shape::RangeSlider(_)
        | Shape::RangeNumber(_) => Value::Number(0.0),
        Shape::ColourList { .. } => Value::Colour(Colour::new(!0)),
        _ => Value::None,
    }
}

impl Piece {
    pub(crate) fn new(id: u32, kind: &'static Kind) -> &'static Self {
        let mut values = kind.start().clone();
        // The player's own style, but for what is this kind's alone.
        let style = crate::look::STYLE.get();
        let styled = if kind.native.is_some() {
            &[][..]
        } else {
            <crate::look::Style as vision_config::Settings>::options()
        };
        for opt in styled {
            use vision_config::Settings;
            let started = crate::look::Style::default().value(opt.key);
            if values.get(opt.key) == started.as_ref()
                && let Some(value) = style.value(opt.key)
            {
                values.insert(opt.key, value);
            }
        }
        // ponytail: never freed, a few kilobytes for each widget ever added in one session.
        Box::leak(Box::new(Self {
            id,
            kind,
            state: RwLock::new(Arc::new(State {
                values,
                place: if kind.native.is_some() {
                    Place::HOME
                } else {
                    Place::default()
                },
                hidden: false,
                locked: false,
                order: 0,
                group: None,
            })),
            version: AtomicU64::new(0),
            plain: AtomicBool::new(true),
        }))
    }

    /// Whether it is a part of the game's HUD that is as the game has it.
    pub fn is_plain(&self) -> bool {
        self.plain.load(Ordering::Relaxed)
    }

    /// Which part of the game's HUD it is.
    pub fn which(&self) -> Option<Which> {
        self.kind.native.as_ref()?;
        crate::vanilla::find(self.kind.id)
    }

    /// Makes a part of the game's HUD what the game has.
    pub fn go_home(&self) {
        self.change(|state| {
            *state = State {
                values: self.kind.start().clone(),
                place: Place::HOME,
                hidden: false,
                locked: false,
                order: 0,
                group: None,
            };
        });
    }

    pub fn state(&self) -> Arc<State> {
        self.state.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn change(&self, change: impl FnOnce(&mut State)) {
        let mut slot = self.state.write().unwrap_or_else(|e| e.into_inner());
        let mut next = State::clone(&slot);
        change(&mut next);
        if next != **slot {
            let plain = next.place.home && !next.hidden && next.values == *self.kind.start();
            self.plain.store(plain, Ordering::Relaxed);
            *slot = Arc::new(next);
            drop(slot);
            self.version.fetch_add(1, Ordering::Release);
            crate::LAYER.mark_unsaved();
        }
    }

    pub(crate) fn save(&self) -> Json {
        let state = self.state();
        let mut set = Map::new();
        for opt in self.kind.options() {
            let value = &state.values[opt.key];
            if Some(value) != self.kind.start().get(opt.key)
                && let Some(json) = value.to_json()
            {
                set.insert(opt.key.into(), json);
            }
        }
        let mut out = json!({
            "kind": self.kind.id,
            "id": self.id,
            "place": state.place.to_json(),
            "order": state.order,
        });
        for (key, on) in [("hidden", state.hidden), ("locked", state.locked)] {
            if on {
                out[key] = true.into();
            }
        }
        if let Some(group) = state.group {
            out["group"] = group.into();
        }
        out["set"] = Json::Object(set);
        out
    }

    /// Takes everything from `json`. False when some of it could not be read.
    pub(crate) fn read(&self, json: &Json) -> bool {
        let mut fine = true;
        let mut values = self.kind.start().clone();
        let set = json.get("set").and_then(Json::as_object);
        for (key, json) in set.into_iter().flatten() {
            // An option this version doesn't have is not a mistake.
            let Some(opt) = self.option(key) else {
                continue;
            };
            let like = &values[opt.key];
            let read = Value::from_json(json, like, &element(opt)).and_then(|v| opt.accept(v));
            match read {
                Some(value) => drop(values.insert(opt.key, value)),
                None => fine = false,
            }
        }
        let place = json.get("place").and_then(Place::from_json);
        fine &= place.is_some();
        let on = |key: &str| json.get(key).and_then(Json::as_bool) == Some(true);
        let whole = |key: &str| json.get(key).and_then(Json::as_i64);
        let next = State {
            values,
            place: place.unwrap_or_default(),
            hidden: on("hidden"),
            locked: on("locked"),
            order: whole("order").unwrap_or(0).clamp(-100_000, 100_000) as i32,
            group: whole("group").and_then(|g| u32::try_from(g).ok()),
        };
        self.change(|state| *state = next);
        fine
    }
}

impl Module for Piece {
    fn about(&self) -> About {
        About {
            id: self.kind.id,
            name: self.kind.name,
            text: self.kind.about,
            category: Category::Hud,
            toggle: None,
            icon: Some(self.kind.icon),
        }
    }
    fn options(&self) -> &'static [Opt] {
        self.kind.options()
    }
    fn value(&self, key: &str) -> Option<Value> {
        self.state().values.get(key).cloned()
    }
    fn default_value(&self, key: &str) -> Option<Value> {
        self.kind.start().get(key).cloned()
    }
    fn element(&self, key: &str) -> Value {
        self.option(key).map_or(Value::None, element)
    }
    fn set(&self, key: &str, value: Value) -> bool {
        let Some((opt, value)) = self.option(key).and_then(|o| Some((o, o.accept(value)?))) else {
            return false;
        };
        self.change(|state| {
            state.values.insert(opt.key, value);
        });
        true
    }
    fn reset_all(&self) {
        self.change(|state| state.values = self.kind.start().clone());
    }
    fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }
}

/// Its file is the layer's; this is only what a share code of its settings has.
impl Document for Piece {
    fn id(&self) -> &'static str {
        self.kind.id
    }
    fn to_json(&self) -> Map<String, Json> {
        match self.save() {
            Json::Object(mut map) => match map.remove("set") {
                Some(Json::Object(set)) => set,
                _ => Map::new(),
            },
            _ => Map::new(),
        }
    }
    fn load(&self, file: &Map<String, Json>) -> Vec<&'static str> {
        let mut json = self.save();
        json["set"] = Json::Object(file.clone());
        if self.read(&json) {
            Vec::new()
        } else {
            vec![self.kind.name]
        }
    }
    fn take_unsaved(&self) -> bool {
        false
    }
    fn mark_unsaved(&self) {
        crate::LAYER.mark_unsaved();
    }
}

impl Piece {
    pub fn key(&self) -> Keybind {
        let state = self.state();
        state
            .values
            .get("key")
            .and_then(Value::as_keys)
            .cloned()
            .unwrap_or_default()
    }
}
