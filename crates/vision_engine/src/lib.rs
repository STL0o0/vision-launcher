//! Vision's core. The interface owns a [`Launcher`] and reads its events; nothing in here
//! knows how anything is drawn.

pub mod horizon;
mod horizon_mods;
mod java_store;
mod launch;
pub mod settings;
pub mod storage;

use std::sync::Arc;

use tokio::sync::Mutex;
use vision_auth::AuthService;
use vision_common::paths;
use vision_events::{EventBus, EventReceiver, GroupedProgressSession};
use vision_java::JavaService;
use vision_mc::{McCtx, MetadataStore};
use vision_net::{NetConfig, RequestClient};

pub use launch::{INSTANCE, instance_dir, log_file};
pub use settings::Settings;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Add a Microsoft account that owns Minecraft to play.")]
    NoAccount,
    #[error("{0} is signed out. Sign in again to play.")]
    SignedOut(String),
    #[error("Horizon has no build for this computer.")]
    Unsupported,
    #[error("Horizon: {0}")]
    Horizon(String),
    #[error("The {0} command failed: {1}")]
    Hook(&'static str, String),
    #[error("The game could not start: {0}")]
    Spawn(String),
    #[error("The game closed with an error ({0}). The game log has the details.")]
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

    /// Installs a newer Horizon nightly if there is one
    pub async fn update_horizon(&self) -> EngineResult<()> {
        let progress = GroupedProgressSession::start(&self.events, "Updating Horizon");
        horizon::update_now(&self.net, &self.events, &progress).await
    }
}
