//! Emoji in the chat as pictures: `:sob:` and the characters both. A port of PolyPlus' chat emoji
//! (Polyfrost, GPL-3.0). The pictures are Twemoji's (Twitter, Inc and other contributors,
//! CC BY 4.0), made smaller.
use crate::text::{Span, Style, Text};
use std::{
    collections::HashMap,
    ops::RangeInclusive,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

/// The font the pictures are the letters of.
pub const FONT: &str = "vision:px/emoji/1";
/// Every picture, in rows of [`COLUMNS`].
pub(crate) const SHEET: &[u8] = include_bytes!("emoji/sheet.png");
pub(crate) const COLUMNS: u32 = 32;
/// Their names, those only understood when typed (`~`), and the characters (`=`), each with the
/// place of its picture.
const NAMES: &str = include_str!("emoji/names.txt");
/// The first picture's character.
const FIRST: u32 = 0xF_0000;
/// The skin tones, which the pictures don't have.
const TONES: RangeInclusive<char> = '\u{1F3FB}'..='\u{1F3FF}';
/// Asks for the coloured form of the character before it.
const COLOURED: char = '\u{FE0F}';

static ON: AtomicBool = AtomicBool::new(false);

struct Names {
    /// The picture of each name.
    of: HashMap<&'static str, char>,
    /// The shortest name of each picture.
    name: HashMap<char, &'static str>,
    sorted: Vec<&'static str>,
    /// The characters by the first of them, the longest first.
    signs: HashMap<char, Vec<(&'static str, char)>>,
    /// The pictures as an emoji keyboard has them.
    all: Vec<char>,
}

static TABLE: LazyLock<Names> = LazyLock::new(|| {
    let mut t = Names {
        of: HashMap::new(),
        name: HashMap::new(),
        sorted: Vec::new(),
        signs: HashMap::new(),
        all: Vec::new(),
    };
    for line in NAMES.lines() {
        let (name, at) = line.rsplit_once(' ').expect("a name and a place");
        let picture = at
            .parse()
            .ok()
            .and_then(|at: u32| char::from_u32(FIRST + at));
        let picture = picture.expect("a place on the sheet");
        if let Some(sign) = name.strip_prefix('=') {
            let first = sign.chars().next().expect("a character");
            t.signs.entry(first).or_default().push((sign, picture));
            continue;
        }
        let typed = name.strip_prefix('~');
        let name = typed.unwrap_or(name);
        t.of.insert(name, picture);
        t.sorted.push(name);
        if typed.is_none() {
            let shortest = t.name.entry(picture).or_insert(name);
            if name.len() < shortest.len() {
                *shortest = name;
            }
        }
    }
    t.sorted.sort_unstable();
    t.all = t.name.keys().copied().collect();
    t.all.sort_unstable();
    for signs in t.signs.values_mut() {
        signs.sort_by_key(|(sign, _)| std::cmp::Reverse(sign.len()));
    }
    t
});

/// Every picture's character and place on the sheet.
pub(crate) fn all() -> impl Iterator<Item = (char, u32)> {
    TABLE.all.iter().map(|c| (*c, u32::from(*c) - FIRST))
}

pub fn turn(on: bool) {
    ON.store(on, Relaxed);
}

pub fn on() -> bool {
    ON.load(Relaxed)
}

/// The picture `name` stands for, as a character of [`FONT`].
pub fn named(name: &str) -> Option<char> {
    TABLE.of.get(name).copied()
}

/// What to write between two colons for `picture`.
pub fn name(picture: char) -> Option<&'static str> {
    TABLE.name.get(&picture).copied()
}

/// The pictures whose names hold `word`, those that begin with it first; every one for none.
pub fn found(word: &str) -> Vec<char> {
    if word.is_empty() {
        return TABLE.all.clone();
    }
    let word = word.to_lowercase();
    let (mut first, mut rest) = (Vec::new(), Vec::new());
    for name in &TABLE.sorted {
        match name.find(&word) {
            Some(0) => first.push(TABLE.of[name]),
            Some(_) => rest.push(TABLE.of[name]),
            None => {}
        }
    }
    for list in [&mut first, &mut rest] {
        list.sort_unstable();
        list.dedup();
    }
    rest.retain(|picture| first.binary_search(picture).is_err());
    first.extend(rest);
    first
}

/// The name begun in `word`: what is after its last colon, when that one doesn't end a name.
pub fn begun(word: &str) -> Option<&str> {
    let (before, name) = word.rsplit_once(':')?;
    let open = before.matches(':').count() % 2 == 0;
    (open && !name.is_empty()).then_some(name)
}

/// The emoji `word`, from its colon on, may become.
pub fn completions(word: &str) -> Vec<String> {
    let Some(start) = word.strip_prefix(':').filter(|start| !start.is_empty()) else {
        return Vec::new();
    };
    let start = start.to_lowercase();
    let from = TABLE.sorted.partition_point(|name| *name < start.as_str());
    let fits = TABLE.sorted[from..].iter();
    fits.take_while(|name| name.starts_with(&start))
        .take(50)
        .map(|name| format!(":{name}:"))
        .collect()
}

/// The text of the one `picture`, looking like what is round it.
pub fn picture(picture: char, around: &Style) -> Span {
    let style = Style {
        font: Some(FONT.into()),
        color: Some(0xFF_FFFF),
        shadow_color: Some(0),
        bold: Some(false),
        italic: Some(false),
        obfuscated: Some(false),
        ..around.clone()
    };
    let mut span = Text::literal(picture.to_string()).spans[0].clone();
    span.style = style;
    span
}

/// The emoji `text` begins with, and how long it is there. `before` is the letter before it.
fn begins(text: &str, before: Option<char>) -> Option<(char, usize)> {
    if let Some(rest) = text.strip_prefix(':') {
        let name = &rest[..rest.find(':')?];
        // The middle of a time or a place (`12:100:30`) is none.
        let number = name.bytes().all(|b| b.is_ascii_digit());
        if number && before.is_some_and(char::is_alphanumeric) {
            return None;
        }
        return Some((named(name)?, name.len() + 2));
    }
    let signs = TABLE.signs.get(&text.chars().next()?)?;
    let (sign, picture) = signs.iter().find(|(sign, _)| text.starts_with(sign))?;
    let rest = &text[sign.len()..];
    let more = |c: &char| *c == COLOURED || TONES.contains(c);
    let more: usize = rest.chars().take_while(more).map(char::len_utf8).sum();
    Some((*picture, sign.len() + more))
}

/// `text` with pictures for its emoji. `None` when it has none.
pub fn dress(text: &Text) -> Option<Text> {
    let may = |c: char| c == ':' || !c.is_ascii();
    if !text.spans.iter().any(|s| s.text.contains(may)) {
        return None;
    }
    let mut out: Vec<Span> = Vec::new();
    let mut changed = false;
    for span in &text.spans {
        // A server's own signs stay what they are.
        if span.style.font.is_some() || span.style.inline_object.is_some() {
            out.push(span.clone());
            continue;
        }
        let part = |text: &str| {
            let mut part = span.clone();
            part.text = text.to_owned();
            part
        };
        let (mut at, mut kept, mut before) = (0, 0, None);
        while let Some(c) = span.text[at..].chars().next() {
            let found = if may(c) {
                begins(&span.text[at..], before)
            } else {
                None
            };
            before = Some(c);
            let Some((which, long)) = found else {
                at += c.len_utf8();
                continue;
            };
            if at > kept {
                out.push(part(&span.text[kept..at]));
            }
            out.push(picture(which, &span.style));
            changed = true;
            at += long;
            kept = at;
        }
        if kept < at || span.text.is_empty() {
            out.push(part(&span.text[kept..]));
        }
    }
    changed.then(|| Text::from_spans(out))
}

/// `text` with the names of its pictures, to copy.
pub fn undress(text: &Text) -> Text {
    let mut spans = text.spans.clone();
    for span in &mut spans {
        if span.style.font.as_deref() == Some(FONT) {
            let named = |c| name(c).map(|name| format!(":{name}:"));
            span.text = span.text.chars().filter_map(named).collect();
            span.style.font = None;
        }
    }
    Text::from_spans(spans)
}

/// A suggestion as the list has it: an emoji's name has its picture before it.
pub fn suggestion(text: &str) -> Text {
    let name = text.strip_prefix(':').and_then(|t| t.strip_suffix(':'));
    let known = name.filter(|_| on()).and_then(named);
    let line = Text::literal(text);
    match known {
        Some(which) => {
            let mut spans = vec![picture(which, &Style::default())];
            spans.extend(Text::literal(format!(" {text}")).spans.iter().cloned());
            Text::from_spans(spans)
        }
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        let text = Text::literal(text);
        let dressed = dress(&text).unwrap_or(text);
        let show = |c| match name(c) {
            Some(name) => format!("<{name}>"),
            None => String::from(c),
        };
        dressed.plain().chars().map(show).collect()
    }

    #[test]
    fn names_and_characters_become_pictures() {
        assert_eq!(shown("so :sob: sad"), "so <sob> sad");
        assert_eq!(shown(":sob::sob:"), "<sob><sob>");
        assert_eq!(shown("\u{1F62D}!"), "<sob>!");
        // The heart with and without its second character, and a hand with a skin tone.
        assert_eq!(shown("\u{2764}\u{FE0F}x"), "<heart>x");
        assert_eq!(shown("\u{1F44D}\u{1F3FD}."), "<+1>.");
        for same in [
            "12:100:30",
            ":nothing_such:",
            "a: b: c",
            "Steve: hi",
            "",
            "\u{627}",
        ] {
            assert_eq!(shown(same), same);
        }
        assert_eq!(shown(":100:"), "<100>");
    }

    #[test]
    fn a_picture_is_white_and_keeps_what_it_does() {
        let text = Text::literal(":sob: x").with_style(&Style {
            color: Some(0xFF_0000),
            insertion: Some("Steve".into()),
            ..Style::default()
        });
        let dressed = dress(&text).unwrap();
        let first = &dressed.spans[0].style;
        assert_eq!(first.color, Some(0xFF_FFFF));
        assert_eq!(first.font.as_deref(), Some(FONT));
        assert_eq!(first.insertion.as_deref(), Some("Steve"));
        assert_eq!(dressed.spans[1].style.color, Some(0xFF_0000));
        assert_eq!(undress(&dressed).plain(), ":sob: x");
        let own = text.map_styles(|s| s.font = Some("server:icons".into()));
        assert!(dress(&own).is_none());
    }

    #[test]
    fn typing_finds_them() {
        assert!(completions(":sob").contains(&":sob:".to_owned()));
        assert!(completions(":").is_empty() && completions("sob").is_empty());
        assert_eq!(begun(":sob::he"), Some("he"));
        assert_eq!(
            (begun(":sob:"), begun(":"), begun("hi")),
            (None, None, None)
        );
        assert_eq!(found("sob")[0], named("sob").unwrap());
        assert!(found("").len() > 700);
        assert!(found("").iter().all(|c| name(*c).is_some()));
    }
}
