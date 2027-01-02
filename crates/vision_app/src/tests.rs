//! Drives the real screens without a window. Set `VISION_SHOTS` to a folder to get PNGs.
use iced_test::simulator::{self, Simulator};

use super::*;

const SIZE: [f32; 2] = [1280.0, 800.0];

fn app() -> App {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        let dir = std::env::temp_dir().join(format!("vision-ui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        paths::set_launcher_dir(dir);
    });
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (launcher, _events) = runtime.block_on(Launcher::load()).unwrap();
    App::new(launcher, Settings { set_up: true, ..Settings::default() })
}

fn account(name: &str) -> MinecraftAccount {
    let mut account = vision_auth::offline_account(name.to_owned());
    account.kind = vision_auth::AccountKind::Microsoft;
    account
}

fn screen(app: &App) -> Simulator<'_, Message> {
    let settings = iced::Settings {
        default_font: ui::regular(),
        fonts: FONTS.iter().map(|font| (*font).into()).collect(),
        ..iced::Settings::default()
    };
    simulator::Simulator::with_size(settings, SIZE, app.view())
}

fn click(app: &mut App, label: &str) {
    let messages: Vec<_> = {
        let mut screen = screen(app);
        screen.click(label).unwrap_or_else(|err| panic!("{label}: {err}"));
        screen.into_messages().collect()
    };
    assert!(!messages.is_empty(), "{label} did nothing");
    settle(app, messages);
}

/// Presses the photo of a world on the rope, or of the main menu
fn press(app: &mut App, pick: Option<&str>) {
    let at = rope::middle(app, pick, SIZE[0]).unwrap_or_else(|| panic!("no photo of {pick:?}"));
    let messages: Vec<_> = {
        let mut screen = screen(app);
        screen.point_at(at);
        let _ = screen.simulate(simulator::click());
        screen.into_messages().collect()
    };
    assert!(!messages.is_empty(), "the photo of {pick:?} did nothing");
    settle(app, messages);
}

fn settle(app: &mut App, messages: Vec<Message>) {
    for message in messages {
        let _ = app.update(message);
    }
    // Lets everything come in
    let start = Instant::now();
    for seconds in [0, 5] {
        let _ = app.update(Message::Frame(start + std::time::Duration::from_secs(seconds)));
    }
}

fn shot(app: &App, name: &str) {
    if let Some(dir) = std::env::var_os("VISION_SHOTS") {
        let mut screen = screen(app);
        // Pictures come in after they were first asked for
        let _ = screen.snapshot(&app.theme()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2500));
        let image = screen.snapshot(&app.theme()).unwrap();
        image.matches_image(PathBuf::from(dir).join(name)).unwrap();
    }
}

#[test]
fn without_an_account_play_leads_to_sign_in() {
    let mut app = app();
    shot(&app, "home-signed-out");
    click(&mut app, "Sign in to play");
    assert_eq!(app.page, Page::Settings(Tab::Accounts));
    shot(&app, "accounts");
}

#[test]
fn every_tab_opens_from_the_top() {
    let mut app = app();
    app.page = Page::Settings(Tab::Help);
    for tab in Tab::ALL {
        click(&mut app, tab.label());
        assert_eq!(app.page, Page::Settings(tab));
        shot(&app, &format!("settings-{}", tab.label().split(' ').next().unwrap().to_lowercase()));
    }
}

#[test]
fn search_finds_settings_on_other_tabs() {
    let mut app = app();
    app.page = Page::Settings(Tab::Launcher);
    for (words, found) in [
        ("shield", "Shield height"),
        ("pause menu", "Pause menu"),
        ("close after launch", "After Minecraft starts"),
        ("console", "Open Console"),
        ("discord", "Ask for help on Discord"),
        ("support", "Vision Discord"),
        ("diagnostics", "Send crash reports"),
        ("anonymous", "Count me too"),
        ("import", "Packs and settings"),
        ("texture", "Resource packs"),
        ("resolution", "Window size"),
    ] {
        let _ = app.update(Message::Search(words.to_owned()));
        let mut screen = screen(&app);
        assert!(screen.find(found).is_ok(), "{words}");
        assert!(screen.find("Start maximized").is_err());
    }
    shot(&app, "settings-search");
}

#[test]
fn a_changed_setting_is_saved() {
    let mut app = app();
    app.page = Page::Settings(Tab::Appearance);
    let animations = app.settings.animations;
    app.settings.animations = !animations;
    let _ = app.update(Message::Change(Box::new(app.settings.clone())));
    assert_eq!(Settings::load(), app.settings);
}

#[test]
fn a_theme_is_the_launchers_and_the_games() {
    let mut app = app();
    app.accounts = vec![account("Steve")];
    let saved = || {
        let file = vision_engine::instance_dir().unwrap().join("vision/config/vision.json");
        std::fs::read_to_string(file).unwrap()
    };
    let settle = |app: &mut App| {
        let start = Instant::now();
        for seconds in [0, 5] {
            let _ = app.update(Message::Frame(start + std::time::Duration::from_secs(seconds)));
        }
    };
    for theme in ["light", "glass_dark", "latte", "minecraft_light", "minecraft_dark"] {
        let _ = app.update(Message::Theme(theme));
        assert_eq!(app.look.palette.id, theme);
        assert!(saved().contains(&format!("\"{theme}\"")));
        for (name, page) in [("home", Page::Home), ("settings", Page::Settings(Tab::Appearance))] {
            app.page = page;
            settle(&mut app);
            shot(&app, &format!("theme-{theme}-{name}"));
        }
    }
    assert_eq!(app.look, Look::load());
    let _ = app.update(Message::Accent("#22C55".to_owned()));
    assert_eq!((app.look.accent, app.accent.as_str()), (None, "#22C55"));
    let _ = app.update(Message::Accent("#22C55E".to_owned()));
    assert_eq!(app.look.accent, Some(0xFF22_C55E));
    // The game would write over it
    app.stage = Some(LaunchStage::Checking);
    let _ = app.update(Message::Theme("nord"));
    assert_eq!(app.look.palette.id, "minecraft_dark");
    assert!(app.error.is_some());
    app.stage = None;
    let _ = app.update(Message::Accent(String::new()));
    let _ = app.update(Message::Theme("dark"));
    assert_eq!(app.look, Look::default());
}

#[test]
fn a_launch_shows_progress_and_ends_with_its_error() {
    let mut app = app();
    let player = account("Steve");
    let _ = app.update(Message::AccountsLoaded(vec![player.clone()], Some(player.id)));
    shot(&app, "home-ready");
    click(&mut app, "Play");
    assert_eq!(app.stage, Some(LaunchStage::Checking));

    let _ = app.update(Message::Activity(Activity {
        stage: app.starting.as_ref().map(|(id, _)| (*id, LaunchStage::Downloading)),
        step: Some(Step {
            label: "Downloading assets".to_owned(),
            fraction: 0.42,
        }),
        ..Activity::default()
    }));
    assert!(screen(&app).find("42%").is_ok());
    shot(&app, "home-downloading");

    let id = app.starting.as_ref().unwrap().0;
    let _ = app.update(Message::GameEnded(id, Err("It broke.".to_owned())));
    assert_eq!(app.stage, None);
    assert!(screen(&app).find("Retry").is_ok() && screen(&app).find("View in Console").is_ok());
    assert!(screen(&app).find("It broke.").is_ok());
    // The exit event can arrive after the result
    let _ = app.update(Message::Activity(Activity {
        stage: Some((id, LaunchStage::Launching)),
        ..Activity::default()
    }));
    assert_eq!(app.stage, None);
    shot(&app, "home-error");
}

fn attempt(state: &str) -> MicrosoftLoginSession {
    MicrosoftLoginSession {
        browser: vision_auth::BrowserLogin {
            auth_url: String::new(),
            state: state.to_owned(),
            redirect_uri: String::new(),
        },
        device: vision_auth::DeviceCodeLogin {
            user_code: "ABCD1234".to_owned(),
            device_code: String::new(),
            verification_uri: "https://www.microsoft.com/link".to_owned(),
            expires_in: 900,
            interval: 5,
            message: String::new(),
        },
    }
}

#[test]
fn a_cancelled_sign_in_does_not_disturb_the_next_one() {
    let mut app = app();
    app.page = Page::Settings(Tab::Accounts);
    app.sign_in = SignIn::Waiting(attempt("second"));
    shot(&app, "accounts-signing-in");
    let _ = app.update(Message::SignedIn("first".to_owned(), Err("cancelled".to_owned())));
    assert_eq!(app.error, None);
    assert!(matches!(app.sign_in, SignIn::Waiting(_)));
    let _ = app.update(Message::SignedIn("second".to_owned(), Err("expired".to_owned())));
    assert_eq!(app.error.as_deref(), Some("expired"));
    assert!(matches!(app.sign_in, SignIn::Idle));
}

fn world(folder: &str, mode: worlds::GameMode) -> World {
    World {
        folder: folder.to_owned(),
        name: folder.to_owned(),
        mode,
        version: "26.4.1".to_owned(),
        last_played: 1_700_000_000_000,
        path: PathBuf::new(),
    }
}

#[test]
fn a_picked_world_is_the_one_that_launches() {
    let mut app = app();
    let player = account("Steve");
    let _ = app.update(Message::AccountsLoaded(vec![player.clone()], Some(player.id)));
    app.worlds = vec![
        world("Sky Islands", worlds::GameMode::Creative),
        world("Long Way Home", worlds::GameMode::Survival),
        world("One Life", worlds::GameMode::Hardcore),
        world("Harbour", worlds::GameMode::Survival),
    ];
    assert!(app.picked().is_none());
    shot(&app, "home-worlds");
    press(&mut app, Some("Long Way Home"));
    assert_eq!(app.picked().map(|world| world.folder.as_str()), Some("Long Way Home"));
    shot(&app, "home-world-picked");

    app.page = Page::Worlds;
    shot(&app, "worlds");
    click(&mut app, "Hardcore");
    assert!(screen(&app).find("One Life").is_ok());
    assert!(screen(&app).find("Harbour").is_err());

    app.page = Page::Versions;
    shot(&app, "versions");
    app.page = Page::Home;
    press(&mut app, None);
    assert!(app.picked().is_none());

    // A world deleted in the game is no longer picked
    let _ = app.update(Message::Pick(Some("Harbour".to_owned())));
    let _ = app.update(Message::GameEnded(1, Ok(())));
    assert_eq!(app.pick, None);
}

#[test]
fn every_page_has_a_way_to_the_others() {
    let mut app = app();
    for (label, page) in [
        ("Versions", Page::Versions),
        ("All worlds", Page::Worlds),
        ("Pictures", Page::Screenshots),
        ("Home", Page::Home),
    ] {
        click(&mut app, label);
        assert_eq!(app.page, page);
    }
    app.page = Page::Screenshots;
    shot(&app, "screenshots");
    let _ = app.update(Message::Open(Page::Settings(Tab::Files)));
    click(&mut app, "Back to Pictures");
    assert_eq!(app.page, Page::Screenshots);
}

#[test]
fn errors_stay_under_the_bell() {
    let mut app = app();
    let _ = app.update(Message::GameEnded(1, Err("It broke.".to_owned())));
    let _ = app.update(Message::DismissError);
    assert!(app.unread);
    assert!(screen(&app).find("It broke.").is_err());
    let _ = app.update(Message::ToggleBell);
    assert!(!app.unread);
    assert!(screen(&app).find("It broke.").is_ok());
    shot(&app, "bell");
}

#[test]
fn dragging_turns_the_skin() {
    let mut app = app();
    let player = account("Steve");
    let _ = app.update(Message::AccountsLoaded(vec![player.clone()], Some(player.id)));
    app.page = Page::Settings(Tab::Accounts);
    let _ = app.update(Message::SkinLoaded(player.id, Some((skin::tests::png(), false))));
    assert!(app.body.is_some());
    shot(&app, "accounts-skin");
    let before = app.yaw;
    let _ = app.update(Message::SkinMoved(Point::new(10.0, 0.0)));
    assert_eq!(app.yaw, before, "not held");
    let _ = app.update(Message::SkinGrabbed);
    let _ = app.update(Message::SkinMoved(Point::new(10.0, 0.0)));
    let _ = app.update(Message::SkinMoved(Point::new(30.0, 0.0)));
    assert!(app.yaw > before);
}

#[test]
fn updates_are_found_and_wait_for_a_restart() {
    let mut app = app();
    app.page = Page::Settings(Tab::Launcher);
    let _ = app.update(Message::CheckUpdate(false));
    assert_eq!(app.news, News::Checking);
    let _ = app.update(Message::UpdateFound(false, Err("offline".to_owned())));
    assert!(app.error.is_none(), "nobody asked");
    let _ = app.update(Message::UpdateFound(true, Err("offline".to_owned())));
    assert!(app.error.is_some());
    let _ = app.update(Message::DismissError);
    let _ = app.update(Message::UpdateFound(true, Ok(None)));
    assert!(screen(&app).find("Check now").is_ok());
    shot(&app, "updates");
    app.news = News::Restart("9.9.9".to_owned());
    assert!(screen(&app).find("Version 9.9.9 is ready.").is_ok());
    assert!(screen(&app).find("Update").is_ok());
    shot(&app, "updates-ready");
    app.games = vec![game(1)];
    let _ = app.update(Message::Restart);
    assert!(app.error.is_none(), "not while a game runs");
}

#[test]
fn pages_glide_in_and_then_nothing_moves() {
    use std::time::Duration;
    let mut app = app();
    app.worlds = vec![world("Sky Islands", worlds::GameMode::Creative)];
    let start = Instant::now();
    let frame = |app: &mut App, millis| {
        let _ = app.update(Message::Frame(start + Duration::from_millis(millis)));
    };
    let _ = app.update(Message::Open(Page::Screenshots));
    let _ = app.update(Message::Open(Page::Home));
    app.worlds = vec![world("Sky Islands", worlds::GameMode::Creative)];
    assert_eq!(app.coming.page, Cue::Armed);
    frame(&mut app, 0);
    frame(&mut app, 110);
    shot(&app, "glide-home");
    assert!(app.coming(app.coming.page, 0).1 > app.coming(app.coming.page, 2).1);
    frame(&mut app, 900);
    assert_eq!(app.coming.page, Cue::Rest);
    assert_eq!(app.coming.scene, Cue::Rest);

    // Another world only changes the picture and its words
    let _ = app.update(Message::Pick(Some("Sky Islands".to_owned())));
    assert_eq!((app.coming.page, app.coming.scene), (Cue::Rest, Cue::Armed));
    frame(&mut app, 1000);
    frame(&mut app, 1080);
    shot(&app, "glide-world");
    frame(&mut app, 2000);

    let _ = app.update(Message::Open(Page::Settings(Tab::Launcher)));
    frame(&mut app, 2100);
    frame(&mut app, 2200);
    shot(&app, "glide-settings");
    frame(&mut app, 3000);
    let _ = app.update(Message::Open(Page::Settings(Tab::Appearance)));
    assert_eq!((app.coming.page, app.coming.part), (Cue::Rest, Cue::Armed));

    frame(&mut app, 3100);
    frame(&mut app, 4000);
    app.settings.animations = false;
    let _ = app.update(Message::Open(Page::Home));
    assert_eq!(app.coming.page, Cue::Rest);
    assert_eq!(app.coming.scene, Cue::Rest);
}

#[test]
fn a_version_is_picked_on_the_front_page() {
    let mut app = app();
    let version = |tag, installed| {
        let mut version = Version::named(tag, "26.4.1", installed);
        version.size = 91_400_000;
        version
    };
    app.versions = vec![
        version("nightly-2026-12-30-aaaaaaa", false),
        version("nightly-2026-12-26-bbbbbbb", true),
    ];
    app.picking = true;
    shot(&app, "home-versions");
    click(&mut app, "Horizon, 26 December 2026");
    assert_eq!(app.horizon(), Some("nightly-2026-12-26-bbbbbbb"));
    assert!(!app.picking);
    assert!(screen(&app).find("Minecraft 26.4.1").is_ok());
    shot(&app, "home-horizon");
    app.picking = true;
    let _ = app.update(Message::UseVersion(None));
    assert_eq!(app.horizon(), None);
}

#[test]
fn a_chosen_world_always_has_its_photo() {
    let mut app = app();
    app.worlds = (0..12).map(|at| world(&format!("World {at}"), worlds::GameMode::Survival)).collect();
    app.pick = Some("World 11".to_owned());
    shot(&app, "home-many-worlds");
    for width in [960.0, 1280.0, 1920.0] {
        assert!(rope::middle(&app, Some("World 11"), width).is_some(), "{width}");
    }
    app.pick = None;
    assert!(rope::middle(&app, None, 960.0).is_some());
}

fn game(id: i64) -> Session {
    Session {
        id,
        profile: "Vision, newest".to_owned(),
        pid: u32::MAX - 1,
        program: PathBuf::from("horizon-client"),
        ready: true,
        ended: false,
        error: None,
    }
}

fn signed_in() -> App {
    let mut app = app();
    let player = account("Steve");
    let _ = app.update(Message::AccountsLoaded(vec![player.clone()], Some(player.id)));
    app
}

#[test]
fn many_presses_start_one_game_and_it_can_be_cancelled() {
    let mut app = signed_in();
    let _ = app.update(Message::Play);
    let first = app.starting.as_ref().unwrap().0;
    for _ in 0..5 {
        let _ = app.update(Message::Play);
    }
    assert_eq!(app.starting.as_ref().unwrap().0, first);
    click(&mut app, "Cancel");
    assert!(app.stage.is_none() && app.starting.is_none());
    assert!(screen(&app).find("Play").is_ok());
}

#[test]
fn more_games_only_when_they_are_allowed() {
    let mut app = signed_in();
    app.games = vec![game(1)];
    assert!(screen(&app).find("Show game").is_ok());
    let _ = app.update(Message::Play);
    assert!(app.stage.is_none(), "the open one is shown instead");
    let _ = app.update(Message::DismissError);

    app.settings.many_games = true;
    assert!(screen(&app).find("Play").is_ok());
    shot(&app, "home-playing");
    let _ = app.update(Message::Play);
    assert_eq!(app.stage, Some(LaunchStage::Checking));
    let id = app.starting.as_ref().unwrap().0;
    let _ = app.update(Message::GameEnded(1, Ok(())));
    assert!(app.stage.is_some(), "the other one still starts");
    let _ = app.update(Message::GameEnded(id, Ok(())));
    app.games = vec![game(2), game(3)];

    // Turned off while two are open: no third one until both are closed
    app.settings.many_games = false;
    let _ = app.update(Message::Play);
    let _ = app.update(Message::GameEnded(2, Ok(())));
    let _ = app.update(Message::Play);
    assert!(app.stage.is_none());
    let _ = app.update(Message::GameEnded(3, Ok(())));
    let _ = app.update(Message::Play);
    assert!(app.stage.is_some());
}

#[test]
fn the_first_start_has_a_quick_setup() {
    let mut app = app();
    app.setup = Some(0);
    for step in 0..setup::STEPS {
        assert_eq!(app.setup, Some(step));
        let _ = app.update(Message::Frame(Instant::now()));
        settle(&mut app, Vec::new());
        shot(&app, &format!("setup-{}", step + 1));
        if step + 1 < setup::STEPS {
            click(&mut app, "Next");
        }
    }
    let mut on = app.tweaks.clone();
    on.full_bright = true;
    let _ = app.update(Message::Tweak(Box::new(on)));
    assert!(Tweaks::load().full_bright, "the same value as in the settings");
    click(&mut app, "Save and play");
    assert!(app.setup.is_none() && Settings::load().set_up);
    // From the middle one press ends it, and nothing changes
    let _ = app.update(Message::Setup(Some(1)));
    click(&mut app, "Skip setup");
    assert!(app.setup.is_none() && app.tweaks.full_bright);
}

#[test]
fn the_console_finds_errors() {
    let mut app = app();
    let log = vision_engine::console::launcher_log().unwrap();
    std::fs::write(log, "INFO all is well\nERROR it broke\naccess_token=abc\n").unwrap();
    click(&mut app, "Console");
    assert_eq!(app.page, Page::Console);
    assert!(screen(&app).find("INFO all is well").is_ok());
    assert!(screen(&app).find("access_token=[hidden]").is_ok());
    shot(&app, "console");
    let _ = app.update(Message::ErrorsOnly(true));
    assert!(screen(&app).find("INFO all is well").is_err() && screen(&app).find("ERROR it broke").is_ok());
    let _ = app.update(Message::Search("nothing like it".to_owned()));
    assert!(screen(&app).find("ERROR it broke").is_err());
}

#[test]
fn nothing_is_sent_before_somebody_says_so() {
    let mut app = app();
    assert!(!app.settings.be_counted && !app.settings.crash_reports && app.counted.is_none());
    app.page = Page::Settings(Tab::Privacy);
    let _ = app.update(Message::Count(None));
    assert!(screen(&app).find("Launcher count unavailable").is_ok());
    let _ = app.update(Message::Count(Some(1)));
    assert!(screen(&app).find("1 Launcher open").is_ok());
    let _ = app.update(Message::Count(Some(0)));
    assert!(screen(&app).find("0 Launchers open").is_ok());
    // A crash keeps to this computer, and its report is there to be read
    let _ = app.update(Message::GameEnded(7, Err("The game crashed.".to_owned())));
    assert!(app.report.is_none());
    let report = online::Report {
        part: "client",
        version: "0.4.0".to_owned(),
        system: "Windows 11".to_owned(),
        report: "Vision, newest\nThe game crashed.\n\nERROR [address] is gone\nthread 'main' panicked at src/game.rs:10:5:\nno more [player]".to_owned(),
    };
    app.report = Some((report.clone(), Sent::Not));
    settle(&mut app, vec![Message::Open(Page::Report)]);
    for line in report.words().lines().filter(|line| !line.is_empty()) {
        assert!(report.words().contains(line));
    }
    assert!(screen(&app).find(report.words().as_str()).is_ok(), "all of it is shown");
    shot(&app, "crash-report");
    let _ = app.update(Message::ReportSent(Err("Vision's server can't be reached. Nothing was sent.".to_owned())));
    assert!(screen(&app).find("Send this report").is_ok(), "it can be tried again");
    let _ = app.update(Message::ReportSent(Ok(())));
    assert!(screen(&app).find("Sent").is_ok());
    // The switch counts this launcher, and lets go of it again
    let on = Settings { be_counted: true, ..app.settings.clone() };
    let _ = app.update(Message::Change(Box::new(on.clone())));
    assert!(app.counted.is_some());
    let _ = app.update(Message::Change(Box::new(Settings { be_counted: false, ..on })));
    assert!(app.counted.is_none());
}

#[test]
fn packs_of_another_launcher_are_shown_before_they_come() {
    use bring::Ask;
    use vision_engine::bring::{Conflict, Item, Kind, Source};
    let mut app = app();
    let source = Source { launcher: "Prism Launcher".to_owned(), name: "Survival".to_owned(), folder: PathBuf::from("x") };
    let item = |kind, name: &str, here| Item { kind, name: name.to_owned(), from: PathBuf::from("x"), bytes: 4_200_000, here };
    let items = vec![
        item(Kind::Packs, "Faithful 32x.zip", true),
        item(Kind::Packs, "Pixel Perfection.zip", false),
        item(Kind::Shaders, "Glow.zip", false),
        item(Kind::Settings, "Controls and video settings", true),
    ];
    settle(&mut app, vec![Message::Open(Page::Bring)]);
    let _ = app.update(Message::Bring(Ask::Found(vec![source.clone()])));
    let _ = app.update(Message::Bring(Ask::Looked(source, items)));
    assert!(screen(&app).find("Bring over 4 things").is_ok());
    shot(&app, "bring");
    click(&mut app, "Faithful 32x.zip");
    assert!(screen(&app).find("Bring over 3 things").is_ok());
    click(&mut app, "Replace mine");
    assert!(screen(&app).find("Yours go into a backup folder first.").is_ok());
    let _ = app.update(Message::Bring(Ask::Conflict(Conflict::KeepBoth)));
    // Not while the game could write over it
    app.games = vec![game(1)];
    let _ = app.update(Message::Bring(Ask::Go));
    assert!(app.error.as_deref().is_some_and(|error| error.starts_with("Close Minecraft first")));
}
