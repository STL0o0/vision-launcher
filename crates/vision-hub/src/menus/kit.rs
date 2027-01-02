//! What the lobby and the pause screen are built from.
use super::Figure;
use crate::{
    canvas::{Align, BODY, CAPTION, HEADING, LABEL, Rect, SMALL, Type, blend, inset},
    theme::fade,
    ui::{Id, Sound, Touch, Ui, id},
};
use horizon_client_render::vision::Weight;
use vision_hud::photo::Photo;

pub const MARGIN: f32 = 28.0;
pub const GAP: f32 = 16.0;
pub const NAV: f32 = 64.0;
pub const LOGO: f32 = 22.0;
pub const PANEL: f32 = 20.0;
pub const HERO: Type = Type {
    size: 21.0,
    weight: Weight::Medium,
};

impl Ui<'_> {
    /// Glass over the world: what is behind it is blurred.
    pub fn glass(&mut self, rect: Rect, radius: f32) {
        self.c.blur(rect, radius, 12.0);
        let (fill, edge) = self.t.glass();
        self.c.rect(rect, radius, fill);
        self.c.border(rect, radius, edge);
    }

    /// The dark along the top and the bottom, so that white can be read there.
    pub fn shades(&mut self, strength: f32) {
        let [_, _, w, h] = self.bounds;
        let ink = |a: f32| fade(self.t.night(), a * strength);
        self.c.fall([0.0, 0.0, w, 62.0], ink(0.92), ink(0.74));
        self.c.fall([0.0, 62.0, w, 88.0], ink(0.74), ink(0.0));
        self.c.fall([0.0, h - 200.0, w, 200.0], ink(0.0), ink(0.6));
    }

    /// The tabs in the middle of the top. The one pressed.
    pub fn nav(&mut self, tabs: &[(&str, &str)], open: usize) -> Option<usize> {
        let widths: Vec<f32> = tabs
            .iter()
            .map(|(l, _)| self.c.width(l, LABEL) + 32.0)
            .collect();
        let all: f32 = widths.iter().sum();
        let mut x = (self.bounds[2] - all) / 2.0;
        self.mark("nav", [x, 12.0, all, NAV - 22.0]);
        let mut out = None;
        for (i, ((label, _), w)) in tabs.iter().zip(widths).enumerate() {
            let rect = [x, 12.0, w, NAV - 22.0];
            let touch = self.touch(id(("nav", i)), rect);
            let lit = self.flag(id(("nav lit", i)), touch.over || i == open);
            let ink = blend(self.t.soft(), self.t.bright(), lit);
            self.text(label, (x + w / 2.0, NAV / 2.0), LABEL, Align::Centre, ink);
            if i == open {
                self.c
                    .rect([x + 16.0, NAV - 15.0, w - 32.0, 2.5], 1.25, self.t.accent);
            }
            if touch.clicked && i != open {
                self.mem.sound(Sound::Click);
                out = Some(i);
            }
            x += w;
        }
        out
    }

    /// A round-cornered button with an icon, right to left from `right`. Whether it was used.
    pub fn nav_icon(&mut self, right: &mut f32, icon: &str, tip: &str) -> bool {
        *right -= 36.0;
        let rect = [*right, NAV / 2.0 - 17.0, 34.0, 34.0];
        self.icon_button(id(("nav icon", tip)), rect, icon, 18.0, tip, true)
    }

    /// The player's face and name, right to left from `right`. Whether it was pressed, where it
    /// `can` be.
    pub fn who(&mut self, right: &mut f32, room: f32, can: bool) -> bool {
        let side = 34.0;
        let end = *right;
        let full = self.c.width(&self.host.player(), LABEL).min(room);
        let whole = [end - side - full - 26.0, NAV / 2.0 - 21.0, side + full + 30.0, 42.0];
        let touch = if can { self.touch(id("who"), whole) } else { Touch::default() };
        let lit = self.flag(id("who lit"), touch.over);
        self.c.rect(whole, 12.0, fade(self.t.bright(), 0.1 * lit));
        *right -= side + 4.0;
        self.face_at([*right, NAV / 2.0 - side / 2.0, side, side]);
        let name = self.host.player();
        let name = self.c.fit(&name, room, LABEL);
        let w = self.c.width(&name, LABEL);
        *right -= w + 10.0;
        self.text(&name, (*right, NAV / 2.0), LABEL, Align::Left, self.t.bright());
        *right -= 10.0;
        if can {
            self.tip(whole, "Play as someone else");
        }
        if touch.clicked {
            self.mem.sound(Sound::Click);
        }
        touch.clicked
    }

    pub fn face_at(&mut self, rect: Rect) {
        let [x, y, w, h] = rect;
        let (gx, gy) = self.c.place.to_gui((x, y));
        let scale = self.c.place.scale;
        let at = [gx, gy, w * scale, h * scale];
        if !self.host.draw_face(self.c.batch, at, self.c.alpha) {
            self.c.rect(rect, 8.0, self.t.accent);
            let first = self.host.player().chars().next().unwrap_or('?');
            let first: String = first.to_uppercase().collect();
            let mid = (x + w / 2.0, y + h / 2.0);
            self.text(&first, mid, LABEL, Align::Centre, self.t.on_accent);
        }
    }

    /// The big button that starts the game.
    pub fn play(&mut self, of: Id, rect: Rect, label: &str, icon: Option<&str>) -> bool {
        let touch = self.touch(of, rect);
        let lit = self.flag(id((of, "lit")), touch.over);
        let accent = self.t.accent;
        for i in 1..=4 {
            let by = i as f32 * (2.0 + 2.0 * lit);
            self.c
                .rect(inset(rect, -by), 14.0 + by, fade(accent, 0.05 + 0.05 * lit));
        }
        self.c.rect(rect, 14.0, accent);
        self.c.rect(rect, 14.0, fade(self.t.on_accent, 0.14 * lit));
        let [x, y, w, h] = rect;
        let mid = y + h / 2.0;
        let text = self.c.width(label, HEADING);
        let lead = if icon.is_some() { 26.0 } else { 0.0 };
        let left = x + (w - text - lead) / 2.0;
        if let Some(icon) = icon {
            self.c.icon(icon, (left + 8.0, mid), 18.0, self.t.on_accent);
        }
        self.text(
            label,
            (left + lead, mid),
            HEADING,
            Align::Left,
            self.t.on_accent,
        );
        if touch.clicked {
            self.mem.sound(Sound::Click);
        }
        touch.clicked
    }

    /// A row of a menu: an icon and what it opens.
    pub fn row(
        &mut self,
        of: Id,
        rect: Rect,
        icon: &str,
        label: &str,
        danger: bool,
        on: bool,
    ) -> bool {
        let touch = if on {
            self.touch(of, rect)
        } else {
            Touch::default()
        };
        let lit = self.flag(id((of, "lit")), touch.over);
        let ink = if danger { self.t.danger } else { self.t.bright() };
        self.c.rect(rect, 10.0, fade(ink, 0.1 * lit));
        let ink = if danger {
            ink
        } else {
            blend(self.t.soft(), ink, lit)
        };
        let ink = fade(ink, if on { 1.0 } else { 0.4 });
        let mid = rect[1] + rect[3] / 2.0;
        self.c
            .icon(icon, (rect[0] + 22.0 + 2.0 * lit, mid), 18.0, ink);
        let room = rect[2] - 60.0;
        self.text_in(label, (rect[0] + 44.0 + 2.0 * lit, mid), room, LABEL, ink);
        if touch.clicked {
            self.mem.sound(Sound::Click);
        }
        touch.clicked
    }

    /// A row of the grid the compact pause menu has: words in the middle of a button.
    pub fn block(&mut self, of: Id, rect: Rect, label: &str, danger: bool, on: bool) -> bool {
        let touch = if on {
            self.touch(of, rect)
        } else {
            Touch::default()
        };
        let lit = self.flag(id((of, "lit")), touch.over);
        let (fill, ink) = if danger {
            (fade(self.t.danger, 0.1 + 0.1 * lit), self.t.danger)
        } else {
            (fade(self.t.bright(), 0.07 + 0.08 * lit), self.t.bright())
        };
        self.c.rect(rect, 10.0, fill);
        self.c.border(rect, 10.0, fade(ink, 0.12 + 0.1 * lit));
        let words = self.c.fit(label, rect[2] - 20.0, LABEL);
        let mid = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        let ink = fade(ink, if on { 1.0 } else { 0.4 });
        self.text(&words, mid, LABEL, Align::Centre, ink);
        if touch.clicked {
            self.mem.sound(Sound::Click);
        }
        touch.clicked
    }

    /// A picture with round corners, or an icon where there is none.
    pub fn icon_box(&mut self, rect: Rect, picture: Option<&Photo>, icon: &str) {
        if let Some(photo) = picture {
            self.c.photo(photo, [0.0, 0.0, 1.0, 1.0], rect, !0);
        } else {
            let round = rect[2] * 0.14;
            self.c.rect(rect, round, self.t.popup);
            self.c.border(rect, round, self.t.glass().1);
            let mid = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
            self.c.icon(icon, mid, rect[2] * 0.42, self.t.muted);
        }
    }

    pub fn hero_name(&mut self, name: &str, at: (f32, f32), room: f32) {
        self.text_in(name, at, room, HERO, self.t.bright());
    }

    /// A dot and how a server is.
    pub fn status(&mut self, (x, y): (f32, f32), room: f32, dot: u32, text: &str, tail: &str) {
        self.c.dot((x + 4.0, y), 4.0, dot);
        let text = self.c.fit(text, room - 14.0, SMALL);
        let w = self.text(&text, (x + 14.0, y), SMALL, Align::Left, self.t.soft());
        if !tail.is_empty() {
            self.text(tail, (x + 24.0 + w, y), SMALL, Align::Left, self.t.muted);
        }
    }

    pub fn eyebrow(&mut self, text: &str, at: (f32, f32)) {
        self.text(&text.to_uppercase(), at, CAPTION, Align::Left, self.t.muted);
    }

    /// The player, with a shadow under them. False when there is nobody to draw.
    pub fn player(&mut self, feet: (f32, f32), block: f32, turn: &Turn, lift: f32) -> bool {
        let shade = |by: f32, a: f32| -> (Vec<(f32, f32)>, u32) {
            let (rx, ry) = (block * 0.42 * by, block * 0.1 * by);
            let edge = (0..28).map(|i| {
                let t = i as f32 / 28.0 * std::f32::consts::TAU;
                (feet.0 + rx * t.cos(), feet.1 + ry * t.sin())
            });
            (edge.collect(), fade(0xFF00_0000, a))
        };
        for i in 0..12 {
            let (edge, ink) = shade(1.4 - 0.08 * i as f32, 0.045);
            self.c.shape(feet, &edge, ink);
        }
        self.figure(feet, block, turn, lift)
    }

    /// The player with nothing to stand on.
    pub fn floats(&mut self, feet: (f32, f32), block: f32, turn: &Turn) -> bool {
        self.figure(feet, block, turn, 0.0)
    }

    fn figure(&mut self, feet: (f32, f32), block: f32, turn: &Turn, lift: f32) -> bool {
        let scale = self.c.place.scale;
        let at = self.c.place.to_gui((feet.0, feet.1 - lift * block));
        // The head follows the mouse.
        let eyes = (feet.0, feet.1 - (1.62 + lift) * block);
        let away = (
            (self.mouse.0 - eyes.0) / block,
            (self.mouse.1 - eyes.1) / block,
        );
        let figure = Figure {
            feet: at,
            block: block * scale,
            turn: turn.yaw,
            look: if turn.coming > 0.0 {
                turn.lead(gaze(away, &Turn::front()))
            } else if turn.held.is_some() {
                (0.0, 0.0)
            } else {
                gaze(away, turn)
            },
            tilt: turn.pitch,
            alpha: self.c.alpha,
        };
        self.host.draw_player(self.c.batch, figure)
    }

    /// A line that says something quietly.
    pub fn note(&mut self, text: &str, at: (f32, f32), width: f32) -> f32 {
        let mut y = at.1;
        for line in self.c.wrap(text, width, SMALL) {
            self.text(&line, (at.0, y), SMALL, Align::Left, self.t.muted);
            y += 17.0;
        }
        y
    }

    pub fn quiet(&mut self, text: &str, at: (f32, f32), room: f32) {
        self.text_in(text, at, room, BODY, self.t.muted);
    }
}

/// How the head turns on its body to look at something `away` from the eyes, in blocks, as if the
/// screen were a little way in front of them. No further than a neck does.
fn gaze(away: (f32, f32), body: &Turn) -> (f32, f32) {
    let angle = |v: f32| (v / 2.0).atan().to_degrees();
    // A body turned up to 180 degrees faces the left of the window, as the game's own figure does.
    // One with its back to the window looks at what is behind the glass instead.
    let behind = body.yaw.to_radians().cos() < 0.0;
    let to = if behind {
        180.0 + angle(away.0)
    } else {
        -angle(away.0)
    };
    let across = (to - body.yaw + 180.0).rem_euclid(360.0) - 180.0;
    // From behind, a head far to the side and up looks as if it fell over.
    let (side, up) = if behind { (42.0, 18.0) } else { (75.0, 60.0) };
    (
        across.clamp(-side, side),
        (angle(away.1) + body.pitch).clamp(-up, up),
    )
}

/// How the player is turned by hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub yaw: f32,
    pub pitch: f32,
    pub held: Option<(f32, f32)>,
    /// When they were last clicked.
    pub hop: f64,
    /// What is left of turning round to the player, 1 to 0.
    pub coming: f32,
}

/// How far the player stands turned at first.
pub const REST: f32 = 18.0;
/// How far they are turned when they begin to turn round to the front, and how many seconds that
/// takes.
const AWAY: f32 = 165.0;
const COMING: f64 = 1.15;

impl Default for Turn {
    fn default() -> Self {
        Self {
            yaw: REST,
            pitch: 0.0,
            held: None,
            hop: f64::MIN,
            coming: 0.0,
        }
    }
}

impl Turn {
    /// Someone who faces the window.
    pub fn front() -> Self {
        Self { yaw: 0.0, ..Self::default() }
    }

    /// Someone with their back to the window, who turns round as [`Turn::come`] is called.
    pub fn away() -> Self {
        Self {
            yaw: AWAY,
            coming: 1.0,
            ..Self::default()
        }
    }

    /// Where they are `since` seconds after they began to turn round. By hand they go elsewhere.
    pub fn come(&mut self, since: f64, motion: bool) {
        if self.coming <= 0.0 {
            return;
        }
        let t = if motion { (since / COMING).clamp(0.0, 1.0) as f32 } else { 1.0 };
        // Slow at both ends.
        self.coming = 1.0 - t * t * (3.0 - 2.0 * t);
        self.yaw = AWAY * self.coming;
    }

    /// The head goes first, and ends up looking `to` where it looks when they stand still.
    fn lead(&self, to: (f32, f32)) -> (f32, f32) {
        let done = 1.0 - self.coming;
        let ahead = -40.0 * (self.coming * std::f32::consts::PI).sin();
        (ahead + to.0 * done, to.1 * done)
    }

    /// Turns the player as `rect` is dragged. How high they hop, in blocks.
    pub fn drag(&mut self, ui: &mut Ui, rect: Rect) -> f32 {
        let of = id("turn the player");
        if let Some(at) = ui.drag(of, rect) {
            if let Some(last) = self.held {
                if at != last {
                    self.coming = 0.0;
                }
                self.yaw -= (at.0 - last.0) * 0.5;
                self.pitch = (self.pitch + (at.1 - last.1) * 0.3).clamp(-45.0, 45.0);
            }
            self.held = Some(at);
        } else if self.held.take().is_some() {
            // Let go without having been turned: a tap.
            let from = ui.mem.held_at;
            if (ui.mouse.0 - from.0).hypot(ui.mouse.1 - from.1) < 4.0 {
                self.hop = ui.now;
            }
        }
        let t = ((ui.now - self.hop) / 0.42) as f32;
        if ui.motion && (0.0..1.0).contains(&t) {
            4.0 * t * (1.0 - t) * 0.42
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_turn_round_without_a_jump_and_stand_as_ever() {
        let mut turn = Turn::away();
        let to = gaze((1.0, 0.5), &Turn::front());
        let mut last = (turn.yaw, turn.lead(to));
        assert!(last.0.to_radians().cos() < 0.0, "their back first");
        for i in 0..=120 {
            turn.come(f64::from(i) / 100.0, true);
            let (yaw, look) = (turn.yaw, turn.lead(to));
            assert!(yaw <= last.0 && last.0 - yaw < 3.0, "{yaw} after {}", last.0);
            assert!((look.0 - last.1.0).abs() < 3.0 && look.0.abs() < 76.0);
            last = (yaw, look);
        }
        assert_eq!((turn, last.1), (Turn::front(), to));
        // Without animations they stand there at once.
        let mut still = Turn::away();
        still.come(0.0, false);
        assert_eq!(still, Turn::front());
    }

    #[test]
    fn the_head_points_at_the_mouse_however_the_body_stands() {
        for yaw in [-40.0, 0.0, REST, 40.0] {
            let body = Turn {
                yaw,
                ..Turn::default()
            };
            // The head's turn in the window: the body's and its own.
            let faces = |x: f32| yaw + gaze((x, 0.0), &body).0;
            assert!(faces(0.0).abs() < 0.01, "straight ahead: {}", faces(0.0));
            assert!((faces(2.0) + 45.0).abs() < 35.01 && faces(2.0) < 0.0);
            assert!(faces(-2.0) > 0.0);
        }
        // Seen from behind, the head turns the same way as the mouse goes.
        let back = Turn {
            yaw: 180.0,
            ..Turn::default()
        };
        assert!(gaze((0.0, 0.0), &back).0.abs() < 0.01);
        assert!(gaze((2.0, 0.0), &back).0 > 0.0);
        assert_eq!(gaze((-90.0, -90.0), &back), (-42.0, -18.0));
        let body = Turn::default();
        assert!(gaze((0.0, 1.0), &body).1 > 0.0, "down is a positive pitch");
        assert!(gaze((0.0, -1.0), &body).1 < 0.0);
    }
}
