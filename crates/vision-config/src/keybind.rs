//! A key option: any number of keys held together, with modifiers.
use serde_json::{Value as Json, json};

pub const CTRL: u8 = 1;
pub const SHIFT: u8 = 2;
pub const ALT: u8 = 4;
pub const META: u8 = 8;

const MODIFIERS: [(u8, &str); 4] = [
    (CTRL, "ctrl"),
    (SHIFT, "shift"),
    (ALT, "alt"),
    (META, "meta"),
];

/// Keys by Minecraft's names (`key.keyboard.g`, `key.mouse.4`), so a file reads the same on
/// every system.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keybind {
    pub keys: Vec<String>,
    pub modifiers: u8,
}

/// A key or button going down, with what was held already.
pub struct Press<'a> {
    pub key: &'a str,
    pub modifiers: u8,
    pub held: &'a dyn Fn(&str) -> bool,
}

impl Press<'_> {
    /// Whether this press completes `bind`.
    pub fn completes(&self, bind: &Keybind) -> bool {
        bind.pressed_by(self.key, self.modifiers, self.held)
    }
}

impl Keybind {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn key(name: &str) -> Self {
        Self {
            keys: vec![name.into()],
            modifiers: 0,
        }
    }

    pub fn is_bound(&self) -> bool {
        !self.keys.is_empty()
    }

    /// Whether every key and modifier is held. `held` answers for a key's name.
    pub fn is_down(&self, modifiers: u8, held: impl Fn(&str) -> bool) -> bool {
        self.is_bound()
            && modifiers & self.modifiers == self.modifiers
            && self.keys.iter().all(|k| held(k))
    }

    /// Whether pressing `key` completes the bind, with the rest of it already held.
    pub fn pressed_by(&self, key: &str, modifiers: u8, held: impl Fn(&str) -> bool) -> bool {
        self.keys.iter().any(|k| k == key) && self.is_down(modifiers, |k| k == key || held(k))
    }

    /// Two binds on the same keys, whatever order they were pressed in.
    pub fn conflicts_with(&self, other: &Self) -> bool {
        self.is_bound()
            && other.is_bound()
            && self.modifiers == other.modifiers
            && self.keys.iter().all(|k| other.keys.contains(k))
            && other.keys.iter().all(|k| self.keys.contains(k))
    }

    /// `Shift + G`; `key_name` names a key in the player's language.
    pub fn label(&self, key_name: impl Fn(&str) -> String) -> String {
        if !self.is_bound() {
            return "None".into();
        }
        let meta = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Win"
        };
        let mut parts: Vec<String> = [(CTRL, "Ctrl"), (SHIFT, "Shift"), (ALT, "Alt"), (META, meta)]
            .into_iter()
            .filter(|(bit, _)| self.modifiers & bit != 0)
            .map(|(_, name)| name.into())
            .collect();
        for key in &self.keys {
            let name = key_name(key);
            if !parts.contains(&name) {
                parts.push(name);
            }
        }
        parts.join(" + ")
    }

    pub fn to_json(&self) -> Json {
        let mods: Vec<&str> = MODIFIERS
            .into_iter()
            .filter(|(bit, _)| self.modifiers & bit != 0)
            .map(|(_, name)| name)
            .collect();
        json!({ "keys": self.keys, "modifiers": mods })
    }

    pub fn from_json(v: &Json) -> Option<Self> {
        match v {
            Json::String(key) if key.is_empty() || key == "key.keyboard.unknown" => {
                Some(Self::none())
            }
            Json::String(key) => Some(Self::key(key)),
            Json::Object(map) => {
                let names = |key: &str| -> Option<Vec<&str>> {
                    match map.get(key) {
                        None => Some(Vec::new()),
                        Some(list) => list.as_array()?.iter().map(Json::as_str).collect(),
                    }
                };
                let modifiers = names("modifiers")?.into_iter().fold(0, |out, name| {
                    out | MODIFIERS.iter().find(|m| m.1 == name).map_or(0, |m| m.0)
                });
                Some(Self {
                    keys: names("keys")?.into_iter().map(String::from).collect(),
                    modifiers,
                })
            }
            _ => None,
        }
    }
}
