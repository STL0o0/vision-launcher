//! A flat bar in place of the hotbar's picture, with numbers or keys on its slots. A port of
//! REDACTION's Blackbar (Polyfrost, GPL-3.0).
use crate::snow::faded;
use horizon_client_render::{
    hud_layout::{GuiDraw, PoseOp},
    text::Text,
};
use std::{sync::Mutex, time::Instant};
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    pub enum Spot {
        TopLeft "top_left" "Top left",
        TopRight "top_right" "Top right",
        BottomLeft "bottom_left" "Bottom left",
        BottomRight "bottom_right" "Bottom right",
        Center "center" "Center",
        Top "top" "Top center",
        Bottom "bottom" "Bottom center",
        Left "left" "Center left",
        Right "right" "Center right",
    }
}

const BAR: Colour = Colour::new(0x4000_0000).with_gradient(0x8000_0000);
const CHOSEN: Colour = Colour::new(0x80FF_FFFF).with_gradient(0xFFFF_FFFF);

settings! {
    pub struct BlackBar in BLACK_BAR = ("black_bar", "Black Bar",
        "A flat bar in place of the hotbar's picture, with numbers or keys on its slots.",
        Category::Hud, "enabled", icon = "minus") {
        enabled: bool = false => Opt::switch("Enabled").about("Draws a flat bar instead of the hotbar's picture.").at("Bar", "Bar"),
        colour: Colour = BAR => Opt::colour("Bar colour").about("May be a gradient.").at("Bar", "Bar").needs("enabled"),
        fit: bool = false => Opt::switch("Fit to hotbar")
            .about("As wide as the hotbar rather than the whole screen. A hotbar moved in the HUD editor always has it so.")
            .at("Bar", "Bar").needs("enabled"),
        hide: bool = true => Opt::switch("Hide in chat").about("The bar slides away while the chat is open.").at("Bar", "Bar").needs("enabled"),
        hide_all: bool = true => Opt::switch("Hide fully").about("The items slide away with it.").at("Bar", "Bar").needs("enabled").needs("hide"),
        chosen: Colour = CHOSEN => Opt::colour("Selection colour").about("May be a gradient.").at("Bar", "Selection").needs("enabled"),
        narrow: bool = false => Opt::switch("Slot sized selection").about("The selection is exactly one slot wide.").at("Bar", "Selection").needs("enabled"),
        smooth: bool = true => Opt::switch("Smooth selection").about("The selection slides from slot to slot.").at("Bar", "Selection").needs("enabled"),
        speed: f32 = 20.0 => Opt::slider("Animation speed", 5.0, 100.0).step(1.0)
            .about("Of the selection and of hiding.").at("Bar", "Selection").needs("enabled"),
        dividers: bool = false => Opt::switch("Slot dividers").at("Bar", "Dividers").needs("enabled"),
        divider_colour: Colour = Colour::new(0x80FF_FFFF) => Opt::colour("Divider colour").about("May be a gradient.").at("Bar", "Dividers").needs("enabled").needs("dividers"),
        thickness: f32 = 0.5 => Opt::slider("Divider thickness", 0.25, 4.0).step(0.25).at("Bar", "Dividers").needs("enabled").needs("dividers"),
        height: f32 = 11.0 => Opt::slider("Divider height", 1.0, 22.0).step(1.0).at("Bar", "Dividers").needs("enabled").needs("dividers"),
        behind: bool = false => Opt::switch("Dividers behind bar").about("The bar's colour tints them.").at("Bar", "Dividers").needs("enabled").needs("dividers"),
        over: bool = false => Opt::switch("Always show dividers").about("Draws them over the selection rather than hiding those it covers.").at("Bar", "Dividers").needs("enabled").needs("dividers"),

        numbers: bool = false => Opt::switch("Slot numbers").about("Works with Minecraft's own hotbar too.").at("Slot numbers", "Labels"),
        keys: bool = true => Opt::switch("Show keybinds").about("The key of each slot instead of its number.").at("Slot numbers", "Labels").needs("numbers"),
        short: bool = true => Opt::switch("Short key names").about("Left Shift is LS, Mouse 4 is M4.").at("Slot numbers", "Labels").needs("numbers").needs("keys"),
        spot: Spot = Spot::TopLeft => Opt::dropdown("Position", Spot::CHOICES).at("Slot numbers", "Look").needs("numbers"),
        scale: f32 = 1.0 => Opt::slider("Scale", 0.5, 2.0).step(0.05).at("Slot numbers", "Look").needs("numbers"),
        ink: Colour = Colour::WHITE => Opt::colour("Colour").at("Slot numbers", "Look").needs("numbers"),
        shadow: bool = false => Opt::switch("Text shadow").at("Slot numbers", "Look").needs("numbers"),
        under: bool = false => Opt::switch("Behind items").at("Slot numbers", "Look").needs("numbers"),
    }
}

const WIDTH: f32 = 182.0;
const HEIGHT: f32 = 22.0;
const PITCH: f32 = 20.0;
/// How far down the bar is when it is hidden.
const HIDDEN: f32 = HEIGHT + 2.0;

/// Where the bar is drawn.
pub struct Moment {
    pub screen: [i32; 2],
    /// A window pixel, in GUI pixels.
    pub pixel: f32,
    pub selected: i32,
    /// The side the off hand is on.
    pub offhand: Option<Side>,
    pub chat: bool,
    /// The bar is not at its own place, and can't reach the sides of the screen.
    pub moved: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
}

/// What moves: the selection, in slots, and how far the bar is down.
struct Moves {
    slot: f32,
    down: f32,
    since: Option<Instant>,
}

static MOVES: Mutex<Moves> = Mutex::new(Moves {
    slot: 0.0,
    down: 0.0,
    since: None,
});

impl Moves {
    fn step(&mut self, set: &BlackBar, selected: f32, chat: bool, now: Instant) {
        let to = if chat && set.hide { HIDDEN } else { 0.0 };
        let ease = match self.since.replace(now) {
            Some(since) => 1.0 - (-now.duration_since(since).as_secs_f32() * set.speed).exp(),
            None => {
                self.down = to;
                self.slot = selected;
                1.0
            }
        };
        self.slot = match set.smooth {
            true => self.slot + (selected - self.slot) * ease,
            false => selected,
        };
        self.down += (to - self.down) * ease;
        // Close enough, so that a still bar stays on its pixels.
        if (to - self.down).abs() < 0.02 {
            self.down = to;
        }
        if (selected - self.slot).abs() < 0.002 {
            self.slot = selected;
        }
    }
}

fn name(draw: &GuiDraw) -> &str {
    match draw {
        GuiDraw::Sprite { sprite, .. } => sprite.strip_prefix("minecraft:").unwrap_or(sprite),
        _ => "",
    }
}

/// `rect` from `colour`'s start at the top to its end at the bottom.
fn fill([x, y, w, h]: [f32; 4], colour: &Colour, alpha: f32, out: &mut Vec<GuiDraw>) {
    out.extend([
        GuiDraw::Push(vec![PoseOp::Translate(x, y), PoseOp::Scale(w, h)]),
        GuiDraw::FillGradient {
            x0: 0,
            y0: 0,
            x1: 1,
            y1: 1,
            top: faded(colour.now(), alpha),
            bottom: faded(colour.along(1.0), alpha),
        },
        GuiDraw::Pop,
    ]);
}

/// The dividers' left sides, for the ones the selection at `chosen` doesn't cover.
fn divided(left: f32, chosen: Option<(f32, f32)>, width: f32) -> impl Iterator<Item = f32> {
    (1..=8)
        .map(move |slot| left + slot as f32 * PITCH + 1.0 - width / 2.0)
        .filter(move |x| chosen.is_none_or(|(from, wide)| x + width <= from || *x >= from + wide))
}

/// The bar with its top at `y` and its selection at the left end `chosen`.
fn layers(
    set: &BlackBar,
    m: &Moment,
    (chosen, y): (Option<f32>, f32),
    alpha: f32,
    out: &mut Vec<GuiDraw>,
) {
    let left = (m.screen[0] / 2) as f32 - WIDTH / 2.0;
    let (wide, inset) = size(set);
    let dividers = |now: bool, out: &mut Vec<GuiDraw>| {
        if !(now && set.dividers) {
            return;
        }
        let width = set.thickness.max(m.pixel);
        let top = y + (HEIGHT - set.height) / 2.0;
        let covered = chosen.filter(|_| !set.over).map(|x| (x, wide));
        for x in divided(left, covered, width) {
            let rect = [x, top, width, set.height];
            fill(rect, &set.divider_colour, alpha, out);
        }
    };
    dividers(set.behind, out);
    let across = match set.fit || m.moved {
        true => [left + inset, WIDTH - 2.0 * inset],
        false => [0.0, m.screen[0] as f32],
    };
    fill([across[0], y, across[1], HEIGHT], &set.colour, alpha, out);
    dividers(!set.behind && !set.over, out);
    if let Some(x) = chosen {
        fill([x, y, wide, HEIGHT], &set.chosen, alpha, out);
    }
    dividers(!set.behind && set.over, out);
}

/// How wide the selection is, and how far in from the hotbar's own.
fn size(set: &BlackBar) -> (f32, f32) {
    let wide = if set.narrow { PITCH } else { HEIGHT };
    (wide, (HEIGHT - wide) / 2.0)
}

/// Puts the bar in the place of the pictures in the hotbar's `draws`. How far down the items are to
/// be drawn, which `draws` already are otherwise.
pub fn hotbar(m: &Moment, draws: &mut Vec<GuiDraw>) -> f32 {
    let set = BLACK_BAR.get();
    if !set.enabled {
        return 0.0;
    }
    let mut moves = MOVES.lock().unwrap_or_else(|e| e.into_inner());
    moves.step(&set, m.selected as f32, m.chat, Instant::now());
    let (slot, down) = (moves.slot, moves.down);
    drop(moves);
    draws.retain(|d| {
        !matches!(name(d), "hud/hotbar" | "hud/hotbar_selection")
            && !name(d).starts_with("hud/hotbar_offhand_")
    });
    let shift = if set.hide_all { down } else { 0.0 };
    let mut out = Vec::with_capacity(draws.len() + 16);
    if down < HEIGHT {
        let left = (m.screen[0] / 2) as f32 - WIDTH / 2.0;
        let y = m.screen[1] as f32 - HEIGHT + down;
        let chosen = left + slot * PITCH + size(&set).1;
        layers(&set, m, (Some(chosen), y), 1.0, &mut out);
        if let Some(side) = m.offhand.filter(|_| set.fit || m.moved) {
            let x = match side {
                Side::Left => left - 7.0 - HEIGHT,
                Side::Right => left + WIDTH + 7.0,
            };
            fill([x, y, HEIGHT, HEIGHT], &set.colour, 1.0, &mut out);
        }
    }
    if shift != 0.0 {
        out.push(GuiDraw::Push(vec![PoseOp::Translate(0.0, shift)]));
        out.append(draws);
        out.push(GuiDraw::Pop);
    } else {
        out.append(draws);
    }
    *draws = out;
    shift
}

/// The same for the hotbar a spectator's menu is.
pub fn spectator(m: &Moment, draws: &mut Vec<GuiDraw>) {
    let set = BLACK_BAR.get();
    let place = draws.iter().find_map(|d| match d {
        GuiDraw::Sprite { y, color, .. } if name(d) == "hud/hotbar" => {
            Some((*y as f32, (color >> 24) as f32 / 255.0))
        }
        _ => None,
    });
    let Some((y, alpha)) = place.filter(|_| set.enabled) else {
        return;
    };
    let chosen = draws.iter().find_map(|d| match d {
        GuiDraw::Sprite { x, .. } if name(d) == "hud/hotbar_selection" => {
            Some((x + 1) as f32 + size(&set).1)
        }
        _ => None,
    });
    draws.retain(|d| !matches!(name(d), "hud/hotbar" | "hud/hotbar_selection"));
    let mut out = Vec::new();
    layers(&set, m, (chosen, y), alpha, &mut out);
    out.append(draws);
    *draws = out;
}

/// Whether the slots have labels, and behind the items.
pub fn labels() -> Option<bool> {
    let set = BLACK_BAR.get();
    let seen = set.numbers && set.ink.now() >> 24 >= 4;
    seen.then_some(set.under)
}

/// The slots' labels, `down` from their place. `key` has the name of a slot's key, empty without
/// one, and `width` how far a text goes.
pub fn label(
    [w, h]: [i32; 2],
    down: f32,
    key: impl Fn(usize) -> String,
    width: impl Fn(&Text) -> i32,
) -> Vec<GuiDraw> {
    let set = BLACK_BAR.get();
    let mut out = Vec::new();
    for slot in 0..9 {
        let text = match (set.keys, set.short) {
            (false, _) => (slot + 1).to_string(),
            (true, false) => key(slot),
            (true, true) => short(&key(slot)),
        };
        if text.is_empty() {
            continue;
        }
        let text = Text::literal(text);
        let at = [
            (w / 2) as f32 - WIDTH / 2.0 + slot as f32 * PITCH + 3.0,
            h as f32 - HEIGHT + 3.0 + down,
        ];
        let [x, y, in_x, in_y] = place(set.spot, at, width(&text));
        out.extend([
            GuiDraw::Push(vec![
                PoseOp::Translate(x, y),
                PoseOp::Scale(set.scale, set.scale),
                PoseOp::Translate(in_x, in_y),
            ]),
            GuiDraw::Text {
                text,
                x: 0,
                y: 0,
                color: set.ink.now(),
                shadow: set.shadow,
            },
            GuiDraw::Pop,
        ]);
    }
    out
}

/// Where a label goes in the slot at `at`, and what of itself is there.
fn place(spot: Spot, [x, y]: [f32; 2], advance: i32) -> [f32; 4] {
    const SLOT: f32 = 16.0;
    const DIGIT: f32 = 7.0;
    const ACROSS: [f32; 9] = [0.0, 1.0, 0.0, 1.0, 0.5, 0.5, 0.5, 0.0, 1.0];
    const DOWN: [f32; 9] = [0.0, 0.0, 1.0, 1.0, 0.5, 0.0, 1.0, 0.5, 0.5];
    let (across, down) = (ACROSS[spot as usize], DOWN[spot as usize]);
    let width = (advance - 1).max(0) as f32;
    [
        x + SLOT * across,
        y + SLOT * down,
        -width * across,
        -DIGIT * down,
    ]
}

/// A key's name in three letters or fewer, when it can be.
fn short(name: &str) -> String {
    const KNOWN: [(&str, &str); 11] = [
        ("space", "Spc"),
        ("backspace", "Bsp"),
        ("back", "Bsp"),
        ("escape", "Esc"),
        ("enter", "Ent"),
        ("return", "Ent"),
        ("left button", "LMB"),
        ("right button", "RMB"),
        ("middle button", "M3"),
        ("button 4", "M4"),
        ("button 5", "M5"),
    ];
    let lower = name.to_lowercase();
    if let Some((_, short)) = KNOWN.iter().find(|(known, _)| *known == lower) {
        return (*short).to_owned();
    }
    let number = |word: &str| word.chars().all(|c| c.is_ascii_digit());
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() > 1 {
        let first = |word: &&str| match number(word) {
            true => (*word).to_owned(),
            false => word.chars().take(1).flat_map(char::to_uppercase).collect(),
        };
        return words.iter().map(first).collect();
    }
    let letters = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let start = |n: usize| name.chars().take(n).collect::<String>();
    match letters.len() {
        n if n > 0 && n < name.len() => start(1) + &name[n..],
        _ => start(3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn keys_have_short_names() {
        let all = [
            ("Space", "Spc"),
            ("Left Shift", "LS"),
            ("Mouse 4", "M4"),
            ("Button 4", "M4"),
            ("Keypad 7", "K7"),
            ("F12", "F12"),
            ("Tab", "Tab"),
            ("1", "1"),
            ("12", "12"),
            ("Insert", "Ins"),
            ("", ""),
        ];
        for (name, wanted) in all {
            assert_eq!(short(name), wanted, "{name}");
        }
    }

    #[test]
    fn labels_sit_where_they_are_put() {
        let at = [100.0, 200.0];
        assert_eq!(place(Spot::TopLeft, at, 6), [100.0, 200.0, 0.0, 0.0]);
        assert_eq!(place(Spot::BottomRight, at, 6), [116.0, 216.0, -5.0, -7.0]);
        assert_eq!(place(Spot::Center, at, 6), [108.0, 208.0, -2.5, -3.5]);
    }

    #[test]
    fn the_selection_hides_the_dividers_it_covers() {
        // The third slot's selection covers the lines on both its sides.
        let chosen = Some((40.0, HEIGHT));
        assert_eq!(divided(0.0, None, 0.5).count(), 8);
        assert_eq!(divided(0.0, chosen, 0.5).count(), 6);
        // One slot wide it ends where the lines are.
        assert_eq!(divided(0.0, Some((41.0, PITCH)), 0.5).count(), 6);
    }

    #[test]
    fn the_bar_slides_away_and_the_selection_follows() {
        let set = BlackBar {
            enabled: true,
            ..Default::default()
        };
        let mut moves = Moves {
            slot: 0.0,
            down: 0.0,
            since: None,
        };
        let start = Instant::now();
        moves.step(&set, 4.0, false, start);
        assert_eq!((moves.slot, moves.down), (4.0, 0.0));
        moves.step(&set, 8.0, true, start + Duration::from_millis(20));
        assert!(moves.slot > 4.0 && moves.slot < 8.0 && moves.down > 0.0 && moves.down < HIDDEN);
        moves.step(&set, 8.0, true, start + Duration::from_secs(9));
        assert_eq!((moves.slot, moves.down), (8.0, HIDDEN));
    }

    #[test]
    fn the_whole_bar_is_drawn_from_the_bottom_up() {
        let set = BlackBar {
            dividers: true,
            ..Default::default()
        };
        let m = Moment {
            screen: [480, 270],
            pixel: 0.25,
            selected: 0,
            offhand: None,
            chat: false,
            moved: false,
        };
        let rects = |set: &BlackBar| {
            let mut out = Vec::new();
            layers(set, &m, (Some(149.0), 248.0), 1.0, &mut out);
            out.iter()
                .filter_map(|d| match d {
                    GuiDraw::Push(ops) => match ops[..] {
                        [PoseOp::Translate(x, _), PoseOp::Scale(w, _)] => Some((x, w)),
                        _ => None,
                    },
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let all = rects(&set);
        assert_eq!(all[0], (0.0, 480.0));
        assert_eq!(all.last(), Some(&(149.0, 22.0)));
        assert_eq!(all.len(), 1 + 7 + 1);
        let fitted = BlackBar {
            fit: true,
            narrow: true,
            dividers: false,
            ..set
        };
        assert_eq!(rects(&fitted)[0], (150.0, 180.0));
    }
}
