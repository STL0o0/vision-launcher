//! What a widget is: its options, its default look and the code that says what it shows.
use crate::{Facts, canvas::Ruler, look::Look, paper::Paper, text::Line};
use std::{collections::HashMap, sync::OnceLock};
use vision_config::{Colour, Field, Keybind, Opt, Value};

/// An option of a widget and what it starts as.
pub struct Row {
    pub opt: Opt,
    pub value: Value,
}

/// What an option can start as.
pub trait Start {
    fn start(self) -> Value;
}
macro_rules! starts {
    ($($t:ty),*) => {$(impl Start for $t {
        fn start(self) -> Value { self.to_value() }
    })*};
}
starts!(bool, f32, String, Colour, Keybind, [f32; 2], Vec<String>);
impl Start for &str {
    fn start(self) -> Value {
        Value::Text(self.into())
    }
}
impl Start for &[&str] {
    fn start(self) -> Value {
        Value::List(self.iter().map(|s| s.start()).collect())
    }
}
/// A plain colour.
impl Start for u32 {
    fn start(self) -> Value {
        Value::Colour(Colour::new(self))
    }
}

/// `rows![key: option => what it starts as, ...]`
#[macro_export]
macro_rules! rows {
    ($($key:literal: $opt:expr => $value:expr),* $(,)?) => {
        vec![$($crate::kind::Row {
            opt: { let mut opt: vision_config::Opt = $opt; opt.key = $key; opt },
            value: $crate::kind::Start::start($value),
        }),*]
    };
}

pub type Values = HashMap<&'static str, Value>;

/// The options of one widget on the screen.
#[derive(Clone, Copy)]
pub struct Set<'a>(pub &'a Values);

impl<'a> Set<'a> {
    fn get(self, key: &str) -> Option<&'a Value> {
        let value = self.0.get(key);
        debug_assert!(value.is_some(), "no option {key}");
        value
    }
    pub fn on(self, key: &str) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or_default()
    }
    pub fn num(self, key: &str) -> f32 {
        let n = self.get(key).and_then(Value::as_number);
        n.unwrap_or_default() as f32
    }
    pub fn count(self, key: &str) -> usize {
        self.num(key).round().max(0.0) as usize
    }
    /// A text, or the id of a choice.
    pub fn text(self, key: &str) -> &'a str {
        self.get(key).and_then(Value::as_text).unwrap_or_default()
    }
    /// Which of `choices` is picked.
    pub fn pick(self, key: &str, choices: vision_config::option::Choices) -> usize {
        let id = self.text(key);
        choices.iter().position(|c| c.0 == id).unwrap_or(0)
    }
    pub fn is(self, key: &str, id: &str) -> bool {
        self.text(key) == id
    }
    pub fn colour(self, key: &str) -> Colour {
        let colour = self.get(key).and_then(Value::as_colour);
        colour.unwrap_or(Colour::new(0xFFFF_FFFF))
    }
    /// The colour as it is now.
    pub fn ink(self, key: &str) -> u32 {
        self.colour(key).now()
    }
    pub fn keys(self, key: &str) -> Keybind {
        let keys = self.get(key).and_then(Value::as_keys);
        keys.cloned().unwrap_or_default()
    }
    /// Both ends of a range.
    pub fn span(self, key: &str) -> (f32, f32) {
        let ends = self.get(key).and_then(<[f32; 2]>::from_value);
        let [from, to] = ends.unwrap_or_default();
        (from, to)
    }
    pub fn numbers(self, key: &str) -> Vec<f32> {
        let list = self.get(key).and_then(Value::as_list).unwrap_or_default();
        list.iter()
            .filter_map(|n| n.as_number().map(|n| n as f32))
            .collect()
    }
    pub fn list(self, key: &str) -> Vec<&'a str> {
        let list = self.get(key).and_then(Value::as_list).unwrap_or_default();
        list.iter().filter_map(Value::as_text).collect()
    }
    /// Whether `id` is among the picked ones.
    pub fn has(self, key: &str, id: &str) -> bool {
        self.list(key).contains(&id)
    }
}

/// What a widget shows this time.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// Nothing now, background and all.
    Nothing,
    /// A value, which gets the player's prefix, suffix and brackets, and a colour of its own.
    Value(String, Option<u32>),
    Lines(Vec<Line>),
    /// Lines of cells; with `true` each column is as wide as its widest.
    Cells(Vec<Vec<Line>>, bool),
    /// So wide and high, drawn by [`Widget::draw`].
    Own(f32, f32),
}

impl Content {
    pub fn value(text: impl Into<String>) -> Self {
        Self::Value(text.into(), None)
    }
}

/// Measures text in the widget's font.
pub struct Pen<'a> {
    pub ruler: Ruler<'a>,
    pub look: &'a Look,
}

impl<'a> Pen<'a> {
    /// Measures in another look.
    pub fn dressed(&self, look: &'a Look) -> Self {
        Self {
            ruler: Ruler {
                slant: look.slant(),
                ..self.ruler
            },
            look,
        }
    }
    pub fn width(&self, text: &str) -> f32 {
        self.ruler.width(&self.look.cased(text), self.look.cut())
    }
    /// How high a line of text is.
    pub fn line(&self) -> f32 {
        self.look.line()
    }
}

/// One widget on the screen: its options are [`Set`], what it remembers is its own.
pub trait Widget {
    /// Hears what happened. Called each time the HUD is drawn, shown or not.
    fn hear(&mut self, _set: Set, _facts: &Facts) {}
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content;
    /// Draws [`Content::Own`] in a box this wide and high.
    fn draw(&mut self, _set: Set, _facts: &Facts, _paper: &mut Paper, _size: (f32, f32)) {}
    /// Draws under its background, in all of its box. `radii` are the background's corners.
    fn under(&mut self, _: Set, _: &Facts, _: &mut Paper, _size: (f32, f32), _radii: [f32; 4]) {}
    /// How much of it is there, from 0 to 1, while it comes in.
    fn entered(&self) -> f32 {
        1.0
    }
    /// It was clicked at `at`, in the box [`Widget::draw`] draws in, while a menu is open.
    /// Whether that did something.
    fn press(&mut self, _: Set, _at: (f32, f32)) -> bool {
        false
    }
    /// A key went down; `pressed` says whether it was a certain one.
    fn pressed(&mut self, _: Set, _pressed: &dyn Fn(&Keybind) -> bool) {}
    /// Asks the game for something once it was drawn, a sound say.
    fn after(&mut self, _host: &mut dyn crate::Host) {}
}

/// A widget that is only worked out from the facts.
pub struct Plain(pub fn(Set, &Facts) -> Content);

impl Widget for Plain {
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        (self.0)(set, facts)
    }
}

/// The groups the widget list sorts into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Info,
    Combat,
    Player,
    Items,
    Media,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Group::Info,
        Group::Combat,
        Group::Player,
        Group::Items,
        Group::Media,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Group::Info => "Info",
            Group::Combat => "Combat",
            Group::Player => "Player",
            Group::Items => "Items",
            Group::Media => "Media",
        }
    }
}

struct Table {
    options: Vec<Opt>,
    start: Values,
}

/// A kind of widget.
pub struct Kind {
    /// Its name in the file.
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub group: Group,
    pub icon: &'static str,
    /// More words it is found by.
    pub tags: &'static [&'static str],
    /// The prefix and suffix a [`Content::Value`] starts with.
    pub affix: Option<(&'static str, &'static str)>,
    /// Brackets round it from the start.
    pub brackets: bool,
    /// Always this big unless the player makes it bigger, without padding.
    pub sized: Option<(f32, f32)>,
    /// The smallest it can be made.
    pub least: (f32, f32),
    pub background: bool,
    /// Made of tiles that each have the background and the padding.
    pub tiled: bool,
    /// It is a part of the game's own HUD, which the game draws.
    pub native: Option<crate::vanilla::Native>,
    rows: fn() -> Vec<Row>,
    make: fn() -> Box<dyn Widget>,
    table: OnceLock<Table>,
}

impl Kind {
    pub const fn new(
        (id, name, group, icon): (&'static str, &'static str, Group, &'static str),
        about: &'static str,
        rows: fn() -> Vec<Row>,
        make: fn() -> Box<dyn Widget>,
    ) -> Self {
        Self {
            id,
            name,
            about,
            group,
            icon,
            tags: &[],
            affix: None,
            brackets: false,
            sized: None,
            least: (6.0, 6.0),
            background: true,
            tiled: false,
            native: None,
            rows,
            make,
            table: OnceLock::new(),
        }
    }
    pub const fn affix(mut self, prefix: &'static str, suffix: &'static str) -> Self {
        self.affix = Some((prefix, suffix));
        self
    }
    pub const fn bracketed(mut self) -> Self {
        self.brackets = true;
        self
    }
    pub const fn tags(mut self, tags: &'static [&'static str]) -> Self {
        self.tags = tags;
        self
    }
    pub const fn sized(mut self, size: (f32, f32), least: (f32, f32)) -> Self {
        self.sized = Some(size);
        self.least = least;
        self
    }
    /// Without a background until the player wants one.
    pub const fn bare(mut self) -> Self {
        self.background = false;
        self
    }

    /// Draws the background itself, on each of its parts.
    pub const fn tiled(mut self) -> Self {
        self.tiled = true;
        self
    }

    /// A part of the game's HUD.
    pub const fn native(mut self, native: crate::vanilla::Native) -> Self {
        self.native = Some(native);
        self
    }

    fn table(&self) -> &Table {
        self.table.get_or_init(|| {
            let mut rows = (self.rows)();
            rows.extend(match &self.native {
                Some(native) => native.rows(),
                None => crate::look::rows(self),
            });
            Table {
                start: rows.iter().map(|r| (r.opt.key, r.value.clone())).collect(),
                options: rows.into_iter().map(|r| r.opt).collect(),
            }
        })
    }
    /// Its own options and then those every widget has.
    pub fn options(&'static self) -> &'static [Opt] {
        &self.table().options
    }
    pub fn start(&self) -> &Values {
        &self.table().start
    }
    pub fn widget(&self) -> Box<dyn Widget> {
        (self.make)()
    }
}

impl std::fmt::Debug for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id)
    }
}
impl PartialEq for Kind {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
