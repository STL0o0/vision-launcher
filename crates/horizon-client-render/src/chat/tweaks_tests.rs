use super::*;
use crate::{chat::tests::font as missing_font, command::Suggestion};

fn tweaks() -> Tweaks {
    Tweaks {
        stack: Some(Stack {
            within: 60,
            next: false,
            around: ("(", ")"),
            colour: 0xaaaaaa,
        }),
        ..Tweaks::default()
    }
}
fn chat(font: &Font, set: &Tweaks) -> Chat {
    let mut chat = Chat::default();
    chat.set_tweaks_with(font, Some(set));
    chat
}
fn say(chat: &mut Chat, font: &Font, text: &str) {
    chat.add_message(font, Text::literal(text), None, ChatSource::Server, 0, true);
}
/// The newest last.
fn shown(chat: &Chat) -> Vec<String> {
    chat.lines
        .iter()
        .rev()
        .map(|line| line.content.plain())
        .collect()
}

#[test]
fn a_repeat_becomes_the_newest_with_a_count() {
    let font = missing_font();
    let mut chat = chat(&font, &tweaks());
    for text in ["gg", "hello", "gg", "gg"] {
        say(&mut chat, &font, text);
    }
    assert_eq!(shown(&chat), ["hello", "gg (3)"]);
    chat.messages[1].at -= 100;
    say(&mut chat, &font, "hello");
    assert_eq!(shown(&chat), ["hello", "gg (3)", "hello"]);
}

#[test]
fn only_a_repeat_right_after_counts_when_asked() {
    let font = missing_font();
    let mut set = tweaks();
    set.stack.as_mut().unwrap().next = true;
    let mut chat = chat(&font, &set);
    for text in ["gg", "hello", "gg", "gg"] {
        say(&mut chat, &font, text);
    }
    assert_eq!(shown(&chat), ["gg", "hello", "gg (2)"]);
}

#[test]
fn a_long_repeat_takes_all_its_lines_along() {
    let font = missing_font();
    let mut chat = chat(&font, &tweaks());
    let long = "a word and ".repeat(20);
    say(&mut chat, &font, &long);
    let lines = chat.lines.len();
    assert!(lines > 1);
    say(&mut chat, &font, "between");
    say(&mut chat, &font, &long);
    assert_eq!(chat.messages.len(), 2);
    let sum: usize = chat.messages.iter().map(|m| m.wrapped).sum();
    assert_eq!(chat.lines.len(), sum);
    assert_eq!(shown(&chat)[0], "between");
}

#[test]
fn the_time_is_written_when_it_changes() {
    let font = missing_font();
    let mut set = tweaks();
    set.times = Some(Times {
        // The same for every message, wherever this runs.
        format: "at",
        around: ("[".to_owned(), "]".to_owned()),
        colour: 0xaaaaaa,
        once: true,
    });
    let mut chat = chat(&font, &set);
    say(&mut chat, &font, "one");
    say(&mut chat, &font, "two");
    assert_eq!(shown(&chat), ["[at] one", "two"]);
    set.times.as_mut().unwrap().once = false;
    chat.set_tweaks_with(&font, Some(&set));
    assert_eq!(shown(&chat), ["[at] one", "[at] two"]);
    chat.set_tweaks_with(&font, None);
    assert_eq!(shown(&chat), ["one", "two"]);
}

#[test]
fn a_blank_message_is_left_out() {
    let font = missing_font();
    let set = Tweaks {
        no_blank: true,
        ..Tweaks::default()
    };
    let mut chat = chat(&font, &set);
    for text in ["", "  ", "\u{a7}r \u{a7}l", "."] {
        say(&mut chat, &font, text);
    }
    assert_eq!(shown(&chat), ["."]);
}

#[test]
fn an_older_session_comes_back_before_the_new_one() {
    let font = missing_font();
    let mut set = tweaks();
    set.keep = true;
    let mut chat = chat(&font, &set);
    for text in ["one", "two", "two"] {
        say(&mut chat, &font, text);
    }
    let kept = chat.take_kept();
    assert_eq!(kept.len(), 3);
    assert!(chat.take_kept().is_empty());

    let mut next = self::chat(&font, &set);
    say(&mut next, &font, "new");
    next.restore_with(&font, kept, Some(Text::literal("---")));
    assert_eq!(shown(&next), ["one", "two (2)", "---", "new"]);
    // What came back is not saved again, and is not shown as if it were new.
    assert_eq!(next.take_kept().len(), 1);
    assert_eq!(crate::chat::time_alpha(5.0, OLD), 0.0);
}

#[test]
fn fewer_messages_are_kept_when_asked() {
    let font = missing_font();
    let mut set = tweaks();
    set.most = Some(200);
    let mut chat = chat(&font, &set);
    for i in 0..150 {
        say(&mut chat, &font, &format!("line {i}"));
    }
    assert_eq!(chat.messages.len(), 150);
    set.most = Some(100);
    chat.set_tweaks_with(&font, Some(&set));
    assert_eq!((chat.messages.len(), chat.lines.len()), (100, 100));
    say(&mut chat, &font, "last");
    assert_eq!((chat.messages.len(), chat.lines.len()), (100, 100));
}

#[test]
fn a_mistyped_word_finds_what_was_meant() {
    let all = [
        "gamemode", "gamerule", "give", "teleport", "time", "weather",
    ];
    let find = |typed: &str| -> Vec<String> {
        let words = all.map(|text| Suggestion {
            range: (1, 1),
            text: text.to_owned(),
            tooltip: None,
            int_value: None,
        });
        nearest(typed, (1, 1 + typed.len()), words.into())
            .into_iter()
            .map(|s| s.text)
            .collect()
    };
    assert_eq!(find("gmaemode"), ["gamemode"]);
    assert_eq!(find("gmr"), ["gamerule"]);
    assert_eq!(find("tp"), ["teleport"]);
    assert_eq!(find("wether"), ["weather"]);
    assert!(find("xyz").is_empty());
    assert!(distance("dimond", "minecraft:diamond").is_some());
}

#[test]
fn a_message_makes_room_for_the_one_in_its_place() {
    let font = missing_font();
    let mut chat = chat(&font, &tweaks());
    for text in ["one", "two", "three"] {
        say(&mut chat, &font, text);
    }
    let two = chat.messages[1].content.clone();
    chat.take_back(&two);
    chat.take_back(&Text::literal("never said"));
    assert_eq!(shown(&chat), ["one", "three"]);
    assert_eq!(chat.lines.len(), 2);
}

#[test]
fn emoji_become_pictures_and_are_copied_as_their_names() {
    let atlas = HudAtlas::boot();
    let mut chat = Chat::default();
    say(&mut chat, &atlas.font, "oh no :sob:");
    assert_eq!(shown(&chat), ["oh no :sob:"]);
    chat.set_emoji(&atlas, true);
    let sob = crate::vision::emoji::named("sob").unwrap();
    assert_eq!(shown(&chat), [format!("oh no {sob}")]);
    assert_eq!(chat.copied(0, true, false).unwrap(), "oh no :sob:");
    assert_eq!(chat.copied(0, false, false).unwrap(), "oh no :sob:");
    chat.set_emoji(&atlas, false);
    assert_eq!(shown(&chat), ["oh no :sob:"]);
}
