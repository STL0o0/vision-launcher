//! A mod's settings on its page in Options > Mods.
use crate::{Colour, Keybind, Kind, Module, Opt, Value, option::Choices};
use mod_api::{
    ClientHost, ClientModifiers, KeyRegistration, Registrar, SettingSpec, SettingValue,
};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicBool, Ordering},
};

/// The longest a text may be.
const TEXT: usize = 256;

/// The settings `module` describes, as Horizon shows and keeps them. The switch that turns the
/// mod on is left out: that is what the switch in the mod list does.
pub struct Page {
    module: &'static dyn Module,
    changed: AtomicBool,
}

impl Page {
    pub const fn new(module: &'static dyn Module) -> Self {
        Self {
            module,
            changed: AtomicBool::new(true),
        }
    }

    fn options(&self) -> impl Iterator<Item = &'static Opt> {
        let toggle = self.module.about().toggle;
        self.module
            .options()
            .iter()
            .filter(move |o| !o.internal && Some(o.key) != toggle)
    }

    /// From `Hooks::register`.
    pub fn register(&self, registrar: &mut dyn Registrar) {
        let mut shown = HashSet::new();
        for option in self.options() {
            let Some(default) = self.module.default_value(option.key) else {
                continue;
            };
            if let (Kind::Keys, Value::Keys(keys)) = (&option.kind, &default) {
                registrar.register_key_mapping(
                    KeyRegistration::new(
                        option.key,
                        keys.keys
                            .first()
                            .map_or("key.keyboard.unknown", String::as_str),
                    )
                    .label(option.title)
                    .modifiers(modifiers(keys)),
                );
                continue;
            }
            for mut spec in specs(option, &default) {
                if !option.about.is_empty() {
                    spec = spec.tooltip(option.about);
                }
                let key = spec.key.clone();
                if registrar.register_setting(spec).is_err() {
                    continue;
                }
                let heading = if option.group.is_empty() {
                    option.category
                } else {
                    option.group
                };
                if heading != "General" {
                    let _ = registrar.categorize_setting(&key, heading);
                }
                if let Some((when, value)) = self.condition(option)
                    && shown.contains(when)
                {
                    let _ = registrar.show_setting_when_choice(&key, when, value);
                }
            }
            shown.insert(option.key);
        }
    }

    /// The one thing `option` waits for, when Horizon's page can say it.
    fn condition(&self, option: &Opt) -> Option<(&'static str, SettingValue)> {
        let toggle = self.module.about().toggle;
        let mut when = option.when.iter().filter(|w| Some(w.key) != toggle);
        let when = when.next().filter(|w| w.any_of.len() == 1)?;
        Some((
            when.key,
            match &when.any_of[0] {
                Value::Bool(on) => SettingValue::Toggle(*on),
                Value::Text(id) => {
                    let of = self.module.option(when.key)?;
                    let (Kind::Dropdown(choices) | Kind::Radio(choices)) = &of.kind else {
                        return None;
                    };
                    SettingValue::Choice(place(choices, id)?)
                }
                _ => return None,
            },
        ))
    }

    /// From `Hooks::setting_changed`.
    pub fn changed(&self) {
        self.changed.store(true, Ordering::Relaxed);
    }

    /// Once a frame, before the settings are read: takes over what the player changed.
    pub fn sync(&self, host: &dyn ClientHost) {
        if !self.changed.swap(false, Ordering::Relaxed) {
            return;
        }
        if let Some(toggle) = self.module.about().toggle {
            self.module.set(toggle, Value::Bool(true));
        }
        for option in self.options() {
            if let Some(value) = self
                .module
                .default_value(option.key)
                .and_then(|default| read(host, option, &default))
            {
                self.module.set(option.key, value);
            }
        }
    }
}

fn modifiers(keys: &Keybind) -> ClientModifiers {
    use crate::keybind::{ALT, CTRL, SHIFT};
    // GLFW's bits: shift 1, control 2, alt 4.
    let bits = [(SHIFT, 1), (CTRL, 2), (ALT, 4)]
        .into_iter()
        .filter(|(bit, _)| keys.modifiers & bit != 0)
        .fold(0, |out, (_, glfw)| out | glfw);
    ClientModifiers::new(bits)
}

fn place(choices: Choices, id: &str) -> Option<usize> {
    choices.iter().position(|c| c.0.eq_ignore_ascii_case(id))
}

fn step(range: &crate::option::Range) -> f64 {
    if range.step > 0.0 {
        range.step
    } else {
        // A smooth slider: a hundred stops, on round numbers.
        let rough = (range.max - range.min) / 100.0;
        let ten = 10f64.powf(rough.log10().floor());
        [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .map(|by| by * ten)
            .find(|s| *s >= rough * 0.999)
            .unwrap_or(rough)
    }
}

/// What `option` is on Horizon's page: one setting, or several for what it has no control for.
fn specs(option: &Opt, default: &Value) -> Vec<SettingSpec> {
    let (key, title) = (option.key, option.title);
    let named = |end: &str| format!("{key}_{end}");
    let entitled = |end: &str| format!("{title}: {end}");
    match (&option.kind, default) {
        (Kind::Switch | Kind::Checkbox, Value::Bool(on)) => {
            vec![SettingSpec::toggle(key, title, *on)]
        }
        (Kind::Slider(r) | Kind::Number(r), Value::Number(n)) => {
            vec![SettingSpec::range(key, title, r.min, r.max, step(r), *n)]
        }
        (Kind::RangeSlider(r) | Kind::RangeNumber(r), Value::List(ends)) => {
            let mut out = Vec::new();
            for (n, end) in ends.iter().zip(["from", "to"]) {
                if let Some(n) = n.as_number() {
                    let (min, max) = (r.min, r.max);
                    out.push(SettingSpec::range(
                        named(end),
                        entitled(end),
                        min,
                        max,
                        step(r),
                        n,
                    ));
                }
            }
            out
        }
        (Kind::Dropdown(choices) | Kind::Radio(choices), Value::Text(id)) => {
            let labels = choices.iter().map(|c| c.1);
            vec![SettingSpec::choice(
                key,
                title,
                labels,
                place(choices, id).unwrap_or(0),
            )]
        }
        (Kind::Multi(choices), Value::List(on)) => choices
            .iter()
            .map(|(id, label)| {
                let on = on.iter().any(|v| v.as_text() == Some(id));
                SettingSpec::toggle(named(id), entitled(label), on)
            })
            .collect(),
        (Kind::Colour { alpha }, Value::Colour(c)) => {
            let mut out = vec![SettingSpec::color(key, title, c.argb & 0xFF_FFFF)];
            if *alpha {
                let percent = (f64::from(c.alpha()) / 2.55).round();
                out.push(SettingSpec::range(
                    named("opacity"),
                    entitled("opacity"),
                    0.0,
                    100.0,
                    1.0,
                    percent,
                ));
            }
            out.push(SettingSpec::toggle(
                named("rainbow"),
                entitled("rainbow"),
                c.chroma,
            ));
            out
        }
        (Kind::Text { .. }, Value::Text(text)) => {
            vec![SettingSpec::text(key, title, text.as_str(), TEXT)]
        }
        (Kind::TextList, Value::List(list)) => {
            let list = list.iter().filter_map(Value::as_text);
            vec![SettingSpec::text_list(key, title, list, TEXT)]
        }
        (Kind::Pairs(_), Value::List(list)) => {
            let list = list.iter().filter_map(|v| match v.as_list()? {
                [a, b] => Some(format!("{} = {}", a.as_text()?, b.as_text()?)),
                _ => None,
            });
            vec![SettingSpec::text_list(key, title, list, TEXT)]
        }
        // Buttons, notes and what Vision has editors of its own for.
        _ => Vec::new(),
    }
}

/// The player's value of `option`, put together from its [`specs`].
fn read(host: &dyn ClientHost, option: &Opt, default: &Value) -> Option<Value> {
    let key = option.key;
    let named = |end: &str| format!("{key}_{end}");
    Some(match &option.kind {
        Kind::Switch | Kind::Checkbox => Value::Bool(host.setting_bool(key)?),
        Kind::Slider(_) | Kind::Number(_) => Value::Number(host.setting_f64(key)?),
        Kind::RangeSlider(_) | Kind::RangeNumber(_) => Value::List(vec![
            Value::Number(host.setting_f64(&named("from"))?),
            Value::Number(host.setting_f64(&named("to"))?),
        ]),
        Kind::Dropdown(choices) | Kind::Radio(choices) => {
            Value::Text(choices.get(host.setting_choice(key)? as usize)?.0.into())
        }
        Kind::Multi(choices) => Value::List(
            choices
                .iter()
                .filter(|(id, _)| host.setting_bool(&named(id)) == Some(true))
                .map(|(id, _)| Value::Text((*id).into()))
                .collect(),
        ),
        Kind::Colour { alpha } => {
            let was = default.as_colour()?;
            let opacity = if *alpha {
                (host.setting_f64(&named("opacity"))? * 2.55).round() as u32
            } else {
                255
            };
            let rgb = host.setting_color(key)?;
            let mut colour = Colour::new(opacity << 24 | rgb);
            colour.speed = was.speed;
            colour.chroma = host.setting_bool(&named("rainbow"))?;
            if was.gradient && was.argb & 0xFF_FFFF == rgb {
                colour = colour.with_gradient(was.end);
            }
            Value::Colour(colour)
        }
        Kind::Text { .. } => Value::Text(host.setting_text(key)?),
        Kind::TextList => Value::List(
            host.setting_text_list(key)?
                .into_iter()
                .map(Value::Text)
                .collect(),
        ),
        Kind::Pairs(_) => Value::List(
            host.setting_text_list(key)?
                .iter()
                .filter_map(|line| line.split_once('='))
                .map(|(a, b)| {
                    Value::List(vec![
                        Value::Text(a.trim().into()),
                        Value::Text(b.trim().into()),
                    ])
                })
                .collect(),
        ),
        _ => return None,
    })
}
