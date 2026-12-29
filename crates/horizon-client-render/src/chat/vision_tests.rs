use super::super::tests::font;
use super::*;
use crate::font::Font;

fn say(chat: &mut Chat, font: &Font, text: &str) {
    chat.add_message(
        font,
        Text::literal(text),
        None,
        ChatSource::Player,
        0,
        false,
    );
}

fn look() -> Look {
    Look {
        heads: Some(Heads {
            deep: false,
            shade: Shade::Off,
            centre: false,
            line_up: false,
            once: true,
        }),
        hover: Some(0x8050_5050),
        copy: true,
        delete: true,
        ..Look::default()
    }
}

fn chat(font: &Font, look: Look) -> Chat {
    let mut chat = Chat::default();
    chat.set_vision_with(font, Some(look), None);
    chat.set_people(Arc::new(People {
        names: [("Alex".to_owned(), 7), ("Steve".to_owned(), 8)].into(),
        shown: vec![("Queen".into(), 9)],
        me: "Steve".into(),
        is_own: Some(|text, me| text.starts_with(&format!("<{me}>"))),
    }));
    chat
}

fn texts(draws: &[GuiDraw]) -> Vec<(String, i32)> {
    let text = |d: &GuiDraw| match d {
        GuiDraw::Text { text, x, .. } => Some((text.plain(), *x)),
        _ => None,
    };
    draws.iter().filter_map(text).collect()
}

fn faces(draws: &[GuiDraw]) -> usize {
    let face = |d: &&GuiDraw| matches!(d, GuiDraw::Blit { uv: [8.0, _], .. });
    draws.iter().filter(face).count()
}

#[test]
fn without_a_look_of_ones_own_it_is_minecrafts() {
    let font = font();
    let mut plain = Chat::default();
    let mut own = Chat::default();
    own.set_vision_with(&font, Some(Look::default()), None);
    for chat in [&mut plain, &mut own] {
        for i in 0..40 {
            say(chat, &font, &format!("line {i} {}", "x".repeat(i * 3)));
        }
        chat.scroll_by(3, true);
    }
    for (ticks, focused) in [(0.0, true), (0.0, false), (190.0, false), (500.0, false)] {
        assert_eq!(
            plain.layout(240, ticks, focused),
            own.vision_layout(240, ticks, focused)
        );
    }
}

#[test]
fn heads_stand_before_the_first_line_of_a_message() {
    let font = font();
    let mut chat = chat(&font, look());
    say(&mut chat, &font, "<Alex> one");
    say(&mut chat, &font, "<Alex> two");
    say(&mut chat, &font, "Server restarts: Alex");
    say(&mut chat, &font, "[VIP] Queen: hi");
    let draws = chat.vision_layout(240, 0.0, true);
    let at: Vec<i32> = texts(&draws).iter().map(|(_, x)| *x).collect();
    assert_eq!(at, [10, 10, 0, 10]);
    assert_eq!(faces(&draws), 2, "the second of two has none");
    assert_eq!(chat.heads_in_view(true), [7, 9]);

    let long = format!("<Alex> {}", "word ".repeat(60));
    say(&mut chat, &font, &long);
    let first = chat
        .lines
        .iter()
        .filter(|l| l.mark.head().is_some())
        .count();
    assert_eq!(first, 4);
    let broad = |chat: &Chat| {
        let wide = |l: &Line| font.width_text(&l.content);
        chat.lines.iter().map(wide).fold(0.0, f32::max)
    };
    assert!(broad(&chat) <= (chat.max_width() - 10) as f32);
    let mut lined = look();
    lined.heads.as_mut().unwrap().line_up = true;
    chat.set_vision_with(&font, Some(lined), None);
    let draws = chat.vision_layout(240, 0.0, true);
    assert!(texts(&draws).iter().all(|(_, x)| *x == 10));
}

#[test]
fn ones_own_messages_stand_out() {
    let font = font();
    let mine = Mine {
        back: Some(0xFF11_2233),
        ink: Some(0xFFFF_AA00),
        bold: true,
    };
    let mut chat = chat(
        &font,
        Look {
            mine: Some(mine),
            heads: None,
            ..look()
        },
    );
    say(&mut chat, &font, "<Steve> hi");
    say(&mut chat, &font, "<Alex> hi");
    let draws = chat.vision_layout(240, 0.0, true);
    let fills: Vec<u32> = draws
        .iter()
        .filter_map(|d| match d {
            GuiDraw::Fill { color, .. } => Some(*color),
            _ => None,
        })
        .collect();
    assert_eq!(fills, [0x7F11_2233, 0x7F00_0000]);
    let inks: Vec<(u32, bool)> = draws
        .iter()
        .filter_map(|d| match d {
            GuiDraw::Text { text, color, .. } => Some((*color, text.spans[0].style.is_bold())),
            _ => None,
        })
        .collect();
    assert_eq!(inks, [(0xFFFF_AA00, true), (0xFFFF_FFFF, false)]);
}

#[test]
fn the_mouse_finds_messages_and_their_buttons() {
    let font = font();
    let mut chat = chat(&font, look());
    say(&mut chat, &font, &"many words ".repeat(12));
    say(&mut chat, &font, "short");
    let lines = chat.lines.len();
    assert!(lines > 2);
    // The screen is 240 high, so the newest line is at 191 to 200.
    chat.vision.as_mut().unwrap().mouse = Some((20.0, 185.0));
    assert_eq!(
        chat.pointed(240),
        Some(Pointed {
            line: 1,
            button: None
        })
    );
    assert_eq!(chat.message_lines(1), 1..lines);
    let buttons = chat.line_buttons(240);
    assert_eq!(
        buttons,
        [
            (Press::Copy, [332.0, 182.0]),
            (Press::Delete, [342.0, 182.0])
        ]
    );
    for (press, [x, y]) in buttons {
        let state = chat.vision.as_mut().unwrap();
        state.mouse = Some((f64::from(x) + 4.0, f64::from(y) + 4.0));
        assert_eq!(chat.pointed(240).unwrap().button, Some(press));
    }
    chat.vision.as_mut().unwrap().mouse = Some((352.0, 185.0));
    assert_eq!(chat.pointed(240), None);

    assert_eq!(
        chat.copied(1, false, false).unwrap(),
        "many words ".repeat(12)
    );
    assert!(chat.copied(1, true, false).unwrap().len() < 100);
    chat.delete_at_with(&font, 2);
    assert_eq!(chat.lines.len(), 1);
    assert_eq!(chat.recent_lines(9), ["short"]);
}

#[test]
fn tabs_leave_messages_out_and_bring_them_back() {
    let font = font();
    let mut chat = chat(&font, look());
    say(&mut chat, &font, "Party > one");
    say(&mut chat, &font, "two");
    let party: fn(&Text) -> bool = |t| t.plain().starts_with("Party");
    chat.set_vision_with(&font, Some(look()), Some((1, party)));
    assert_eq!(chat.lines.len(), 1);
    say(&mut chat, &font, "three");
    say(&mut chat, &font, "Party > four");
    assert_eq!(chat.lines.len(), 2);
    chat.set_vision_with(&font, Some(look()), None);
    assert_eq!(chat.lines.len(), 4);
    chat.set_vision_with(&font, None, None);
    assert!(chat.vision.is_none() && chat.lines.len() == 4);
}

#[test]
fn lines_glide_to_where_they_are_scrolled() {
    let font = font();
    let slow = Look {
        glide: 1000.0,
        intro: 1000.0,
        ..look()
    };
    let mut chat = chat(&font, slow);
    for i in 0..60 {
        say(&mut chat, &font, &i.to_string());
    }
    assert!(chat.slide() > 8.9, "the last one is still coming in");
    let faint = texts(&chat.vision_layout(240, 0.0, false));
    assert_eq!(faint.last().unwrap().0, "58", "it is not there yet");
    chat.glide_by(7, true);
    assert_eq!((chat.scroll, chat.shown_scroll()), (7, 0));
    assert_eq!(chat.slide(), 0.0);
    let state = chat.vision.as_mut().unwrap();
    state.glide = state.glide.map(|(far, since)| {
        let ago = std::time::Duration::from_secs(500);
        (far, since.checked_sub(ago).unwrap_or(since))
    });
    assert!(matches!(chat.shown_scroll(), 0 | 5));
    chat.reset_scroll();
    assert_eq!(chat.shown_scroll(), 0);
    chat.glide_by(1, true);
    assert_eq!(chat.shown_scroll(), 1, "one line is there at once");
}

#[test]
fn a_picture_has_the_lines_from_the_oldest_down() {
    let font = font();
    let mut chat = chat(&font, look());
    say(&mut chat, &font, "<Alex> hi");
    say(&mut chat, &font, "second");
    let lines = chat.pictured(None);
    assert_eq!(lines, [1, 0]);
    let how = Plate {
        shadow: false,
        edge: true,
        back: None,
    };
    let (draws, size) = chat.picture(&font, &lines, how).unwrap();
    assert_eq!(size[1], 20);
    assert_eq!(texts(&draws).len(), 18, "eight dark copies of each");
    assert_eq!(faces(&draws), 1);
    assert!(chat.picture(&font, &[], how).is_none());
}

#[test]
fn colours_become_codes_and_corners_stay_in_the_box() {
    assert_eq!(coded(&Text::legacy("§a§lhi§r there")), "§a§lhi§r there§r");
    let GuiDraw::Triangles(fan) = rounded([0.0, 0.0, 40.0, 9.0], [6.0, 0.0], u32::MAX) else {
        panic!("not a fan");
    };
    let area: f32 = fan
        .iter()
        .map(|[a, b, c]| {
            let [a, b, c] = [a.pos, b.pos, c.pos];
            ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])) / 2.0
        })
        .sum();
    // Two corners of a square less a quarter of a circle.
    let gone = 2.0 * 36.0 * (1.0 - std::f32::consts::FRAC_PI_4);
    assert!((area - (360.0 - gone)).abs() < 1.0, "{area}");
    let mut out = Vec::new();
    icon(
        &mut out,
        [".##..##..", "", "", "", "", "", "", "", ""],
        (1, 1),
        9,
    );
    assert_eq!(out.len(), 2);
}
