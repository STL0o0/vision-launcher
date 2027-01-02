//! What every page is built from. A frame is drawn and answered in one go: a widget draws
//! itself and says whether it was used, and what lies on top of it is known from the frame
//! before.
use crate::{
    canvas::{Align, Canvas, Rect, Type, inside, overlap},
    edit::Edit,
    theme::{Theme, fade},
};
use horizon_client_render::{clipboard::Clipboard, hud::HudBatch};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};
use vision_config::{Keybind, Module, Store};

pub type Id = u64;

/// An id from anything that names a widget.
pub fn id(of: impl Hash) -> Id {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// How long things take to move, in seconds.
pub const QUICK: f64 = 0.15;
pub const SLOW: f64 = 0.24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouse {
    Left,
    Right,
    Middle,
    Other(u8),
}

/// What the player did since the last frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Press(Mouse),
    Release(Mouse),
    /// Lines of a wheel, up being more than 0.
    Scroll(f32),
    /// A key by Minecraft's name with the modifiers held (`vision_config::keybind`).
    Key {
        name: String,
        modifiers: u8,
    },
    KeyUp(String),
    Text(char),
}

/// Something the game does for the menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Close,
    EditHud,
    /// Shows a folder in the system's file browser.
    OpenFolder(std::path::PathBuf),
    /// Shows a file in the program for its kind.
    OpenFile(std::path::PathBuf),
    /// Shows a page in the browser.
    OpenLink(String),
    /// A mod's button.
    Action {
        module: &'static str,
        key: &'static str,
    },
    /// Opens the settings that an installed mod of Horizon's list brings, and turns one on or off.
    OpenMod(String),
    SwitchMod(String),
    Sound(Sound),
    /// Opens Vision's own menu.
    OpenMenu,
    /// Something of the lobby or the pause screen.
    Menu(crate::menus::Ask),
    /// Something is done to the lobby's scenes.
    Scene(crate::menus::Change),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Open,
    Close,
    Click,
    On,
    Off,
    Slide,
    Error,
}

/// One of the game's own controls.
#[derive(Clone, Debug, PartialEq)]
pub struct GameKey {
    pub id: String,
    pub title: String,
    pub group: String,
    pub bind: Keybind,
    pub is_default: bool,
}

/// What the menu needs of the game.
pub trait Host {
    fn clipboard(&mut self) -> &mut dyn Clipboard;
    /// A key by Minecraft's name, in the player's language.
    fn key_name(&self, key: &str) -> String;
    fn game_keys(&self) -> Vec<GameKey> {
        Vec::new()
    }
    /// Binds one of the game's controls, or puts back its default for `None`.
    fn set_game_key(&mut self, _id: &str, _bind: Option<Keybind>) {}
    fn player(&self) -> String;
    /// Under the player's name.
    fn version(&self) -> String;
    /// Where exported profiles go.
    fn export_folder(&self) -> std::path::PathBuf;
    /// The player's face over `rect` (GUI pixels). False when there is none.
    fn draw_face(&self, _batch: &mut HudBatch, _rect: [f32; 4], _alpha: f32) -> bool {
        false
    }
    /// The player as they are, for the menus they stand in. False when there is nobody yet.
    fn draw_player(&mut self, _batch: &mut HudBatch, _figure: crate::menus::Figure) -> bool {
        false
    }
}

#[derive(Clone, Copy)]
struct Motion {
    from: f32,
    to: f32,
    start: f64,
    length: f64,
    used: u64,
}

impl Motion {
    fn at(&self, now: f64) -> f32 {
        let t = ((now - self.start) / self.length).clamp(0.0, 1.0) as f32;
        // Ease out cubic, which is what [.33, 1, .68, 1] draws.
        let t = 1.0 - (1.0 - t).powi(3);
        self.from + (self.to - self.from) * t
    }
}

#[derive(Clone, Copy, Default)]
struct Scroll {
    target: f32,
    height: f32,
}

/// What stays from one frame to the next.
#[derive(Default)]
pub struct Memory {
    motions: HashMap<Id, Motion>,
    scrolls: HashMap<Id, Scroll>,
    /// Regions that take the mouse from what is under them, with their layer: the last frame's
    /// and the ones gathered now.
    covers: Vec<(u8, Rect)>,
    covering: Vec<(u8, Rect)>,
    /// Held down on, until the button is let go.
    pub held: Option<Id>,
    /// Where the mouse was when it was pressed.
    pub held_at: (f32, f32),
    pub edit: Option<Edit>,
    pub last_mouse: (f32, f32),
    /// Something was dragged further than a click.
    pub dragged: bool,
    frame: u64,
    /// The tooltip's words, and since when the mouse has rested on it.
    tip: Option<(Id, f64)>,
    pub requests: Vec<Request>,
    last_slide: f64,
    /// Where things a tour can point at are this frame.
    pub marks: HashMap<&'static str, Rect>,
    /// What can be pressed this frame, for the keys and the controller.
    pub stops: Vec<Rect>,
    /// What [`Memory::join`] carries over: motions begun again, and a field left.
    restarted: Vec<Id>,
    left_edit: bool,
}

impl Memory {
    pub fn scroll_to(&mut self, area: Id, y: f32) {
        self.scrolls.entry(area).or_default().target = y;
    }
    pub fn sound(&mut self, sound: Sound) {
        self.requests.push(Request::Sound(sound));
    }
    /// Starts a motion again from 0, for a page that comes in.
    pub fn restart(&mut self, of: Id) {
        self.motions.remove(&of);
        self.restarted.push(of);
    }
    pub fn leave_edit(&mut self) {
        self.edit = None;
        self.left_edit = true;
    }
    /// Takes in what was asked of another memory while this one was in use.
    pub fn join(&mut self, mut asked: Memory) {
        self.requests.append(&mut asked.requests);
        for of in asked.restarted {
            self.motions.remove(&of);
        }
        if asked.left_edit {
            self.edit = None;
        }
        self.scrolls.extend(asked.scrolls);
        self.restarted.clear();
        self.left_edit = false;
    }
}

/// How the mouse meets a widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Touch {
    pub over: bool,
    pub held: bool,
    pub clicked: bool,
    /// Clicked with the right button.
    pub menu: bool,
}

pub struct Ui<'a> {
    pub c: Canvas<'a>,
    pub host: &'a mut dyn Host,
    pub store: &'a mut Store,
    pub modules: &'a [&'static dyn Module],
    pub t: Theme,
    pub mem: &'a mut Memory,
    pub events: Vec<Event>,
    /// In design pixels.
    pub mouse: (f32, f32),
    /// The modifiers held.
    pub modifiers: u8,
    /// Popups stay inside this: the window, or the whole screen for the HUD editor.
    pub bounds: Rect,
    pub now: f64,
    /// Off: everything jumps to where it is going.
    pub motion: bool,
    layer: u8,
    clip: Rect,
    /// Said above everything at the end of the frame.
    tip: Option<(String, Rect)>,
}

const EVERYWHERE: Rect = [-1e5, -1e5, 2e5, 2e5];

impl<'a> Ui<'a> {
    pub fn new(
        c: Canvas<'a>,
        host: &'a mut dyn Host,
        store: &'a mut Store,
        modules: &'a [&'static dyn Module],
        t: Theme,
        mem: &'a mut Memory,
        events: Vec<Event>,
        mouse: (f32, f32),
        now: f64,
        motion: bool,
    ) -> Self {
        mem.frame += 1;
        mem.covers = std::mem::take(&mut mem.covering);
        mem.marks.clear();
        mem.stops.clear();
        if events.iter().any(|e| matches!(e, Event::Press(_))) {
            mem.held = None;
            mem.held_at = mouse;
            mem.dragged = false;
        }
        Self {
            c,
            host,
            store,
            modules,
            t,
            mem,
            events,
            mouse,
            modifiers: 0,
            bounds: [0.0, 0.0, crate::WIDTH, crate::HEIGHT],
            now,
            motion,
            layer: 0,
            clip: EVERYWHERE,
            tip: None,
        }
    }

    /// Ends the frame: what was let go of is no longer held, and motions of widgets that are gone
    /// are forgotten.
    pub fn finish(&mut self) {
        self.draw_tip();
        self.mem.last_mouse = self.mouse;
        if self.pressed(Mouse::Left)
            && let Some(edit) = &self.mem.edit
            && self.mem.held != Some(edit.id)
        {
            self.mem.edit = None;
        }
        if self.released(Mouse::Left) || self.released(Mouse::Right) {
            self.mem.held = None;
        }
        if self.mem.frame.is_multiple_of(512) {
            let frame = self.mem.frame;
            self.mem.motions.retain(|_, m| frame - m.used < 512);
        }
    }

    pub fn pressed(&self, button: Mouse) -> bool {
        self.events.contains(&Event::Press(button))
    }
    pub fn released(&self, button: Mouse) -> bool {
        self.events.contains(&Event::Release(button))
    }
    /// Takes a press of the key `name` with exactly `modifiers`.
    pub fn take_key(&mut self, name: &str, modifiers: u8) -> bool {
        let at = self.events.iter().position(
            |e| matches!(e, Event::Key { name: n, modifiers: m } if n == name && *m == modifiers),
        );
        at.map(|i| self.events.remove(i)).is_some()
    }

    /// `to`, got to over `seconds` since it last changed.
    pub fn ease(&mut self, of: Id, to: f32, seconds: f64) -> f32 {
        self.ease_from(of, to, to, seconds)
    }
    /// [`Self::ease`], starting at `first` when it was not there before.
    pub fn ease_from(&mut self, of: Id, first: f32, to: f32, seconds: f64) -> f32 {
        let (now, frame) = (self.now, self.mem.frame);
        if !self.motion {
            return to;
        }
        let m = self.mem.motions.entry(of).or_insert(Motion {
            from: first,
            to,
            start: now,
            length: seconds,
            used: frame,
        });
        m.used = frame;
        if m.to != to {
            (m.from, m.to, m.start, m.length) = (m.at(now), to, now, seconds);
        }
        m.at(now)
    }
    /// Says that `rect` is what a tour's `name` means.
    pub fn mark(&mut self, name: &'static str, rect: Rect) {
        self.mem.marks.insert(name, rect);
    }
    pub fn flag(&mut self, of: Id, on: bool) -> f32 {
        self.ease(of, f32::from(on), QUICK)
    }

    /// Whether the mouse is on `rect` with nothing over it.
    pub fn over(&self, rect: Rect) -> bool {
        inside(rect, self.mouse)
            && inside(self.clip, self.mouse)
            && !self
                .mem
                .covers
                .iter()
                .any(|(layer, r)| *layer > self.layer && inside(*r, self.mouse))
    }

    /// Whether any of `rect` can be seen.
    pub fn seen(&self, rect: Rect) -> bool {
        let part = overlap(self.clip, rect);
        part[2] > 0.0 && part[3] > 0.0
    }

    /// Makes `rect` something to press.
    pub fn touch(&mut self, of: Id, rect: Rect) -> Touch {
        if self.seen(rect) {
            self.mem.stops.push(rect);
        }
        let over = self.over(rect);
        if over && (self.pressed(Mouse::Left) || self.pressed(Mouse::Right)) {
            self.mem.held = Some(of);
        }
        let held = self.mem.held == Some(of);
        Touch {
            over,
            held,
            clicked: over && held && self.released(Mouse::Left) && !self.mem.dragged,
            menu: over && held && self.released(Mouse::Right),
        }
    }

    /// Where a drag of `of` has the mouse, while it goes on.
    pub fn drag(&mut self, of: Id, rect: Rect) -> Option<(f32, f32)> {
        if self.pressed(Mouse::Left) && self.over(rect) {
            self.mem.held = Some(of);
        }
        (self.mem.held == Some(of)).then_some(self.mouse)
    }

    /// Draws `what` with nothing outside `rect` showing or taking the mouse.
    pub fn clip<T>(&mut self, rect: Rect, what: impl FnOnce(&mut Self) -> T) -> T {
        let start = self.c.batch.vertices.len();
        let outer = self.clip;
        self.clip = overlap(outer, rect);
        let out = what(self);
        self.clip = outer;
        let (x, y) = self.c.place.to_gui((rect[0], rect[1]));
        let (right, bottom) = self.c.place.to_gui((rect[0] + rect[2], rect[1] + rect[3]));
        self.c.batch.clip_since(start, x, y, right, bottom);
        out
    }

    /// Draws `what` over everything so far; `cover` keeps the mouse from what is under it.
    pub fn above<T>(&mut self, cover: Rect, what: impl FnOnce(&mut Self) -> T) -> T {
        let outer = std::mem::replace(&mut self.clip, EVERYWHERE);
        self.layer += 1;
        self.mem.covering.push((self.layer, cover));
        let out = what(self);
        self.layer -= 1;
        self.clip = outer;
        out
    }

    pub fn faded<T>(&mut self, alpha: f32, what: impl FnOnce(&mut Self) -> T) -> T {
        let outer = self.c.alpha;
        self.c.alpha *= alpha;
        let out = what(self);
        self.c.alpha = outer;
        out
    }

    /// A page that scrolls: `what` draws it from the `y` it is given and returns where it ends.
    pub fn scroll(&mut self, of: Id, rect: Rect, what: impl FnOnce(&mut Self, f32) -> f32) {
        let [x, y, w, h] = rect;
        let mut state = self.mem.scrolls.get(&of).copied().unwrap_or_default();
        let most = (state.height - h).max(0.0);
        if self.over(rect) {
            for event in &self.events {
                if let Event::Scroll(lines) = event {
                    state.target -= lines * 64.0;
                }
            }
        }
        let bar = [x + w - 9.0, y, 9.0, h];
        let thumb_h = (h * h / state.height.max(1.0)).max(32.0);
        if most > 0.0
            && let Some((_, my)) = self.drag(id((of, "bar")), bar)
        {
            state.target = (my - y - thumb_h / 2.0) / (h - thumb_h) * most;
        }
        state.target = state.target.clamp(0.0, most);
        let at = self.ease(id((of, "at")), state.target, QUICK).min(most);
        let end = self.clip(rect, |ui| what(ui, y - at));
        state.height = end + at - y;
        self.mem.scrolls.insert(of, state);
        if most > 0.0 {
            let wide = self.over(bar) || self.mem.held == Some(id((of, "bar")));
            let lit = self.flag(id((of, "lit")), wide);
            let thumb = [
                x + w - 6.0 - lit,
                y + at / most * (h - thumb_h),
                3.0 + 2.0 * lit,
                thumb_h,
            ];
            self.c.rect(thumb, 3.0, fade(self.t.text, 0.18 + 0.2 * lit));
        }
    }

    pub fn text(&mut self, text: &str, at: (f32, f32), kind: Type, align: Align, argb: u32) -> f32 {
        self.c.text(text, at, kind, align, argb)
    }

    /// `text` cut to `width`; the whole of it is said on hover when it was cut.
    pub fn text_in(
        &mut self,
        text: &str,
        at: (f32, f32),
        width: f32,
        kind: Type,
        argb: u32,
    ) -> f32 {
        let shown = self.c.fit(text, width, kind);
        let drawn = self.c.text(&shown, at, kind, Align::Left, argb);
        if shown != text {
            let rect = [at.0, at.1 - kind.size * 0.7, drawn, kind.size * 1.4];
            self.tip(rect, text);
        }
        drawn
    }

    /// Says `text` once the mouse has rested on `rect`.
    pub fn tip(&mut self, rect: Rect, text: &str) {
        let of = id((text, rect[0].to_bits(), rect[1].to_bits()));
        if !self.over(rect) || self.mem.held.is_some() {
            if self.mem.tip.is_some_and(|(id, _)| id == of) {
                self.mem.tip = None;
            }
            return;
        }
        match self.mem.tip {
            Some((id, since)) if id == of => {
                if self.now - since > 0.4 {
                    self.tip = Some((text.into(), rect));
                }
            }
            _ => self.mem.tip = Some((of, self.now)),
        }
    }

    fn draw_tip(&mut self) {
        let Some((text, rect)) = self.tip.take() else {
            return;
        };
        let kind = crate::canvas::SMALL;
        let lines = self.c.wrap(&text, 320.0, kind);
        let w = lines
            .iter()
            .fold(0.0f32, |w, l| w.max(self.c.width(l, kind)))
            + 20.0;
        let h = lines.len() as f32 * 17.0 + 12.0;
        let [left, top, wide, _] = self.bounds;
        let most = (left + wide - w - 8.0).max(left + 8.0);
        let x = (rect[0] + rect[2] / 2.0 - w / 2.0).clamp(left + 8.0, most);
        let y = if rect[1] - h - 6.0 > top + 4.0 {
            rect[1] - h - 6.0
        } else {
            rect[1] + rect[3] + 6.0
        };
        self.c.rect([x, y, w, h], crate::theme::SM, self.t.popup);
        self.c.border([x, y, w, h], crate::theme::SM, self.t.border);
        for (i, line) in lines.iter().enumerate() {
            let at = (x + 10.0, y + 14.5 + i as f32 * 17.0);
            self.c.text(line, at, kind, Align::Left, self.t.text);
        }
    }

    /// A sound for a slider, not more often than one can be heard.
    pub fn slide_sound(&mut self) {
        if self.now - self.mem.last_slide > 0.06 {
            self.mem.last_slide = self.now;
            self.mem.sound(Sound::Slide);
        }
    }
}
