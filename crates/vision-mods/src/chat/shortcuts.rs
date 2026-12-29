//! Commands with a short name of the player's own.

/// `message` with the shortcut it begins with written out. A longer shortcut goes before one it
/// begins with.
pub(super) fn expand(message: &str, list: &[(String, String)]) -> String {
    let bare = |s: &str| s.trim().trim_start_matches('/').to_owned();
    let Some(command) = message.strip_prefix('/') else {
        return message.to_owned();
    };
    let fits = |short: &str| {
        !short.is_empty()
            && command
                .get(..short.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(short))
            && matches!(command.as_bytes().get(short.len()), None | Some(b' '))
    };
    list.iter()
        // A second one of the same name counts, as if it was written over the first.
        .rev()
        .map(|(short, long)| (bare(short), long.trim()))
        .filter(|(short, long)| fits(short) && !long.is_empty())
        .reduce(|a, b| if b.0.len() > a.0.len() { b } else { a })
        .map_or_else(
            || message.to_owned(),
            |(short, long)| {
                // One slash is the command's; with two the other is part of its name (`//set`).
                let long = long.strip_prefix('/').unwrap_or(long);
                format!("/{long}{}", &command[short.len()..])
            },
        )
}

#[cfg(test)]
mod tests {
    use super::expand;

    #[test]
    fn a_shortcut_is_written_out() {
        let list = [
            ("g", "gamemode"),
            ("g c", "gamemode creative"),
            ("/s", "//set"),
        ]
        .map(|(a, b)| (a.to_owned(), b.to_owned()));
        let to = |m| expand(m, &list);
        assert_eq!(to("/g survival"), "/gamemode survival");
        assert_eq!(to("/G"), "/gamemode");
        assert_eq!(to("/g c"), "/gamemode creative");
        assert_eq!(to("/give me"), "/give me");
        assert_eq!(to("/s stone"), "//set stone");
        assert_eq!(to("g survival"), "g survival");
        assert_eq!(to("/é"), "/é");
    }
}
