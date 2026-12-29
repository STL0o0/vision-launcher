//! Whether a message is the player's own, by how the game and servers write who said it.
use regex::Regex;
use std::sync::LazyLock;

/// A letter, digit or underscore, as names have them.
const W: &str = "0-9A-Za-z_";

fn regex(pattern: &str) -> Regex {
    Regex::new(&pattern.replace("{W}", W)).expect("a pattern of ours")
}

static OUTGOING: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^(?:To (?:\[[^\]]+\] )?[{W}]{1,16}: |You whisper to |\[me -> )"));
static INCOMING: LazyLock<Regex> = LazyLock::new(|| regex(r"^\[(?:\[[^\]]+\] *)*[^:]+ -> me\] "));
static ANGLE: LazyLock<Regex> = LazyLock::new(|| regex(r"^(?:\[[^\]]+\] *)*<([^>]+)> "));
static EMOTE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^\* ((?:\[[^\]]+\] *)*[^{W}\s\[]*[{W}]{1,16}) "));
/// "Guild > [MVP+] ~Steve ★ [GM]: "
static SENDER: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"^(?:From |[{W}-]+ ?[>»] )?(?:\[[^\]]+\] *|[^{W}\s\[][^{W}\s]* )*[^{W}\s\[]*([{W}]{1,16})\s*[^{W}\s\[:»]*(?:\s*\[[^\]]*\])*\s*: ",
    )
});

/// Whether `text`, without colour codes, was said by the player `name`.
pub fn is_own(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    if OUTGOING.is_match(text) {
        return true;
    }
    if INCOMING.is_match(text) {
        return false;
    }
    // "<Steve> hi" and "* Steve waves" become "Steve: hi" and "Steve: waves".
    let line = ANGLE.replace(text, "$1: ");
    let line = EMOTE.replace(&line, "$1: ");
    let same = |word: &str| word.eq_ignore_ascii_case(name);
    outer_words(&line).is_some_and(|words| words.into_iter().flatten().any(same))
        || SENDER.captures(&line).is_some_and(|c| same(&c[1]))
}

/// The first and the last word before the end of who it is from, as in "GOLD Steve: " and
/// "Steve BEDFIGHT MASTER: ". None when there is no such end.
fn outer_words(line: &str) -> Option<[Option<&str>; 2]> {
    let mut words = [None, None];
    let mut rest = line;
    loop {
        if (rest.starts_with(": ") || rest.starts_with("» ")) && rest.len() < line.len() {
            return Some(words);
        }
        let first = rest.chars().next()?;
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let long = match first {
            '[' => rest.find(']')? + 1,
            c if word(c) => {
                let end = rest.find(|c| !word(c)).unwrap_or(rest.len());
                let slot = usize::from(words[0].is_some());
                words[slot] = Some(&rest[..end]);
                end
            }
            '.' | ',' | '!' | '?' | '\'' | '\n' => return None,
            // The end itself, at the very start.
            ':' | '»' if rest[first.len_utf8()..].starts_with(' ') => return None,
            c => c.len_utf8(),
        };
        rest = &rest[long..];
    }
}

#[cfg(test)]
mod tests {
    use super::is_own;

    #[test]
    fn your_own_messages_are_known_from_others() {
        for own in [
            "<Steve> hi",
            "[Owner] <Steve> hi",
            "* Steve waves",
            "Steve: hi",
            "[MVP+] Steve: hi",
            "Guild > [MVP+] ~Steve ★ [GM]: hi",
            "Party > [VIP] Steve: gg",
            "GOLD Steve: hi",
            "Steve BEDFIGHT MASTER: hi",
            "[5✫] [VIP] steve: hi",
            "Steve » hi",
            "To [MVP+] Alex: hi",
            "You whisper to Alex: hi",
            "[me -> Alex] hi",
            "[VIP]  Steve: two spaces",
            " Steve : empty prefix and suffix",
            "P» Steve: hi",
            "Party » Steve: hi",
            "[GAME] ❚==❚ Bridge Godlike V [MVP+] Steve: gg",
            "[Rank: VIP] Steve: hi",
            "~Steve ★: hi",
            "\u{e04d}\u{e040}\u{2064}Steve: hi",
            "Steve » note: hi",
            "<[VIP]Steve> hi",
            "[me -> bob] I saw [alice -> me] hi",
        ] {
            assert!(is_own(own, "Steve"), "{own}");
        }
        for other in [
            "<Alex> Steve: hi",
            "Alex: Steve: hi",
            "[Alex -> me] Steve: hi",
            "From [MVP+] Alex: hi",
            "Guild > Alex: Steve is here",
            "Steve joined the game",
            "Steve was killed by Alex. Score: 3",
            "Steve2: hi",
            ": Steve",
            "GOLD Alex: hi Steve",
            "P» Alex: Steve: hi",
            "Alex: [Steve]: hi",
            "[Steve: Set the time to 1000]",
            " Winner: Steve  ▏  Loser: Alex",
            "Party » Steve disbanded the party.",
            "Steve joined. Tip: say hi",
            "Welcome Steve! Rules: be nice",
            "Steve's Stats: 12 wins",
            "To join the party click here: Steve",
            "ONLINE: Steve, bob",
            "Winner: Steve",
            "There are 2 of a max of 20 players online: Steve, bob",
            "",
        ] {
            assert!(!is_own(other, "Steve"), "{other}");
        }
        assert!(!is_own("<Steve> hi", ""));
        for part in ["a", "[", "[a] ", "★", "a ★", " "] {
            let _ = is_own(&part.repeat(20_000), "Steve");
        }
    }
}
