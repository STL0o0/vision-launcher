//! The parts of Minecraft's own HUD, for the game that draws them (`vision_hud::vanilla`).
use crate::{VISION, Vision};
use vision_hud::{
    canvas::Rect,
    vanilla::{Fix, Part, Which},
};

fn ask<T>(what: impl FnOnce(&mut Vision) -> T) -> Option<T> {
    VISION.with_borrow_mut(|vision| vision.as_mut().map(what))
}

/// The game starts on its HUD.
pub fn begin_parts() {
    ask(|v| {
        let editing = v.is_editing();
        v.play.stage.parts.begin(editing);
    });
}

/// Whether every part is as the game has it and nobody edits them, so that there is nothing to do.
pub fn parts_plain() -> bool {
    ask(|v| v.play.stage.parts.plain()).unwrap_or(true)
}

/// Whether the HUD editor is open, which shows the parts there is nothing in as well.
pub fn editing() -> bool {
    ask(|v| v.is_editing()).unwrap_or(false)
}

/// The part `which`; none when the player hid it.
pub fn part(which: Which) -> Option<Part> {
    match ask(|v| v.play.stage.parts.part(which)) {
        Some(part) => part,
        None => Some(Part::plain(which)),
    }
}

/// Whether `which` was drawn this frame.
pub fn drew(which: Which) -> bool {
    ask(|v| v.play.stage.parts.drew(which)).unwrap_or(false)
}

/// Where `part` goes, which the game has at `own` on a `screen` of GUI pixels, each `gui` of the
/// window's. `how`: how much smaller it is made, and whether it is an example for the editor.
pub fn fix(part: &Part, own: Rect, (screen, gui): ((f32, f32), f32), how: (f32, bool)) -> Fix {
    let fix = ask(|v| v.play.stage.fix(part, own, (screen, gui), how));
    fix.unwrap_or(Fix::none(own))
}
