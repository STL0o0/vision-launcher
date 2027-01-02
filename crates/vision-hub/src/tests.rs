//! The menu used as a player uses it: the mouse and the keys go in, the settings change.
use crate::{
    Event, Frame, GameKey, HEIGHT, Host, Hub, Mouse, PREFS, Page, Request, WIDTH, canvas::Place,
    popups::Popup,
};
use horizon_client_render::{
    clipboard::Clipboard,
    hud::{HudAtlas, HudBatch},
};
use std::{path::PathBuf, sync::Mutex};
use vision_config::{Category, Colour, Document, Keybind, Module, Opt, Store, settings};

settings! {
    struct Lamp in LAMP = ("lamp", "Lamp", "Shines.", Category::Render, "on") {
        on: bool = false => Opt::switch("Enabled"),
        bright: f32 = 0.0 => Opt::slider("Brightness", 0.0, 10.0).step(1.0),
        name: String = String::new() => Opt::text("Name"),
        key: Keybind = Keybind::none() => Opt::keys("Key"),
        colour: Colour = Colour::WHITE => Opt::colour("Colour"),
        secret: bool = false => Opt::switch("Only with it on").only_with("on"),
    }
}
settings! {
    struct Bell in BELL = ("bell", "Bell", "Rings.", Category::Hud, "on") {
        on: bool = false => Opt::switch("Enabled"),
    }
}

/// The settings are the game's own statics, so the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

#[derive(Default)]
struct Board(String);
impl Clipboard for Board {
    fn get(&mut self) -> String {
        self.0.clone()
    }
    fn set(&mut self, text: &str) {
        self.0 = text.into();
    }
}

#[derive(Default)]
struct Game {
    board: Board,
    bound: Vec<(String, Option<Keybind>)>,
}
impl Host for Game {
    fn clipboard(&mut self) -> &mut dyn Clipboard {
        &mut self.board
    }
    fn key_name(&self, key: &str) -> String {
        key.trim_start_matches("key.keyboard.").to_uppercase()
    }
    fn game_keys(&self) -> Vec<GameKey> {
        vec![GameKey {
            id: "key.jump".into(),
            title: "Jump".into(),
            group: "Movement".into(),
            bind: Keybind::key("key.keyboard.space"),
            is_default: true,
        }]
    }
    fn set_game_key(&mut self, id: &str, bind: Option<Keybind>) {
        self.bound.push((id.into(), bind));
    }
    fn player(&self) -> String {
        "Player".into()
    }
    fn version(&self) -> String {
        "Vision".into()
    }
    fn export_folder(&self) -> PathBuf {
        std::env::temp_dir()
    }
}

/// Draws no items and no player.
struct Things;

impl vision_hud::Host for Things {
    fn item(
        &mut self,
        _: &mut HudBatch,
        _: &HudAtlas,
        _: &vision_hud::Stack,
        _: (f32, f32),
        _: f32,
        _: bool,
    ) {
    }
    fn player(
        &mut self,
        _: &mut HudBatch,
        _: &HudAtlas,
        _: [f32; 4],
        _: vision_hud::paper::Turn,
    ) -> bool {
        false
    }
    fn sound(&mut self, _: &str, _: f32, _: f32) {}
}

pub(crate) struct Desk {
    pub hub: Hub,
    pub stage: vision_hud::Stage,
    pub modifiers: u8,
    game: Game,
    store: Store,
    atlas: HudAtlas,
    pub now: f64,
    /// In design pixels.
    pub mouse: (f32, f32),
    pub asked: Vec<Request>,
    /// In GUI pixels, for [`Self::with_frame`].
    pub pointer: (f32, f32),
    _folder: tempfile::TempDir,
    _turn: std::sync::MutexGuard<'static, ()>,
}

const MODULES: [&dyn Module; 2] = [&LAMP, &BELL];

impl Desk {
    pub fn new() -> Self {
        let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        PREFS.reset_all();
        LAMP.reset_all();
        BELL.reset_all();
        let folder = tempfile::tempdir().expect("a folder");
        let documents: Vec<&'static dyn Document> = vec![&PREFS, &LAMP, &BELL];
        let mut desk = Self {
            hub: Hub::new(),
            stage: vision_hud::Stage::new(),
            modifiers: 0,
            game: Game::default(),
            store: Store::open(folder.path().into(), documents),
            atlas: HudAtlas::boot(),
            now: 1.0,
            mouse: (0.0, 0.0),
            asked: Vec::new(),
            pointer: (0.0, 0.0),
            _folder: folder,
            _turn: turn,
        };
        // Everything where it is going, so that a click lands on what was seen.
        PREFS.change(|p| (p.motion, p.first_tours) = (false, false));
        desk.hub.open();
        desk.frame(Vec::new());
        desk
    }

    /// The screen in GUI pixels, and window pixels to one of them.
    pub fn screen(&self) -> (f32, f32) {
        let batch = HudBatch::scratch([1920, 1080]);
        (batch.width, batch.height)
    }
    pub fn gui(&self) -> f32 {
        HudBatch::scratch([1920, 1080]).scale
    }

    /// One frame of a menu that is not the hub, with the mouse at [`Self::pointer`].
    pub fn with_frame(&mut self, events: Vec<Event>, draw: impl FnOnce(Frame)) {
        let mut batch = HudBatch::scratch([1920, 1080]);
        self.atlas.font.begin_frame(batch.scale);
        let (screen, gui) = ((batch.width, batch.height), batch.scale);
        draw(Frame {
            open: true,
            modifiers: self.modifiers,
            batch: &mut batch,
            atlas: &self.atlas,
            screen,
            gui,
            mouse: self.pointer,
            events,
            now: self.now,
            host: &mut self.game,
            store: &mut self.store,
            modules: &MODULES,
        });
        let sound = |v: &[f32; 2]| v[0].is_finite() && v[1].is_finite();
        assert!(batch.vertices.iter().all(|v| sound(&v.pos)));
        self.now += 0.01;
    }

    pub fn frame(&mut self, events: Vec<Event>) {
        let size = [1920, 1080];
        let mut batch = HudBatch::scratch(size);
        self.atlas.font.begin_frame(batch.scale);
        let (screen, gui) = ((batch.width, batch.height), batch.scale);
        let place = Place::centred(screen, gui, (WIDTH, HEIGHT), PREFS.get().size);
        let facts = vision_hud::Facts {
            editing: true,
            now: self.now,
            ..Default::default()
        };
        let editing = self.hub.is_editing();
        if editing {
            let when = vision_hud::When::default();
            self.stage
                .draw(&mut batch, &self.atlas, &facts, &mut Things, when);
        }
        let frame = Frame {
            open: true,
            modifiers: self.modifiers,
            batch: &mut batch,
            atlas: &self.atlas,
            screen,
            gui,
            mouse: place.to_gui(self.mouse),
            events,
            now: self.now,
            host: &mut self.game,
            store: &mut self.store,
            modules: &MODULES,
        };
        if editing {
            let bench = crate::Bench {
                stage: &mut self.stage,
                host: &mut Things,
                facts: &facts,
            };
            self.hub.draw_editor(frame, bench);
        } else {
            self.hub.draw(frame);
        }
        assert!(
            batch
                .vertices
                .iter()
                .all(|v| v.pos[0].is_finite() && v.pos[1].is_finite())
        );
        self.now += 0.01;
        self.asked.extend(self.hub.take_requests());
    }

    fn press(&mut self, x: f32, y: f32, button: Mouse) {
        self.mouse = (x, y);
        self.frame(Vec::new());
        self.frame(vec![Event::Press(button)]);
        self.frame(vec![Event::Release(button)]);
        self.frame(Vec::new());
    }
    fn click(&mut self, x: f32, y: f32) {
        self.press(x, y, Mouse::Left);
    }
    fn key(&mut self, name: &str, modifiers: u8) {
        let name = format!("key.keyboard.{name}");
        self.frame(vec![
            Event::Key {
                name: name.clone(),
                modifiers,
            },
            Event::KeyUp(name),
        ]);
        self.frame(Vec::new());
    }
    fn typed(&mut self, text: &str) {
        self.frame(text.chars().map(Event::Text).collect());
    }
    fn settings(&mut self) {
        self.hub.go(Page::Options {
            module: "lamp",
            tab: String::new(),
        });
        self.frame(Vec::new());
        self.frame(Vec::new());
    }
}

/// The first card, its footer, and the second one's.
const CARD: (f32, f32) = (416.0, 190.0);
const FOOT: (f32, f32) = (416.0, 256.0);
/// The middles of the settings page's rows, in order, and of its controls.
const CONTROL: f32 = 1329.0;

#[test]
fn a_cards_footer_turns_the_mod_on_and_the_card_opens_it() {
    let mut desk = Desk::new();
    desk.click(FOOT.0, FOOT.1);
    assert!(LAMP.get().on);
    assert_eq!(*desk.hub.page(), Page::Mods);
    desk.click(FOOT.0, FOOT.1);
    assert!(!LAMP.get().on);
    desk.click(CARD.0, CARD.1);
    assert_eq!(
        *desk.hub.page(),
        Page::Options {
            module: "lamp",
            tab: String::new()
        }
    );
    // The mouse's back button, then forward.
    desk.press(700.0, 600.0, Mouse::Other(4));
    assert_eq!(*desk.hub.page(), Page::Mods);
    desk.press(700.0, 600.0, Mouse::Other(5));
    assert_ne!(*desk.hub.page(), Page::Mods);
}

#[test]
fn a_horizon_mods_card_opens_its_settings_or_says_how_to_reach_it() {
    let mut desk = Desk::new();
    let added = |name: &str, settings, on| crate::Added {
        id: name.to_lowercase(),
        name: name.into(),
        version: "2.0.0".into(),
        on,
        settings,
        switch: true,
        keys: vec![("Open".into(), "key.keyboard.v".into())],
        ..Default::default()
    };
    // The tab of their own is the last one.
    let mut show = |one: crate::Added| {
        desk.hub.set_added(vec![one]);
        desk.hub.mods_tab = usize::MAX;
        desk.asked.clear();
        desk.click(CARD.0, CARD.1);
        desk.asked.retain(|r| !matches!(r, Request::Sound(_)));
        std::mem::take(&mut desk.asked)
    };
    assert_eq!(show(added("Voice", true, true)), [Request::OpenMod("voice".into())]);
    assert_eq!(show(added("Voice", true, false)), [], "one that is off has no page");
    assert_eq!(show(added("Quiet", false, true)), []);
    desk.click(FOOT.0, FOOT.1);
    assert!(desk.asked.contains(&Request::SwitchMod("quiet".into())));
    // All of them are on the first tab too, and the search finds them.
    desk.hub.mods_tab = 0;
    desk.hub.filter = "quiet".into();
    desk.asked.clear();
    desk.click(FOOT.0, FOOT.1);
    assert!(desk.asked.contains(&Request::SwitchMod("quiet".into())));
    // Gone again, the tab is too.
    desk.hub.set_added(Vec::new());
    desk.hub.filter.clear();
    desk.hub.mods_tab = usize::MAX;
    desk.frame(Vec::new());
}

#[test]
fn a_menu_over_the_page_keeps_the_click_from_what_is_under_it() {
    let mut desk = Desk::new();
    desk.press(CARD.0, CARD.1, Mouse::Right);
    assert!(matches!(desk.hub.popup, Some(Popup::Menu { .. })));
    // The menu lies over the footer: its second entry makes the mod a favourite.
    desk.click(CARD.0 + 60.0, CARD.1 + 57.0);
    assert!(desk.hub.popup.is_none());
    assert!(!LAMP.get().on);
    assert_eq!(PREFS.get().favourites, ["lamp"]);
    // A click outside only closes it.
    desk.press(CARD.0, CARD.1, Mouse::Right);
    desk.click(1200.0, 650.0);
    assert!(desk.hub.popup.is_none());
    assert_eq!(*desk.hub.page(), Page::Mods);
}

#[test]
fn a_card_is_dragged_to_another_place_and_that_is_kept() {
    let mut desk = Desk::new();
    desk.mouse = CARD;
    desk.frame(vec![Event::Press(Mouse::Left)]);
    for x in [430.0, 500.0, 700.0] {
        desk.mouse.0 = x;
        desk.frame(Vec::new());
    }
    desk.frame(Vec::new());
    desk.frame(vec![Event::Release(Mouse::Left)]);
    desk.frame(Vec::new());
    assert_eq!(PREFS.get().order, ["bell", "lamp"]);
    assert_eq!(*desk.hub.page(), Page::Mods);
}

/// The middle of the control of the row called `title`, found the way a player does: by trying
/// down the page until `it` happens.
fn seek(desk: &mut Desk, x: f32, mut it: impl FnMut(&mut Desk) -> bool) -> bool {
    let mut y = 100.0;
    while y < 690.0 {
        desk.click(x, y);
        if it(desk) {
            return true;
        }
        y += 12.0;
    }
    false
}

#[test]
fn the_controls_change_the_settings() {
    let mut desk = Desk::new();
    desk.settings();
    assert!(seek(&mut desk, CONTROL, |_| LAMP.get().on));
    // The far end of the slider.
    let rail = CONTROL + 21.0 - 84.0 - 10.0;
    assert!(seek(&mut desk, rail, |_| LAMP.get().bright > 8.0));
    assert!(seek(&mut desk, 1200.0, |d| {
        d.typed("abc");
        LAMP.get().name == "abc"
    }));
    desk.key("backspace", 0);
    desk.key("a", vision_config::keybind::CTRL);
    desk.typed("hi");
    assert_eq!(LAMP.get().name, "hi");
}

#[test]
fn a_bind_takes_the_keys_held_and_escape_unbinds_it() {
    let mut desk = Desk::new();
    desk.settings();
    assert!(seek(&mut desk, 1250.0, |d| d.hub.recording.is_some()));
    assert!(desk.hub.wants_keys());
    let hold = |name: &str, modifiers| Event::Key {
        name: format!("key.keyboard.{name}"),
        modifiers,
    };
    desk.frame(vec![hold("left.shift", 2)]);
    desk.frame(vec![hold("g", 2)]);
    desk.frame(vec![Event::KeyUp("key.keyboard.g".into())]);
    desk.frame(Vec::new());
    let bind = Keybind {
        keys: vec!["key.keyboard.g".into()],
        modifiers: 2,
    };
    assert_eq!(LAMP.get().key, bind);
    assert!(seek(&mut desk, 1250.0, |d| d.hub.recording.is_some()));
    desk.key("escape", 0);
    assert!(!LAMP.get().key.is_bound());
    // That escape was the bind's: the menu is still open.
    assert!(!desk.asked.contains(&Request::Close));
    desk.key("escape", 0);
    assert!(desk.asked.contains(&Request::Close));
}

#[test]
fn search_finds_an_option_and_goes_to_it() {
    let mut desk = Desk::new();
    desk.key("k", vision_config::keybind::CTRL);
    assert!(matches!(desk.hub.popup, Some(Popup::Search { .. })));
    desk.typed("brightnes");
    desk.key("enter", 0);
    assert_eq!(
        *desk.hub.page(),
        Page::Options {
            module: "lamp",
            tab: "General".into()
        }
    );
    assert_eq!(desk.hub.filter, "Brightness");
}

#[test]
fn a_profile_is_made_named_and_deleted() {
    let mut desk = Desk::new();
    LAMP.change(|l| l.bright = 7.0);
    desk.hub.go(Page::Profiles);
    desk.frame(Vec::new());
    // The card after the default one makes a new profile.
    desk.click(690.0, 190.0);
    assert!(matches!(desk.hub.popup, Some(Popup::Name { .. })));
    desk.frame(Vec::new());
    desk.typed("bad/name");
    desk.key("enter", 0);
    assert!(matches!(
        &desk.hub.popup,
        Some(Popup::Name { error: Some(_), .. })
    ));
    desk.key("a", vision_config::keybind::CTRL);
    desk.typed("PvP");
    desk.key("enter", 0);
    assert!(desk.hub.popup.is_none());
    assert_eq!(desk.store.profile(), "PvP");
    assert_eq!(LAMP.get().bright, 0.0);
    // Back to the default one, whose settings are as they were.
    desk.store.open_profile("").expect("the default profile");
    assert_eq!(LAMP.get().bright, 7.0);
    desk.store.delete_profile("PvP").expect("deleted");
    assert_eq!(desk.store.profile_names(), [""]);
}

#[test]
fn every_page_and_theme_draws_at_every_size_and_with_motion() {
    let mut desk = Desk::new();
    PREFS.change(|p| p.motion = true);
    for palette in crate::theme::Palette::ALL {
        PREFS.change(|p| p.palette = *palette);
        for page in [
            Page::Mods,
            Page::Options {
                module: "lamp",
                tab: String::new(),
            },
            Page::Options {
                module: "gone",
                tab: String::new(),
            },
            Page::Profiles,
            Page::Keybinds,
            Page::Wardrobe,
            Page::Packs,
            Page::Themes,
            Page::Fonts,
            Page::Preferences,
            Page::Credits,
        ] {
            desk.hub.go(page);
            for _ in 0..3 {
                desk.frame(vec![Event::Scroll(-1.0)]);
            }
        }
    }
    for (w, h) in [
        (320, 240),
        (640, 480),
        (1280, 720),
        (3840, 2160),
        (800, 1600),
    ] {
        for gui in 1..=4 {
            let gui = gui as f32;
            let screen = (w as f32 / gui, h as f32 / gui);
            let place = Place::centred(screen, gui, (WIDTH, HEIGHT), 1.4);
            let (x, y) = place.to_gui((WIDTH, HEIGHT));
            assert!(
                place.origin.0 >= 0.0 && place.origin.1 >= 0.0,
                "{w}x{h} at {gui}"
            );
            assert!(
                x <= screen.0 + 1.0 && y <= screen.1 + 1.0,
                "{w}x{h} at {gui}"
            );
        }
    }
}

#[test]
fn the_first_tour_shows_once_and_leaves_out_what_is_not_there() {
    let mut desk = Desk::new();
    PREFS.change(|p| p.first_tours = true);
    desk.hub.open();
    desk.frame(Vec::new());
    assert!(desk.hub.guide.is_on());
    // Nothing under it can be pressed.
    desk.press(WIDTH - 35.0, 37.0, Mouse::Left);
    assert!(desk.asked.iter().all(|r| *r != Request::Close));
    for _ in 0..12 {
        desk.frame(vec![Event::Key {
            name: "key.keyboard.enter".into(),
            modifiers: 0,
        }]);
    }
    assert!(!desk.hub.guide.is_on());
    assert_eq!(PREFS.get().tours, ["mods"]);
    desk.hub.open();
    desk.frame(Vec::new());
    assert!(!desk.hub.guide.is_on());
}
