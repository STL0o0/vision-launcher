//! A mod's settings as one plain struct, and the same settings seen option by option.
use crate::{Opt, Value, option::Shown};
use serde_json::{Map, Value as Json};
use std::sync::{
    Arc, OnceLock, RwLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

/// The kinds of mod the mod list sorts into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Combat,
    Hud,
    Render,
    World,
    Chat,
    Server,
    Performance,
    Utility,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Category::Combat,
        Category::Hud,
        Category::Render,
        Category::World,
        Category::Chat,
        Category::Server,
        Category::Performance,
        Category::Utility,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Category::Combat => "Combat",
            Category::Hud => "HUD",
            Category::Render => "Visuals",
            Category::World => "World",
            Category::Chat => "Chat",
            Category::Server => "Servers",
            Category::Performance => "Performance",
            Category::Utility => "Utility",
        }
    }
}

/// What the mod list says about a mod.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct About {
    /// Its file's name.
    pub id: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    pub category: Category,
    /// The switch that turns the whole mod on, shown on its card.
    pub toggle: Option<&'static str>,
    /// The icon on its card; its category's when none.
    pub icon: Option<&'static str>,
}

impl About {
    /// What a part of another mod's settings says of itself: nothing.
    pub const PART: About = About {
        id: "",
        name: "",
        text: "",
        category: Category::Utility,
        toggle: None,
        icon: None,
    };
}

/// Implemented by [`settings!`](crate::settings) and [`joined!`](crate::joined).
pub trait Settings: Clone + Default + PartialEq + Send + Sync + 'static {
    const ABOUT: About;
    fn options() -> &'static [Opt];
    fn value(&self, key: &str) -> Option<Value>;
    /// False when the option isn't there or doesn't take the value.
    fn assign(&mut self, key: &str, value: &Value) -> bool;
    fn element(key: &str) -> Value;
}

/// The settings in use. The game takes a copy with [`Live::get`] once a frame or tick; the
/// settings screen changes them through [`Module`].
pub struct Live<S> {
    now: OnceLock<RwLock<Arc<S>>>,
    version: AtomicU64,
    unsaved: AtomicBool,
    /// Entries of the file this version doesn't know, written back as they were.
    unknown: RwLock<Option<Map<String, Json>>>,
}

impl<S: Settings> Default for Live<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Settings> Live<S> {
    pub const fn new() -> Self {
        Self {
            now: OnceLock::new(),
            version: AtomicU64::new(0),
            unsaved: AtomicBool::new(false),
            unknown: RwLock::new(None),
        }
    }

    fn cell(&self) -> &RwLock<Arc<S>> {
        self.now.get_or_init(Default::default)
    }

    /// The settings as they count now: switched off where a server refuses the mod.
    pub fn get(&self) -> Arc<S> {
        let kept = self.kept();
        let Some(toggle) = S::ABOUT.toggle.filter(|_| crate::refused(S::ABOUT.id)) else {
            return kept;
        };
        let mut off = S::clone(&kept);
        off.assign(toggle, &Value::Bool(false));
        Arc::new(off)
    }

    /// What the player chose, whatever a server refuses.
    pub fn kept(&self) -> Arc<S> {
        self.cell()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Goes up with every change, for what is worked out from the settings.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire) + crate::refused::turn()
    }

    /// Changes them from the mod's own code; saved like a change on the screen.
    pub fn change(&self, change: impl FnOnce(&mut S)) {
        let mut slot = self.cell().write().unwrap_or_else(|e| e.into_inner());
        let mut next = S::clone(&slot);
        change(&mut next);
        if next != **slot {
            *slot = Arc::new(next);
            drop(slot);
            self.version.fetch_add(1, Ordering::Release);
            self.unsaved.store(true, Ordering::Release);
        }
    }
}

/// Something kept in a file of its own in every profile.
pub trait Document: Send + Sync {
    /// The file's name, without `.json`.
    fn id(&self) -> &'static str;
    fn to_json(&self) -> Map<String, Json>;
    /// Replaces everything with the file's; what the file doesn't have goes back to its
    /// default. Returns the names of what could not be read.
    fn load(&self, file: &Map<String, Json>) -> Vec<&'static str>;
    /// Whether there is something to save, clearing it.
    fn take_unsaved(&self) -> bool;
    fn mark_unsaved(&self);
    /// The entries left out of exported profiles.
    fn secrets(&self) -> Vec<&'static str> {
        Vec::new()
    }
}

/// A mod's settings without their type: what the screen, search and codes use.
pub trait Module: Document {
    fn about(&self) -> About;
    fn options(&self) -> &'static [Opt];
    fn value(&self, key: &str) -> Option<Value>;
    fn default_value(&self, key: &str) -> Option<Value>;
    /// What an entry of the list `key` looks like.
    fn element(&self, key: &str) -> Value;
    /// Sets an option; the value is held to what it takes. False when it can't be.
    fn set(&self, key: &str, value: Value) -> bool;
    fn reset_all(&self);
    fn version(&self) -> u64;

    fn option(&self, key: &str) -> Option<&'static Opt> {
        self.options().iter().find(|o| o.key == key)
    }
    fn is_default(&self, key: &str) -> bool {
        self.value(key) == self.default_value(key)
    }
    fn reset(&self, key: &str) -> bool {
        self.default_value(key).is_some_and(|v| self.set(key, v))
    }
    /// Whether the mod is on (always, when it has no switch).
    fn enabled(&self) -> bool {
        match self.about().toggle {
            Some(key) => self.value(key).and_then(|v| v.as_bool()) == Some(true),
            None => true,
        }
    }
    /// How the page shows `option` with the settings as they are.
    fn shown(&self, option: &Opt) -> Shown {
        if option.internal {
            return Shown::Hidden;
        }
        if self.about().toggle == Some(option.key) && crate::refused(self.id()) {
            return Shown::Greyed;
        }
        let on = |key: &&str| self.value(key).and_then(|v| v.as_bool()) == Some(true);
        let taken = !option.taken_by.is_empty() && option.taken_by.iter().all(on);
        let mut shown = if taken { Shown::Greyed } else { Shown::Yes };
        for when in &option.when {
            let met = self.value(when.key).is_some_and(|v| match v.as_list() {
                // One of what is picked.
                Some(list) => list.iter().any(|v| when.any_of.contains(v)),
                None => when.any_of.contains(&v),
            });
            if met {
                continue;
            }
            if when.hide {
                return Shown::Hidden;
            }
            shown = Shown::Greyed;
        }
        shown
    }
}

impl<S: Settings> Module for Live<S> {
    fn about(&self) -> About {
        S::ABOUT
    }
    fn options(&self) -> &'static [Opt] {
        S::options()
    }
    fn value(&self, key: &str) -> Option<Value> {
        self.get().value(key)
    }
    fn default_value(&self, key: &str) -> Option<Value> {
        S::default().value(key)
    }
    fn element(&self, key: &str) -> Value {
        S::element(key)
    }
    fn set(&self, key: &str, value: Value) -> bool {
        let Some(value) = self.option(key).and_then(|o| o.accept(value)) else {
            return false;
        };
        if S::ABOUT.toggle == Some(key) && crate::refused(S::ABOUT.id) && value != Value::Bool(false) {
            return false;
        }
        let mut ok = false;
        self.change(|s| ok = s.assign(key, &value));
        ok
    }
    fn reset_all(&self) {
        self.change(|s| *s = S::default());
    }
    fn version(&self) -> u64 {
        self.version()
    }
}

impl<S: Settings> Document for Live<S> {
    fn id(&self) -> &'static str {
        S::ABOUT.id
    }
    fn secrets(&self) -> Vec<&'static str> {
        S::options()
            .iter()
            .filter(|o| o.is_secret())
            .map(|o| o.key)
            .collect()
    }
    fn take_unsaved(&self) -> bool {
        self.unsaved.swap(false, Ordering::AcqRel)
    }
    fn mark_unsaved(&self) {
        self.unsaved.store(true, Ordering::Release);
    }
    fn to_json(&self) -> Map<String, Json> {
        let now = self.kept();
        let unknown = self.unknown.read().unwrap_or_else(|e| e.into_inner());
        let mut out = unknown.clone().unwrap_or_default();
        for option in S::options() {
            if let Some(json) = now.value(option.key).and_then(|v| v.to_json()) {
                out.insert(option.key.into(), json);
            }
        }
        out
    }
    fn load(&self, file: &Map<String, Json>) -> Vec<&'static str> {
        let mut next = S::default();
        let mut left = file.clone();
        let mut bad = Vec::new();
        for option in S::options() {
            let mut json = left.remove(option.key);
            for old in option.was {
                let old = left.remove(*old);
                json = json.or(old);
            }
            let (Some(json), Some(like)) = (json, next.value(option.key)) else {
                continue;
            };
            if like == Value::None {
                continue;
            }
            let read = Value::from_json(&json, &like, &S::element(option.key))
                .and_then(|v| option.accept(v))
                .is_some_and(|v| next.assign(option.key, &v));
            if !read {
                bad.push(option.title);
            }
        }
        *self.unknown.write().unwrap_or_else(|e| e.into_inner()) =
            (!left.is_empty()).then_some(left);
        let mut slot = self.cell().write().unwrap_or_else(|e| e.into_inner());
        if next != **slot {
            *slot = Arc::new(next);
            self.version.fetch_add(1, Ordering::Release);
        }
        bad
    }
}

/// Describes a mod's settings: the struct the game reads and the options the player sees.
///
/// ```
/// use vision_config::{Category, Opt, settings};
/// settings! {
///     /// The example's settings.
///     pub struct Example in EXAMPLE = ("example", "Example", "What it does.", Category::Utility, "on") {
///         on: bool = false => Opt::switch("Enabled"),
///         size: f32 = 1.0 => Opt::slider("Size", 0.5, 2.0).step(0.25).needs("on"),
///     }
/// }
/// assert_eq!(EXAMPLE.get().size, 1.0);
/// ```
///
/// Without `in …` it is a part of a mod's settings, for [`joined!`](crate::joined).
#[macro_export]
macro_rules! settings {
    ($(#[$meta:meta])* $vis:vis struct $name:ident in $live:ident = ($($about:tt)*) { $($body:tt)* }) => {
        $vis static $live: $crate::Live<$name> = $crate::Live::new();
        $crate::settings!(@write ($crate::about!($($about)*)) $(#[$meta])* $vis struct $name { $($body)* });
    };
    (@write ($about:expr) $(#[$meta:meta])* $vis:vis struct $name:ident {
        $($(#[$fmeta:meta])* $field:ident: $ty:ty = $default:expr => $opt:expr),* $(,)?
    }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        $vis struct $name { $($(#[$fmeta])* pub $field: $ty),* }

        impl Default for $name {
            fn default() -> Self { Self { $($field: $default),* } }
        }

        impl $crate::Settings for $name {
            const ABOUT: $crate::About = $about;
            fn options() -> &'static [$crate::Opt] {
                static OPTIONS: std::sync::OnceLock<Vec<$crate::Opt>> = std::sync::OnceLock::new();
                OPTIONS.get_or_init(|| vec![$({
                    let mut opt: $crate::Opt = $opt;
                    opt.key = stringify!($field);
                    opt
                }),*])
            }
            fn value(&self, key: &str) -> Option<$crate::Value> {
                match key {
                    $(stringify!($field) => Some($crate::Field::to_value(&self.$field)),)*
                    _ => None,
                }
            }
            fn assign(&mut self, key: &str, value: &$crate::Value) -> bool {
                match key {
                    $(stringify!($field) => match <$ty as $crate::Field>::from_value(value) {
                        Some(v) => { self.$field = v; true }
                        None => false,
                    },)*
                    _ => false,
                }
            }
            fn element(key: &str) -> $crate::Value {
                match key {
                    $(stringify!($field) => <$ty as $crate::Field>::element(),)*
                    _ => $crate::Value::None,
                }
            }
        }
    };
    ($(#[$meta:meta])* $vis:vis struct $name:ident { $($body:tt)* }) => {
        $crate::settings!(@write ($crate::About::PART) $(#[$meta])* $vis struct $name { $($body)* });
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! about {
    ($id:literal, $title:literal, $text:literal, $category:expr $(, $toggle:literal)? $(, icon = $icon:literal)?) => {
        $crate::About {
            id: $id,
            name: $title,
            text: $text,
            category: $category,
            toggle: {
                #[allow(unused_mut, unused_assignments)]
                let mut toggle: Option<&'static str> = None;
                $(toggle = Some($toggle);)?
                toggle
            },
            icon: {
                #[allow(unused_mut, unused_assignments)]
                let mut icon: Option<&'static str> = None;
                $(icon = Some($icon);)?
                icon
            },
        }
    };
}

/// The settings of a mod that uses the same part more than once: a struct of parts, whose
/// options have the part's prefix before their name. The last function changes a part's
/// option for its place here, or leaves it out with `None`.
///
/// ```
/// use vision_config::{Category, Module, Opt, joined, settings};
/// settings! { pub struct Side { size: f32 = 1.0 => Opt::slider("Size", 0.5, 2.0) } }
/// joined! {
///     pub struct Both in BOTH = ("both", "Both", "Two sides.", Category::Utility) {
///         left: Side = Side::default() => "left_", |o| Some(o.at("Left", ""));
///         right: Side = Side { size: 2.0 } => "right_", |o| Some(o.at("Right", ""));
///     }
/// }
/// assert_eq!(BOTH.get().right.size, 2.0);
/// assert_eq!(BOTH.options()[1].key, "right_size");
/// ```
#[macro_export]
macro_rules! joined {
    ($(#[$meta:meta])* $vis:vis struct $name:ident in $live:ident = ($($about:tt)*) {
        $($(#[$fmeta:meta])* $field:ident: $ty:ty = $default:expr => $prefix:literal, $change:expr;)*
    }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        $vis struct $name { $($(#[$fmeta])* pub $field: $ty),* }

        impl Default for $name {
            fn default() -> Self { Self { $($field: $default),* } }
        }
        $vis static $live: $crate::Live<$name> = $crate::Live::new();

        impl $crate::Settings for $name {
            const ABOUT: $crate::About = $crate::about!($($about)*);
            fn options() -> &'static [$crate::Opt] {
                static OPTIONS: std::sync::OnceLock<Vec<$crate::Opt>> = std::sync::OnceLock::new();
                OPTIONS.get_or_init(|| {
                    let mut all = Vec::new();
                    $($crate::module::join::<$ty>(&mut all, $prefix, $change);)*
                    all
                })
            }
            fn value(&self, key: &str) -> Option<$crate::Value> {
                $(if let Some(v) = key.strip_prefix($prefix).and_then(|k| $crate::Settings::value(&self.$field, k)) {
                    return Some(v);
                })*
                None
            }
            fn assign(&mut self, key: &str, value: &$crate::Value) -> bool {
                $(if let Some(k) = key.strip_prefix($prefix) && $crate::Settings::value(&self.$field, k).is_some() {
                    return $crate::Settings::assign(&mut self.$field, k, value);
                })*
                false
            }
            fn element(key: &str) -> $crate::Value {
                $(if let Some(k) = key.strip_prefix($prefix) && $crate::Settings::value(&<$ty>::default(), k).is_some() {
                    return <$ty as $crate::Settings>::element(k);
                })*
                $crate::Value::None
            }
        }
    };
}

#[doc(hidden)]
pub fn join<S: Settings>(all: &mut Vec<Opt>, prefix: &str, change: impl Fn(Opt) -> Option<Opt>) {
    let name = |key: &'static str| -> &'static str {
        if prefix.is_empty() {
            key
        } else {
            // Once for each option of the mod, however long the game runs.
            format!("{prefix}{key}").leak()
        }
    };
    all.extend(S::options().iter().filter_map(|option| {
        let mut option = option.clone();
        option.key = name(option.key);
        for when in &mut option.when {
            when.key = name(when.key);
        }
        change(option)
    }));
}
