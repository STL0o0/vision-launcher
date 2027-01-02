//! What the launcher and the games say, ready to be shown: the end of a log, without anything
//! that lets somebody into an account.
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use vision_common::paths;

use crate::EngineResult;

/// No more than this is read from the end of a log
const MOST: u64 = 768 << 10;

/// What stands for a secret
pub const HIDDEN: &str = "[hidden]";

/// Words whose value is a secret, in any case
const SECRETS: [&str; 12] = [
    "access_token", "accesstoken", "refresh_token", "refreshtoken", "id_token", "client_token",
    "clienttoken", "session_token", "authorization", "password", "api_key", "x-api-key",
];

/// The launcher's own log
pub fn launcher_log() -> EngineResult<PathBuf> {
    let folder = paths::logs_dir()?;
    std::fs::create_dir_all(&folder)?;
    Ok(folder.join("launcher.log"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub level: Level,
    pub text: String,
}

/// The last lines of a log. An empty one when there is none yet
pub fn tail(path: &Path) -> Vec<Line> {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(path)?;
        let long = file.metadata()?.len();
        file.seek(SeekFrom::Start(long.saturating_sub(MOST)))?;
        let mut bytes = Vec::new();
        file.take(MOST).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let bytes = read().unwrap_or_default();
    let cut = bytes.len() as u64 == MOST;
    // What the middle of a line starts with is no line
    String::from_utf8_lossy(&bytes).lines().skip(usize::from(cut)).map(line).collect()
}

fn line(text: &str) -> Line {
    let text = redact(&without_colors(text));
    Line { level: level(&text), text }
}

fn level(text: &str) -> Level {
    let start: String = text.chars().take(90).collect();
    let has = |words: &[&str]| words.iter().any(|word| start.contains(word));
    if has(&["ERROR", "panicked", "error:", "Error:", "FATAL"]) {
        Level::Error
    } else if has(&["WARN", "warning:"]) {
        Level::Warning
    } else {
        Level::Other
    }
}

/// The codes that color a terminal
fn without_colors(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `text` without tokens, passwords and the name of the computer's user
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((at, value)) = next_secret(rest) {
        out.push_str(&rest[..at]);
        out.push_str(HIDDEN);
        rest = &rest[at + value..];
    }
    out.push_str(rest);
    match home() {
        Some(home) => out.replace(&home, "~").replace(&home.replace('\\', "/"), "~"),
        None => out,
    }
}

fn home() -> Option<String> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    home.into_string().ok().filter(|home| home.len() > 3)
}

/// Where the first secret of `text` starts and how long it is
fn next_secret(text: &str) -> Option<(usize, usize)> {
    // Of ASCII only, so that the places are the same in both
    let small = text.to_ascii_lowercase();
    let named = SECRETS.iter().filter_map(|word| {
        let mut from = 0;
        while let Some(found) = small[from..].find(word) {
            let after = from + found + word.len();
            if let Some(span) = value_at(text, after) {
                return Some(span);
            }
            from = after;
        }
        None
    });
    let bearer = ["bearer ", "--accesstoken ", "xbl3.0 x="].iter().filter_map(|word| {
        let after = small.find(word)? + word.len();
        let long = word_at(text, after);
        (long > 0 && !text[after..].starts_with(HIDDEN)).then_some((after, long))
    });
    // What a sign-in hands out looks like this wherever it stands
    let token = text.match_indices("eyJ").find_map(|(at, _)| {
        let long = word_at(text, at);
        (long > 40).then_some((at, long))
    });
    named.chain(bearer).chain(token).min()
}

/// The value after a name: `="x"`, `: x`, `":"x"`
fn value_at(text: &str, after: usize) -> Option<(usize, usize)> {
    let rest = &text[after..];
    let skipped = rest.trim_start_matches(['"', '\'', ' ', '\\']);
    let value = skipped.strip_prefix([':', '='])?.trim_start_matches(['"', '\'', ' ', '\\']);
    if value.starts_with(HIDDEN) {
        return None;
    }
    let at = text.len() - value.len();
    let bearer = value.get(..7).is_some_and(|word| word.eq_ignore_ascii_case("bearer "));
    let long = if bearer { 7 + word_at(text, at + 7) } else { word_at(text, at) };
    (long > 0).then_some((at, long))
}

fn word_at(text: &str, at: usize) -> usize {
    let ends = |c: char| c.is_whitespace() || "\"',;&)}]\\".contains(c);
    text[at..].find(ends).unwrap_or(text.len() - at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_lets_anybody_in() {
        for (said, shown) in [
            (r#"{"access_token":"abc.def","name":"Alex"}"#, r#"{"access_token":"[hidden]","name":"Alex"}"#),
            ("Authorization: Bearer abc123 sent", "Authorization: [hidden] sent"),
            ("GET /a?refresh_token=xyz&page=2", "GET /a?refresh_token=[hidden]&page=2"),
            ("--accessToken 123 --width 3", "--accessToken [hidden] --width 3"),
            ("no secret here: token bucket", "no secret here: token bucket"),
            ("access_token=a access_token=b", "access_token=[hidden] access_token=[hidden]"),
            ("passwörter und password = geheim ü", "passwörter und password = [hidden] ü"),
        ] {
            assert_eq!(redact(said), shown);
        }
        let token = format!("got eyJ{} back", "a".repeat(60));
        assert_eq!(redact(&token), "got [hidden] back");
        assert_eq!(redact(&redact(&token)), "got [hidden] back");
    }

    #[test]
    fn lines_say_how_bad_they_are() {
        let path = std::env::temp_dir().join(format!("vision-tail-{}.log", std::process::id()));
        std::fs::write(&path, "\u{1b}[32m INFO\u{1b}[0m fine\nWARN hm\nthread 'main' panicked at x\n").unwrap();
        let lines = tail(&path);
        assert_eq!(lines[0], Line { level: Level::Other, text: " INFO fine".to_owned() });
        assert_eq!((lines[1].level, lines[2].level), (Level::Warning, Level::Error));
        std::fs::remove_file(&path).unwrap();
        assert!(tail(&path).is_empty());
    }
}
