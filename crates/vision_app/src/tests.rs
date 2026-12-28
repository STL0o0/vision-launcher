//! Drives the real screens without a window. Set `VISION_SHOTS` to a folder to get PNGs.
use iced_test::simulator::{self, Simulator};

use super::*;

fn app() -> App {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        let dir = std::env::temp_dir().join(format!("vision-ui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        paths::set_launcher_dir(dir);
    });
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (launcher, _events) = runtime.block_on(Launcher::load()).unwrap();
    App::new(launcher, Settings::default())
}

fn account(name: &str) -> MinecraftAccount {
    let mut account = vision_auth::offline_account(name.to_owned());
    account.kind = vision_auth::AccountKind::Microsoft;
    account
}

fn screen(app: &App) -> Simulator<'_, Message> {
    let settings = iced::Settings {
        default_font: ui::REGULAR,
        fonts: FONTS.iter().map(|font| (*font).into()).collect(),
        ..iced::Settings::default()
    };
    simulator::Simulator::with_size(settings, [1120.0, 720.0], app.view())
}

fn click(app: &mut App, label: &str) {
    let messages: Vec<_> = {
        let mut screen = screen(app);
        screen.click(label).unwrap_or_else(|err| panic!("{label}: {err}"));
        screen.into_messages().collect()
    };
    assert!(!messages.is_empty(), "{label} did nothing");
    for message in messages {
        let _ = app.update(message);
    }
}

fn shot(app: &App, name: &str) {
    if let Some(dir) = std::env::var_os("VISION_SHOTS") {
        let image = screen(app).snapshot(&app.theme()).unwrap();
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
fn every_tab_opens_from_the_sidebar() {
    let mut app = app();
    click(&mut app, "Settings");
    assert_eq!(app.page, Page::Settings(Tab::Launcher));
    shot(&app, "settings-launcher");
    for tab in [
        Tab::Java,
        Tab::Storage,
        Tab::Appearance,
        Tab::Minecraft,
        Tab::Accounts,
    ] {
        click(&mut app, tab.label());
        assert_eq!(app.page, Page::Settings(tab));
        shot(&app, &format!("settings-{}", tab.label().to_lowercase()));
    }
}

#[test]
fn search_finds_settings_on_other_tabs() {
    let mut app = app();
    app.page = Page::Settings(Tab::Launcher);
    let _ = app.update(Message::Search("resol".to_owned()));
    let mut screen = screen(&app);
    assert!(screen.find("Resolution").is_ok());
    assert!(screen.find("Start maximized").is_err());
    drop(screen);
    shot(&app, "settings-search");
}

#[test]
fn a_changed_setting_is_saved() {
    let mut app = app();
    app.page = Page::Settings(Tab::Appearance);
    click(&mut app, "Light");
    assert_eq!(Settings::load(), app.settings);
    assert_eq!(app.settings.mode, vision_engine::settings::Mode::Light);
    shot(&app, "settings-light");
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
        stage: Some(LaunchStage::Downloading),
        step: Some(Step {
            label: "Downloading assets".to_owned(),
            fraction: 0.42,
        }),
        error: None,
    }));
    assert!(screen(&app).find("42%").is_ok());
    shot(&app, "home-downloading");

    let _ = app.update(Message::GameEnded(Err("It broke.".to_owned())));
    assert_eq!(app.stage, None);
    assert!(screen(&app).find("It broke.").is_ok());
    // The exit event can arrive after the result
    let _ = app.update(Message::Activity(Activity {
        stage: Some(LaunchStage::Launching),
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
