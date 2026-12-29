//! Emoji in the chat as pictures, their names completed as you type, and a picker beside the chat
//! box. A port of PolyPlus' chat emoji (Polyfrost, GPL-3.0).
use horizon_client_render::vision::emoji;
use vision_config::{Category, Opt, settings};

settings! {
    pub struct ChatEmoji in CHAT_EMOJI = ("chat_emoji", "Chat Emoji",
        "Shows :sob: and emoji characters as pictures in the chat, and helps you type them.",
        Category::Chat, "enabled", icon = "chat") {
        enabled: bool = false => Opt::switch("Enabled")
            .about("What you send stays text, like :sob:. Others see a picture if their game has this too."),
        suggest: bool = true => Opt::switch("Suggest while typing").about("After a colon and a letter. Tab takes the first.").needs("enabled"),
        picker: bool = true => Opt::switch("Picker").about("A button in the chat box with every emoji. Shift keeps it open.").needs("enabled"),
        recent: Vec<String> = Vec::new() => Opt::texts("Recent").internal(),
    }
}

/// A row of the picker.
pub const ACROSS: usize = 9;

pub(crate) fn frame() {
    emoji::turn(CHAT_EMOJI.get().enabled);
}

/// The emoji the word before the cursor may become.
pub fn completions(word: &str) -> Vec<String> {
    let set = CHAT_EMOJI.get();
    match set.enabled && set.suggest {
        true => emoji::completions(word),
        false => Vec::new(),
    }
}

/// What the picker shows with `word` before the cursor: the ones it begins, else those used last
/// in a row of their own, and every one.
pub fn shown(word: &str) -> Vec<Option<char>> {
    if let Some(name) = emoji::begun(word) {
        return emoji::found(name).into_iter().map(Some).collect();
    }
    let recent = &CHAT_EMOJI.get().recent;
    let recent = recent.iter().filter_map(|name| emoji::named(name));
    let mut out: Vec<_> = recent.take(ACROSS).map(Some).collect();
    if !out.is_empty() {
        out.resize(ACROSS, None);
    }
    out.extend(emoji::found("").into_iter().map(Some));
    out
}

/// `picture` was picked: it is the first of the ones used last.
pub fn used(picture: char) {
    let Some(name) = emoji::name(picture) else {
        return;
    };
    CHAT_EMOJI.change(|set| {
        set.recent.retain(|n| n != name);
        set.recent.insert(0, name.to_owned());
        set.recent.truncate(ACROSS);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picker_has_the_recent_ones_first() {
        let sob = emoji::named("sob").unwrap();
        CHAT_EMOJI.change(|set| set.recent.clear());
        assert!(shown("").len() > 700);
        used(emoji::named("heart").unwrap());
        used(sob);
        let all = shown("hi");
        assert_eq!(all[0], Some(sob));
        assert_eq!(all[2..ACROSS], [None; ACROSS - 2]);
        assert_eq!(shown(":sob")[0], Some(sob));
        assert!(completions(":sob").is_empty(), "it is off");
    }
}
