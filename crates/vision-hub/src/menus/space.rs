//! Worlds and servers as planets: they go round the Vision eye, which watches the pointer.
//! That a menu can be a small universe is Dreams Menu's idea (MrDmCreeepeR, brought to this
//! engine by kwent). Nothing of theirs is in here: the planets, the eye, the motion and the code
//! are Vision's own.
use super::{Ask, Facts, Lobby, Menus, Open, Spot, State, kit::Turn};
use crate::{
    PREFS,
    canvas::{Align, BODY, HEADING, LABEL, Rect, SMALL},
    prefs::{Prefs, Source},
    theme::fade,
    ui::{Event, Mouse, Sound, Ui, id},
    widgets::{Field, Look},
};
use horizon_client_render::vision::blink::{self, Lids};
use std::f32::consts::{PI, TAU};

/// How many planets each orbit has room for, and how far out it is.
const ORBITS: [(usize, f32); 3] = [(4, 262.0), (6, 446.0), (8, 640.0)];
const PAGE: usize = 18;
/// Orbits are seen from a little above.
const FLAT: f32 = 0.5;
/// How fast the innermost one turns by itself, in radians a second.
const DRIFT: f32 = 0.035;
/// How long the eye takes to close before the view changes, and to open after.
const SHUT: f32 = 0.2;
const WAKE: f32 = 0.5;
/// How long the planets take to come out to their orbits, and the flight to one.
const ARRIVE: f32 = 1.3;
const FLY: f32 = 0.75;
/// If nothing came of a flight for so long, the view comes back.
const LOST: f32 = 6.0;
const STARS: u32 = 190;

struct Flight {
    since: f64,
    /// The planet's place in the list, which is where the view flies.
    to: usize,
    ask: Option<Ask>,
}

#[derive(Default)]
pub(crate) struct Space {
    open: bool,
    /// When it was last opened or closed.
    since: Option<f64>,
    spin: f32,
    /// What dragging and scrolling left the orbits turning at.
    push: f32,
    held: Option<f32>,
    last: Option<f64>,
    find: String,
    page: usize,
    flight: Option<Flight>,
}

impl Space {
    /// The eye blinks and the universe is there, or gone.
    pub fn go(&mut self, open: bool, now: f64) {
        if self.open != open {
            *self = Self {
                open,
                since: Some(now),
                spin: self.spin,
                ..Self::default()
            };
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The menu came back: from a list of the game's own the universe is still there, from a
    /// world it is not.
    pub fn arrive(&mut self) {
        if self.flight.take().is_some() {
            (self.open, self.since) = (false, None);
        }
    }

    /// How closed the eye is, and whether the universe is behind it.
    fn blink(&self, now: f64, motion: bool) -> (f32, bool) {
        let Some(since) = self.since.filter(|_| motion) else {
            return (0.0, self.open);
        };
        let t = (now - since) as f32;
        if t < SHUT {
            (blink::closing(t / SHUT), !self.open)
        } else {
            (1.0 - smooth((t - SHUT) / WAKE), self.open)
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(mut n: u32) -> u32 {
    n = (n ^ 61) ^ (n >> 16);
    n = n.wrapping_mul(9);
    n ^= n >> 4;
    n = n.wrapping_mul(0x27D4_EB2D);
    n ^ (n >> 15)
}

/// 0 to 1, always the same for the same `n`.
fn chance(n: u32) -> f32 {
    (hash(n) & 0xFFFF) as f32 / 65535.0
}

fn seed(name: &str) -> u32 {
    name.bytes().fold(0x811C_9DC5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// Smooth noise, 0 to 1.
fn noise(seed: u32, [x, y, z]: [f32; 3]) -> f32 {
    let cell = [x.floor(), y.floor(), z.floor()];
    let part = [smooth(x - cell[0]), smooth(y - cell[1]), smooth(z - cell[2])];
    let mut sum = 0.0;
    for corner in 0..8u32 {
        let (mut at, mut weight) = (seed, 1.0);
        for axis in 0..3 {
            let far = corner >> axis & 1;
            let n = cell[axis] as i32 + far as i32;
            at = at.wrapping_mul(31).wrapping_add(n as u32);
            weight *= if far == 1 { part[axis] } else { 1.0 - part[axis] };
        }
        sum += weight * chance(at);
    }
    sum
}

/// What a planet is made of, from the deepest to the highest, and its clouds.
struct Kind {
    ground: [u32; 5],
    clouds: Option<u32>,
}

const KINDS: [Kind; 8] = [
    // Seas and forests.
    Kind {
        ground: [0xFF1F_4E9E, 0xFF2F_73C8, 0xFFD9_C98B, 0xFF5F_9E3F, 0xFF3F_7A34],
        clouds: Some(0xFFF2_F6FA),
    },
    // Deserts.
    Kind {
        ground: [0xFF8E_4B22, 0xFFB8_6A32, 0xFFD8_A860, 0xFFE8_CB86, 0xFFF3_E2AC],
        clouds: None,
    },
    // Ice.
    Kind {
        ground: [0xFF4C_86C4, 0xFF7F_B7E6, 0xFFB9_DCF4, 0xFFE6_F2FA, 0xFFFF_FFFF],
        clouds: Some(0xFFFF_FFFF),
    },
    // Mushroom fields.
    Kind {
        ground: [0xFF3D_5F8C, 0xFF5D_84AE, 0xFF7E_6A78, 0xFF94_7C8C, 0xFFC2_3B36],
        clouds: Some(0xFFE9_E2EC),
    },
    // Cherry groves.
    Kind {
        ground: [0xFF2F_6E9A, 0xFF52_9CC0, 0xFF7B_B25A, 0xFFE7_9CC2, 0xFFF7_C6DC],
        clouds: Some(0xFFFF_F3F8),
    },
    // The End.
    Kind {
        ground: [0xFF1B_1328, 0xFF3A_2A55, 0xFFB9_B67A, 0xFFDD_DBA2, 0xFF8E_5FA8],
        clouds: None,
    },
    // Badlands.
    Kind {
        ground: [0xFF6A_3522, 0xFF9A_4F2C, 0xFFC4_6A34, 0xFFD9_9A56, 0xFF7C_3A2C],
        clouds: Some(0xFFF0_DCC8),
    },
    // Jungles.
    Kind {
        ground: [0xFF14_5E63, 0xFF24_8A83, 0xFF3C_8B2E, 0xFF2C_6E22, 0xFF1D_5218],
        clouds: Some(0xFFE4_F2E8),
    },
];
/// What a hardcore world is.
const NETHER: Kind = Kind {
    ground: [0xFFF2_8A1C, 0xFFD6_4A12, 0xFF6E_1F1C, 0xFF4B_1416, 0xFF31_0D12],
    clouds: None,
};

/// `argb` in the light `lit`: shadows are a little blue.
fn lit(argb: u32, lit: f32) -> u32 {
    let part = |shift: u32, least: f32| {
        let v = (argb >> shift & 0xFF) as f32 * (least + (1.0 - least) * lit);
        (v as u32).min(255) << shift
    };
    argb & 0xFF00_0000 | part(16, 0.10) | part(8, 0.12) | part(0, 0.22)
}

/// One planet: where it is on the screen, and how it looks.
struct Planet {
    at: (f32, f32),
    radius: f32,
    seed: u32,
    hard: bool,
    /// How far it has turned.
    turn: f32,
    /// Towards the light.
    sun: [f32; 3],
}

impl Planet {
    /// Draws it in square blocks, as everything in the game is.
    fn draw(&self, ui: &mut Ui) {
        let r = self.radius;
        let cells = (r / 2.7).clamp(9.0, 34.0) as i32;
        let side = 2.0 * r / cells as f32;
        let kind = if self.hard {
            &NETHER
        } else {
            &KINDS[self.seed as usize % KINDS.len()]
        };
        let ring = self.seed >> 8 & 3 == 0;
        if ring {
            self.ring(ui, kind, false);
        }
        let (tilt_sin, tilt_cos) = (0.5 * (chance(self.seed ^ 7) - 0.5)).sin_cos();
        let (sin, cos) = self.turn.sin_cos();
        let (csin, ccos) = (self.turn * 1.35).sin_cos();
        for row in 0..cells {
            let v = (row as f32 + 0.5) / cells as f32 * 2.0 - 1.0;
            // Neighbours of one colour are one piece.
            let mut run: Option<(i32, u32)> = None;
            for column in 0..=cells {
                let u = (column as f32 + 0.5) / cells as f32 * 2.0 - 1.0;
                let away = u * u + v * v;
                let ink = (away <= 1.0 && column < cells).then(|| {
                    let z = (1.0 - away).sqrt();
                    let (x, y) = (u * tilt_cos + v * tilt_sin, v * tilt_cos - u * tilt_sin);
                    let on = [x * cos + z * sin, y, z * cos - x * sin];
                    let land = 0.65 * noise(self.seed, on.map(|n| n * 1.9 + 40.0))
                        + 0.35 * noise(self.seed ^ 91, on.map(|n| n * 4.3 + 40.0));
                    let step = ((land - 0.28) / 0.44 * 5.0).clamp(0.0, 4.0) as usize;
                    let mut ground = kind.ground[step];
                    if let Some(clouds) = kind.clouds {
                        let over = [x * ccos + z * csin, y * 2.2, z * ccos - x * csin];
                        if noise(self.seed ^ 5, over.map(|n| n * 2.4 + 80.0)) > 0.66 {
                            ground = clouds;
                        }
                    }
                    let light = u * self.sun[0] + v * self.sun[1] + z * self.sun[2];
                    let light = ((light * 0.9 + 0.35).clamp(0.0, 1.0) * 5.0).round() / 5.0;
                    // Lava shines by itself.
                    let glows = self.hard && step == 0;
                    lit(ground, if glows { 1.0 } else { light })
                });
                if run.map(|r| r.1) != ink {
                    if let Some((from, ink)) = run {
                        let x = self.at.0 - r + from as f32 * side;
                        let y = self.at.1 - r + row as f32 * side;
                        let wide = (column - from) as f32 * side;
                        ui.c.fall([x, y, wide, side], ink, ink);
                    }
                    run = ink.map(|ink| (column, ink));
                }
            }
        }
        if ring {
            self.ring(ui, kind, true);
        }
    }

    /// The half of the ring behind the planet, or before it.
    fn ring(&self, ui: &mut Ui, kind: &Kind, front: bool) {
        let ink = kind.ground[3];
        for (by, a) in [(1.5, 0.75), (1.66, 0.45), (1.8, 0.25)] {
            let points: Vec<(f32, f32)> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0 * PI + if front { 0.0 } else { PI };
                    let (x, y) = (t.cos() * by * self.radius, t.sin() * by * 0.3 * self.radius);
                    (self.at.0 + x + y * 0.25, self.at.1 + y - x * 0.18)
                })
                .collect();
            ui.c.path(&points, false, self.radius * 0.1, fade(ink, a));
        }
    }
}

/// The view flying towards something: `near` is 0 before and 1 when it is there.
#[derive(Clone, Copy)]
struct Camera {
    middle: (f32, f32),
    to: (f32, f32),
    near: f32,
}

impl Camera {
    fn zoom(&self) -> f32 {
        1.0 + 11.0 * self.near * self.near * self.near
    }

    fn see(&self, at: (f32, f32)) -> (f32, f32) {
        let (zoom, near) = (self.zoom(), smooth(self.near * 1.4));
        let from = (
            self.middle.0 + (self.to.0 - self.middle.0) * near,
            self.middle.1 + (self.to.1 - self.middle.1) * near,
        );
        (
            self.middle.0 + (at.0 - from.0) * zoom,
            self.middle.1 + (at.1 - from.1) * zoom,
        )
    }
}

/// Which orbit the planet `i` of `count` is on, and its part of the way round.
fn seat(i: usize, count: usize) -> (usize, f32) {
    let mut first = 0;
    for (orbit, (room, _)) in ORBITS.iter().enumerate() {
        let here = (count - first).min(*room);
        if i < first + here {
            let apart = (i - first) as f32 / here as f32;
            // No two orbits begin on the same side.
            return (orbit, apart + 0.13 + orbit as f32 * 0.31);
        }
        first += here;
    }
    (ORBITS.len() - 1, 0.0)
}

impl Menus {
    /// The way to every world or server: the planets, or the game's own list.
    pub(super) fn browse(&mut self, ui: &mut Ui, source: Source) {
        if PREFS.get().planets {
            PREFS.change(|p| p.play_from = source);
            self.lobby.space.go(true, ui.now);
        } else {
            Self::ask(ui, list(source));
        }
    }

    /// Draws the universe if it is what shows. The lids of the blink are drawn by
    /// [`Self::draw_lids`] afterwards, over whichever of the two views it is.
    pub(super) fn draw_space(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs) -> bool {
        if !self.lobby.space.blink(ui.now, ui.motion).1 {
            return false;
        }
        let single = prefs.play_from == Source::Worlds;
        let all = if single { facts.worlds } else { facts.servers };
        let wanted = self.lobby.space.find.to_lowercase();
        let found: Vec<&Spot> = all
            .iter()
            .filter(|s| s.name.to_lowercase().contains(&wanted))
            .collect();
        let pages = found.len().div_ceil(PAGE).max(1);
        let space = &mut self.lobby.space;
        space.page = space.page.min(pages - 1);
        let shown: Vec<&Spot> = found
            .iter()
            .skip(space.page * PAGE)
            .take(PAGE)
            .copied()
            .collect();

        if ui.take_key("key.keyboard.escape", 0) && space.flight.is_none() {
            if space.find.is_empty() {
                space.go(false, ui.now);
            } else {
                space.find.clear();
            }
        }
        self.universe(ui, &shown, single);
        let chrome = ui.ease(
            id("space chrome"),
            f32::from(self.lobby.space.flight.is_none()),
            0.25,
        );
        ui.faded(chrome, |ui| {
            self.controls(ui, all.is_empty(), found.len(), pages, single);
        });
        true
    }

    fn universe(&mut self, ui: &mut Ui, spots: &[&Spot], single: bool) {
        let [_, _, w, h] = ui.bounds;
        let all = ui.bounds;
        let fit = (w / 1500.0).min(h / 930.0).min(1.2);
        let space = &mut self.lobby.space;
        let dt = space.last.map_or(0.0, |last| (ui.now - last).clamp(0.0, 0.1)) as f32;
        space.last = Some(ui.now);

        // Turned by hand and by the wheel; it goes on for a while when it is let go.
        if let Some((x, _)) = ui.drag(id("turn space"), all) {
            if let Some(from) = space.held.replace(x) {
                let by = -(x - from) / (420.0 * fit);
                space.spin += by;
                if dt > 0.0 {
                    space.push = space.push * 0.7 + by / dt * 0.3;
                }
            }
        } else {
            space.held = None;
        }
        for event in &ui.events {
            if let Event::Scroll(lines) = event {
                space.push += lines * 0.35;
            }
        }
        if space.held.is_none() {
            space.push = space.push.clamp(-4.0, 4.0);
            space.spin += space.push * dt;
            space.push *= (-3.0 * dt).exp();
        }

        // The opening: everything comes out of the eye.
        let since = space
            .since
            .map_or(f32::MAX, |s| (ui.now - s) as f32 - SHUT);
        let motion = ui.motion;
        let come = |after: f32| {
            if motion {
                1.0 - (1.0 - ((since - after) / ARRIVE).clamp(0.0, 1.0)).powi(4)
            } else {
                1.0
            }
        };
        // The flight to the chosen one.
        let mut near = 0.0;
        if let Some(flight) = &mut space.flight {
            let gone = (ui.now - flight.since) as f32;
            near = if ui.motion {
                (gone / FLY).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if near >= 1.0
                && let Some(ask) = flight.ask.take()
            {
                ui.mem.requests.push(super::Request::Menu(ask));
            }
        }
        if space
            .flight
            .as_ref()
            .is_some_and(|f| (ui.now - f.since) as f32 > LOST)
        {
            space.flight = None;
            near = 0.0;
        }

        let middle = (w / 2.0, h * 0.49);
        let count = spots.len();
        let spin = space.spin;
        // Each planet's place, how far it is (-1 at the back) and how big it looks.
        let place = |i: usize| {
            let (orbit, apart) = seat(i, count);
            let out = ORBITS[orbit].1 * fit * come(0.07 * i as f32);
            // Outer orbits are slower.
            let angle = apart * TAU + spin / (1.0 + orbit as f32 * 0.55) + (1.0 - come(0.0)) * 2.2;
            let (sin, cos) = angle.sin_cos();
            let at = (middle.0 + cos * out, middle.1 + sin * out * FLAT);
            let own = 34.0 + 10.0 * chance(seed(&spots[i].id) ^ 3) + if count > 4 { 0.0 } else { 14.0 };
            (at, sin, own * fit * (1.0 + 0.2 * sin))
        };
        let to = space
            .flight
            .as_ref()
            .filter(|f| f.to < count)
            .map_or(middle, |f| place(f.to).0);
        let camera = Camera { middle, to, near };
        let flying = space.flight.is_some();

        sky(ui, spin, camera);
        for (orbit, (_, out)) in ORBITS.iter().enumerate() {
            if count > 0 && seat(count - 1, count).0 >= orbit {
                let out = out * fit * come(0.05);
                let line: Vec<(f32, f32)> = (0..96)
                    .map(|i| {
                        let (sin, cos) = (i as f32 / 96.0 * TAU).sin_cos();
                        camera.see((middle.0 + cos * out, middle.1 + sin * out * FLAT))
                    })
                    .collect();
                ui.c.path(&line, true, 1.0, fade(0xFFFF_FFFF, 0.10 * (1.0 - near)));
            }
        }

        // From the back to the front, with the eye between.
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|a, b| place(*a).1.total_cmp(&place(*b).1));
        let mut looked = false;
        let mut over = None;
        for i in order {
            let (at, depth, radius) = place(i);
            if depth >= 0.0 && !std::mem::replace(&mut looked, true) {
                eye(ui, camera.see(middle), 74.0 * fit * camera.zoom() * come(0.0), 1.0 - near);
            }
            let spot = spots[i];
            let seen = camera.see(at);
            let key = seed(&spot.id);
            let mut radius = radius * camera.zoom();
            if !flying {
                let rect = [seen.0 - radius, seen.1 - radius, 2.0 * radius, 2.0 * radius];
                let touch = ui.touch(id(("planet", spot.id.as_str())), rect);
                if i == 0 {
                    ui.mark("planet", rect);
                }
                let lifted = ui.flag(id(("planet lit", spot.id.as_str())), touch.over);
                radius *= 1.0 + 0.16 * lifted;
                if touch.over {
                    over = Some((i, seen, radius));
                }
                if touch.clicked && !matches!(spot.state, State::Blocked(_)) {
                    ui.mem.sound(Sound::Click);
                    space.flight = Some(Flight {
                        since: ui.now,
                        to: i,
                        ask: Some(Self::remember(spot, single)),
                    });
                } else if touch.clicked {
                    ui.mem.sound(Sound::Error);
                }
            }
            // The eye is the light, a little before the planets.
            let light = (middle.0 - at.0, middle.1 - at.1);
            let long = (light.0 * light.0 + light.1 * light.1 + 150.0 * 150.0).sqrt();
            Planet {
                at: seen,
                radius,
                seed: key,
                hard: spot.detail.starts_with("Hardcore"),
                turn: ui.now as f32 * (0.12 + 0.1 * chance(key ^ 9)) + chance(key) * TAU,
                sun: [light.0 / long, light.1 / long, 150.0 / long],
            }
            .draw(ui);
            if !single {
                moon(ui, seen, radius, &spot.state, key);
            }
            let words = (1.0 - near * 4.0).max(0.0) * come(0.35) * (0.72 + 0.28 * depth);
            let name = ui.c.fit(&spot.name, 150.0, SMALL);
            let under = (seen.0, seen.1 + radius + 15.0);
            ui.text(&name, under, SMALL, Align::Centre, fade(0xFFFF_FFFF, words));
        }
        if !looked {
            eye(ui, camera.see(middle), 74.0 * fit * camera.zoom() * come(0.0), 1.0 - near);
        }

        // While something is pointed at or held it stands still, so that it can be hit.
        let calm = ui.ease(id("space calm"), f32::from(over.is_some()), 0.3);
        if ui.motion && space.held.is_none() {
            space.spin += DRIFT * dt * (1.0 - calm);
        }
        if !flying {
            floating(ui, fit, come(0.2));
        }
        if let Some((i, at, radius)) = over {
            card(ui, spots[i], single, at, radius);
        }
        if near > 0.0 {
            ui.c.rect(all, 0.0, fade(0xFF00_0000, smooth((near - 0.55) / 0.45)));
        }
    }

    /// What is around the planets.
    fn controls(&mut self, ui: &mut Ui, none: bool, found: usize, pages: usize, single: bool) {
        if self.lobby.space.flight.is_some() {
            return;
        }
        let [_, _, w, h] = ui.bounds;
        let now = ui.now;
        let back = [28.0, 22.0, 84.0, 36.0];
        ui.mark("space back", back);
        if ui.button(id("space back"), back, "Back", None, Look::Plain, true) {
            self.lobby.space.go(false, now);
        }
        let switch = [w / 2.0 - 140.0, 22.0, 280.0, 36.0];
        let labels = ["Singleplayer", "Multiplayer"];
        let picked = usize::from(!single);
        if let Some(to) = ui.segments(id("space of"), switch, &labels, picked, true) {
            PREFS.change(|p| p.play_from = [Source::Worlds, Source::Servers][to]);
            // They come out of the eye again.
            let space = &mut self.lobby.space;
            (space.page, space.since) = (0, Some(now - f64::from(SHUT)));
            space.find.clear();
        }
        let look = Field {
            icon: Some("search"),
            ..Field::default()
        };
        let hint = if single { "Find a world" } else { "Find a server" };
        let rect = [w - 28.0 - 230.0, 22.0, 230.0, 36.0];
        let find = self.lobby.space.find.clone();
        let (typed, text) = ui.field(id("space find"), rect, &find, hint, look, true);
        if typed.changed {
            (self.lobby.space.find, self.lobby.space.page) = (text, 0);
        }

        let source = if single { Source::Worlds } else { Source::Servers };
        let (new, what) = if single {
            ("New world", Open::NewWorld)
        } else {
            ("Add a server", Open::AddServer)
        };
        let (wide, y) = (150.0, h - 28.0 - 38.0);
        let left = w / 2.0 - wide - 6.0;
        let rect = [left, y, wide, 38.0];
        if ui.button(id("space new"), rect, new, Some("plus"), Look::Primary, true) {
            Self::ask(ui, what);
        }
        let rect = [left + wide + 12.0, y, wide, 38.0];
        ui.mark("space list", rect);
        ui.tip(rect, "The game's list, to edit, copy or delete");
        if ui.button(id("space list"), rect, "Manage", Some("list"), Look::Plain, true) {
            Self::ask(ui, list(source));
        }
        if pages > 1 {
            let at = self.lobby.space.page;
            let words = format!("{} of {pages}", at + 1);
            let x = w - 28.0 - 200.0;
            ui.text(&words, (x + 100.0, y + 19.0), LABEL, Align::Centre, 0xFFFF_FFFF);
            for (label, x, to) in [
                ("Newer", x, at.checked_sub(1)),
                ("Older", x + 136.0, Some(at + 1).filter(|p| *p < pages)),
            ] {
                let rect = [x, y, 64.0, 38.0];
                if ui.button(id(label), rect, label, None, Look::Ghost, to.is_some())
                    && let Some(to) = to
                {
                    self.lobby.space.page = to;
                    self.lobby.space.since = Some(now - f64::from(SHUT));
                }
            }
        }
        if found == 0 {
            let words = match (none, single) {
                (false, _) => "Nothing by that name",
                (true, true) => "No worlds yet. Make the first one.",
                (true, false) => "No servers yet. Add the first one.",
            };
            let at = (w / 2.0, h * 0.49 + 140.0);
            ui.text(words, at, HEADING, Align::Centre, 0xFFFF_FFFF);
        }
    }

    /// The blink between the lobby and the universe, over everything.
    pub(super) fn draw_lids(&mut self, ui: &mut Ui) {
        let (closed, _) = self.lobby.space.blink(ui.now, ui.motion);
        blink::draw(ui.c.batch, ui.c.atlas, Lids { closed, shut: 0.0 }, None);
    }
}

fn list(source: Source) -> Open {
    match source {
        Source::Worlds => Open::Worlds,
        Source::Servers => Open::Servers,
    }
}

/// The dark, its stars and what glows far away.
fn sky(ui: &mut Ui, spin: f32, camera: Camera) {
    let [_, _, w, h] = ui.bounds;
    let deep = [0xFF05_060C, 0xFF0A_0D18];
    ui.c.fall([0.0, 0.0, w, h / 2.0], deep[0], deep[1]);
    ui.c.fall([0.0, h / 2.0, w, h / 2.0], deep[1], deep[0]);
    let accent = ui.t.accent;
    ui.c.glow((w * 0.2, h * 0.25), h * 0.7, fade(accent, 0.07));
    ui.c.glow((w * 0.84, h * 0.78), h * 0.6, fade(0xFF5B_4BD6, 0.09));
    let lean = (
        (ui.mouse.0 - w / 2.0) * -0.012,
        (ui.mouse.1 - h / 2.0) * -0.012,
    );
    let now = ui.now as f32;
    for i in 0..STARS {
        let far = 0.3 + 0.7 * chance(i * 5 + 1);
        let x = (chance(i * 5 + 2) * 1.1 - spin * 0.05 * far).rem_euclid(1.1) - 0.05;
        let at = (
            x * w + lean.0 * far * 2.0,
            chance(i * 5 + 3) * h + lean.1 * far * 2.0,
        );
        let glint = if ui.motion {
            0.65 + 0.35 * (now * (0.6 + 1.6 * chance(i * 5 + 4)) + i as f32).sin()
        } else {
            0.8
        };
        let side = (1.0 + 2.2 * far * far).round();
        let ink = match i % 9 {
            0 => accent,
            1 | 2 => 0xFFFF_E3B8,
            _ => 0xFFFF_FFFF,
        };
        let ink = fade(ink, glint * (0.35 + 0.6 * far));
        if camera.near > 0.0 {
            // They rush past.
            let away = (at.0 - w / 2.0, at.1 - h / 2.0);
            let (from, to) = (
                1.0 + 2.5 * camera.near.powi(3) * far,
                1.0 + 3.6 * camera.near.powi(2) * far,
            );
            let on = |by: f32| (w / 2.0 + away.0 * by, h / 2.0 + away.1 * by);
            ui.c.stroke(on(from), on(to), side, ink);
        } else {
            ui.c.fall([at.0, at.1, side, side], ink, ink);
        }
    }
    // Now and then one falls.
    let (round, t) = ((now / 7.0) as u32, (now % 7.0) / 0.8);
    if ui.motion && t < 1.0 {
        let from = (chance(round * 3) * w, chance(round * 3 + 1) * h * 0.5);
        let on = |t: f32| (from.0 + t * 260.0, from.1 + t * 110.0);
        let ink = fade(0xFFFF_FFFF, 0.8 * (t * PI).sin());
        ui.c.stroke(on((t - 0.25).max(0.0)), on(t), 2.0, ink);
    }
}

/// The Vision eye in the middle. Its pupil follows the pointer, and it blinks.
fn eye(ui: &mut Ui, at: (f32, f32), size: f32, seen: f32) {
    if size < 1.0 || seen <= 0.0 {
        return;
    }
    let now = ui.now as f32;
    let breath = if ui.motion { 0.06 * (now * 0.9).sin() } else { 0.0 };
    let white = fade(0xFFFF_FFFF, seen);
    ui.c.glow(at, size * (3.4 + breath * 4.0), fade(ui.t.accent, 0.3 * seen));
    ui.c.glow(at, size * 1.9, fade(0xFFFF_FFFF, 0.16 * seen));
    // Shut for a moment every few seconds, sometimes twice.
    let beat = now % 5.3;
    let blink = |from: f32| (1.0 - ((beat - from) / 0.11).abs()).max(0.0);
    let twice = if (now / 5.3) as u32 % 3 == 1 { blink(0.62) } else { 0.0 };
    let open = if ui.motion {
        1.0 - blink(0.3).max(twice) * 0.94
    } else {
        1.0
    };
    let high = size * 0.6 * open;
    let edge: Vec<(f32, f32)> = (0..48)
        .map(|i| {
            let t = i as f32 / 48.0 * TAU;
            let (sin, cos) = t.sin_cos();
            // Pointed at both ends.
            (at.0 + cos * size, at.1 + sin * sin.abs().powf(0.35) * high)
        })
        .collect();
    ui.c.shape(at, &edge, fade(0xFF0A_0D16, seen));
    let away = (ui.mouse.0 - at.0, ui.mouse.1 - at.1);
    let long = away.0.hypot(away.1).max(1.0);
    let reach = (long / 420.0).min(1.0) * size * 0.3;
    let look = (
        at.0 + away.0 / long * reach,
        at.1 + away.1 / long * reach * 0.45 * open,
    );
    let ball = (size * 0.4).min(high * 0.92);
    ui.c.circle(look, ball, white);
    ui.c.circle(look, ball * 0.52, fade(0xFF0A_0D16, seen));
    let shine = (look.0 + ball * 0.2, look.1 - ball * 0.2);
    ui.c.circle(shine, ball * 0.13, white);
    ui.c.path(&edge, true, (size * 0.075).max(1.5), white);
}

/// How a server is, as a small moon that goes round it.
fn moon(ui: &mut Ui, at: (f32, f32), radius: f32, state: &State, key: u32) {
    let ink = match state {
        State::Ready | State::Online { .. } => ui.t.success,
        State::Asking => ui.t.muted,
        State::Offline => ui.t.danger,
        State::Blocked(_) => ui.t.warning,
    };
    let (sin, cos) = (ui.now as f32 * 0.5 + chance(key ^ 21) * TAU).sin_cos();
    let at = (
        at.0 + cos * radius * 1.42,
        at.1 - radius * 0.35 + sin * radius * 0.4,
    );
    ui.c.glow(at, radius * 0.5, fade(ink, 0.35));
    ui.c.rect(
        [at.0 - radius * 0.1, at.1 - radius * 0.1, radius * 0.2, radius * 0.2],
        0.0,
        ink,
    );
}

/// The player, who floats at the side.
fn floating(ui: &mut Ui, fit: f32, come: f32) {
    let [_, _, w, h] = ui.bounds;
    if w < 1100.0 {
        return;
    }
    let now = if ui.motion { ui.now as f32 } else { 0.0 };
    let block = 92.0 * fit;
    let feet = (
        w * 0.065 - (1.0 - come) * 260.0,
        h * 0.93 + 11.0 * (now * 0.7).sin(),
    );
    let turn = Turn {
        yaw: 24.0 + 9.0 * (now * 0.41).sin(),
        pitch: 9.0 + 6.0 * (now * 0.53).cos(),
        ..Turn::default()
    };
    ui.faded(come, |ui| ui.floats(feet, block, &turn));
}

/// What is known of the one pointed at.
fn card(ui: &mut Ui, spot: &Spot, single: bool, at: (f32, f32), radius: f32) {
    let [_, _, w, h] = ui.bounds;
    // A frame of four corners round it.
    let r = radius + 9.0;
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = (at.0 + sx * r, at.1 + sy * r);
        let arm = r * 0.34;
        let line = [
            (corner.0 - sx * arm, corner.1),
            corner,
            (corner.0, corner.1 - sy * arm),
        ];
        ui.c.path(&line, false, 2.5, ui.t.accent);
    }
    let (wide, high) = (292.0, 88.0);
    let left = if at.0 + r + 14.0 + wide < w - 12.0 {
        at.0 + r + 14.0
    } else {
        at.0 - r - 14.0 - wide
    };
    let card: Rect = [left, (at.1 - high / 2.0).clamp(70.0, h - high - 80.0), wide, high];
    ui.glass(card, 16.0);
    let [x, y, ..] = card;
    let icon = if single { "cube" } else { "globe" };
    ui.icon_box([x + 12.0, y + 12.0, 64.0, 64.0], spot.picture.as_ref(), icon);
    let (x, room) = (x + 90.0, wide - 102.0);
    ui.text_in(&spot.name, (x, y + 25.0), room, BODY, ui.t.bright());
    ui.state(spot, (x, y + 47.0), room, 2);
}

impl Lobby {
    /// Whether the eye is anywhere but wide open.
    pub fn blinking(&self, now: f64, motion: bool) -> bool {
        self.space.blink(now, motion).0 > 0.0
    }
}

/// Lets the mouse button that is not used by the planets through to nothing.
pub(super) fn swallow(ui: &mut Ui) {
    ui.events.retain(|e| {
        !matches!(e, Event::Press(Mouse::Left | Mouse::Right) | Event::Release(_))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_planet_has_a_place_of_its_own() {
        for count in 1..=PAGE {
            let seats: Vec<_> = (0..count).map(|i| seat(i, count)).collect();
            for (i, a) in seats.iter().enumerate() {
                for b in &seats[..i] {
                    let apart = (a.1 - b.1).rem_euclid(1.0);
                    assert!(a.0 != b.0 || apart.min(1.0 - apart) > 0.09, "{count}: {a:?} {b:?}");
                }
            }
        }
        assert_eq!(ORBITS.iter().map(|o| o.0).sum::<usize>(), PAGE);
    }

    #[test]
    fn the_eye_closes_over_the_change() {
        let mut space = Space::default();
        assert_eq!(space.blink(0.0, true), (0.0, false));
        space.go(true, 10.0);
        assert_eq!(space.blink(10.0, true), (0.0, false));
        assert!(!space.blink(10.0 + f64::from(SHUT) * 0.9, true).1);
        let (closed, there) = space.blink(10.0 + f64::from(SHUT) + 0.001, true);
        assert!(there && closed > 0.95);
        assert_eq!(space.blink(12.0, true), (0.0, true));
        // Without animations it is there at once.
        assert_eq!(space.blink(10.0, false), (0.0, true));
    }

    #[test]
    fn the_flight_ends_at_the_planet() {
        let camera = Camera {
            middle: (800.0, 450.0),
            to: (300.0, 200.0),
            near: 1.0,
        };
        assert_eq!(camera.see((300.0, 200.0)), (800.0, 450.0));
        let still = Camera { near: 0.0, ..camera };
        assert_eq!(still.see((300.0, 200.0)), (300.0, 200.0));
    }

    #[test]
    fn noise_stays_between_its_ends() {
        for i in 0..2000 {
            let at = [i as f32 * 0.37 - 300.0, i as f32 * 0.11, i as f32 * -0.23];
            let n = noise(7, at);
            assert!((0.0..=1.0).contains(&n), "{n}");
        }
    }
}
