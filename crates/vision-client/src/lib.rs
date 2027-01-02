//! Vision's own menu and mods in the running game. One [`Vision`] lives on the window's thread,
//! from the start screen to the last world; the game hands it window events and a batch to draw
//! in, and carries out what it asks for.
#![forbid(unsafe_code)]
mod heard;
mod host;
mod hud;
mod invites;
mod menus;
pub mod parts;
mod replay;
mod slow;
#[cfg(test)]
mod tests;

use horizon_client_render::{
    clipboard::SystemClipboard,
    hud::{HudAtlas, HudBatch},
    keybinds,
    settings::Settings,
};
use std::{
    cell::RefCell,
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use horizon_client_render::vision::fonts;
use vision_config::{
    Document, Keybind, Module, Store,
    keybind::{ALT, CTRL, META, Press, SHIFT},
    store::Notice,
};
use vision_hub::{
    Bench, Event, Frame, Hub, Menus, Mouse, PREFS, menus::scenes::Scenes,
};
use vision_hud::{Facts, LAYER, look::STYLE, vanilla::MINECRAFT};
use vision_replay::settings::REPLAY;
use winit::{
    event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent},
    keyboard::{ModifiersState, PhysicalKey},
};

pub use host::Player;
pub use hud::{frame, happen, has_huds};
pub use menus::Show;
pub use replay::ReplayKey;
pub use slow::SlowSays;
pub use vision_config;
pub use vision_hub::{Added, PREFS as PREFERENCES, Request, Sound, menus as screens, prefs, tour::Step};
pub use vision_hud;

/// How much of Minecraft's music is heard while other programs play, from 0 to 1.
pub fn music_level() -> f32 {
    vision_hush::level(PREFS.get().make_room)
}
/// The players who said that they play Vision, since the game started.
static VISION_USERS: std::sync::Mutex<std::collections::BTreeSet<u128>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

pub fn plays_vision(uuid: u128, plays: bool) {
    let mut users = VISION_USERS.lock().unwrap_or_else(|e| e.into_inner());
    if plays {
        users.insert(uuid);
    } else {
        users.remove(&uuid);
    }
}
/// Whether names get Vision's logo, and whether others are told to give the player's one.
pub fn marks_names() -> bool {
    PREFS.get().name_marks
}
pub fn shares_mark() -> bool {
    PREFS.get().share_mark
}
/// Which of the players in a tab list get the logo.
pub fn marks_listed(ids: &[u128], own: u128) -> Vec<bool> {
    if !marks_names() {
        return Vec::new();
    }
    let users = VISION_USERS.lock().unwrap_or_else(|e| e.into_inner());
    ids.iter().map(|id| *id == own || users.contains(id)).collect()
}

/// The mods menu's theme for the game's own settings pages.
pub fn settings_look() -> horizon_client_render::vision::Look {
    let prefs = PREFS.get();
    let t = prefs.theme();
    horizon_client_render::vision::Look {
        page: t.page,
        sidebar: t.sidebar,
        card: t.card,
        control: t.control,
        popup: t.popup,
        border: t.border,
        text: t.text,
        muted: t.muted,
        on_accent: t.on_accent,
        accent: t.accent,
        thumb: t.thumb,
        track: t.track,
        success: t.success,
        warning: t.warning,
        danger: t.danger,
        light: t.light,
        glows: prefs.glows,
        round: t.round,
        pixel: t.pixel,
    }
}
pub use vision_media::Now;
pub use vision_mods::{self as mods, crosshair};
pub use vision_mods_agpl::{self as agpl, sprint};
pub use vision_net;
pub use vision_replay;
pub use vision_packs;
pub use vision_pov;
pub use vision_wardrobe;

/// What plays on this computer.
pub fn song() -> Option<Now> {
    vision_media::now()
}

/// Every mod with settings, in the order the menu lists them.
pub fn modules() -> Vec<&'static dyn Module> {
    let mut all = vision_mods::modules();
    all.extend(vision_mods_agpl::modules());
    all.push(&MINECRAFT);
    all.push(&REPLAY);
    all.push(&vision_wardrobe::WARDROBE);
    all.push(&vision_pov::LIVE_POV);
    all.sort_by_key(|m| m.about().name);
    all
}

/// The keys that do in every menu what they do in the game: a screenshot, the debug screen and
/// the full screen.
const ALWAYS: [&str; 3] = ["key.keyboard.f2", "key.keyboard.f3", "key.keyboard.f11"];

/// What became of a window event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Took {
    /// The game's to handle.
    No,
    /// Taken.
    Yes,
    /// The key that opens the menu, and nothing is open.
    Open,
    /// The key that opens the HUD editor.
    EditHud,
}

/// What the menu is told of the game each time it is drawn.
pub struct Around<'a> {
    pub batch: &'a mut HudBatch,
    pub atlas: &'a HudAtlas,
    /// In GUI pixels.
    pub mouse: (f32, f32),
    pub settings: &'a mut Settings,
    pub player: &'a str,
    pub version: &'a str,
    /// The player's skin in the atlas.
    pub skin: Option<&'a str>,
    /// The world the player lives in: its server's address, empty for one of their own.
    pub world: Option<&'a str>,
    /// What the HUD editor shows. Without it the HUDs show examples.
    pub scene: Option<Scene<'a>>,
    /// Draws the player for the menus they stand in, which the hub is not.
    pub figure: Option<Player<'a>>,
}

/// The game as a HUD sees it, and what draws its items.
pub struct Scene<'a> {
    pub facts: Facts,
    pub host: Box<dyn vision_hud::Host + 'a>,
}

/// What the game has to do after the menu was drawn.
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    pub requests: Vec<Request>,
    /// The game's own settings were changed: save and apply them.
    pub settings: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Closed,
    Menu,
    Editor,
    /// Replay's editor.
    Studio,
    /// The name of a take is asked for.
    Naming,
}

pub struct Vision {
    hub: Hub,
    /// The lobby, the pause screen and the tours of the game's own menus.
    menus: Menus,
    /// What the player did there since the last frame.
    menu_events: heard::Heard,
    pub scenes: Scenes,
    play: hud::Play,
    store: Store,
    modules: Vec<&'static dyn Module>,
    mode: Mode,
    /// The editor was opened from the menu and goes back to it.
    back: bool,
    /// When the menu or the editor opened.
    since: f64,
    events: heard::Heard,
    /// Where the window last said the mouse is.
    pointer: Option<(f32, f32)>,
    /// The modifiers held.
    modifiers: u8,
    started: Instant,
    clipboard: SystemClipboard,
    invites: invites::Invites,
    /// Knows the codes of Play with Friends.
    pub is_code: fn(&str) -> bool,
    exports: PathBuf,
    root: PathBuf,
    replay: replay::Replay,
    /// The Slow Mod Finder while it runs, and what the game has to say for it.
    slow: Option<slow::Slow>,
    slow_says: Option<slow::SlowSays>,
    /// The player is in a world, as of the last frame.
    in_world: bool,
    /// The menu closed by itself: the game has to hear of it.
    closes: bool,
    /// No field of the game's waits for letters: the keys that record work over its screens.
    pub may_record: bool,
    /// A screen of the game's is over Replay's editor, which waits for it to close.
    pub aside: bool,
    /// The keys and buttons held, by Minecraft's names.
    held: HashSet<String>,
    /// The font as it was last set: the menu and the game's options both change it.
    font: String,
    /// The one before Minecraft's, for when the options turn that off.
    before: String,
    /// The switch of the Discord activity, which the game's options have too.
    discord: bool,
}

thread_local! {
    static VISION: RefCell<Option<Vision>> = const { RefCell::new(None) };
}

/// Vision on this thread, its settings read from `folder` the first time.
pub fn with<T>(folder: impl FnOnce() -> PathBuf, what: impl FnOnce(&mut Vision) -> T) -> T {
    VISION.with_borrow_mut(|vision| what(vision.get_or_insert_with(|| Vision::new(&folder()))))
}

/// Vision on this thread once there is one.
fn known(what: impl FnOnce(&mut Vision)) {
    VISION.with_borrow_mut(|vision| {
        if let Some(vision) = vision {
            what(vision);
        }
    });
}

/// Whether the menu stops a singleplayer world.
pub fn pauses() -> bool {
    PREFS.get().pause
}

/// Whether the game's HUD is hidden behind the menu. The editor needs it to be seen.
pub fn hides_hud() -> bool {
    let (editing, studio) = VISION.with_borrow(|v| {
        let v = v.as_ref();
        (
            v.is_some_and(Vision::is_editing),
            v.is_some_and(Vision::has_studio),
        )
    });
    if studio {
        return !REPLAY.get().hud;
    }
    PREFS.get().hide_hud && !editing
}

/// Live POV's question, its picture and its sign, over everything else.
pub fn draw_pov(batch: &mut HudBatch, atlas: &HudAtlas, gui: f32, mouse: Option<(f32, f32)>, menu: bool) {
    let t = PREFS.get().theme();
    vision_pov::draw::draw(vision_pov::draw::Screen {
        batch,
        atlas,
        gui,
        inks: vision_pov::draw::Inks {
            sheet: t.popup,
            control: t.chip | 0xFF00_0000,
            border: t.border,
            text: t.text,
            muted: t.muted,
            accent: t.accent,
            on_accent: t.on_accent,
            round: t.round,
        },
        mouse,
        menu,
        key: &|bind| bind.label(|key| keybinds::display_name(key).plain()),
    });
}

/// Writes what has changed, before the game ends.
pub fn save() {
    known(|vision| vision.store.save());
}

fn modifiers_of(state: ModifiersState) -> u8 {
    [
        (state.control_key(), CTRL),
        (state.shift_key(), SHIFT),
        (state.alt_key(), ALT),
        (state.super_key(), META),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .fold(0, |all, (_, bit)| all | bit)
}

fn button(button: MouseButton) -> Mouse {
    match button {
        MouseButton::Left => Mouse::Left,
        MouseButton::Right => Mouse::Right,
        MouseButton::Middle => Mouse::Middle,
        MouseButton::Back => Mouse::Other(4),
        MouseButton::Forward => Mouse::Other(5),
        MouseButton::Other(n) => Mouse::Other(n.saturating_add(1).min(255) as u8),
    }
}

impl Vision {
    fn new(folder: &Path) -> Self {
        let modules = modules();
        let mut huds = vision_mods_agpl::HUDS.to_vec();
        huds.push(&vision_replay::hud::RECORDING);
        vision_hud::widgets::add(huds);
        let mut documents: Vec<&'static dyn Document> = vec![&PREFS, &STYLE, &LAYER];
        documents.extend(modules.iter().map(|m| *m as &'static dyn Document));
        let root = folder.join("vision");
        vision_wardrobe::start(&root);
        vision_packs::start(folder, &root);
        let tools = root.join("replay").join("ffmpeg");
        vision_pov::set_tool(Arc::new(move |progress| {
            vision_replay::ffmpeg::resolve(&REPLAY.get().ffmpeg, &tools, progress)
        }));
        fonts::look_in(&root.join("fonts"));
        let mut vision = Self {
            hub: Hub::new(),
            menus: Menus::default(),
            menu_events: heard::Heard::default(),
            scenes: Scenes::open(root.join("scenes"), menus::dice()),
            play: hud::Play::default(),
            exports: root.join("exports"),
            root: root.clone(),
            replay: replay::Replay::default(),
            slow: None,
            slow_says: None,
            in_world: false,
            closes: false,
            may_record: false,
            aside: false,
            store: Store::open(root, documents),
            modules,
            mode: Mode::Closed,
            back: false,
            since: 0.0,
            events: heard::Heard::default(),
            pointer: None,
            modifiers: 0,
            started: Instant::now(),
            clipboard: SystemClipboard::default(),
            invites: invites::Invites::default(),
            is_code: |_| false,
            held: HashSet::new(),
            // Told to the options at the first frame: the launcher may have picked another.
            font: String::new(),
            before: fonts::VISION.into(),
            discord: PREFS.get().discord,
        };
        let font = PREFS.get().font.clone();
        fonts::choose(&font);
        if font != fonts::MINECRAFT {
            vision.before = font;
        }
        vision
    }

    /// The menu at the packs page.
    pub fn open_packs(&mut self, shaders: bool) {
        use vision_packs::Kind;
        self.open();
        let kind = if shaders { Kind::Shaders } else { Kind::Textures };
        self.hub.packs_of(kind);
    }

    /// The menu's switch of the Discord activity and the options' are one. Whether that changed
    /// the options.
    fn same_discord(&mut self) -> bool {
        let (menu, options) = (PREFS.get().discord, horizon_discord::enabled());
        if menu != self.discord {
            self.discord = menu;
            horizon_discord::set_enabled(menu);
            return options != menu;
        }
        if options != self.discord {
            self.discord = options;
            PREFS.change(|p| p.discord = options);
        }
        false
    }

    pub fn is_open(&self) -> bool {
        self.mode != Mode::Closed && !(self.aside && self.mode == Mode::Studio)
    }

    pub fn is_editing(&self) -> bool {
        self.mode == Mode::Editor
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// Whether [`Vision::draw`] has something on screen that moves.
    pub fn draws(&self) -> bool {
        self.is_open() || self.menus.shown().is_some() || self.hub.toasts.showing(self.now())
    }

    pub fn open(&mut self) {
        if self.mode == Mode::Editor {
            self.hub.close_editor();
        }
        if self.mode != Mode::Menu {
            self.mode = Mode::Menu;
            self.since = self.now();
            self.events.clear();
            self.hub.open();
        }
    }

    /// Whether the menus show every world and server.
    pub fn wants_all(&self) -> bool {
        self.menus.wants_all()
    }

    /// Whether the menu shows the player in their clothes.
    pub fn shows_player(&self) -> bool {
        self.mode == Mode::Menu && *self.hub.page() == vision_hub::Page::Wardrobe
    }

    /// Opens the waypoints with a new one where the player stands.
    pub fn new_waypoint(&mut self) {
        self.open();
        self.hub.new_waypoint();
    }

    /// Opens the settings of one mod.
    pub fn open_mod(&mut self, module: &'static str) {
        self.open();
        self.hub.go(vision_hub::Page::Options {
            module,
            tab: String::new(),
        });
    }

    /// Something else shows for a while, and [`Vision::resume`] brings the menu back as it was.
    pub fn step_aside(&mut self) {
        self.mode = Mode::Closed;
        self.events.clear();
        self.store.save();
    }

    pub fn resume(&mut self) {
        self.mode = Mode::Menu;
        self.events.clear();
    }

    /// The installed mods that aren't Vision's.
    pub fn set_added(&mut self, added: Vec<vision_hub::Added>) {
        self.hub.set_added(added);
    }

    /// Opens the HUD editor, over the menu when that is open.
    pub fn edit(&mut self) {
        if self.mode != Mode::Editor {
            self.back = self.mode == Mode::Menu;
            self.mode = Mode::Editor;
            self.since = self.now();
            self.events.clear();
            self.hub.open_editor();
        }
    }

    pub fn close(&mut self) {
        if self.mode == Mode::Editor {
            self.hub.close_editor();
        }
        // What was over Replay's editor goes back to it.
        self.mode = if self.replay.studio.is_some() {
            Mode::Studio
        } else {
            Mode::Closed
        };
        self.events.clear();
        self.store.save();
    }

    /// Whether every key of `bind` is held.
    pub fn is_down(&self, bind: &Keybind, modifiers: ModifiersState) -> bool {
        bind.is_down(modifiers_of(modifiers), |k| self.held.contains(k))
    }

    /// Whether a key or button is held, by Minecraft's name for it.
    pub fn holds(&self, name: &str) -> bool {
        self.held.contains(name)
    }

    /// A key the automation socket presses or lets go, by Minecraft's name for it: it sends no
    /// window event.
    pub fn hold(&mut self, name: &str, down: bool) {
        if down {
            self.held.insert(name.into());
        } else {
            self.held.remove(name);
        }
    }

    /// Hears a window event. `free` says whether a key may act now: no text field has the
    /// keyboard and no other screen waits for a key.
    pub fn event(&mut self, event: &WindowEvent, modifiers: ModifiersState, free: bool) -> Took {
        let modifiers = modifiers_of(modifiers);
        self.modifiers = modifiers;
        match event {
            WindowEvent::ModifiersChanged(now) => {
                self.modifiers = modifiers_of(now.state());
                Took::No
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let name = match event.physical_key {
                    PhysicalKey::Code(code) => keybinds::key_name(code),
                    PhysicalKey::Unidentified(_) => None,
                };
                let typed = event.text.as_deref().unwrap_or_default();
                let pressed = event.state == ElementState::Pressed;
                self.key(name, typed, modifiers, (pressed, event.repeat), free)
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.mouse(*button, *state == ElementState::Pressed, modifiers, free)
            }
            WindowEvent::MouseWheel { delta, .. } if self.listens() => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(at) => (at.y / 40.0) as f32,
                };
                if lines != 0.0 {
                    self.heard().push(Event::Scroll(lines));
                }
                Took::Yes
            }
            WindowEvent::DroppedFile(file) if self.mode == Mode::Menu && self.hub.dropped(file) => {
                Took::Yes
            }
            WindowEvent::Ime(Ime::Commit(text)) if self.listens() => {
                self.heard().extend(text.chars().map(Event::Text));
                Took::Yes
            }
            WindowEvent::CursorMoved { position, .. } => {
                let at = (position.x as f32, position.y as f32);
                self.pointer = Some(at);
                self.heard().moved(at);
                Took::No
            }
            WindowEvent::Focused(true) => {
                self.look_for_invite();
                Took::No
            }
            WindowEvent::Focused(false) => {
                self.held.clear();
                vision_mods::keys::forget();
                self.modifiers = 0;
                Took::No
            }
            _ => Took::No,
        }
    }

    fn key(
        &mut self,
        name: Option<&'static str>,
        typed: &str,
        modifiers: u8,
        (pressed, repeat): (bool, bool),
        free: bool,
    ) -> Took {
        let asked = match name {
            Some(name) if pressed && !repeat => self.asked(name, modifiers),
            _ => None,
        };
        if let Some(name) = name
            && !repeat
        {
            self.hud_key(name, modifiers, pressed, free);
        }
        if !self.is_open() {
            match asked {
                Some(open) if free && !self.menus.wants_keys() => return open,
                _ if self.menus.takes_all() => {}
                _ => return Took::No,
            }
        }
        let types = self.typing();
        if !types && name.is_some_and(|name| ALWAYS.contains(&name)) {
            return Took::No;
        }
        if self.is_open()
            && let Some(asked) = asked
            && !types
            && self.again(asked)
        {
            return Took::Yes;
        }
        if !pressed {
            self.heard()
                .extend(name.map(|name| Event::KeyUp(name.into())));
            // A key held since before the menu opened is let go in the game too.
            return Took::No;
        }
        self.heard().extend(name.map(|name| Event::Key {
            name: name.into(),
            modifiers,
        }));
        if modifiers & (CTRL | META) == 0 || modifiers & ALT != 0 {
            let typed = typed.chars().filter(|c| !c.is_control());
            self.heard().extend(typed.map(Event::Text));
        }
        Took::Yes
    }

    fn mouse(&mut self, which: MouseButton, pressed: bool, modifiers: u8, free: bool) -> Took {
        let name = keybinds::mouse_name(which);
        let asked = pressed.then(|| self.asked(&name, modifiers)).flatten();
        self.hud_key(&name, modifiers, pressed, free);
        if !self.is_open() {
            let clicks = matches!(which, MouseButton::Left | MouseButton::Right);
            return match asked {
                Some(open) if free => open,
                _ if self.menus.takes_all() => self.pressed(which, pressed),
                _ if pressed && clicks && self.play.press(self.now()) => Took::Yes,
                _ => Took::No,
            };
        }
        self.pressed(which, pressed)
    }

    fn pressed(&mut self, which: MouseButton, pressed: bool) -> Took {
        let which = button(which);
        let event = if pressed {
            Event::Press(which)
        } else {
            Event::Release(which)
        };
        let at = self.pointer;
        self.heard().button(event, at);
        // As with keys, a release is the game's too.
        if pressed { Took::Yes } else { Took::No }
    }

    /// The key that opened what is open, or the one of the other, was pressed. Whether that
    /// does something.
    fn again(&mut self, asked: Took) -> bool {
        match (self.mode, asked) {
            (Mode::Editor, Took::Open) => self.open(),
            (Mode::Menu, Took::EditHud) => self.edit(),
            (Mode::Studio | Mode::Naming, _) => return false,
            _ if PREFS.get().key_closes => self.hub.close(),
            _ => return false,
        }
        true
    }

    /// Notes a key or button that went down or up, and lets the HUDs with keys of their own
    /// hear it while the player plays.
    fn hud_key(&mut self, name: &str, modifiers: u8, pressed: bool, free: bool) {
        vision_mods::keys::heard(name, pressed, free && !self.is_open());
        if free && !self.is_open() || !pressed {
            let now = self.now();
            let held = |k: &str| self.held.contains(k);
            self.play.stage.key(name, modifiers, held, pressed, now);
            if pressed && free {
                let press = Press {
                    key: name,
                    modifiers,
                    held: &held,
                };
                self.replay.pressed(&press, true);
                vision_mods_agpl::pressed(&press);
                vision_mods::pressed(&press);
            }
            if pressed && PREFS.get().hide_huds_key.pressed_by(name, modifiers, held) {
                self.play.hidden = !self.play.hidden;
            }
        } else if self.may_record {
            let held = |k: &str| self.held.contains(k);
            let press = Press {
                key: name,
                modifiers,
                held: &held,
            };
            self.replay.pressed(&press, false);
        }
        if pressed {
            self.held.insert(name.into());
        } else {
            self.held.remove(name);
        }
    }

    /// What pressing `key` opens.
    fn asked(&self, key: &str, modifiers: u8) -> Option<Took> {
        let prefs = PREFS.get();
        let held = |k: &str| self.held.contains(k);
        if prefs.open_key.pressed_by(key, modifiers, held) {
            Some(if prefs.hud_first && !self.is_open() {
                Took::EditHud
            } else {
                Took::Open
            })
        } else if prefs.edit_key.pressed_by(key, modifiers, held) {
            Some(Took::EditHud)
        } else {
            None
        }
    }

    /// Draws the menu when it is open and what has to be said when it is not, and keeps the
    /// files. With [`Request::Close`] it has closed here already.
    pub fn draw(&mut self, mut around: Around) -> Asked {
        self.store.tick(Instant::now());
        self.in_world = around.world.is_some();
        let mut settings = self.same_font(around.settings) | self.same_discord();
        for notice in self.store.take_notices() {
            self.say(&notice);
        }
        let now = self.now();
        if hud::has_huds() {
            self.play.lives_in(now, around.world);
        }
        vision_mods::smart_search::frame(&self.root);
        if !self.is_open() && !self.hub.toasts.showing(now) {
            return Asked {
                settings,
                ..Asked::default()
            };
        }
        if matches!(self.mode, Mode::Studio | Mode::Naming) {
            let requests = self.draw_replay(around);
            if requests.contains(&Request::Close) {
                self.close();
            }
            return Asked { requests, settings };
        }
        let mut nowhere = hud::Nowhere;
        let mut blank = Facts::default();
        let mut scene = around.scene.take();
        let (facts, stage_host): (&mut Facts, &mut dyn vision_hud::Host) = match &mut scene {
            Some(scene) => (&mut scene.facts, scene.host.as_mut()),
            None => (&mut blank, &mut nowhere),
        };
        if self.is_editing() {
            self.staged(around.batch, around.atlas, facts, stage_host);
        }
        let (screen, gui) = (
            (around.batch.width, around.batch.height),
            around.batch.scale,
        );
        let mut host = host::InGame {
            clipboard: &mut self.clipboard,
            settings: &mut *around.settings,
            atlas: around.atlas,
            player: around.player,
            version: around.version,
            skin: around.skin,
            exports: &self.exports,
            figure: around.figure.map(|draw| draw as host::Player),
            changed: false,
        };
        // A preview has the menu step aside, so it is seen in the world.
        let peeks = self.mode == Mode::Menu && vision_mods::particles::preview().is_some();
        let (events, at) = self.events.frame(gui);
        let frame = Frame {
            batch: around.batch,
            atlas: around.atlas,
            screen,
            gui,
            mouse: at.unwrap_or(around.mouse),
            events,
            modifiers: self.modifiers,
            now,
            host: &mut host,
            store: &mut self.store,
            modules: &self.modules,
            open: self.mode != Mode::Closed && !peeks,
        };
        if self.mode == Mode::Editor {
            let bench = Bench {
                stage: &mut self.play.stage,
                host: stage_host,
                facts,
            };
            self.hub.draw_editor(frame, bench);
        } else {
            self.hub.draw(frame);
        }
        settings |= host.changed;
        settings |= self.same_font(around.settings) | self.same_discord();
        let mut requests = self.hub.take_requests();
        for r in &mut requests {
            if matches!(r, Request::Action { module, key }
                if *module == vision_hud::vanilla::ID && *key == "edit")
            {
                *r = Request::EditHud;
            }
        }
        let mut shown = None;
        requests.retain(|r| match r {
            Request::Action {
                module: "voice_chat",
                key: "open",
            } if around.world.is_none() => {
                self.open_mod("voice_chat");
                self.tell("Voice Chat", "Join a server to open its menu.");
                false
            }
            Request::Action {
                module: "schematics",
                key: "open",
            } if around.world.is_none() => {
                self.tell("Schematics", "Join a world to see your schematics.");
                false
            }
            Request::Action { module, key } => {
                self.closes |= *module == "schematics";
                let (ours, file) = self.slow_button(module, key);
                shown = file.or(shown.take());
                !ours && !vision_mods::press(module, key)
            }
            _ => true,
        });
        requests.extend(shown.map(Request::OpenFile));
        if std::mem::take(&mut self.closes) {
            requests.push(Request::Close);
        }
        if around.world.is_none() && vision_mods::particles::preview().is_some() {
            vision_mods::particles::end_preview();
            self.tell("Particles", "Join a world to see a preview.");
        }
        if self.is_editing() && self.back && requests.contains(&Request::Close) {
            requests.retain(|r| *r != Request::Close);
            self.open();
        } else if requests.contains(&Request::Close) {
            self.close();
        }
        if requests.contains(&Request::EditHud) {
            requests.retain(|r| *r != Request::EditHud);
            self.edit();
        }
        Asked { requests, settings }
    }

    /// The menu's font choice and the game's options' are one. Whether that changed the options.
    fn same_font(&mut self, settings: &mut Settings) -> bool {
        let (menu, minecraft) = (PREFS.get().font.clone(), settings.extras.minecraft_font);
        let mut changed = false;
        if menu != self.font {
            fonts::choose(&menu);
            settings.extras.minecraft_font = menu == fonts::MINECRAFT;
            changed = settings.extras.minecraft_font != minecraft;
            self.font = menu;
        } else if minecraft != (self.font == fonts::MINECRAFT) {
            self.font = if minecraft {
                fonts::MINECRAFT.into()
            } else {
                self.before.clone()
            };
            PREFS.change(|p| p.font.clone_from(&self.font));
            fonts::choose(&self.font);
        }
        if self.font != fonts::MINECRAFT && self.before != self.font {
            self.before.clone_from(&self.font);
        }
        vision_hud::look::set_menu_font(settings.extras.minecraft_font);
        changed
    }

    /// Tells the player what became of a settings file.
    fn say(&mut self, notice: &Notice) {
        let name = |id: &str| {
            let module = self.modules.iter().find(|m| m.id() == id);
            module.map_or("Vision", |m| m.about().name).to_owned()
        };
        match notice {
            Notice::Reset { id, options } => {
                let what = match options.len() {
                    0 => "Its settings could not be read and are the defaults again.".to_owned(),
                    1 => "One of its settings could not be read and is the default again.".into(),
                    n => {
                        format!("{n} of its settings could not be read and are the defaults again.")
                    }
                };
                self.hub.toasts.warn(&name(id), &what);
            }
            Notice::NotSaved { id, why } => {
                let title = format!("{} is not saved", name(id));
                self.hub.toasts.warn(&title, why);
            }
        }
    }

    /// Whether the key `name`, which just went down, answers Live POV's question or ends it.
    pub fn pov_key(&self, name: &str, modifiers: ModifiersState) -> bool {
        let modifiers = modifiers_of(modifiers);
        vision_pov::draw::key(|bind| bind.pressed_by(name, modifiers, |key| self.held.contains(key)))
    }

    /// Something for the player to read in the corner.
    pub fn tell(&mut self, title: &str, text: &str) {
        self.hub.toasts.say(title, text);
    }

    /// Where the active profile's settings are.
    pub fn folder(&self) -> std::path::PathBuf {
        self.store.folder()
    }

    /// The menu's sounds as the game's own: which one, its pitch and how loud.
    pub fn sound(sound: Sound) -> Option<(&'static str, f32, f32)> {
        let prefs = PREFS.get();
        let (event, pitch, volume) = match sound {
            Sound::Open => ("minecraft:ui.toast.in", 1.15, 0.9),
            Sound::Close => ("minecraft:ui.toast.out", 1.1, 0.9),
            Sound::Click => ("minecraft:ui.button.click", 1.0, 0.5),
            Sound::On => ("minecraft:ui.button.click", 1.25, 0.5),
            Sound::Off => ("minecraft:ui.button.click", 0.85, 0.5),
            Sound::Slide => ("minecraft:ui.button.click", 1.7, 0.12),
            Sound::Error => ("minecraft:block.note_block.bass", 0.7, 0.8),
        };
        prefs
            .sounds
            .then_some((event, pitch, volume * prefs.volume))
    }
}
