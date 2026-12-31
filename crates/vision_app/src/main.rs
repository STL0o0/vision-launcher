#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod art;
mod chrome;
mod home;
mod motion;
mod pages;
mod rope;
mod settings_view;
mod skin;
mod ui;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use iced::widget::image;
use iced::{Element, Point, Subscription, Task, Theme, window};
use uuid::Uuid;
use vision_auth::{LoginPageCopy, MicrosoftLoginSession, MinecraftAccount};
use vision_common::paths;
use vision_engine::look::{self, Look};
use vision_engine::settings::WhilePlaying;
use vision_engine::storage::{self, Usage};
use vision_engine::worlds::{self, World};
use vision_engine::update::{self, Update};
use vision_engine::versions::{self, Version};
use vision_engine::{Launcher, Settings};
use vision_events::{EventReceiver, LaunchStage};
use vision_java::JavaRuntime;

use activity::{Activity, Step};
use motion::Cue;
use skin::Skin;
use ui::Colors;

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
    Versions,
    Worlds,
    Screenshots,
    Settings(Tab),
}

impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Versions => "Versions",
            Self::Worlds => "Worlds",
            Self::Screenshots => "Pictures",
            Self::Settings(_) => "Settings",
        }
    }
}

/// Which worlds are listed
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldFilter {
    All,
    Survival,
    Creative,
    Hardcore,
}

/// What the window's frame would do, if it had one
#[derive(Debug, Clone, Copy)]
pub enum WindowAction {
    Drag,
    Resize(window::Direction),
    Minimize,
    Maximize,
    Close,
}

#[derive(Debug, Clone, Copy)]
pub enum Folder {
    Data,
    Game,
    Log,
    Screenshots,
    /// The chosen world's
    World,
}

pub enum SignIn {
    Idle,
    Starting,
    Waiting(MicrosoftLoginSession),
}

#[derive(Debug, Clone)]
pub enum Message {
    /// While something comes in
    Frame(Instant),
    Open(Page),
    Search(String),
    Change(Box<Settings>),
    /// One of the game's themes, by its id
    Theme(&'static str),
    /// `#RRGGBB` as it is typed, or nothing for the theme's own
    Accent(String),
    DismissError,
    ToggleBell,
    Window(WindowAction),
    Resized,
    Maximized(bool),
    OpenFolder(Folder),
    OpenShot(PathBuf),
    /// The world to start in, by its folder, or the title screen
    Pick(Option<String>),
    Filter(WorldFilter),
    /// Opens or closes the versions over the front page
    ToggleVersions,
    VersionsLoaded(Result<Vec<Version>, String>),
    /// The version to play from now on, by its tag; nothing is Vision
    UseVersion(Option<String>),
    SkinLoaded(Uuid, Option<(Vec<u8>, bool)>),
    SkinGrabbed,
    SkinMoved(Point),
    SkinDropped,
    Activity(Activity),

    Play,
    GameEnded(Result<(), String>),
    /// Look for a newer Vision; whether the player asked for it
    CheckUpdate(bool),
    UpdateFound(bool, Result<Option<Update>, String>),
    Updated(Result<(), String>),
    Restart,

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

/// What is known about newer versions
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    Unknown,
    Checking,
    Newest,
    /// This version is in place, and used from the next start on
    Restart(String),
}

/// The body starts turned a little, so that it looks solid
const START_YAW: f32 = 0.45;

/// The picture behind everything: whether it is Home's, and the chosen world
pub type Scene = (bool, Option<String>);

/// What is coming in at the moment
#[derive(Default)]
pub struct Coming {
    pub scene: Cue,
    /// The scene before, still behind the new one
    pub old: Scene,
    pub page: Cue,
    /// What a tab of the settings shows
    pub part: Cue,
    pub bell: Cue,
}

pub struct App {
    now: Instant,
    coming: Coming,
    launcher: Arc<Launcher>,
    settings: Settings,
    /// The game's theme, font and accent
    look: Look,
    /// The accent as it is typed
    accent: String,
    data_dir: String,
    page: Page,
    /// The page that settings lead back to
    before: Page,
    maximized: bool,
    search: String,
    error: Option<String>,
    /// The errors of this run, oldest first
    notes: Vec<String>,
    unread: bool,
    bell_open: bool,

    worlds: Vec<World>,
    pick: Option<String>,
    filter: WorldFilter,
    /// Every build of Horizon there is, the newest first
    versions: Vec<Version>,
    picking: bool,
    /// Whether Vision's own engine is there, and the Minecraft version it plays
    vision_there: bool,
    last_vision: Option<String>,
    shots: Vec<(PathBuf, image::Handle)>,

    skins: HashMap<Uuid, Skin>,
    /// The active account's body as it is turned now
    body: Option<image::Handle>,
    yaw: f32,
    /// Where the pointer was last while it turns the body
    grabbed: Option<Option<f32>>,

    accounts: Vec<MinecraftAccount>,
    default_account: Option<Uuid>,
    sign_in: SignIn,

    /// `None` while no game is starting or running
    stage: Option<LaunchStage>,
    step: Option<Step>,
    updating: bool,
    /// Found, and waiting for the game to close
    found: Option<Update>,
    news: News,
    has_log: bool,

    runtimes: Vec<JavaRuntime>,
    scanning: bool,
    usage: Option<Usage>,
}

impl App {
    fn new(launcher: Arc<Launcher>, settings: Settings) -> Self {
        let mut app = Self::empty(launcher, settings);
        app.use_version();
        app
    }

    fn empty(launcher: Arc<Launcher>, settings: Settings) -> Self {
        Self {
            now: Instant::now(),
            coming: Coming::default(),
            launcher,
            settings,
            look: Look::default(),
            accent: String::new(),
            data_dir: paths::data_dir()
                .map(|dir| dir.display().to_string())
                .unwrap_or_default(),
            page: Page::Home,
            before: Page::Home,
            maximized: false,
            search: String::new(),
            error: None,
            notes: Vec::new(),
            unread: false,
            bell_open: false,
            worlds: Vec::new(),
            pick: None,
            filter: WorldFilter::All,
            versions: Vec::new(),
            picking: false,
            vision_there: false,
            last_vision: None,
            shots: Vec::new(),
            skins: HashMap::new(),
            body: None,
            yaw: START_YAW,
            grabbed: None,
            accounts: Vec::new(),
            default_account: None,
            sign_in: SignIn::Idle,
            stage: None,
            step: None,
            updating: false,
            found: None,
            news: News::Unknown,
            has_log: vision_engine::log_file().is_ok_and(|log| log.is_file()),
            runtimes: Vec::new(),
            scanning: false,
            usage: None,
        }
    }

    pub fn colors(&self) -> Colors {
        if matches!(self.page, Page::Settings(_)) {
            Colors::of(&self.look, self.settings.animations)
        } else {
            Colors::camp(&self.look, self.settings.animations)
        }
    }

    /// The build of Horizon that is chosen; none is Vision
    pub fn horizon(&self) -> Option<&str> {
        Some(self.settings.version.as_str()).filter(|tag| !tag.is_empty())
    }

    fn look_at_versions(&mut self) {
        self.versions = versions::known();
        (self.vision_there, self.last_vision) = vision_engine::horizon::vision();
    }

    /// Shows the worlds of the version that is chosen, with the last one played on the front page
    fn use_version(&mut self) {
        let minecraft = self.settings.version_minecraft.clone();
        vision_engine::use_instance(self.horizon().is_some().then_some(minecraft));
        self.look_at_versions();
        self.worlds = worlds::worlds().unwrap_or_default();
        self.pick = self.worlds.first().map(|world| world.folder.clone());
    }

    /// The colors for the `order`th thing of a page that may be coming in, and how far it is
    pub fn coming(&self, cue: Cue, order: usize) -> (Colors, f32) {
        let seen = cue.seen(self.now, order);
        (self.colors().seen(seen), seen)
    }

    /// The colors of what a tab of the settings shows
    pub fn part(&self) -> Colors {
        self.coming(self.coming.part, 0).0
    }

    pub fn scene(&self) -> Scene {
        (self.page == Page::Home, self.picked().map(|world| world.folder.clone()))
    }

    pub fn active_account(&self) -> Option<&MinecraftAccount> {
        self.accounts
            .iter()
            .find(|account| Some(account.id) == self.default_account)
            .or_else(|| self.accounts.first())
    }

    /// The world the game starts in
    pub fn picked(&self) -> Option<&World> {
        let folder = self.pick.as_ref()?;
        self.worlds.iter().find(|world| world.folder == *folder)
    }

    /// Shows an error, and keeps it under the bell
    fn fail(&mut self, error: String) {
        if self.notes.last() != Some(&error) {
            self.notes.push(error.clone());
        }
        if self.notes.len() > 8 {
            self.notes.remove(0);
        }
        self.unread = !self.bell_open;
        self.error = Some(error);
    }

    fn fail_if(&mut self, error: Option<String>) {
        self.error = None;
        if let Some(error) = error {
            self.fail(error);
        }
    }

    fn turn_body(&mut self) {
        let skin = self.active_account().and_then(|account| self.skins.get(&account.id));
        self.body = skin.map(|skin| skin.body(self.yaw));
    }

    fn load_skins(&self) -> Task<Message> {
        let missing = self
            .accounts
            .iter()
            .filter(|account| account.is_microsoft() && !self.skins.contains_key(&account.id));
        Task::batch(missing.map(|account| {
            let (launcher, id) = (self.launcher.clone(), account.id);
            Task::perform(
                async move {
                    launcher.skin(id).await.unwrap_or_else(|err| {
                        tracing::warn!(%err, "could not load a skin");
                        None
                    })
                },
                move |skin| Message::SkinLoaded(id, skin),
            )
        }))
    }

    /// Puts on what the game last saved
    fn wear(&mut self, look: Look) {
        ui::write_in(&look.font);
        self.accent = look.accent.map_or_else(String::new, |c| format!("#{:06X}", c & 0xFF_FFFF));
        self.look = look;
    }

    /// The game writes its settings when it closes, so while it is open they are its own to change
    fn restyle(&mut self, change: impl FnOnce() -> std::io::Result<Look>) {
        if self.stage.is_some() {
            self.fail("The game is open: press Right Shift in it and pick your theme there.".to_owned());
            return;
        }
        match change() {
            Ok(look) => self.wear(look),
            Err(err) => self.fail(format!("Your theme could not be saved: {err}")),
        }
    }

    /// Reads the worlds again, and which versions are there
    fn look_again(&mut self) {
        self.look_at_versions();
        self.worlds = worlds::worlds().unwrap_or_default();
        if self.picked().is_none() {
            self.pick = None;
        }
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

    fn load_versions(&self) -> Task<Message> {
        let launcher = self.launcher.clone();
        Task::perform(
            async move { launcher.versions().await.map_err(words) },
            Message::VersionsLoaded,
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
        if let Message::Frame(now) = message {
            self.now = now;
            let Coming { scene, page, part, bell, .. } = &mut self.coming;
            for cue in [scene, page, part, bell] {
                cue.tick(now);
            }
            return Task::none();
        }
        let (scene, page, bell) = (self.scene(), self.page, self.bell_open);
        let task = self.handle(message);
        if self.settings.animations {
            if self.scene() != scene {
                self.coming.old = scene;
                self.coming.scene = Cue::Armed;
            }
            if self.page != page {
                self.coming.part = Cue::Armed;
                if !matches!((self.page, page), (Page::Settings(_), Page::Settings(_))) {
                    self.coming.page = Cue::Armed;
                }
            }
            if self.bell_open && !bell {
                self.coming.bell = Cue::Armed;
            }
        }
        task
    }

    /// Frames are only asked for while something comes in
    fn subscription(&self) -> Subscription<Message> {
        let Coming { scene, page, part, bell, .. } = &self.coming;
        let resized = window::resize_events().map(|_| Message::Resized);
        if [scene, page, part, bell].into_iter().all(|cue| *cue == Cue::Rest) {
            return resized;
        }
        Subscription::batch([resized, window::frames().map(Message::Frame)])
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Frame(_) => {}
            Message::Open(page) => {
                if !matches!(self.page, Page::Settings(_)) {
                    self.before = self.page;
                }
                self.page = page;
                self.search.clear();
                self.grabbed = None;
                self.picking = false;
                match page {
                    Page::Home | Page::Versions | Page::Worlds => self.look_again(),
                    Page::Screenshots => {
                        let shots = worlds::screenshots(30).unwrap_or_default();
                        self.shots = shots
                            .into_iter()
                            .map(|path| (path.clone(), image::Handle::from_path(path)))
                            .collect();
                    }
                    Page::Settings(_) => {}
                }
                return match page {
                    Page::Settings(Tab::Java) => self.load_java(false),
                    Page::Settings(Tab::Storage) => measure(),
                    Page::Versions => self.load_versions(),
                    _ => Task::none(),
                };
            }
            Message::Search(search) => self.search = search,
            Message::Change(settings) => {
                self.settings = *settings;
                if let Err(err) = self.settings.save() {
                    self.fail(format!("Your settings could not be saved: {err}"));
                }
            }
            Message::Theme(id) => self.restyle(|| Look::pick(id)),
            Message::Accent(typed) => {
                let color = ui::parse_hex(&typed).map(|color| {
                    let [r, g, b, _] = color.into_rgba8();
                    u32::from_be_bytes([0xFF, r, g, b])
                });
                if color.is_some() || typed.is_empty() {
                    self.restyle(|| Look::paint(color));
                } else {
                    self.accent = typed;
                }
            }
            Message::DismissError => self.error = None,
            Message::ToggleBell => {
                self.bell_open = !self.bell_open;
                self.unread = false;
            }
            Message::Window(action) => {
                return window::latest().and_then(move |id| match action {
                    WindowAction::Drag => window::drag(id),
                    WindowAction::Resize(direction) => window::drag_resize(id, direction),
                    WindowAction::Minimize => window::minimize(id, true),
                    WindowAction::Maximize => window::toggle_maximize(id),
                    WindowAction::Close => window::close(id),
                });
            }
            Message::Resized => {
                return window::latest()
                    .and_then(window::is_maximized)
                    .map(Message::Maximized);
            }
            Message::Maximized(maximized) => self.maximized = maximized,
            Message::Pick(world) => self.pick = world,
            Message::Filter(filter) => self.filter = filter,
            Message::ToggleVersions => {
                self.picking = !self.picking;
                if self.picking {
                    return self.load_versions();
                }
            }
            Message::VersionsLoaded(Ok(versions)) => self.versions = versions,
            // The ones that are known already are still there
            Message::VersionsLoaded(Err(err)) => tracing::warn!(%err, "no list of versions"),
            Message::UseVersion(tag) => {
                self.picking = false;
                if self.stage.is_some() || self.horizon() == tag.as_deref() {
                    return Task::none();
                }
                let minecraft = tag
                    .as_ref()
                    .and_then(|tag| self.versions.iter().find(|version| version.tag == *tag))
                    .map(|version| version.minecraft.clone());
                self.settings.version = tag.unwrap_or_default();
                self.settings.version_minecraft = minecraft.unwrap_or_default();
                if let Err(err) = self.settings.save() {
                    self.fail(format!("Your settings could not be saved: {err}"));
                }
                self.use_version();
            }
            Message::OpenShot(path) => {
                if let Err(err) = open::that_detached(path) {
                    self.fail(words(err));
                }
            }
            Message::SkinLoaded(id, skin) => {
                if let Some(skin) = skin.and_then(|(png, slim)| Skin::read(&png, slim)) {
                    self.skins.insert(id, skin);
                    self.turn_body();
                }
            }
            Message::SkinGrabbed => self.grabbed = Some(None),
            Message::SkinDropped => self.grabbed = None,
            Message::SkinMoved(at) => {
                if let Some(last) = &mut self.grabbed {
                    let moved = at.x - last.unwrap_or(at.x);
                    *last = Some(at.x);
                    if moved != 0.0 {
                        self.yaw += moved * 0.012;
                        self.turn_body();
                    }
                }
            }
            Message::OpenFolder(folder) => {
                if let Err(err) = self.open_folder(folder) {
                    self.fail(err);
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
                let world = self.picked().map(|world| world.folder.clone());
                return Task::perform(
                    async move { launcher.play(&settings, world.as_deref()).await.map_err(words) },
                    Message::GameEnded,
                );
            }
            Message::GameEnded(result) => {
                self.stage = None;
                self.step = None;
                self.has_log = vision_engine::log_file().is_ok_and(|log| log.is_file());
                self.look_again();
                self.wear(Look::load());
                self.fail_if(result.err());
                let show = window::latest().and_then(|id| window::minimize(id, false));
                // A failed token renewal marks the account as signed out
                return Task::batch([self.load_accounts(), show, self.install_found()]);
            }
            Message::CheckUpdate(asked) => {
                if self.updating || self.news == News::Checking {
                    return Task::none();
                }
                self.news = News::Checking;
                let launcher = self.launcher.clone();
                return Task::perform(
                    async move { launcher.check_update().await.map_err(words) },
                    move |found| Message::UpdateFound(asked, found),
                );
            }
            Message::UpdateFound(asked, found) => match found {
                Ok(Some(update)) => {
                    self.news = News::Unknown;
                    self.found = Some(update);
                    return self.install_found();
                }
                Ok(None) => self.news = News::Newest,
                Err(err) => {
                    self.news = News::Unknown;
                    tracing::warn!(%err, "could not look for updates");
                    // Being offline is no reason to greet anyone with an error
                    if asked {
                        self.fail(err);
                    }
                }
            },
            Message::Updated(result) => {
                self.updating = false;
                self.step = None;
                match (self.found.take(), result) {
                    (_, Err(err)) => {
                        self.news = News::Unknown;
                        self.fail(err);
                    }
                    (Some(update), Ok(())) if update.needs_restart() => {
                        self.news = News::Restart(update.version);
                    }
                    _ => self.news = News::Newest,
                }
            }
            Message::Restart => {
                if self.stage.is_some() || self.updating {
                    return Task::none();
                }
                let again = std::env::current_exe()
                    .and_then(|exe| std::process::Command::new(exe).spawn());
                match again {
                    Ok(_) => return iced::exit(),
                    Err(err) => self.fail(format!("Vision could not start again: {err}")),
                }
            }

            Message::AccountsLoaded(accounts, default) => {
                self.accounts = accounts;
                self.default_account = default;
                self.turn_body();
                return self.load_skins();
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
                self.fail(err);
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
                    self.fail_if(result.err());
                }
                return self.load_accounts();
            }
            Message::AccountsChanged(result) => {
                self.fail_if(result.err());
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
                    Err(err) => self.fail(err),
                }
            }

            Message::UsageMeasured(Ok(usage)) => self.usage = Some(usage),
            Message::UsageMeasured(Err(err)) => self.fail(err),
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

    /// Installs the update that was found, once no game runs
    fn install_found(&mut self) -> Task<Message> {
        let Some(update) = self.found.clone() else {
            return Task::none();
        };
        if self.stage.is_some() || self.updating {
            return Task::none();
        }
        self.updating = true;
        let launcher = self.launcher.clone();
        Task::perform(
            async move { launcher.install_update(&update).await.map_err(words) },
            Message::Updated,
        )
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
            self.fail(error);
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
            self.fail("Your browser could not be opened. Use the code below instead.".to_owned());
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let page = match self.page {
            Page::Home => home::view(self),
            Page::Versions => pages::versions(self),
            Page::Worlds => pages::worlds(self),
            Page::Screenshots => pages::screenshots(self),
            Page::Settings(tab) => settings_view::view(self, tab),
        };
        chrome::frame(self, page)
    }

    fn open_folder(&self, folder: Folder) -> Result<(), String> {
        let game = || vision_engine::instance_dir().map_err(words);
        let path = match folder {
            Folder::Data => paths::data_dir().map_err(words)?.to_path_buf(),
            Folder::Game => game()?,
            Folder::Log => vision_engine::log_file().map_err(words)?,
            Folder::Screenshots => game()?.join("screenshots"),
            Folder::World => match self.picked() {
                Some(world) => world.path.clone(),
                None => game()?.join("saves"),
            },
        };
        if !matches!(folder, Folder::Log) {
            std::fs::create_dir_all(&path).map_err(words)?;
        }
        open::that_detached(path).map_err(words)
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

const FONTS: [&[u8]; 12] = [
    include_bytes!("../assets/fonts/Poppins/Poppins-Regular.ttf"),
    include_bytes!("../assets/fonts/Poppins/Poppins-Medium.ttf"),
    include_bytes!("../assets/fonts/Poppins/Poppins-SemiBold.ttf"),
    // The others the game has to choose from
    include_bytes!("../assets/fonts/more/Geist-Regular.ttf"),
    include_bytes!("../assets/fonts/more/Geist-Medium.ttf"),
    include_bytes!("../assets/fonts/more/Geist-SemiBold.ttf"),
    include_bytes!("../assets/fonts/more/GeistMono-Regular.ttf"),
    include_bytes!("../assets/fonts/more/PixelifySans-Medium.ttf"),
    include_bytes!("../assets/fonts/more/PixelifySans-SemiBold.ttf"),
    include_bytes!("../assets/fonts/more/BricolageGrotesque-Regular.ttf"),
    include_bytes!("../assets/fonts/more/BricolageGrotesque-Medium.ttf"),
    include_bytes!("../assets/fonts/more/BricolageGrotesque-SemiBold.ttf"),
];

/// Windows 11 rounds the corners of a window without a frame only when asked. Linux finds the icon
/// and the name of a window by this name, which `vision.desktop` has too
#[cfg_attr(not(windows), allow(unused_variables))]
fn on_this_system(square: bool) -> window::settings::PlatformSpecific {
    #[cfg(windows)]
    return window::settings::PlatformSpecific {
        corner_preference: if square {
            window::settings::platform::CornerPreference::DoNotRound
        } else {
            window::settings::platform::CornerPreference::Round
        },
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    return window::settings::PlatformSpecific {
        application_id: "vision".to_owned(),
        ..Default::default()
    };
    #[cfg(not(any(windows, target_os = "linux")))]
    Default::default()
}

fn app_icon() -> Option<window::Icon> {
    let picture = ::image::load_from_memory(include_bytes!("../assets/icon.png")).ok()?;
    let (width, height) = (picture.width(), picture.height());
    window::icon::from_rgba(picture.into_rgba8().into_raw(), width, height).ok()
}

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

    update::tidy();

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
    let look = Look::load();
    let square = look.round == 0.0;
    let maximized = settings.start_maximized;
    let receiver: Mutex<Option<EventReceiver>> = Mutex::new(Some(receiver));

    let boot = move || {
        let mut app = App::new(launcher.clone(), settings.clone());
        app.wear(look.clone());
        if app.settings.animations {
            app.coming.page = Cue::Armed;
        }
        let receiver = receiver.lock().ok().and_then(|mut slot| slot.take());
        let events = receiver.map_or_else(Task::none, |receiver| {
            Task::run(activity::watch(receiver), Message::Activity)
        });
        let look = if app.settings.auto_update {
            Task::done(Message::CheckUpdate(false))
        } else {
            Task::none()
        };
        let start = Task::batch([app.load_accounts(), events, look]);
        (app, start)
    };
    let mut app = iced::application(boot, App::update, App::view)
        .title("Vision")
        .theme(App::theme)
        .subscription(App::subscription)
        .default_font(ui::regular())
        .window(window::Settings {
            size: iced::Size::new(1280.0, 800.0),
            min_size: Some(iced::Size::new(960.0, 640.0)),
            maximized,
            decorations: false,
            icon: app_icon(),
            platform_specific: on_this_system(square),
            ..window::Settings::default()
        });
    for font in FONTS {
        app = app.font(font);
    }
    for font in look::font_files() {
        app = app.font(font);
    }
    app.run()
}

#[cfg(test)]
mod tests;
