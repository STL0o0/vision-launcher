#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod home;
mod settings_view;
mod ui;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use iced::widget::{button, column, container, row, space, text};
use iced::{Center, Element, Fill, Task, Theme, window};
use uuid::Uuid;
use vision_auth::{LoginPageCopy, MicrosoftLoginSession, MinecraftAccount};
use vision_common::paths;
use vision_engine::settings::WhilePlaying;
use vision_engine::storage::{self, Usage};
use vision_engine::{Launcher, Settings};
use vision_events::{EventReceiver, LaunchStage};
use vision_java::JavaRuntime;

use activity::{Activity, Step};
use ui::{Colors, Icon, Kind, MEDIUM, SEMIBOLD, button_style, icon, notice};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Launcher,
    Java,
    Storage,
    Appearance,
    Minecraft,
    Accounts,
}

impl Tab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Launcher => "Launcher",
            Self::Java => "Java",
            Self::Storage => "Storage",
            Self::Appearance => "Appearance",
            Self::Minecraft => "Minecraft",
            Self::Accounts => "Accounts",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Settings(Tab),
}

#[derive(Debug, Clone, Copy)]
pub enum Folder {
    Data,
    Game,
    Log,
}

pub enum SignIn {
    Idle,
    Starting,
    Waiting(MicrosoftLoginSession),
}

#[derive(Debug, Clone)]
pub enum Message {
    Open(Page),
    Search(String),
    Change(Box<Settings>),
    DismissError,
    OpenFolder(Folder),
    Activity(Activity),

    Play,
    GameEnded(Result<(), String>),
    UpdateHorizon,
    HorizonUpdated(Result<(), String>),

    AccountsLoaded(Vec<MinecraftAccount>, Option<Uuid>),
    SignIn,
    SignInReady(Result<MicrosoftLoginSession, String>),
    OpenSignInPage,
    CancelSignIn,
    /// The attempt it belongs to, and how it ended
    SignedIn(String, Result<(), String>),
    AccountsChanged(Result<(), String>),
    UseAccount(Uuid),
    RemoveAccount(Uuid),

    ScanJava,
    PickJava,
    RemoveJava(String),
    JavaLoaded(Result<Vec<JavaRuntime>, String>),

    UsageMeasured(Result<Usage, String>),
    CleanUp,
}

pub struct App {
    launcher: Arc<Launcher>,
    settings: Settings,
    data_dir: String,
    page: Page,
    search: String,
    error: Option<String>,

    accounts: Vec<MinecraftAccount>,
    default_account: Option<Uuid>,
    sign_in: SignIn,

    /// `None` while no game is starting or running
    stage: Option<LaunchStage>,
    step: Option<Step>,
    updating: bool,
    has_log: bool,

    runtimes: Vec<JavaRuntime>,
    scanning: bool,
    usage: Option<Usage>,
}

impl App {
    fn new(launcher: Arc<Launcher>, settings: Settings) -> Self {
        Self {
            launcher,
            settings,
            data_dir: paths::data_dir()
                .map(|dir| dir.display().to_string())
                .unwrap_or_default(),
            page: Page::Home,
            search: String::new(),
            error: None,
            accounts: Vec::new(),
            default_account: None,
            sign_in: SignIn::Idle,
            stage: None,
            step: None,
            updating: false,
            has_log: vision_engine::log_file().is_ok_and(|log| log.is_file()),
            runtimes: Vec::new(),
            scanning: false,
            usage: None,
        }
    }

    pub fn colors(&self) -> Colors {
        Colors::of(&self.settings)
    }

    pub fn active_account(&self) -> Option<&MinecraftAccount> {
        self.accounts
            .iter()
            .find(|account| Some(account.id) == self.default_account)
            .or_else(|| self.accounts.first())
    }

    fn load_accounts(&self) -> Task<Message> {
        let launcher = self.launcher.clone();
        Task::perform(
            async move {
                let mut accounts = launcher.auth.list_accounts().await;
                accounts.sort_by_key(|account| account.username.to_lowercase());
                let default = launcher.auth.default_account().await.ok().flatten();
                (accounts, default.map(|account| account.id))
            },
            |(accounts, default)| Message::AccountsLoaded(accounts, default),
        )
    }

    fn load_java(&self, scan: bool) -> Task<Message> {
        let launcher = self.launcher.clone();
        Task::perform(
            async move {
                if scan {
                    launcher.java.rescan().await.map_err(words)?;
                }
                launcher.java.list_runtimes().await.map_err(words)
            },
            Message::JavaLoaded,
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Open(page) => {
                self.page = page;
                self.search.clear();
                return match page {
                    Page::Settings(Tab::Java) => self.load_java(false),
                    Page::Settings(Tab::Storage) => measure(),
                    _ => Task::none(),
                };
            }
            Message::Search(search) => self.search = search,
            Message::Change(settings) => {
                self.settings = *settings;
                if let Err(err) = self.settings.save() {
                    self.error = Some(format!("Your settings could not be saved: {err}"));
                }
            }
            Message::DismissError => self.error = None,
            Message::OpenFolder(folder) => {
                if let Err(err) = open_folder(folder) {
                    self.error = Some(err);
                }
            }
            Message::Activity(activity) => return self.on_activity(activity),

            Message::Play => {
                if self.stage.is_some() || self.updating {
                    return Task::none();
                }
                self.error = None;
                self.stage = Some(LaunchStage::Checking);
                let (launcher, settings) = (self.launcher.clone(), self.settings.clone());
                return Task::perform(
                    async move { launcher.play(&settings).await.map_err(words) },
                    Message::GameEnded,
                );
            }
            Message::GameEnded(result) => {
                self.stage = None;
                self.step = None;
                self.has_log = vision_engine::log_file().is_ok_and(|log| log.is_file());
                self.error = result.err();
                let show = window::latest().and_then(|id| window::minimize(id, false));
                // A failed token renewal marks the account as signed out
                return Task::batch([self.load_accounts(), show]);
            }
            Message::UpdateHorizon => {
                if self.stage.is_some() || self.updating {
                    return Task::none();
                }
                self.updating = true;
                let launcher = self.launcher.clone();
                return Task::perform(
                    async move { launcher.update_horizon().await.map_err(words) },
                    Message::HorizonUpdated,
                );
            }
            Message::HorizonUpdated(result) => {
                self.updating = false;
                self.error = result.err();
            }

            Message::AccountsLoaded(accounts, default) => {
                self.accounts = accounts;
                self.default_account = default;
            }
            Message::SignIn => {
                self.error = None;
                self.sign_in = SignIn::Starting;
                let launcher = self.launcher.clone();
                return Task::perform(
                    async move {
                        launcher
                            .auth
                            .begin_microsoft_login(login_page())
                            .await
                            .map_err(words)
                    },
                    Message::SignInReady,
                );
            }
            Message::SignInReady(Err(err)) => {
                self.error = Some(err);
                self.sign_in = SignIn::Idle;
            }
            Message::SignInReady(Ok(session)) => {
                self.sign_in = SignIn::Waiting(session.clone());
                self.open_sign_in_page();
                let launcher = self.launcher.clone();
                let attempt = session.browser.state.clone();
                return Task::perform(
                    async move {
                        launcher
                            .auth
                            .finish_microsoft_login(session)
                            .await
                            .map(|_| ())
                            .map_err(words)
                    },
                    move |result| Message::SignedIn(attempt.clone(), result),
                );
            }
            Message::OpenSignInPage => self.open_sign_in_page(),
            Message::CancelSignIn => {
                if let SignIn::Waiting(session) =
                    std::mem::replace(&mut self.sign_in, SignIn::Idle)
                {
                    let launcher = self.launcher.clone();
                    return Task::future(async move {
                        launcher
                            .auth
                            .cancel_microsoft_login(&session.browser.state)
                            .await;
                    })
                    .discard();
                }
            }
            Message::SignedIn(attempt, result) => {
                // A cancelled attempt ends late, maybe while a new one is already waiting
                let current = matches!(&self.sign_in, SignIn::Waiting(session) if session.browser.state == attempt);
                if current {
                    self.sign_in = SignIn::Idle;
                    self.error = result.err();
                }
                return self.load_accounts();
            }
            Message::AccountsChanged(result) => {
                self.error = result.err();
                return self.load_accounts();
            }
            Message::UseAccount(id) => {
                let launcher = self.launcher.clone();
                return self.after(async move {
                    launcher.auth.set_default_account(Some(id)).await.map_err(words)
                });
            }
            Message::RemoveAccount(id) => {
                let launcher = self.launcher.clone();
                return self
                    .after(async move { launcher.auth.remove_account(id).await.map_err(words) });
            }

            Message::ScanJava => {
                self.scanning = true;
                return self.load_java(true);
            }
            Message::PickJava => {
                let launcher = self.launcher.clone();
                return Task::perform(
                    async move {
                        let dialog = rfd::AsyncFileDialog::new()
                            .set_title("Select a Java installation folder");
                        if let Some(folder) = dialog.pick_folder().await {
                            launcher
                                .java
                                .add_custom_runtime(folder.path().to_path_buf())
                                .await
                                .map_err(words)?;
                        }
                        launcher.java.list_runtimes().await.map_err(words)
                    },
                    Message::JavaLoaded,
                );
            }
            Message::RemoveJava(path) => {
                let launcher = self.launcher.clone();
                return Task::perform(
                    async move {
                        launcher.java.remove_runtime(&path).await.map_err(words)?;
                        launcher.java.list_runtimes().await.map_err(words)
                    },
                    Message::JavaLoaded,
                );
            }
            Message::JavaLoaded(result) => {
                self.scanning = false;
                match result {
                    Ok(runtimes) => self.runtimes = runtimes,
                    Err(err) => self.error = Some(err),
                }
            }

            Message::UsageMeasured(Ok(usage)) => self.usage = Some(usage),
            Message::UsageMeasured(Err(err)) => self.error = Some(err),
            Message::CleanUp => {
                return Task::perform(
                    async {
                        storage::clean_up().await.map_err(words)?;
                        storage::measure().await.map_err(words)
                    },
                    Message::UsageMeasured,
                );
            }
        }
        Task::none()
    }

    /// Runs an account change, then shows the accounts as they are now
    fn after(
        &self,
        work: impl Future<Output = Result<(), String>> + Send + 'static,
    ) -> Task<Message> {
        Task::perform(work, Message::AccountsChanged)
    }

    fn on_activity(&mut self, activity: Activity) -> Task<Message> {
        self.step = activity.step;
        if let Some(error) = activity.error {
            self.error = Some(error);
        }
        let Some(stage) = activity.stage else {
            return Task::none();
        };
        // `GameEnded` clears the stage; a late event must not bring it back
        if self.stage.is_none() || stage == LaunchStage::Exited {
            return Task::none();
        }
        let started = stage == LaunchStage::Running && self.stage != Some(LaunchStage::Running);
        self.stage = Some(stage);
        if !started {
            return Task::none();
        }
        match self.settings.while_playing {
            WhilePlaying::KeepVisible => Task::none(),
            WhilePlaying::Minimize => window::latest().and_then(|id| window::minimize(id, true)),
            WhilePlaying::Close => iced::exit(),
        }
    }

    fn open_sign_in_page(&mut self) {
        if let SignIn::Waiting(session) = &self.sign_in
            && let Err(err) = open::that_detached(session.auth_url())
        {
            tracing::warn!(%err, "could not open the browser");
            self.error =
                Some("Your browser could not be opened. Use the code below instead.".to_owned());
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let c = self.colors();
        let nav = |label, image, page: Page, on: bool| {
            let ink = if on { c.text } else { c.muted };
            button(
                row![
                    icon(image, 16.0, ink),
                    text(label).size(14).font(MEDIUM).color(ink)
                ]
                .spacing(8)
                .align_y(Center),
            )
            .padding([8, 14])
            .on_press(Message::Open(page))
            .style(move |_, status| {
                button_style(c, if on { Kind::Secondary } else { Kind::Ghost }, status)
            })
        };
        let account = self
            .active_account()
            .map_or("Not signed in", |account| account.username.as_str());
        let top = row![
            icon(Icon::Vision, 26.0, c.text),
            text("Vision").size(18).font(SEMIBOLD),
            space().width(16),
            nav("Home", Icon::Play, Page::Home, self.page == Page::Home),
            nav(
                "Settings",
                Icon::Settings,
                Page::Settings(Tab::Launcher),
                matches!(self.page, Page::Settings(_))
            ),
            space::horizontal(),
            nav(account, Icon::Users, Page::Settings(Tab::Accounts), false),
        ]
        .spacing(8)
        .align_y(Center);

        let mut page = column![top].spacing(20);
        if let Some(error) = &self.error {
            page = page.push(notice(c, error, c.danger));
        }
        page = page.push(match self.page {
            Page::Home => home::view(self),
            Page::Settings(tab) => settings_view::view(self, tab),
        });
        container(page).padding([20, 28]).width(Fill).height(Fill).into()
    }

    fn theme(&self) -> Theme {
        self.colors().theme()
    }
}

fn words(err: impl std::fmt::Display) -> String {
    err.to_string()
}

fn measure() -> Task<Message> {
    Task::perform(
        async { storage::measure().await.map_err(words) },
        Message::UsageMeasured,
    )
}

fn open_folder(folder: Folder) -> Result<(), String> {
    let path = match folder {
        Folder::Data => paths::data_dir().map_err(words)?.to_path_buf(),
        Folder::Game => vision_engine::instance_dir().map_err(words)?,
        Folder::Log => vision_engine::log_file().map_err(words)?,
    };
    if !matches!(folder, Folder::Log) {
        std::fs::create_dir_all(&path).map_err(words)?;
    }
    open::that_detached(path).map_err(words)
}

/// What the browser shows when Microsoft hands back to Vision
fn login_page() -> LoginPageCopy {
    LoginPageCopy {
        waiting_heading: "Signing you in".to_owned(),
        waiting_body: "This takes a few seconds.".to_owned(),
        success_heading: "You're signed in".to_owned(),
        success_body: "Close this tab and go back to Vision.".to_owned(),
        failed_heading: "Sign-in didn't finish".to_owned(),
        failed_body: "Go back to Vision and try again.".to_owned(),
    }
}

const FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/Poppins/Poppins-Regular.ttf"),
    include_bytes!("../assets/fonts/Poppins/Poppins-Medium.ttf"),
    include_bytes!("../assets/fonts/Poppins/Poppins-SemiBold.ttf"),
];

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,vision_engine=info,vision=info".into()),
        )
        .init();
    // Keeps everything in one folder of your choice, for a portable copy or a test run
    if let Some(dir) = std::env::var_os("VISION_DATA_DIR") {
        paths::set_launcher_dir(PathBuf::from(dir));
    }

    let loaded = tokio::runtime::Runtime::new()
        .map_err(words)
        .and_then(|runtime| runtime.block_on(Launcher::load()).map_err(words));
    let (launcher, receiver) = match loaded {
        Ok(loaded) => loaded,
        Err(err) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Vision could not start")
                .set_description(err)
                .show();
            std::process::exit(1);
        }
    };
    let settings = Settings::load();
    let maximized = settings.start_maximized;
    let receiver: Mutex<Option<EventReceiver>> = Mutex::new(Some(receiver));

    let boot = move || {
        let app = App::new(launcher.clone(), settings.clone());
        let receiver = receiver.lock().ok().and_then(|mut slot| slot.take());
        let events = receiver.map_or_else(Task::none, |receiver| {
            Task::run(activity::watch(receiver), Message::Activity)
        });
        let start = Task::batch([app.load_accounts(), events]);
        (app, start)
    };
    let mut app = iced::application(boot, App::update, App::view)
        .title("Vision")
        .theme(App::theme)
        .default_font(ui::REGULAR)
        .window(window::Settings {
            size: iced::Size::new(1120.0, 720.0),
            min_size: Some(iced::Size::new(880.0, 560.0)),
            maximized,
            ..window::Settings::default()
        });
    for font in FONTS {
        app = app.font(font);
    }
    app.run()
}

#[cfg(test)]
mod tests;
