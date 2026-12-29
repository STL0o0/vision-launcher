//! Names shown as other names: every text the game draws or measures goes through [`shown`].
use std::{
    borrow::Cow,
    sync::{
        RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

static ANY: AtomicBool = AtomicBool::new(false);
static SHOWN: RwLock<Swaps> = RwLock::new(Swaps::NONE);

/// Texts to put others in the place of, whatever their case. Where several fit, the longest does.
#[derive(Clone, Debug)]
pub struct Swaps {
    /// Longest first: what to look for in lower case, and what to put there.
    pairs: Vec<(String, String)>,
    /// Which bytes a pair begins with, in lower case.
    begins: [bool; 256],
}

impl Swaps {
    pub const NONE: Self = Self {
        pairs: Vec::new(),
        begins: [false; 256],
    };

    /// The first of two pairs that look for the same thing counts.
    pub fn new(pairs: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut swaps = Self::NONE;
        for (from, to) in pairs {
            let from = from.to_ascii_lowercase();
            let Some(first) = from.bytes().next() else {
                continue;
            };
            if swaps.pairs.iter().all(|(f, _)| *f != from) {
                swaps.begins[usize::from(first)] = true;
                swaps.pairs.push((from, to));
            }
        }
        swaps
            .pairs
            .sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
        swaps
    }

    pub fn swap<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let bytes = text.as_bytes();
        let mut out = String::new();
        let (mut at, mut copied) = (0, 0);
        while at < bytes.len() {
            if self.begins[usize::from(bytes[at].to_ascii_lowercase())]
                && let Some((from, to)) = self.pairs.iter().find(|(from, _)| {
                    let there = bytes.get(at..at + from.len());
                    there.is_some_and(|there| there.eq_ignore_ascii_case(from.as_bytes()))
                })
            {
                out.push_str(&text[copied..at]);
                out.push_str(to);
                at += from.len();
                copied = at;
            } else {
                at += 1;
            }
        }
        if copied == 0 {
            return Cow::Borrowed(text);
        }
        out.push_str(&text[copied..]);
        Cow::Owned(out)
    }
}

/// `text` as it is to be drawn.
#[inline]
pub fn shown(text: &str) -> Cow<'_, str> {
    if !any() {
        return Cow::Borrowed(text);
    }
    let swaps = SHOWN.read().unwrap_or_else(|e| e.into_inner());
    swaps.swap(text)
}

/// Whether any name is shown as another.
#[inline]
pub fn any() -> bool {
    ANY.load(Ordering::Relaxed)
}

/// Sets what is shown as what.
pub fn show(swaps: Swaps) {
    let any = !swaps.pairs.is_empty();
    *SHOWN.write().unwrap_or_else(|e| e.into_inner()) = swaps;
    ANY.store(any, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_name_that_fits_is_swapped() {
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        let swaps = Swaps::new([
            pair("Sam", "One"),
            pair("SamTheMan", "Two"),
            pair("sam", "Three"),
            pair("", "Four"),
        ]);
        assert_eq!(swaps.swap("[VIP] samtheman: hi SAM!"), "[VIP] Two: hi One!");
        assert!(matches!(swaps.swap("§aé nobody Sa"), Cow::Borrowed(_)));
        assert_eq!(swaps.swap("éSam§"), "éOne§");
    }
}
