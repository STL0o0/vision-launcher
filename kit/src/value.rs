//! The value of an option as the settings screen and the files see it, and the plain Rust
//! types a mod keeps it in.
use crate::{Colour, Keybind};
use serde_json::{Value as Json, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A button or a note: nothing to store.
    None,
    Bool(bool),
    Number(f64),
    Text(String),
    Colour(Colour),
    Keys(Keybind),
    List(Vec<Value>),
}

impl Value {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_colour(&self) -> Option<Colour> {
        match self {
            Value::Colour(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_keys(&self) -> Option<&Keybind> {
        match self {
            Value::Keys(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(v) => Some(v),
            _ => None,
        }
    }

    /// `None` for what has nothing to store.
    pub fn to_json(&self) -> Option<Json> {
        Some(match self {
            Value::None => return None,
            Value::Bool(v) => json!(v),
            Value::Number(v) if v.fract() == 0.0 && v.abs() < 1e15 => json!(*v as i64),
            Value::Number(v) => json!(v),
            Value::Text(v) => json!(v),
            Value::Colour(v) => v.to_json(),
            Value::Keys(v) => v.to_json(),
            Value::List(v) => Json::Array(v.iter().filter_map(Value::to_json).collect()),
        })
    }

    /// Reads `json` as the same kind of value as `like`, which is the option's default.
    /// `element` is what an empty list would hold.
    pub fn from_json(json: &Json, like: &Value, element: &Value) -> Option<Value> {
        Some(match like {
            Value::None => return None,
            Value::Bool(_) => Value::Bool(json.as_bool()?),
            Value::Number(_) => {
                let n = json.as_f64()?;
                Value::Number(n)
            }
            // A choice was once kept by its place in the list; the field resolves the number.
            Value::Text(_) => match json {
                Json::Number(n) => Value::Number(n.as_f64()?),
                _ => Value::Text(json.as_str()?.into()),
            },
            Value::Colour(_) => Value::Colour(Colour::from_json(json)?),
            Value::Keys(_) => Value::Keys(Keybind::from_json(json)?),
            // An entry that holds several values: each as the one in its place.
            Value::List(like) if *element == Value::None => Value::List(
                json.as_array()
                    .filter(|list| list.len() == like.len())?
                    .iter()
                    .zip(like)
                    .map(|(j, like)| Value::from_json(j, like, &Value::None))
                    .collect::<Option<_>>()?,
            ),
            Value::List(_) => Value::List(
                json.as_array()?
                    .iter()
                    .map(|j| Value::from_json(j, element, &Value::None))
                    .collect::<Option<_>>()?,
            ),
        })
    }
}

/// A Rust type an option can be kept in.
pub trait Field: Sized {
    fn to_value(&self) -> Value;
    fn from_value(value: &Value) -> Option<Self>;
    /// What one entry of a list of these looks like (`Value::None` when it is no list).
    fn element() -> Value {
        Value::None
    }
}

impl Field for () {
    fn to_value(&self) -> Value {
        Value::None
    }
    fn from_value(_: &Value) -> Option<Self> {
        None
    }
}
impl Field for bool {
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
    fn from_value(value: &Value) -> Option<Self> {
        value.as_bool()
    }
}
impl Field for String {
    fn to_value(&self) -> Value {
        Value::Text(self.clone())
    }
    fn from_value(value: &Value) -> Option<Self> {
        value.as_text().map(Into::into)
    }
}
impl Field for Colour {
    fn to_value(&self) -> Value {
        Value::Colour(*self)
    }
    fn from_value(value: &Value) -> Option<Self> {
        value.as_colour()
    }
}
impl Field for Keybind {
    fn to_value(&self) -> Value {
        Value::Keys(self.clone())
    }
    fn from_value(value: &Value) -> Option<Self> {
        value.as_keys().cloned()
    }
}

macro_rules! numbers {
    ($($t:ty: $read:expr),*) => {$(
        impl Field for $t {
            fn to_value(&self) -> Value {
                Value::Number(f64::from(*self))
            }
            fn from_value(value: &Value) -> Option<Self> {
                let read: fn(f64) -> $t = $read;
                value.as_number().filter(|n| n.is_finite()).map(read)
            }
        }
    )*};
}
numbers!(
    i32: |n| n.round() as i32,
    u32: |n| n.round() as u32,
    u8: |n| n.round() as u8,
    f64: |n| n
);

impl Field for f32 {
    /// The number as it is written (0.1), not the nearest double to it (0.100000001).
    fn to_value(&self) -> Value {
        Value::Number(self.to_string().parse().unwrap_or(f64::from(*self)))
    }
    fn from_value(value: &Value) -> Option<Self> {
        value
            .as_number()
            .filter(|n| n.is_finite())
            .map(|n| n as f32)
    }
}

impl<T: Field + Default> Field for Vec<T> {
    fn to_value(&self) -> Value {
        Value::List(self.iter().map(Field::to_value).collect())
    }
    fn from_value(value: &Value) -> Option<Self> {
        value.as_list()?.iter().map(T::from_value).collect()
    }
    fn element() -> Value {
        T::default().to_value()
    }
}
impl<T: Field + Default + Copy, const N: usize> Field for [T; N] {
    fn to_value(&self) -> Value {
        Value::List(self.iter().map(Field::to_value).collect())
    }
    fn from_value(value: &Value) -> Option<Self> {
        let list = value.as_list().filter(|l| l.len() == N)?;
        let mut out = [T::default(); N];
        for (slot, v) in out.iter_mut().zip(list) {
            *slot = T::from_value(v)?;
        }
        Some(out)
    }
    fn element() -> Value {
        T::default().to_value()
    }
}

impl Field for (String, String) {
    fn to_value(&self) -> Value {
        Value::List(vec![self.0.to_value(), self.1.to_value()])
    }
    fn from_value(value: &Value) -> Option<Self> {
        let [a, b] = value.as_list()? else {
            return None;
        };
        Some((String::from_value(a)?, String::from_value(b)?))
    }
}

/// An option picked from a fixed list, kept in a file by its name.
///
/// ```
/// vision_config::choice! {
///     /// Where it sits.
///     pub enum Side { Left "left" "Left", Right "right" "Right" }
/// }
/// assert_eq!(Side::default(), Side::Left);
/// ```
#[macro_export]
macro_rules! choice {
    ($(#[$meta:meta])* $vis:vis enum $name:ident {
        $first:ident $first_id:literal $first_label:literal
        $(, $item:ident $id:literal $label:literal)* $(,)?
    }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        $vis enum $name { #[default] $first $(, $item)* }

        #[allow(dead_code)]
        impl $name {
            pub const ALL: &'static [$name] = &[$name::$first $(, $name::$item)*];
            /// The file name and the label of each, in order.
            pub const CHOICES: &'static [(&'static str, &'static str)] =
                &[($first_id, $first_label) $(, ($id, $label))*];
            pub fn id(self) -> &'static str { Self::CHOICES[self as usize].0 }
            pub fn label(self) -> &'static str { Self::CHOICES[self as usize].1 }
        }
        impl $crate::Field for $name {
            fn to_value(&self) -> $crate::Value { $crate::Value::Text(self.id().into()) }
            fn from_value(value: &$crate::Value) -> Option<Self> {
                match value {
                    $crate::Value::Number(n) if *n >= 0.0 => Self::ALL.get(*n as usize).copied(),
                    _ => {
                        let name = value.as_text()?;
                        Self::ALL.iter().copied().find(|v| v.id().eq_ignore_ascii_case(name))
                    }
                }
            }
        }
    };
}
