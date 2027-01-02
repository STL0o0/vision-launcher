//! The menus that take the whole screen: the lobby, which is the main menu with the player in a
//! scene from their worlds, and the pause screen. What is in them and where follows PolyPlus's
//! (Polyfrost, GPL-3.0, `THIRD_PARTY_NOTICES.md`), as far as it doesn't need their servers.
mod accounts;
mod crash;
mod customize;
pub(crate) mod kit;
mod lobby;
mod pause;
pub mod scenes;
mod space;
#[cfg(test)]
mod tests;
mod widgets;

use crate::{
    PREFS,
    canvas::{Canvas, Place, Rect, Slant, inside},
    prefs::PauseStyle,
    shell::Frame,
    tour::{Guide, Step},
    ui::{Event, Memory, Mouse, Request, SLOW, Ui, id},
};
use scenes::Scene;
use vision_hud::{cover::Covers, photo::Photo, turn::Turn as Fade};
use vision_media::Now;

pub use accounts::{Account, Switching};
pub use customize::Change;
pub(crate) use lobby::Lobby;
pub(crate) use pause::Pause;

/// Which menu shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Lobby,
    Pause,
    /// What went wrong, after a crash or a lost connection.
    Crash,
    /// One of the game's own, by the name its tour goes by.
    Game(&'static str),
}

/// What the game does for these menus.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Plays the world in this folder.
    World(String),
    /// Joins the server at this address.
    Server(String),
    /// Joins the friend's world that is offered, or doesn't.
    Invite(bool),
    Open(Open),
    /// Presses the pause menu's button with this id.
    Row(u8),
    /// Makes a scene of where the player is.
    SaveScene,
    /// Looks who is signed in to the Launcher.
    Accounts,
    /// Goes on as the account with this id, and no longer wants to.
    Account(String),
    NoAccount,
}

/// Something the game has a screen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Worlds,
    NewWorld,
    Servers,
    AddServer,
    DirectConnect,
    Realms,
    Friends,
    Options,
    Language,
    Accessibility,
    Credits,
    /// The editor of what was recorded.
    Replays,
    Quit,
}

/// How a world or a server is.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Ready,
    /// The server was not heard of yet.
    Asking,
    Online {
        players: Option<i64>,
        ms: u64,
    },
    Offline,
    /// It can't be played, and why.
    Blocked(String),
}

/// A world or a server to play.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// The world's folder or the server's address.
    pub id: String,
    pub name: String,
    pub detail: String,
    pub picture: Option<Photo>,
    pub state: State,
}

/// One of the pause menu's buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: u8,
    pub label: String,
    pub icon: &'static str,
    pub on: bool,
    /// Why it is off, or what it is.
    pub tip: String,
    pub kind: Kind,
    /// Where Minecraft's own menu has it, in GUI pixels.
    pub at: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Resume,
    Plain,
    /// Under "More" where there is little room.
    More,
    Quit,
}

/// Where the player is, for the pause screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Where {
    /// "Singleplayer", "Multiplayer".
    pub kind: String,
    pub name: String,
    pub detail: String,
    /// For how many seconds.
    pub since: u64,
}

/// Where the player's feet are in the scene and how high a block is there, as parts of the
/// screen's height; `across` is a part of its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub across: f32,
    pub down: f32,
    pub block: f32,
    /// How they are turned at first, in degrees.
    pub turn: f32,
}

impl Default for Stand {
    fn default() -> Self {
        Self {
            across: 0.5,
            down: 0.79,
            block: 0.27,
            turn: kit::REST,
        }
    }
}

/// The player as a menu shows them. Lengths are in GUI pixels, turns in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    /// Between the feet.
    pub feet: (f32, f32),
    /// A block's height.
    pub block: f32,
    /// To the right of facing the window.
    pub turn: f32,
    /// The head's, on top of the body's.
    pub look: (f32, f32),
    pub tilt: f32,
    pub alpha: f32,
}

/// What these menus show of the game.
pub struct Facts<'a> {
    pub worlds: &'a [Spot],
    pub servers: &'a [Spot],
    pub rows: &'a [Row],
    pub place: &'a Where,
    pub song: Option<Now>,
    pub scenes: &'a [Scene],
    /// The one that shows.
    pub scene: Option<&'a str>,
    /// Why no scene can be made here, or how far one is; nothing when it can.
    pub scene_state: scenes::Making,
    pub stand: Stand,
    /// How far the opening animation has become the menu, 0 to 1.
    pub opened: f32,
    /// Playing with others is allowed, and there are friends to show.
    pub online: bool,
    pub friends: bool,
    /// Replay is on: there is an editor to open.
    pub replays: bool,
    /// A friend's world the player may join, by what may be shown of its address.
    pub invite: Option<&'a str>,
    /// Who can play, when the game knows its Launcher.
    pub accounts: &'a [Account],
    pub switching: &'a Switching,
}

/// What the menus of the whole screen keep.
pub struct Menus {
    pub(crate) mem: Memory,
    pub(crate) guide: Guide,
    pub(crate) lobby: Lobby,
    pub(crate) pause: Pause,
    pub(crate) crash: crash::Crash,
    accounts: accounts::Accounts,
    pub(crate) covers: Covers,
    /// The names and the cover on their way from one song to the next.
    pub(crate) names: Fade<(String, String)>,
    pub(crate) picture: Fade<Option<Photo>>,
    pub(crate) frames: widgets::Frames,
    which: Option<Which>,
    /// Which of the last frame's things to press the keys are on.
    focus: Option<Rect>,
    real_mouse: (f32, f32),
}

impl Default for Menus {
    fn default() -> Self {
        Self {
            mem: Memory::default(),
            guide: Guide::default(),
            lobby: Lobby::default(),
            pause: Pause::default(),
            crash: crash::Crash::default(),
            accounts: accounts::Accounts::default(),
            covers: Covers::default(),
            names: Fade::default(),
            picture: Fade::default(),
            frames: widgets::Frames::default(),
            which: None,
            focus: None,
            real_mouse: (0.0, 0.0),
        }
    }
}

/// How many design pixels there are across a full window, as in PolyPlus.
const DESIGN: (f32, f32) = (1600.0, 900.0);
/// Smaller than this, text could not be read: less fits instead.
const LEAST: f32 = 0.72;

/// The whole of a `screen` of GUI pixels as the menus' design.
pub fn whole(screen: (f32, f32), gui: f32, zoom: f32) -> (Place, Rect) {
    let window = (screen.0 * gui, screen.1 * gui);
    let px = ((window.0 / DESIGN.0).min(window.1 / DESIGN.1) * zoom).max(LEAST);
    let place = Place {
        origin: (0.0, 0.0),
        scale: px / gui,
        gui,
    };
    (place, [0.0, 0.0, window.0 / px, window.1 / px])
}

/// Where the lobby's logo is, for the opening animation to end in: its left edge, the middle of
/// its capitals and its size, in GUI pixels.
pub fn logo_place(screen: (f32, f32), gui: f32) -> [f32; 3] {
    let (place, _) = whole(screen, gui, PREFS.get().size);
    let (x, y) = place.to_gui((kit::MARGIN, kit::NAV / 2.0));
    [x, y, kit::LOGO * place.scale]
}

impl Menus {
    /// Whether a tour covers the menu.
    pub fn is_touring(&self) -> bool {
        self.guide.is_on()
    }

    /// Whether every world and server is to be known, not only the last few.
    pub fn wants_all(&self) -> bool {
        self.lobby.space.is_open()
    }

    /// Shows the worlds or the servers as planets.
    pub fn show_planets(&mut self, now: f64) {
        self.lobby.space.go(true, now);
    }

    /// Whether typed keys belong to a field.
    pub fn wants_keys(&self) -> bool {
        self.mem.edit.is_some()
    }

    /// Opens or closes the lobby's panel for making it one's own.
    pub fn open_side(&mut self, open: bool) {
        self.lobby.customize = open;
    }

    pub fn shown(&self) -> Option<Which> {
        self.which
    }

    /// Another menu shows now, or none.
    pub fn show(&mut self, which: Option<Which>) {
        if self.which == which {
            return;
        }
        self.which = which;
        self.accounts = accounts::Accounts::default();
        self.guide.gone();
        self.mem.leave_edit();
        self.mem.held = None;
        self.focus = None;
        self.mem.restart(id("menu in"));
        match which {
            Some(Which::Lobby) => {
                self.lobby.arrive();
                self.guide.first("lobby");
            }
            Some(Which::Pause) => {
                self.pause = Pause::default();
                self.guide.first("pause");
            }
            Some(Which::Crash) => self.crash = crash::Crash::default(),
            Some(Which::Game(_)) | None => {}
        }
    }

    /// Starts the tour of one of the game's own menus, the first time it shows.
    pub fn first_tour(&mut self, of: &str, steps: Vec<Step>) {
        self.guide.first_with(of, steps);
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.mem.requests)
    }

    /// Whether the game's own cursor and keys have nothing to do here.
    pub fn takes_all(&self) -> bool {
        match self.which {
            Some(Which::Lobby | Which::Pause | Which::Crash) => true,
            Some(Which::Game(_)) => self.is_touring(),
            None => false,
        }
    }

    /// Draws the menu that shows. `marks` are the parts of the game's own menu that its tour
    /// points at, in GUI pixels.
    pub fn draw(&mut self, frame: Frame, facts: &Facts, marks: &[(&'static str, Rect)]) {
        let Some(which) = self.which else { return };
        let prefs = PREFS.get();
        let (place, all) = whole(frame.screen, frame.gui, prefs.size);
        let mut events = frame.events;
        let mouse = self.steer(&mut events, place.to_design(frame.mouse));
        self.guide.keys(&mut events, frame.now);
        let theme = PREFS.get().theme();
        let canvas = Canvas {
            batch: frame.batch,
            atlas: frame.atlas,
            place,
            alpha: 1.0,
            round: theme.round,
            slant: Slant::default(),
        };
        let mut mem = std::mem::take(&mut self.mem);
        let mut ui = Ui::new(
            canvas,
            frame.host,
            frame.store,
            frame.modules,
            theme,
            &mut mem,
            events,
            mouse,
            frame.now,
            prefs.motion,
        );
        let ui = &mut ui;
        ui.modifiers = frame.modifiers;
        ui.bounds = all;
        self.frames.note(ui.now);
        for (name, [x, y, w, h]) in marks {
            let (left, top) = place.to_design((*x, *y));
            ui.mark(name, [left, top, w / place.scale, h / place.scale]);
        }
        match which {
            Which::Lobby => self.draw_lobby(ui, facts, &prefs),
            Which::Pause => {
                let shown = ui.ease_from(id("menu in"), 0.0, 1.0, SLOW);
                if prefs.pause_style != PauseStyle::Minecraft {
                    self.draw_pause(ui, facts, &prefs, shown);
                }
            }
            Which::Crash => {
                let shown = ui.ease_from(id("menu in"), 0.0, 1.0, SLOW);
                self.draw_crash(ui, facts, shown);
            }
            Which::Game(_) => {}
        }
        if let Some(focus) = self.focus {
            let ring = crate::canvas::inset(focus, -2.0);
            ui.c.outline(ring, 10.0, 2.0, ui.t.accent);
        }
        self.guide.draw(ui);
        ui.finish();
        let asked = std::mem::replace(&mut self.mem, mem);
        self.mem.join(asked);
    }

    /// Lets Tab, the arrows and Enter move between the things to press. Where the mouse is for
    /// the menu: on what the keys are on, until it is moved.
    fn steer(&mut self, events: &mut Vec<Event>, mouse: (f32, f32)) -> (f32, f32) {
        let moved = (mouse.0 - self.real_mouse.0).hypot(mouse.1 - self.real_mouse.1) > 0.5;
        if moved || events.iter().any(|e| matches!(e, Event::Press(_))) {
            self.real_mouse = mouse;
            self.focus = None;
        }
        let stops = std::mem::take(&mut self.mem.stops);
        if self.mem.edit.is_some() || self.guide.is_on() {
            self.focus = None;
            return mouse;
        }
        let mut pressed = false;
        events.retain(|event| {
            let Event::Key { name, modifiers } = event else {
                return true;
            };
            let way = match name.trim_start_matches("key.keyboard.") {
                "tab" if *modifiers & vision_config::keybind::SHIFT != 0 => Way::Back,
                "tab" => Way::On,
                "left" => Way::Towards(-1.0, 0.0),
                "right" => Way::Towards(1.0, 0.0),
                "up" => Way::Towards(0.0, -1.0),
                "down" => Way::Towards(0.0, 1.0),
                "enter" | "keypad.enter" | "space" if self.focus.is_some() => {
                    pressed = true;
                    return false;
                }
                _ => return true,
            };
            self.focus = next(&stops, self.focus, way);
            false
        });
        if pressed {
            events.push(Event::Press(Mouse::Left));
            events.push(Event::Release(Mouse::Left));
        }
        match self.focus {
            Some([x, y, w, h]) => (x + w / 2.0, y + h / 2.0),
            None => mouse,
        }
    }

    /// What can be pressed, in GUI pixels, for whoever moves the pointer itself.
    pub fn stops(&self, screen: (f32, f32), gui: f32) -> Vec<Rect> {
        let (place, _) = whole(screen, gui, PREFS.get().size);
        let to = |[x, y, w, h]: Rect| {
            let (x, y) = place.to_gui((x, y));
            [x, y, w * place.scale, h * place.scale]
        };
        self.mem.stops.iter().copied().map(to).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    On,
    Back,
    Towards(f32, f32),
}

/// Where the focus goes from `at`.
fn next(stops: &[Rect], at: Option<Rect>, way: Way) -> Option<Rect> {
    let here = at.and_then(|at| stops.iter().position(|s| near(*s, at)));
    let Some(here) = here else {
        return match way {
            Way::Back => stops.last(),
            _ => stops.first(),
        }
        .copied();
    };
    let count = stops.len();
    let (dx, dy) = match way {
        Way::On => return Some(stops[(here + 1) % count]),
        Way::Back => return Some(stops[(here + count - 1) % count]),
        Way::Towards(dx, dy) => (dx, dy),
    };
    let middle = |[x, y, w, h]: Rect| (x + w / 2.0, y + h / 2.0);
    let from = middle(stops[here]);
    let cost = |to: Rect| {
        let (x, y) = middle(to);
        let (x, y) = (x - from.0, y - from.1);
        let (along, aside) = (x * dx + y * dy, (x * dy).abs() + (y * dx).abs());
        (along > 1.0).then_some(along + 2.5 * aside)
    };
    stops
        .iter()
        .filter_map(|s| cost(*s).map(|c| (c, *s)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, s)| s)
        .or(at)
}

fn near(a: Rect, b: Rect) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0) || {
        let (x, y) = (b[0] + b[2] / 2.0, b[1] + b[3] / 2.0);
        inside(a, (x, y)) && (a[2] - b[2]).abs() < 12.0
    }
}

/// How long it has been: "12m", "3h 05m".
pub(crate) fn lasted(seconds: u64) -> String {
    let minutes = seconds / 60;
    if minutes < 60 {
        format!("{minutes}m")
    } else {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    }
}
