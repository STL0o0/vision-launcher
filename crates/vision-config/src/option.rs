//! What an option is called, how it is shown and which values it takes.
use crate::Value;

/// How the settings screen shows an option.
#[derive(Clone, Debug)]
pub enum Kind {
    Switch,
    Checkbox,
    /// Runs something of the mod's; the text on it.
    Button(&'static str),
    /// A note between the options.
    Info(Level),
    Colour {
        alpha: bool,
    },
    Text {
        placeholder: &'static str,
        multiline: bool,
        /// Hidden while shown, and left out of share codes and exported profiles.
        secret: bool,
    },
    Slider(Range),
    Number(Range),
    Keys,
    Dropdown(Choices),
    Radio(Choices),
    /// Any number of the choices.
    Multi(Choices),
    /// The choices in an order the player drags them into; with `checks` each can be left out.
    Order {
        choices: Choices,
        checks: bool,
    },
    /// A start and an end on one slider.
    RangeSlider(Range),
    RangeNumber(Range),
    File {
        folder: bool,
        types: &'static [&'static str],
    },
    TextList,
    /// Two texts in each row; what the empty boxes show.
    Pairs([&'static str; 2]),
    /// Rows of several controls each, no more than so many; the player sorts and copies them.
    Rows(&'static [Cell], usize),
    NumberList(Range),
    SliderList(Range),
    ColourList {
        alpha: bool,
    },
    FileList {
        types: &'static [&'static str],
    },
    ItemList,
    EffectList,
    /// Shown by the mod's own editor, which this names; it may keep other options too.
    Drawing(&'static str),
}

impl Kind {
    /// Whether it is the list of every sound, which grows with the game's.
    pub fn is_sounds(&self) -> bool {
        matches!(self, Kind::Drawing("sounds"))
    }
}

/// One control in a row of [`Kind::Rows`].
#[derive(Clone, Copy, Debug)]
pub enum Cell {
    Switch,
    /// With what the empty box shows.
    Text(&'static str),
    Pick(Choices),
    Keys,
}

/// The file name and the label of each choice.
pub type Choices = &'static [(&'static str, &'static str)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    /// 0 for a smooth slider.
    pub step: f64,
    pub unit: &'static str,
    /// Writes a value instead of the number and unit.
    pub format: Option<fn(f64) -> String>,
}

impl Range {
    pub fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            step: 0.0,
            unit: "",
            format: None,
        }
    }

    pub fn clamp(&self, v: f64) -> f64 {
        v.max(self.min).min(self.max)
    }

    /// `v` on the nearest step, held within the range.
    pub fn snap(&self, v: f64) -> f64 {
        let v = self.clamp(v);
        if self.step > 0.0 {
            // Rounded again so that a step of 0.1 shows 0.3, not 0.30000000000000004.
            let on = self.min + ((v - self.min) / self.step).round() * self.step;
            self.clamp((on * 1e6).round() / 1e6)
        } else {
            v
        }
    }

    pub fn label(&self, v: f64) -> String {
        if let Some(format) = self.format {
            return format(v);
        }
        let mut text = format!("{v:.2}");
        if text.contains('.') {
            text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
        }
        if text == "-0" {
            text = "0".into();
        }
        text + self.unit
    }
}

/// What another option must hold for this one to be used.
#[derive(Clone, Debug, PartialEq)]
pub struct When {
    pub key: &'static str,
    pub any_of: Vec<Value>,
    /// Left out of the page rather than greyed.
    pub hide: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Yes,
    Greyed,
    Hidden,
}

/// One option of a mod.
#[derive(Clone, Debug)]
pub struct Opt {
    /// Its name in the file; filled in by `settings!`.
    pub key: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// The tab it is on, and the heading it is under.
    pub category: &'static str,
    pub group: &'static str,
    /// The fold it sits in, under its group.
    pub fold: Option<&'static str>,
    pub kind: Kind,
    pub when: Vec<When>,
    /// Greyed while every one of these switches is on.
    pub taken_by: &'static [&'static str],
    /// Kept in the file but never shown.
    pub internal: bool,
    /// Names it had in older files.
    pub was: &'static [&'static str],
    /// More words search finds it by.
    pub keywords: &'static [&'static str],
    /// A switch that sits on its fold's header, and whether that fold starts open.
    pub heads: Option<bool>,
}

impl Opt {
    pub fn new(title: &'static str, kind: Kind) -> Self {
        Self {
            key: "",
            title,
            about: "",
            category: "General",
            group: "",
            fold: None,
            kind,
            when: Vec::new(),
            taken_by: &[],
            internal: false,
            was: &[],
            keywords: &[],
            heads: None,
        }
    }
    pub fn switch(title: &'static str) -> Self {
        Self::new(title, Kind::Switch)
    }
    pub fn checkbox(title: &'static str) -> Self {
        Self::new(title, Kind::Checkbox)
    }
    pub fn button(title: &'static str, text: &'static str) -> Self {
        Self::new(title, Kind::Button(text))
    }
    pub fn info(level: Level, text: &'static str) -> Self {
        Self::new(text, Kind::Info(level))
    }
    pub fn colour(title: &'static str) -> Self {
        Self::new(title, Kind::Colour { alpha: true })
    }
    /// A colour without an opacity.
    pub fn solid(title: &'static str) -> Self {
        Self::new(title, Kind::Colour { alpha: false })
    }
    pub fn text(title: &'static str) -> Self {
        Self::new(
            title,
            Kind::Text {
                placeholder: "",
                multiline: false,
                secret: false,
            },
        )
    }
    pub fn slider(title: &'static str, min: f64, max: f64) -> Self {
        Self::new(title, Kind::Slider(Range::new(min, max)))
    }
    pub fn number(title: &'static str, min: f64, max: f64) -> Self {
        Self::new(title, Kind::Number(Range::new(min, max)))
    }
    pub fn range(title: &'static str, min: f64, max: f64) -> Self {
        Self::new(title, Kind::RangeSlider(Range::new(min, max)))
    }
    pub fn keys(title: &'static str) -> Self {
        Self::new(title, Kind::Keys)
    }
    pub fn dropdown(title: &'static str, choices: Choices) -> Self {
        Self::new(title, Kind::Dropdown(choices))
    }
    pub fn radio(title: &'static str, choices: Choices) -> Self {
        Self::new(title, Kind::Radio(choices))
    }
    pub fn multi(title: &'static str, choices: Choices) -> Self {
        Self::new(title, Kind::Multi(choices))
    }
    pub fn drawing(title: &'static str, editor: &'static str) -> Self {
        Self::new(title, Kind::Drawing(editor))
    }
    pub fn texts(title: &'static str) -> Self {
        Self::new(title, Kind::TextList)
    }
    pub fn pairs(title: &'static str, hints: [&'static str; 2]) -> Self {
        Self::new(title, Kind::Pairs(hints))
    }
    pub fn rows(title: &'static str, cells: &'static [Cell], most: usize) -> Self {
        Self::new(title, Kind::Rows(cells, most))
    }

    pub fn about(mut self, text: &'static str) -> Self {
        self.about = text;
        self
    }
    /// Its tab and heading.
    pub fn at(mut self, category: &'static str, group: &'static str) -> Self {
        (self.category, self.group) = (category, group);
        self
    }
    pub fn fold(mut self, name: &'static str) -> Self {
        self.fold = Some(name);
        self
    }
    /// Puts the switch on its fold's header, which starts `open` or shut.
    pub fn heads(mut self, open: bool) -> Self {
        self.heads = Some(open);
        self
    }
    pub fn internal(mut self) -> Self {
        self.internal = true;
        self
    }
    pub fn was(mut self, names: &'static [&'static str]) -> Self {
        self.was = names;
        self
    }
    pub fn keywords(mut self, words: &'static [&'static str]) -> Self {
        self.keywords = words;
        self
    }
    /// Greyed while the switch `key` is off.
    pub fn needs(self, key: &'static str) -> Self {
        self.when(key, vec![Value::Bool(true)], false)
    }
    /// Left out while the switch `key` is off.
    pub fn only_with(self, key: &'static str) -> Self {
        self.when(key, vec![Value::Bool(true)], true)
    }
    /// Left out while the switch `key` is on.
    pub fn only_without(self, key: &'static str) -> Self {
        self.when(key, vec![Value::Bool(false)], true)
    }
    /// Left out unless the choice `key` is one of `ids`.
    pub fn only_if(self, key: &'static str, ids: &[&str]) -> Self {
        let any_of = ids.iter().map(|id| Value::Text((*id).into())).collect();
        self.when(key, any_of, true)
    }
    /// Greyed while every one of the switches `keys` is on.
    pub fn taken_by(mut self, keys: &'static [&'static str]) -> Self {
        self.taken_by = keys;
        self
    }
    fn when(mut self, key: &'static str, any_of: Vec<Value>, hide: bool) -> Self {
        self.when.push(When { key, any_of, hide });
        self
    }
    pub fn step(mut self, step: f64) -> Self {
        if let Some(range) = self.range_mut() {
            range.step = step;
        }
        self
    }
    pub fn unit(mut self, unit: &'static str) -> Self {
        if let Some(range) = self.range_mut() {
            range.unit = unit;
        }
        self
    }
    pub fn format(mut self, format: fn(f64) -> String) -> Self {
        if let Some(range) = self.range_mut() {
            range.format = Some(format);
        }
        self
    }
    pub fn placeholder(mut self, text: &'static str) -> Self {
        if let Kind::Text { placeholder, .. } = &mut self.kind {
            *placeholder = text;
        }
        self
    }
    pub fn multiline(mut self) -> Self {
        if let Kind::Text { multiline, .. } = &mut self.kind {
            *multiline = true;
        }
        self
    }
    pub fn secret(mut self) -> Self {
        if let Kind::Text { secret, .. } = &mut self.kind {
            *secret = true;
        }
        self
    }

    fn range_mut(&mut self) -> Option<&mut Range> {
        match &mut self.kind {
            Kind::Slider(r)
            | Kind::Number(r)
            | Kind::RangeSlider(r)
            | Kind::RangeNumber(r)
            | Kind::NumberList(r)
            | Kind::SliderList(r) => Some(r),
            _ => None,
        }
    }
    pub fn range_of(&self) -> Option<Range> {
        self.clone().range_mut().copied()
    }
    /// Whether it leaves the game with a share code or an exported profile.
    pub fn is_secret(&self) -> bool {
        matches!(self.kind, Kind::Text { secret: true, .. })
    }

    /// `value` made one this option takes, or `None` when it is of the wrong kind.
    pub fn accept(&self, value: Value) -> Option<Value> {
        let known = |choices: Choices, v: &Value| match v {
            Value::Number(n) => *n >= 0.0 && (*n as usize) < choices.len(),
            _ => v
                .as_text()
                .is_some_and(|id| choices.iter().any(|c| c.0.eq_ignore_ascii_case(id))),
        };
        match &self.kind {
            Kind::Button(_) | Kind::Info(_) => None,
            Kind::Slider(r) | Kind::Number(r) => {
                let n = value.as_number().filter(|n| !n.is_nan())?;
                Some(Value::Number(r.clamp(n)))
            }
            Kind::RangeSlider(r) | Kind::RangeNumber(r) => {
                let [a, b] = value.as_list()? else {
                    return None;
                };
                let (a, b) = (r.clamp(a.as_number()?), r.clamp(b.as_number()?));
                Some(Value::List(vec![
                    Value::Number(a.min(b)),
                    Value::Number(a.max(b)),
                ]))
            }
            Kind::NumberList(r) | Kind::SliderList(r) => value
                .as_list()?
                .iter()
                .map(|v| v.as_number().map(|n| Value::Number(r.clamp(n))))
                .collect::<Option<_>>()
                .map(Value::List),
            Kind::Dropdown(choices) | Kind::Radio(choices) => {
                known(choices, &value).then_some(value)
            }
            // A choice this version doesn't know is dropped, not the whole list.
            Kind::Multi(choices) | Kind::Order { choices, .. } => {
                let list = value.as_list()?;
                Some(Value::List(
                    list.iter().filter(|v| known(choices, v)).cloned().collect(),
                ))
            }
            Kind::Rows(cells, most) => {
                let fits = |(cell, v): (&Cell, &Value)| match cell {
                    Cell::Switch => v.as_bool().is_some(),
                    Cell::Text(_) => v.as_text().is_some(),
                    Cell::Pick(choices) => known(choices, v),
                    Cell::Keys => v.as_keys().is_some(),
                };
                let row = |v: &&Value| {
                    v.as_list()
                        .is_some_and(|l| l.len() == cells.len() && cells.iter().zip(l).all(fits))
                };
                let list = value.as_list()?;
                Some(Value::List(
                    list.iter().filter(row).take(*most).cloned().collect(),
                ))
            }
            Kind::Colour { alpha: false } => {
                let mut c = value.as_colour()?;
                c.argb |= 0xFF00_0000;
                c.end |= 0xFF00_0000;
                Some(Value::Colour(c))
            }
            _ => Some(value),
        }
    }
}
