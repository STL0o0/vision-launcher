//! Messages and commands on keys.
//!
//! AutoText - Sends a saved chat message or command when you press a key. Copyright (C) 2026
//! Polyfrost, AGPL-3.0-or-later; ported to Rust for Vision.
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};
use vision_config::{
    Category, Field, Keybind, Opt, Value, choice,
    keybind::{ALT, CTRL, META, Press, SHIFT},
    option::Cell,
    settings,
};

/// The most messages there can be.
pub const MOST: usize = 100;
/// The most letters chat takes.
const LONGEST: usize = 256;

choice! {
    /// What a press does with the text.
    pub enum Way { Send "send" "Send now", Write "prefill" "Write in chat" }
}

/// One text and its key.
#[derive(Clone, Debug, PartialEq)]
pub struct Macro {
    pub on: bool,
    pub text: String,
    pub way: Way,
    pub keys: Keybind,
}

impl Default for Macro {
    fn default() -> Self {
        Self {
            on: true,
            text: String::new(),
            way: Way::Send,
            keys: Keybind::none(),
        }
    }
}

impl Field for Macro {
    fn to_value(&self) -> Value {
        Value::List(vec![
            self.on.to_value(),
            self.text.to_value(),
            self.way.to_value(),
            self.keys.to_value(),
        ])
    }
    fn from_value(value: &Value) -> Option<Self> {
        let [on, text, way, keys] = value.as_list()? else {
            return None;
        };
        Some(Self {
            on: bool::from_value(on)?,
            text: String::from_value(text)?,
            way: Way::from_value(way)?,
            keys: Keybind::from_value(keys)?,
        })
    }
}

static CELLS: [Cell; 4] = [
    Cell::Switch,
    Cell::Text("Message or /command"),
    Cell::Pick(Way::CHOICES),
    Cell::Keys,
];

settings! {
    /// The player's texts.
    pub struct AutoText in AUTO_TEXT = ("auto_text", "Auto Text",
        "Sends a message or a command of yours when you press a key, or writes it in the chat first.",
        Category::Chat, "on", icon = "keyboard") {
        on: bool = false => Opt::switch("Enabled"),
        list: Vec<Macro> = Vec::new() => Opt::rows("Your Texts", &CELLS, MOST)
            .about("Each has its own key; two on the same key do nothing. They work while you play, with no menu open. On Hypixel, chat messages can only be written in chat, not sent; commands like /play are sent.")
            .keywords(&["macro", "hotkey", "command", "message", "bind"]),
    }
}

/// What the game is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    /// Send a line, as if it was typed.
    Send(String),
    /// Open the chat with it.
    Write(String),
    /// Nothing: this server takes no chat that wasn't typed.
    Refuse,
}

/// The text as chat takes it, or nothing when it doesn't.
fn clean(raw: &str) -> Option<String> {
    if raw.chars().any(|c| c == '§' || c.is_control()) {
        return None;
    }
    let mut out = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.is_empty() || out == "/" || out.encode_utf16().count() > LONGEST {
        return None;
    }
    // One space stays, so that "/r " waits for more.
    if raw.ends_with(char::is_whitespace) {
        out.push(' ');
    }
    (!out.starts_with("/ ")).then_some(out)
}

/// Whether other players read what `line` sends.
fn is_chat(line: &str) -> bool {
    let Some(command) = line.strip_prefix('/') else {
        return true;
    };
    let command = command.to_lowercase();
    let mut words = command.split(' ');
    let name = words.next().unwrap_or_default();
    let name = name.split_once(':').map_or(name, |(_, name)| name);
    let next = words.next().unwrap_or_default();
    match name {
        "ac" | "achat" | "pc" | "pchat" | "gc" | "gchat" | "oc" | "ochat" | "cc" | "coopchat"
        | "msg" | "message" | "tell" | "w" | "whisper" | "r" | "reply" | "shout" => true,
        "p" | "party" => next == "chat",
        "g" | "guild" => matches!(next, "chat" | "officer" | "officerchat" | "o"),
        _ => false,
    }
}

/// The modifier a key is itself.
fn modifier(key: &str) -> u8 {
    match key.strip_prefix("key.keyboard.").unwrap_or_default() {
        "left.control" | "right.control" => CTRL,
        "left.shift" | "right.shift" => SHIFT,
        "left.alt" | "right.alt" => ALT,
        "left.win" | "right.win" => META,
        _ => 0,
    }
}

/// Which text this press is for: the only one on just these keys.
fn chosen<'a>(list: &'a [Macro], press: &Press) -> Option<&'a Macro> {
    let own = |bind: &Keybind| {
        bind.keys
            .iter()
            .fold(bind.modifiers, |all, k| all | modifier(k))
    };
    let mut fits = list.iter().filter(|m| m.on && press.completes(&m.keys));
    let one = fits.find(|m| press.modifiers & !own(&m.keys) == 0)?;
    let twice = |m: &&Macro| m.on && m.keys.conflicts_with(&one.keys);
    (list.iter().filter(twice).count() == 1).then_some(one)
}

/// Keeps a held-down hand from flooding the chat: three in a row, then a rest.
#[derive(Default)]
struct Pace {
    last: Option<Instant>,
    row: u32,
    rests_until: Option<Instant>,
}

impl Pace {
    fn may(&mut self, now: Instant) -> bool {
        if self.rests_until.is_some_and(|until| now < until) {
            return false;
        }
        let soon = self
            .last
            .is_some_and(|last| now - last < Duration::from_secs(1));
        self.row = if soon { self.row + 1 } else { 1 };
        self.last = Some(now);
        if self.row >= 3 {
            self.rests_until = Some(now + Duration::from_millis(1500));
            self.row = 0;
        }
        true
    }
}

#[derive(Default)]
struct State {
    /// What was pressed for since the last tick.
    asked: VecDeque<Macro>,
    pace: Pace,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(state.get_or_insert_with(State::default))
}

pub(crate) fn pressed(press: &Press) {
    let set = AUTO_TEXT.get();
    if set.on
        && let Some(one) = chosen(&set.list, press)
    {
        with(|s| s.asked.push_back(one.clone()));
    }
}

/// Once a tick while the player plays: what is to be done. `strict` on a server that takes no
/// chat that wasn't typed.
pub fn due(strict: bool, now: Instant) -> Option<Do> {
    with(|s| {
        let asked = std::mem::take(&mut s.asked);
        asked
            .into_iter()
            .find_map(|one| decide(&one, &mut s.pace, strict, now))
    })
}

/// The player left the game: nothing is left over for the next.
pub fn forget() {
    with(|s| *s = State::default());
}

fn decide(one: &Macro, pace: &mut Pace, strict: bool, now: Instant) -> Option<Do> {
    let line = clean(&one.text)?;
    if one.way == Way::Send && strict && is_chat(&line) {
        return Some(Do::Refuse);
    }
    pace.may(now).then(|| match one.way {
        Way::Send => Do::Send(line.trim_end().to_owned()),
        Way::Write => Do::Write(line),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_text(text: &str, way: Way) -> Macro {
        Macro {
            text: text.into(),
            way,
            ..Macro::default()
        }
    }

    #[test]
    fn texts_are_made_fit_for_chat() {
        assert_eq!(clean("  hello   there "), Some("hello there ".into()));
        assert_eq!(clean("/r "), Some("/r ".into()));
        for bad in ["", "   ", "/", "/ ", "/ play", "a\nb", "§chi"] {
            assert_eq!(clean(bad), None, "{bad:?}");
        }
        assert_eq!(
            clean(&"é".repeat(256)).map(|t| t.chars().count()),
            Some(256)
        );
        assert_eq!(clean(&"é".repeat(257)), None);
    }

    #[test]
    fn a_strict_server_only_gets_commands() {
        let now = Instant::now();
        let to = |text, way| decide(&with_text(text, way), &mut Pace::default(), true, now);
        assert_eq!(to("gg", Way::Send), Some(Do::Refuse));
        assert_eq!(to("/PC gg", Way::Send), Some(Do::Refuse));
        assert_eq!(to("/party chat gg", Way::Send), Some(Do::Refuse));
        assert_eq!(to("/hypixel:msg a b", Way::Send), Some(Do::Refuse));
        assert_eq!(
            to("/party list", Way::Send),
            Some(Do::Send("/party list".into()))
        );
        assert_eq!(
            to("/play duels ", Way::Send),
            Some(Do::Send("/play duels".into()))
        );
        assert_eq!(to("gg", Way::Write), Some(Do::Write("gg".into())));
    }

    #[test]
    fn three_in_a_row_then_a_rest() {
        let start = Instant::now();
        let mut pace = Pace::default();
        let mut at = |ms| pace.may(start + Duration::from_millis(ms));
        assert!(at(0) && at(300) && at(600));
        assert!(!at(900) && !at(2000));
        assert!(at(2100) && at(3200) && at(3300) && at(3400));
        assert!(!at(3500));
    }

    #[test]
    fn only_the_very_keys_count() {
        let key = |name: &str, modifiers| Keybind {
            keys: vec![format!("key.keyboard.{name}")],
            modifiers,
        };
        let of = |keys| Macro {
            keys,
            ..Macro::default()
        };
        let list = [
            of(key("g", 0)),
            of(key("g", SHIFT)),
            of(key("h", 0)),
            of(key("h", 0)),
        ];
        let press = |name: &str, modifiers| {
            let name = format!("key.keyboard.{name}");
            let press = Press {
                key: &name,
                modifiers,
                held: &|_| false,
            };
            chosen(&list, &press).map(|m| m.keys.clone())
        };
        assert_eq!(press("g", 0), Some(key("g", 0)));
        assert_eq!(press("g", SHIFT), Some(key("g", SHIFT)));
        assert_eq!(press("g", CTRL), None, "another key with it");
        assert_eq!(press("h", 0), None, "two on one key");
        let alone = [of(key("left.shift", 0))];
        let shift = Press {
            key: "key.keyboard.left.shift",
            modifiers: SHIFT,
            held: &|_| false,
        };
        assert!(chosen(&alone, &shift).is_some());
    }

    #[test]
    fn the_file_keeps_every_part() {
        use vision_config::Module as _;
        let one = Macro {
            on: false,
            text: "/play duels".into(),
            way: Way::Write,
            keys: Keybind::key("key.mouse.4"),
        };
        let list = vec![one].to_value();
        let option = AUTO_TEXT.option("list").expect("the list");
        assert_eq!(option.accept(list.clone()), Some(list.clone()));
        let json = list.to_json().expect("something to store");
        let element = Vec::<Macro>::element();
        assert_eq!(Value::from_json(&json, &list, &element), Some(list));
    }
}
