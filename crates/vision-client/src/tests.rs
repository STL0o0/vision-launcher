use super::*;
use horizon_client_render::hud::HudAtlas;

/// One test at a time: the settings are the whole program's.
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Desk {
    vision: Vision,
    atlas: HudAtlas,
    settings: Settings,
    _folder: tempfile::TempDir,
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    Desk {
        vision: Vision::new(folder.path()),
        atlas: HudAtlas::boot(),
        settings: Settings::default(),
        _folder: folder,
    }
}

impl Desk {
    fn draw(&mut self) -> Asked {
        let mut batch = HudBatch::scratch([1920, 1080]);
        self.vision.draw(Around {
            batch: &mut batch,
            atlas: &self.atlas,
            mouse: (5.0, 5.0),
            settings: &mut self.settings,
            player: "Player",
            version: "Vision",
            skin: None,
            world: None,
            scene: None,
            figure: None,
        })
    }
    fn press(&mut self, key: &'static str, free: bool) -> Took {
        let took = self.vision.key(Some(key), "", 0, (true, false), free);
        self.vision.key(Some(key), "", 0, (false, false), free);
        took
    }
}

const SHIFT_KEY: &str = "key.keyboard.right.shift";

#[test]
fn the_key_opens_and_closes_the_menu_and_leaves_typing_alone() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    assert_eq!(desk.press(SHIFT_KEY, false), Took::No, "someone is typing");
    assert_eq!(desk.press("key.keyboard.g", true), Took::No);
    assert_eq!(desk.press(SHIFT_KEY, true), Took::Open);
    desk.vision.open();
    assert!(desk.draw().requests.contains(&Request::Sound(Sound::Open)));
    assert_eq!(
        desk.press("key.keyboard.g", true),
        Took::Yes,
        "not the game's"
    );
    assert_eq!(desk.press(SHIFT_KEY, true), Took::Yes);
    assert!(desk.draw().requests.contains(&Request::Close));
    assert!(!desk.vision.is_open());
    assert_eq!(
        desk.draw(),
        Asked::default(),
        "nothing is left on the screen"
    );
}

#[test]
fn escape_and_the_editor_key_are_heard() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    PREFS.change(|p| p.edit_key = Keybind::key("key.keyboard.h"));
    assert_eq!(desk.press("key.keyboard.h", true), Took::EditHud);
    desk.vision.open();
    desk.draw();
    desk.press("key.keyboard.escape", true);
    assert!(desk.draw().requests.contains(&Request::Close));
    PREFS.change(|p| p.edit_key = Keybind::none());
}

#[test]
fn the_font_is_one_choice_in_the_menu_and_the_options() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    PREFS.change(|p| p.font = fonts::MINECRAFT.into());
    assert!(desk.draw().settings && desk.settings.extras.minecraft_font);
    assert!(!desk.draw().settings, "said once");
    desk.settings.extras.minecraft_font = false;
    desk.draw();
    assert_eq!(PREFS.get().font, fonts::VISION);
}

#[test]
fn the_font_before_minecrafts_comes_back() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    PREFS.change(|p| p.font = "Geist".into());
    assert!(!desk.draw().settings && !desk.settings.extras.minecraft_font);
    desk.settings.extras.minecraft_font = true;
    desk.draw();
    assert_eq!(PREFS.get().font, fonts::MINECRAFT);
    desk.settings.extras.minecraft_font = false;
    desk.draw();
    assert_eq!(PREFS.get().font, "Geist");
    PREFS.change(|p| p.font = fonts::VISION.into());
    desk.draw();
}

#[test]
fn the_discord_activity_is_one_switch_in_the_menu_and_the_options() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    desk.draw();
    PREFS.change(|p| p.discord = false);
    assert!(desk.draw().settings && !horizon_discord::enabled());
    assert!(!desk.draw().settings, "said once");
    horizon_discord::set_enabled(true);
    desk.draw();
    assert!(PREFS.get().discord);
}

#[test]
fn a_control_is_bound_to_the_last_key_pressed() {
    use vision_hub::Host;
    let mut desk = desk();
    let mut host = host::InGame {
        clipboard: &mut desk.vision.clipboard,
        settings: &mut desk.settings,
        atlas: &desk.atlas,
        player: "Player",
        version: "Vision",
        skin: None,
        exports: &desk.vision.exports,
        figure: None,
        changed: false,
    };
    let jump = |host: &host::InGame| {
        let keys = host.game_keys();
        keys.into_iter().find(|k| k.id == "key.jump").unwrap()
    };
    assert!(jump(&host).is_default);
    let bind = Keybind {
        keys: vec!["key.keyboard.g".into(), "key.keyboard.j".into()],
        modifiers: 0,
    };
    host.set_game_key("key.jump", Some(bind));
    assert_eq!(jump(&host).bind, Keybind::key("key.keyboard.j"));
    host.set_game_key("key.jump", Some(Keybind::none()));
    assert!(!jump(&host).bind.is_bound());
    host.set_game_key("key.jump", None);
    assert!(jump(&host).is_default && host.changed);
}

#[test]
fn the_editor_goes_back_to_where_it_was_opened() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    PREFS.change(|p| (p.first_tours, p.edit_key) = (false, Keybind::key("key.keyboard.h")));
    desk.vision.edit();
    desk.draw();
    assert!(desk.vision.is_editing());
    assert_eq!(desk.press(SHIFT_KEY, true), Took::Yes);
    assert!(
        desk.vision.is_open() && !desk.vision.is_editing(),
        "the menu"
    );
    assert_eq!(desk.press("key.keyboard.h", true), Took::Yes);
    assert!(desk.vision.is_editing());
    desk.draw();
    desk.press("key.keyboard.escape", true);
    assert!(!desk.draw().requests.contains(&Request::Close));
    assert!(
        desk.vision.is_open() && !desk.vision.is_editing(),
        "the menu again"
    );
    desk.vision.close();
    desk.vision.edit();
    desk.draw();
    desk.press("key.keyboard.escape", true);
    assert!(desk.draw().requests.contains(&Request::Close));
    assert!(!desk.vision.is_open());
    PREFS.change(|p| (p.first_tours, p.edit_key) = (true, Keybind::none()));
}

#[test]
fn the_huds_are_told_what_happened_once() {
    use vision_hud::{Happened, Kind, Set, When, Widget};
    struct Ears;
    static HEARD: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    impl Widget for Ears {
        fn content(&mut self, _: Set, facts: &Facts, _: &vision_hud::Pen) -> vision_hud::Content {
            let mut heard = HEARD.lock().unwrap();
            heard.extend(facts.happened.iter().map(|h| format!("{:?}", h.1)));
            vision_hud::Content::Nothing
        }
    }
    static KIND: Kind = Kind::new(
        ("ears", "Ears", vision_hud::kind::Group::Info, "info"),
        "",
        Vec::new,
        || Box::new(Ears),
    );
    let _alone = ALONE.lock();
    let mut desk = desk();
    assert!(!has_huds());
    let piece = LAYER.add(&KIND);
    desk.vision.play.lives_in(0.0, Some("play.example.org"));
    desk.vision.play.lives_in(0.0, Some("play.example.org"));
    desk.vision.play.happen(0.0, Happened::Placed);
    let mut show = || {
        let mut batch = HudBatch::scratch([1920, 1080]);
        let facts = Facts::default();
        let atlas = &desk.atlas;
        let mut host = hud::Nowhere;
        desk.vision
            .hud(&mut batch, atlas, facts, &mut host, When::default());
        std::mem::take(&mut *HEARD.lock().unwrap())
    };
    assert_eq!(show(), ["Joined", "Placed"]);
    assert!(show().is_empty());
    LAYER.remove(piece.id);
}

#[test]
fn every_mod_has_an_icon_there_is() {
    for module in modules() {
        let Some(icon) = module.about().icon else {
            continue;
        };
        assert!(
            horizon_client_render::vision::icons::ICONS
                .iter()
                .any(|(name, _)| *name == icon),
            "{}: {icon}",
            module.id()
        );
    }
}

#[test]
fn every_mod_reads_back_what_it_saves() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = modules();
    all.extend([&PREFS as &dyn Module, &vision_hud::look::STYLE]);
    for module in all {
        let saved = module.to_json();
        assert_eq!(module.load(&saved), Vec::<&str>::new(), "{}", module.id());
        assert_eq!(module.to_json(), saved, "{}", module.id());
    }
}

#[test]
fn the_replay_editor_keeps_the_keys_and_what_is_over_it_goes_back_to_it() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    REPLAY.change(|r| r.on = true);
    let vision = &mut desk.vision;
    vision.open_studio(1);
    desk.draw();
    assert!(desk.vision.in_studio());
    assert_eq!(desk.press("key.keyboard.f9", true), Took::Yes);
    assert!(
        desk.vision.take_replay_keys().is_empty(),
        "nothing is recorded in it"
    );
    desk.vision.open();
    assert!(!desk.vision.in_studio());
    desk.vision.close();
    assert!(desk.vision.in_studio());
    desk.vision.close_studio();
    assert!(!desk.vision.is_open());
    REPLAY.change(|r| r.on = false);
}

#[test]
fn replay_records_over_menus_but_not_while_someone_types() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    REPLAY.change(|r| r.on = true);
    let mut keys = |key, free, may_record| {
        desk.vision.may_record = may_record;
        desk.press(key, free);
        desk.vision.take_replay_keys()
    };
    let (record, accept) = ("key.keyboard.f9", "key.keyboard.y");
    assert_eq!(keys(record, true, true), [ReplayKey::Record]);
    assert_eq!(
        keys(record, false, true),
        [ReplayKey::Record],
        "over a chest"
    );
    assert_eq!(keys(record, false, false), [], "in the chat");
    assert_eq!(keys(accept, true, true), [ReplayKey::Accept]);
    assert_eq!(keys(accept, false, true), []);
    REPLAY.change(|r| r.on = false);
    assert_eq!(keys(record, true, true), []);
}

#[test]
fn a_take_is_named_and_the_dialog_goes() {
    let _alone = ALONE.lock();
    let mut desk = desk();
    desk.vision.name_take("one.vreplay".into(), 40);
    desk.draw();
    desk.vision.type_text("My win");
    desk.draw();
    desk.press("key.keyboard.enter", false);
    assert!(desk.draw().requests.contains(&Request::Close));
    assert!(!desk.vision.is_open());
    let saved = std::fs::read_to_string(desk.vision.root().join("replay/editor.json")).unwrap();
    assert!(
        saved.contains("My win") && saved.contains("one.vreplay@40"),
        "{saved}"
    );
}
