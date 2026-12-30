//! The guided tour of a menu: a hole in a dark screen round what is meant, and a card beside it
//! that says what it is for. It works as PolyPlus's does (GPL-3.0, `THIRD_PARTY_NOTICES.md`).
use crate::{
    PREFS,
    canvas::{Align, BODY, CAPTION, HEADING, Rect, inset, inside},
    shell::Page,
    theme::MD,
    ui::{Event, Mouse, SLOW, Sound, Ui, id},
    widgets::Look,
};

/// One stop. `at` names what [`Ui::mark`] marked; "" is the middle of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub at: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

const fn step(at: &'static str, title: &'static str, text: &'static str) -> Step {
    Step { at, title, text }
}

struct Tour {
    /// The menu it is about, as [`Prefs::tours`](crate::Prefs) remembers it.
    of: String,
    steps: Vec<Step>,
    at: usize,
    since: Option<f64>,
}

/// Shows the tour that is on, if any, and remembers which ones were had.
#[derive(Default)]
pub struct Guide {
    tour: Option<Tour>,
}

/// It waits this long, so that the menu is seen before it is explained.
const WAIT: f64 = 0.9;
const CARD: f32 = 340.0;
const GAP: f32 = 16.0;

/// The stops of each of Vision's own menus.
fn steps(of: &str) -> &'static [Step] {
    match of {
        "mods" => {
            const {
                &[
                    step(
                        "",
                        "Welcome to Vision",
                        "Every mod of the game is in this menu. This tour shows you round in a minute. You can skip it and take it again at any time.",
                    ),
                    step(
                        "sidebar",
                        "The pages",
                        "Your mods, profiles and keybinds, your capes and skins, and how the menu itself looks.",
                    ),
                    step(
                        "search",
                        "Search everything",
                        "Finds any mod or setting by name. Ctrl + K opens it from any page.",
                    ),
                    step(
                        "mods",
                        "Your mods",
                        "Each card is a mod. Click its switch to turn it on or off, and the card to open its settings. Right click for more, like favourites.",
                    ),
                    step(
                        "edit hud",
                        "Your HUD",
                        "Opens the HUD editor, where you put things like your FPS, keystrokes or armour on the screen.",
                    ),
                    step(
                        "close",
                        "That's it",
                        "Escape or the same key that opened the menu closes it. Everything is saved on its own.",
                    ),
                ]
            }
        }
        "options" => {
            const {
                &[
                    step(
                        "page",
                        "A mod's settings",
                        "Changes work at once. An arrow beside a setting puts it back to its default, and a right click copies or pastes its value.",
                    ),
                    step(
                        "filter",
                        "Lots of settings?",
                        "Type here to see only the ones you are looking for.",
                    ),
                    step(
                        "page menu",
                        "More",
                        "Reset the whole mod, or share its settings with a friend as a short code.",
                    ),
                ]
            }
        }
        "profiles" => {
            const {
                &[
                    step(
                        "page",
                        "Profiles",
                        "A profile is a full set of settings: every mod, your HUD and your keybinds. Keep one for each way you play.",
                    ),
                    step(
                        "page tools",
                        "Make or import one",
                        "Start from the defaults, from a copy of what you have now, or from a file someone gave you.",
                    ),
                ]
            }
        }
        "keybinds" => {
            const {
                &[
                    step(
                        "page",
                        "Keybinds",
                        "Every key of the game and of your mods in one place. Click one, then press the new key. Escape clears it.",
                    ),
                    step(
                        "page tools",
                        "Two ways to see them",
                        "As a list, or on a picture of your keyboard, where you see which keys are free and which ones clash.",
                    ),
                ]
            }
        }
        "wardrobe" => {
            const {
                &[
                    step(
                        "wardrobe tabs",
                        "Your wardrobe",
                        "Capes, skins, an editor to draw your own skin, and the capes of your Minecraft account.",
                    ),
                    step(
                        "wardrobe source",
                        "Yours or new ones",
                        "Pick from your own files, or search laby.net. You can also drop a picture on this window: GIFs become moving capes.",
                    ),
                    step(
                        "wardrobe player",
                        "See it on you",
                        "What you pick is on you at once, in the world too. Only you see it, until you upload a skin to your account here.",
                    ),
                ]
            }
        }
        "packs" => {
            const {
                &[
                    step(
                        "packs tabs",
                        "Packs without a browser",
                        "Texture packs from Modrinth and shaders from Horizon's own list, all made for this version.",
                    ),
                    step(
                        "packs search",
                        "Find one",
                        "Search, or pick a look below. Get puts a pack in your folder and Use turns it on, right here.",
                    ),
                ]
            }
        }
        "fonts" => {
            const {
                &[step(
                    "fonts search",
                    "Any font you like",
                    "Every font your computer has. The one you press is the font of the whole game: menus, HUD, chat and signs. Put a font file in the folder and it is here too.",
                )]
            }
        }
        "themes" => {
            const {
                &[step(
                    "page",
                    "Themes",
                    "Press a picture and the whole game looks like it. The Minecraft ones are square and in pixels, and My theme is yours to colour.",
                )]
            }
        }
        "preferences" => {
            const {
                &[step(
                    "page",
                    "Preferences",
                    "The key that opens this menu, its size, sounds and font. Turn on the Minecraft font here if you like that look better.",
                )]
            }
        }
        "lobby" => {
            const {
                &[
                    step(
                        "",
                        "Welcome to Vision",
                        "This is your main menu. You stand in it yourself: drag to turn round, click for a hop.",
                    ),
                    step(
                        "play",
                        "Jump back in",
                        "The last world or server you played is ready here. Switch between singleplayer and multiplayer on top.",
                    ),
                    step(
                        "play button",
                        "Play",
                        "One click and you are in. Below it are the others you played, and all of them behind All.",
                    ),
                    step(
                        "nav",
                        "Everything else",
                        "Your worlds, servers and Realms, Vision's mods, and the editor for what is on your screen while you play.",
                    ),
                    step(
                        "dock",
                        "Make it yours",
                        "Show a place from your own worlds behind you, choose what is on this menu, or go back to the classic one.",
                    ),
                    step(
                        "tools",
                        "The rest",
                        "Minecraft's settings, language, friends, and quitting the game.",
                    ),
                ]
            }
        }
        "pause" => {
            const {
                &[
                    step(
                        "rows",
                        "The pause menu",
                        "Everything Minecraft has here, and where you are and for how long.",
                    ),
                    step(
                        "cards",
                        "Your cards",
                        "Your music, the time and how the game runs. Pick which ones show in Vision's preferences, under Pause menu.",
                    ),
                    step(
                        "save scene",
                        "Save this place",
                        "Liked the view? Keep it, and your main menu shows it behind you.",
                    ),
                    step(
                        "nav",
                        "Mods and HUD",
                        "Vision's mods and the HUD editor, without leaving the game.",
                    ),
                ]
            }
        }
        "editor" => {
            const {
                &[
                    step(
                        "",
                        "The HUD editor",
                        "Here you decide what is on your screen while you play, and where.",
                    ),
                    step(
                        "add",
                        "Add a HUD",
                        "Opens the list of everything there is. Click one to add it, or drag it right to where you want it.",
                    ),
                    step(
                        "",
                        "Move and size it",
                        "Drag a HUD to move it. It snaps to edges, middles and other HUDs; hold Alt to move it freely. Drag a corner to change its size.",
                    ),
                    step(
                        "",
                        "Change it",
                        "Double click a HUD for its settings: text, colours, background and when it shows. Right click for everything else.",
                    ),
                    step(
                        "style",
                        "One look for all",
                        "Changes the font, colours and corners of every HUD at once.",
                    ),
                    step(
                        "done",
                        "Finished?",
                        "Click Done or press Escape. Ctrl + Z undoes anything you did here.",
                    ),
                ]
            }
        }
        _ => &[],
    }
}

impl Page {
    pub(crate) fn tour(&self) -> &'static str {
        match self {
            Page::Mods => "mods",
            Page::Options { .. } => "options",
            Page::Profiles => "profiles",
            Page::Keybinds => "keybinds",
            Page::Wardrobe => "wardrobe",
            Page::Packs => "packs",
            Page::Themes => "themes",
            Page::Fonts => "fonts",
            Page::Preferences => "preferences",
            Page::Credits => "",
        }
    }
}

impl Guide {
    /// The tour of `of`, unless the player had it before or wants none.
    pub fn first(&mut self, of: &str) {
        self.first_with(of, steps(of).to_vec());
    }

    /// [`Self::first`] with steps of the caller's own, for the game's menus.
    pub fn first_with(&mut self, of: &str, steps: Vec<Step>) {
        let prefs = PREFS.get();
        if prefs.first_tours && !prefs.tours.iter().any(|t| t == of) {
            self.begin(of, steps);
        }
    }

    pub fn start(&mut self, of: &str) {
        self.begin(of, steps(of).to_vec());
    }

    pub fn begin(&mut self, of: &str, steps: Vec<Step>) {
        self.tour = (!steps.is_empty()).then(|| Tour {
            of: of.into(),
            steps,
            at: 0,
            since: None,
        });
    }

    /// Whether a tour covers the menu.
    pub fn is_on(&self) -> bool {
        self.tour.is_some()
    }

    /// The menu that had the tour is gone.
    pub fn gone(&mut self) {
        self.tour = None;
    }

    fn end(&mut self) {
        if let Some(tour) = self.tour.take() {
            PREFS.change(|p| {
                if !p.tours.contains(&tour.of) {
                    p.tours.push(tour.of);
                }
            });
        }
    }

    /// Takes the keys while a tour shows.
    pub fn keys(&mut self, events: &mut Vec<Event>, now: f64) {
        let Some(tour) = &mut self.tour else {
            return;
        };
        let wait = if PREFS.get().motion { WAIT } else { 0.0 };
        if tour.since.is_none_or(|since| now - since < wait) {
            return;
        }
        let mut ended = false;
        for event in events.iter() {
            let Event::Key { name, .. } = event else {
                continue;
            };
            match name.trim_start_matches("key.keyboard.") {
                "escape" => ended = true,
                "enter" | "right" | "space" => {
                    tour.at += 1;
                    ended |= tour.at >= tour.steps.len();
                }
                "left" => tour.at = tour.at.saturating_sub(1),
                _ => {}
            }
        }
        events.retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_) | Event::Scroll(_)));
        if ended {
            self.end();
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let Some(tour) = &mut self.tour else {
            return;
        };
        let since = *tour.since.get_or_insert_with(|| {
            ui.mem.restart(id("tour in"));
            ui.now
        });
        if ui.motion && ui.now - since < WAIT {
            return;
        }
        // What isn't on the screen is not explained.
        while tour.at < tour.steps.len() && {
            let at = tour.steps[tour.at].at;
            !at.is_empty() && !ui.mem.marks.contains_key(at)
        } {
            tour.at += 1;
        }
        let Some(step) = tour.steps.get(tour.at).copied() else {
            return self.end();
        };
        let (at, count) = (tour.at, tour.steps.len());
        let [bx, by, bw, bh] = ui.bounds;
        let middle = (bx + bw / 2.0, by + bh / 2.0);
        let hole = match ui.mem.marks.get(step.at) {
            Some(rect) => crate::canvas::overlap(inset(*rect, -8.0), inset(ui.bounds, 2.0)),
            None => [middle.0, middle.1, 0.0, 0.0],
        };
        let mut moved = [0.0; 4];
        for (i, to) in hole.into_iter().enumerate() {
            moved[i] = ui.ease_from(id(("tour hole", i)), to, to, SLOW);
        }
        let hole = moved;
        let lines = ui.c.wrap(step.text, CARD - 40.0, BODY);
        let h = 118.0 + lines.len() as f32 * 20.0;
        let card = beside(hole, (CARD, h), ui.bounds, step.at.is_empty());
        let t = ui.ease_from(id("tour in"), 0.0, 1.0, 0.45);
        let (mut next, mut skip, mut back) = (false, false, false);
        let everywhere = [-1e5, -1e5, 2e5, 2e5];
        ui.above(everywhere, |ui| {
            ui.faded(t, |ui| {
                scrim(ui, hole);
                if hole[2] > 1.0 {
                    ui.c.border(hole, MD, ui.t.accent);
                }
                ui.sheet(card);
                let [x, y, w, h] = card;
                let count = format!("Tour  ·  {} of {count}", at + 1);
                let ink = ui.t.muted;
                ui.text(&count, (x + 20.0, y + 22.0), CAPTION, Align::Left, ink);
                let ink = ui.t.text;
                ui.text(step.title, (x + 20.0, y + 45.0), HEADING, Align::Left, ink);
                for (i, line) in lines.iter().enumerate() {
                    let at = (x + 20.0, y + 72.0 + i as f32 * 20.0);
                    ui.text(line, at, BODY, Align::Left, ui.t.muted);
                }
                let row = y + h - 46.0;
                let button = [x + 14.0, row, 96.0, 32.0];
                skip = ui.button(
                    id("tour skip"),
                    button,
                    "Skip tour",
                    None,
                    Look::Ghost,
                    true,
                );
                let last = at + 1 == tour.steps.len();
                let button = [x + w - 100.0, row, 84.0, 32.0];
                let label = if last { "Done" } else { "Next" };
                next = ui.button(id("tour next"), button, label, None, Look::Primary, true);
                if at > 0 {
                    let button = [x + w - 182.0, row, 74.0, 32.0];
                    back = ui.button(id("tour back"), button, "Back", None, Look::Plain, true);
                }
            });
        });
        if back {
            tour.at -= 1;
        }
        if next {
            tour.at += 1;
        }
        if skip || tour.at >= tour.steps.len() {
            ui.mem.sound(Sound::On);
            self.end();
        } else if ui.pressed(Mouse::Left) && !inside(card, ui.mouse) && hole[2] > 1.0 {
            // Nothing under it can be used: a click there only brings the card to mind.
            ui.mem.restart(id("tour in"));
        }
    }
}

/// The dark over everything but `hole`, whose corners are round.
fn scrim(ui: &mut Ui, hole: Rect) {
    let dark = 0x9900_0000;
    // All of the screen, wherever the window ends.
    let [bx, by, bw, bh] = inset(ui.bounds, -4000.0);
    let [x, y, w, h] = hole;
    if w <= 1.0 {
        return ui.c.rect([bx, by, bw, bh], 0.0, dark);
    }
    let (right, bottom) = (x + w, y + h);
    ui.c.rect([bx, by, bw, y - by], 0.0, dark);
    ui.c.rect([bx, bottom, bw, by + bh - bottom], 0.0, dark);
    ui.c.rect([bx, y, x - bx, h], 0.0, dark);
    ui.c.rect([right, y, bx + bw - right, h], 0.0, dark);
    // The corners between the round of the hole and the square of the rest.
    let r = (MD * ui.c.round).min(w / 2.0).min(h / 2.0);
    if r < 1.0 {
        return;
    }
    let corners = [
        ((x, y), (x + r, y + r), 2.0),
        ((right, y), (right - r, y + r), 3.0),
        ((right, bottom), (right - r, bottom - r), 0.0),
        ((x, bottom), (x + r, bottom - r), 1.0),
    ];
    for (corner, centre, quarter) in corners {
        let mut last = None;
        for i in 0..=6 {
            let turn = (quarter + i as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
            let point = (centre.0 + r * turn.cos(), centre.1 + r * turn.sin());
            if let Some(last) = last {
                ui.c.triangle(corner, last, point, dark);
            }
            last = Some(point);
        }
    }
}

/// The card's place: beside the hole where there is room, else over the bottom of it.
fn beside(hole: Rect, (w, h): (f32, f32), bounds: Rect, middle: bool) -> Rect {
    let [bx, by, bw, bh] = inset(bounds, 12.0);
    let [x, y, hw, hh] = hole;
    let (cx, cy) = (x + hw / 2.0, y + hh / 2.0);
    if middle {
        return [cx - w / 2.0, cy - h / 2.0, w, h];
    }
    let most = ((bx + bw - w).max(bx), (by + bh - h).max(by));
    let (across, down) = (
        (cx - w / 2.0).clamp(bx, most.0),
        (cy - h / 2.0).clamp(by, most.1),
    );
    let places = [
        (x + hw + GAP, down),
        (x - GAP - w, down),
        (across, y + hh + GAP),
        (across, y - GAP - h),
    ];
    let fits = |(x, y): &(f32, f32)| *x >= bx && *y >= by && *x <= most.0 && *y <= most.1;
    let (x, y) = places
        .into_iter()
        .find(fits)
        .unwrap_or((across, (y + hh - h - GAP).clamp(by, most.1)));
    [x, y, w, h]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_keeps_out_of_the_hole() {
        let bounds = [0.0, 0.0, 1391.0, 700.0];
        let (w, h) = (CARD, 180.0);
        for hole in [
            [10.0, 10.0, 260.0, 680.0],
            [300.0, 90.0, 200.0, 40.0],
            [1300.0, 20.0, 40.0, 40.0],
            [400.0, 600.0, 300.0, 50.0],
        ] {
            let card = beside(hole, (w, h), bounds, false);
            let both = crate::canvas::overlap(card, hole);
            assert!(both[2] <= 0.0 || both[3] <= 0.0, "{hole:?} {card:?}");
            assert!(card[0] >= 0.0 && card[1] >= 0.0);
            assert!(card[0] + w <= bounds[2] && card[1] + h <= bounds[3]);
        }
        // No room anywhere: still on the screen.
        let card = beside([20.0, 20.0, 1350.0, 660.0], (w, h), bounds, false);
        assert!(card[1] + h <= 700.0 && card[0] >= 0.0);
    }

    #[test]
    fn every_page_has_a_tour() {
        for of in [
            "mods",
            "options",
            "profiles",
            "keybinds",
            "themes",
            "preferences",
            "editor",
            "lobby",
            "pause",
        ] {
            assert!(!steps(of).is_empty(), "{of}");
        }
    }
}
