//! What Live POV puts over the game: the question with its two answers, the small picture, which
//! can be moved and resized while the mouse is free, and the sign that somebody watches.
use crate::{LIVE_POV, PATIENCE, Stage, State, state};
use horizon_client_render::hud::{HudAtlas, HudBatch};
use vision_config::{Module, Value};
use vision_hud::canvas::{Align, BODY, Canvas, LABEL, Place, Rect, SMALL, Slant, fade, inside};

/// The menu's colours.
#[derive(Clone, Copy, Debug)]
pub struct Inks {
    pub sheet: u32,
    pub control: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub round: f32,
}

pub struct Screen<'a> {
    pub batch: &'a mut HudBatch,
    pub atlas: &'a HudAtlas,
    /// Window pixels to a GUI pixel.
    pub gui: f32,
    pub inks: Inks,
    /// Where the mouse is, in GUI pixels, while it is free.
    pub mouse: Option<(f32, f32)>,
    /// Vision's own menu is open, which the picture would cover.
    pub menu: bool,
    /// A key's name for the player.
    pub key: &'a dyn Fn(&vision_config::keybind::Keybind) -> String,
}

const LIVE: u32 = 0xFFF0_4747;
const GRIP: f32 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    /// The picture, where it was taken.
    Picture((f32, f32)),
    /// Its corner.
    Corner,
}

/// What can be clicked, in design pixels as it was drawn last, and what is held.
#[derive(Default)]
pub struct Hand {
    place: Option<Place>,
    pub(crate) yes: Option<Rect>,
    pub(crate) no: Option<Rect>,
    pub(crate) picture: Option<Rect>,
    screen: (f32, f32),
    held: Option<Held>,
}

/// Where a picture as wide as `wide` of the screen goes, with its middle at `x, y` of the room there is.
fn place((sw, sh): (f32, f32), shape: f32, (x, y): (f32, f32), wide: f32) -> Rect {
    let w = (sw * wide).min(sh * 0.9 * shape).max(120.0);
    let h = w / shape;
    [(sw - w).max(0.0) * x.clamp(0.0, 1.0), (sh - h).max(0.0) * y.clamp(0.0, 1.0), w, h]
}

fn part(at: f32, room: f32) -> f32 {
    if room > 1.0 { (at / room).clamp(0.0, 1.0) } else { 0.5 }
}

fn put(key: &str, value: f32) {
    LIVE_POV.set(key, Value::Number(f64::from(value)));
}

pub fn draw(screen: Screen) {
    state(|s| draw_all(s, screen));
}

/// Whether there is anything to draw, so that the HUD isn't held over.
pub fn moves() -> bool {
    LIVE_POV.get().enabled && state(|s| s.watch.is_some() || s.share.is_some() || asks(s))
}

fn asks(s: &State) -> bool {
    s.asking.as_ref().is_some_and(|a| a.name.is_some())
}

fn draw_all(s: &mut State, screen: Screen) {
    let Screen { batch, atlas, gui, inks, mouse, menu, key } = screen;
    let window = (batch.width * gui, batch.height * gui);
    let scale = (window.1 / 1080.0).clamp(0.6, 3.0) / gui;
    let place = Place { origin: (0.0, 0.0), scale, gui };
    let size = (batch.width / scale, batch.height / scale);
    let mouse = mouse.map(|m| place.to_design(m));
    let mut c = Canvas { batch, atlas, place, alpha: 1.0, round: inks.round, slant: Slant::default() };
    (s.hand.place, s.hand.screen) = (Some(place), size);
    (s.hand.yes, s.hand.no, s.hand.picture) = (None, None, None);
    if menu {
        s.hand.held = None;
    } else {
        picture(s, &mut c, &inks, size, mouse);
    }
    sign(s, &mut c, &inks, size, key);
    // Keys go to the menu while one is open; there the buttons are clicked.
    let name = |bind: &vision_config::keybind::Keybind| (!menu && bind.is_bound()).then(|| key(bind));
    question(s, &mut c, &inks, size, mouse, &name);
}

fn sheet(c: &mut Canvas, inks: &Inks, rect: Rect) {
    c.rect(rect, 14.0, inks.sheet | 0xF000_0000);
    c.border(rect, 14.0, inks.border);
}

fn question(s: &mut State, c: &mut Canvas, inks: &Inks, (w, _): (f32, f32), mouse: Option<(f32, f32)>, key: &dyn Fn(&vision_config::keybind::Keybind) -> Option<String>) {
    let Some(asking) = &s.asking else { return };
    let Some(name) = &asking.name else { return };
    let set = LIVE_POV.get();
    let rect = [(w - 430.0) / 2.0, 70.0, 430.0, 132.0];
    sheet(c, inks, rect);
    let [x, y, ..] = rect;
    c.icon("eye", (x + 30.0, y + 30.0), 20.0, inks.accent);
    let title = c.fit(&format!("{name} wants to watch your game"), 360.0, LABEL);
    c.text(&title, (x + 52.0, y + 30.0), LABEL, Align::Left, inks.text);
    let direct = asking.direct && !set.hide;
    let about = match (set.hud, direct) {
        (true, true) => "With your HUD and chat. You will see each other's IP address.",
        (true, false) => "With your HUD and chat.",
        (false, true) => "Without your HUD and chat. You will see each other's IP address.",
        (false, false) => "Without your HUD and chat.",
    };
    c.text(about, (x + 20.0, y + 56.0), SMALL, Align::Left, inks.muted);
    let at = [20.0, 220.0].map(|dx| [x + dx, y + 78.0, 190.0, 36.0]);
    let buttons = [("Accept", &set.yes, at[0]), ("Decline", &set.no, at[1])];
    (s.hand.yes, s.hand.no) = (Some(at[0]), Some(at[1]));
    for (i, (label, bind, at)) in buttons.into_iter().enumerate() {
        let (fill, ink) = if i == 0 { (inks.accent, inks.on_accent) } else { (inks.control, inks.text) };
        c.rect(at, 8.0, fill);
        if mouse.is_some_and(|m| inside(at, m)) {
            c.rect(at, 8.0, 0x22FF_FFFF);
        }
        let label = key(bind).map_or_else(|| label.to_owned(), |key| format!("{label}  ({key})"));
        c.text(&label, (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0), BODY, Align::Centre, ink);
    }
    // How long it still waits.
    let left = 1.0 - (asking.since.elapsed().as_secs_f32() / PATIENCE.as_secs_f32()).clamp(0.0, 1.0);
    c.rect([x + 14.0, y + 128.0, 402.0 * left, 2.0], 1.0, inks.accent);
}

/// Always there while somebody watches, also where the HUD is hidden.
fn sign(s: &State, c: &mut Canvas, inks: &Inks, (w, _): (f32, f32), key: &dyn Fn(&vision_config::keybind::Keybind) -> String) {
    let Some(share) = &s.share else { return };
    let live = matches!(share.stage, Stage::Live(_));
    let set = LIVE_POV.get();
    let mut text = if live { format!("{} is watching", share.name) } else { share.stage.says(&share.got) };
    if set.stop.is_bound() {
        text += &format!("  ·  {} to stop", key(&set.stop));
    }
    let wide = c.width(&text, SMALL) + 42.0;
    let rect = [(w - wide) / 2.0, 8.0, wide, 26.0];
    c.rect(rect, 13.0, inks.sheet | 0xE000_0000);
    c.border(rect, 13.0, inks.border);
    c.circle((rect[0] + 16.0, rect[1] + 13.0), 4.5, if live { LIVE } else { inks.muted });
    c.text(&text, (rect[0] + 28.0, rect[1] + 13.0), SMALL, Align::Left, inks.text);
}

fn picture(s: &mut State, c: &mut Canvas, inks: &Inks, size: (f32, f32), mouse: Option<(f32, f32)>) {
    let Some(watch) = &s.watch else {
        s.hand.held = None;
        return;
    };
    let shape = watch.photo.as_ref().map_or(16.0 / 9.0, |p| p.width as f32 / p.height.max(1) as f32);
    let set = LIVE_POV.get();
    let rect = place(size, shape, (set.x, set.y), set.wide);
    let [x, y, w, h] = rect;
    c.rect([x - 2.0, y - 2.0, w + 4.0, h + 4.0], 4.0, inks.sheet | 0xFF00_0000);
    match &watch.photo {
        Some(photo) => c.photo(photo, [0.0, 0.0, 1.0, 1.0], rect, !0),
        None => {
            let says = watch.stage.says(&watch.got);
            c.icon("eye", (x + w / 2.0, y + h / 2.0 - 12.0), 24.0, inks.muted);
            c.text(&says, (x + w / 2.0, y + h / 2.0 + 14.0), SMALL, Align::Centre, inks.muted);
        }
    }
    let name = c.fit(&watch.name, w - 50.0, SMALL);
    let wide = c.width(&name, SMALL) + 34.0;
    c.rect([x + 8.0, y + 8.0, wide, 22.0], 11.0, 0xB010_1216);
    let live = matches!(watch.stage, Stage::Live(_));
    c.circle((x + 20.0, y + 19.0), 4.0, if live { LIVE } else { 0xFF9A_A0AC });
    c.text(&name, (x + 30.0, y + 19.0), SMALL, Align::Left, 0xFFFF_FFFF);
    s.hand.picture = Some(rect);
    if let Some(mouse) = mouse {
        let over = s.hand.held.is_some() || inside(rect, mouse);
        c.border(rect, 2.0, if over { inks.accent } else { fade(inks.accent, 0.4) });
        let (right, bottom) = (x + w, y + h);
        c.triangle((right, bottom - GRIP), (right, bottom), (right - GRIP, bottom), if over { inks.accent } else { fade(inks.accent, 0.6) });
    } else {
        s.hand.held = None;
    }
}

impl State {
    /// What was drawn last may be over by now, and nothing was drawn since.
    pub(crate) fn forget_gone(&mut self) {
        if self.watch.is_none() {
            (self.hand.picture, self.hand.held) = (None, None);
        }
        if !asks(self) {
            (self.hand.yes, self.hand.no) = (None, None);
        }
    }
}

/// The left button went down or up at `at`, in GUI pixels. Whether it was for Live POV.
pub fn click(at: (f32, f32), down: bool) -> bool {
    let answer = state(|s| {
        s.forget_gone();
        let Some(at) = s.hand.place.map(|p| p.to_design(at)) else { return Err(false) };
        if !down {
            return Err(s.hand.held.take().is_some());
        }
        let hits = |rect: Option<Rect>| rect.is_some_and(|r| inside(r, at));
        if hits(s.hand.yes) {
            return Ok(true);
        }
        if hits(s.hand.no) {
            return Ok(false);
        }
        let Some([x, y, w, h]) = s.hand.picture.filter(|r| inside(*r, at)) else { return Err(false) };
        let corner = (x + w - at.0) + (y + h - at.1) <= GRIP;
        s.hand.held = Some(if corner { Held::Corner } else { Held::Picture((at.0 - x, at.1 - y)) });
        Err(true)
    });
    match answer {
        Ok(yes) => {
            crate::answer(yes);
            true
        }
        Err(took) => took,
    }
}

/// The mouse is at `at` now, in GUI pixels. Whether something of Live POV is held.
pub fn drag(at: (f32, f32)) -> bool {
    state(|s| {
        let (Some(held), Some(place), Some([x, y, w, h])) = (s.hand.held, s.hand.place, s.hand.picture) else { return false };
        let (at, (sw, sh)) = (place.to_design(at), s.hand.screen);
        match held {
            Held::Picture((dx, dy)) => {
                put("x", part(at.0 - dx, sw - w));
                put("y", part(at.1 - dy, sh - h));
            }
            Held::Corner => {
                // The other corner stays where it is.
                let new = (at.0 - x).clamp(120.0, (sw - x).min((sh - y) * w / h).max(120.0));
                put("wide", (new / sw).clamp(0.1, 0.8));
                put("x", part(x, sw - new));
                put("y", part(y, sh - new * h / w));
            }
        }
        true
    })
}

/// A key went down in the game. Whether it was for Live POV.
pub fn key(pressed: impl Fn(&vision_config::keybind::Keybind) -> bool) -> bool {
    let set = LIVE_POV.get();
    if !set.enabled {
        return false;
    }
    if state(|s| asks(s)) {
        for (bind, yes) in [(&set.yes, true), (&set.no, false)] {
            if pressed(bind) {
                crate::answer(yes);
                return true;
            }
        }
    }
    if pressed(&set.stop) && state(|s| s.watch.is_some() || s.share.is_some()) {
        crate::stop();
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_stays_on_the_screen() {
        for (at, wide) in [((0.0, 0.0), 0.27), ((1.0, 1.0), 0.8), ((0.5, 3.0), 0.1), ((1.0, 0.4), 5.0)] {
            for screen in [(1920.0, 1080.0), (854.0, 480.0)] {
                let [x, y, w, h] = place(screen, 16.0 / 9.0, at, wide);
                assert!(x >= 0.0 && y >= 0.0 && x + w <= screen.0 + 0.1 && y + h <= screen.1 + 0.1, "{at:?} {wide}");
            }
        }
        // Where it is put is where it is drawn.
        let size = (1920.0, 1080.0);
        let [_, _, w, h] = place(size, 16.0 / 9.0, (0.0, 0.0), 0.27);
        let [x, y, ..] = place(size, 16.0 / 9.0, (part(300.0, size.0 - w), part(200.0, size.1 - h)), 0.27);
        assert!((x - 300.0).abs() < 0.1 && (y - 200.0).abs() < 0.1);
    }
}
