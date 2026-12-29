//! What Hypixel's messages look like: the patterns the original mod's community keeps.
use regex::{Captures, Regex};
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

struct Pattern {
    source: String,
    /// Only what is said after the last `: ` counts.
    said: bool,
    whole: OnceLock<Option<Regex>>,
    part: OnceLock<Option<Regex>>,
}

/// Java's `\w` and `\d` know only English letters.
fn english(source: &str) -> String {
    source
        .replace("\\w", "[0-9A-Za-z_]")
        .replace("\\W", "[^0-9A-Za-z_]")
        .replace("\\d", "[0-9]")
}

static WORDS: LazyLock<HashMap<String, Pattern>> = LazyLock::new(|| {
    let all: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/hypixel/words.json")).unwrap_or_default();
    let all = all.as_object().into_iter().flatten();
    all.filter_map(|(name, of)| {
        let source = match of {
            serde_json::Value::String(one) => one.clone(),
            of => {
                let parts = of["patterns"].as_array()?.iter();
                let parts: Vec<String> = parts
                    .filter_map(|p| Some(format!("(?:{})", p.as_str()?)))
                    .collect();
                let around = |key: &str| of[key].as_str().unwrap_or_default().to_owned();
                around("prefix") + &parts.join("|") + &around("suffix")
            }
        };
        // This engine cannot look ahead: `said` and the callers do that.
        let after = source.replace("(?!.+: )", "");
        let pattern = Pattern {
            said: after != source,
            source: english(&after.replace("(?!You )", "")),
            whole: OnceLock::new(),
            part: OnceLock::new(),
        };
        Some((name.clone(), pattern))
    })
    .collect()
});

fn compile(source: &str) -> Option<Regex> {
    Regex::new(source)
        .inspect_err(|e| log::error!("a pattern of Hypixel's messages is wrong: {e}"))
        .ok()
}

/// All of `text` as the pattern `name` has it.
pub fn whole<'t>(name: &str, text: &'t str) -> Option<Captures<'t>> {
    let pattern = WORDS.get(name)?;
    let regex = pattern
        .whole
        .get_or_init(|| compile(&format!("^(?:{})$", pattern.source)));
    regex.as_ref()?.captures(text)
}

pub fn is(name: &str, text: &str) -> bool {
    whole(name, text).is_some()
}

/// Whether the pattern `name` is somewhere in `text`.
pub fn has(name: &str, text: &str) -> bool {
    let Some(pattern) = WORDS.get(name) else {
        return false;
    };
    let from = match text.rfind(": ") {
        Some(at) if pattern.said => at,
        _ => 0,
    };
    let regex = pattern.part.get_or_init(|| compile(&pattern.source));
    regex
        .as_ref()
        .is_some_and(|regex| regex.is_match(&text[from..]))
}

/// A name an account can have. What goes into a command is checked by this first.
pub fn is_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_is_understood() {
        assert!(WORDS.len() > 30, "{}", WORDS.len());
        for (name, pattern) in &*WORDS {
            assert!(
                Regex::new(&pattern.source).is_ok(),
                "{name}: {}",
                pattern.source
            );
            assert!(!pattern.source.contains("(?!"), "{name}");
        }
    }
}
