//! Vision's core. The interface owns a [`Launcher`] and reads its events; nothing in here
//! knows how anything is drawn.

pub mod bring;
pub mod console;
pub mod hand;
pub mod look;
pub mod horizon;
mod horizon_mods;
mod java_store;
mod launch;
pub mod online;
pub mod sessions;
pub mod settings;
pub mod storage;
pub mod tweaks;
pub mod update;
pub mod versions;
pub mod worlds;

use std::sync::Arc;

use tokio::sync::Mutex;
use vision_auth::AuthService;
use vision_common::paths;
use vision_events::{EventBus, EventReceiver, GroupedProgressSession};
use vision_java::JavaService;
use vision_mc::{McCtx, MetadataStore};
use vision_net::{NetConfig, RequestClient};

pub use launch::{instance_dir, use_instance, vision_dir};
pub use settings::Settings;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Add a Microsoft account that owns Minecraft to play.")]
    NoAccount,
    #[error("{0} is signed out. Sign in again to play.")]
    SignedOut(String),
    #[error("Vision has no build for this computer.")]
    Unsupported,
    #[error("Horizon no longer offers this version. Pick another one.")]
    VersionGone,
    #[error("Vision: {0}")]
    Horizon(String),
    #[error("{0}")]
    Bring(String),
    #[error("Updating Vision failed: {0}")]
    Update(String),
    #[error("The skin could not be loaded: {0}")]
    Skin(String),
    #[error("The {0} command failed: {1}")]
    Hook(&'static str, String),
    #[error("The game could not start: {0}")]
    Spawn(String),
    #[error("The game closed before its window opened ({0}). The console says why.")]
    NotStarted(std::process::ExitStatus),
    #[error("The game closed with an error ({0}). The console has the details.")]
    Crashed(std::process::ExitStatus),
    #[error(transparent)]
    Auth(#[from] vision_auth::AuthError),
    #[error(transparent)]
    Java(#[from] vision_java::JavaError),
    #[error(transparent)]
    Minecraft(#[from] vision_mc::McError),
    #[error(transparent)]
    Request(#[from] vision_net::RequestError),
    #[error(transparent)]
    Paths(#[from] vision_common::PathsError),
    #[error(transparent)]
    Files(#[from] polyio::IOError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Url(#[from] url::ParseError),
}

pub type EngineResult<T> = Result<T, EngineError>;

pub struct Launcher {
    pub auth: AuthService,
    pub java: JavaService,
    events: EventBus,
    net: RequestClient,
    metadata: Mutex<MetadataStore>,
}

impl Launcher {
    /// Loads accounts and Java runtimes from disk. Touches no network
    pub async fn load() -> EngineResult<(Arc<Self>, EventReceiver)> {
        let (events, receiver) = EventBus::channel();
        let net = RequestClient::new(NetConfig::default())?;
        let auth = AuthService::load(net.clone(), events.clone()).await?;
        let store = java_store::FileJavaStore::load(paths::data_dir()?.join("java.json"));
        let java = JavaService::new(Arc::new(store), net.clone(), events.clone());
        let launcher = Self {
            auth,
            java,
            events,
            net,
            metadata: Mutex::new(MetadataStore::new()),
        };
        Ok((Arc::new(launcher), receiver))
    }

    fn mc(&self) -> McCtx {
        McCtx::new(self.net.clone(), self.events.clone())
    }

    /// A player's skin as Mojang has it: the PNG, and whether its arms are the slim ones
    pub async fn skin(&self, player: uuid::Uuid) -> EngineResult<Option<(Vec<u8>, bool)>> {
        let id = player.simple().to_string();
        let profile = vision_mc::fetch_player_profile_view(&self.net, &id, None).await?;
        let Some(url) = profile.skin_url else {
            return Ok(None);
        };
        let failed = |err: reqwest::Error| EngineError::Skin(err.to_string());
        let answer = self.net.http().get(url).send().await.map_err(failed)?;
        let png = answer
            .error_for_status()
            .map_err(failed)?
            .bytes()
            .await
            .map_err(failed)?;
        Ok(Some((png.to_vec(), profile.is_slim)))
    }

    /// Looks for a newer Vision on GitHub
    pub async fn check_update(&self) -> EngineResult<Option<update::Update>> {
        let builds = horizon::builds_dir()?;
        update::check(&self.net, &update::feed(), &builds, update::VERSION).await
    }

    /// Puts `update` in place. The game must not be running
    pub async fn install_update(&self, update: &update::Update) -> EngineResult<()> {
        let progress = GroupedProgressSession::start(&self.events, "Updating Vision");
        let exe = std::env::current_exe()?;
        let builds = horizon::builds_dir()?;
        update::install(&self.net, &self.events, &progress, update, &builds, Some(&exe)).await
    }
}
