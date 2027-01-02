//! Pressing Play: account, game files, Java for the preparation, Horizon, then the game itself
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::RwLock;
use std::time::{Duration, Instant};

use tokio::process::Command;
use vision_common::{paths, process};
use vision_events::{GroupedProgressSession, LaunchStage};
use vision_mc::{
    NativesMode, download_minecraft, download_version_info, game_files_missing,
    resolve_minecraft_version,
};

use crate::versions::{self, Version};
use crate::sessions::{self, Session};
use crate::{EngineError, EngineResult, Launcher, Settings, horizon, horizon_mods};

/// The Minecraft version of the Horizon that is picked instead of Vision
static PICKED: RwLock<Option<String>> = RwLock::new(None);

/// Whose worlds, options and screenshots [`instance_dir`] is about: Vision's, or those of the
/// builds of Horizon for `minecraft`. They are apart, so that an older game never opens and
/// breaks a world of a newer one
pub fn use_instance(minecraft: Option<String>) {
    if let Ok(mut picked) = PICKED.write() {
        *picked = minecraft;
    }
}

/// Where Vision's own game keeps its things, whichever version is picked
pub fn vision_dir() -> EngineResult<PathBuf> {
    Ok(paths::data_dir()?.join("instances").join("Horizon"))
}

/// Worlds, options and screenshots
pub fn instance_dir() -> EngineResult<PathBuf> {
    let picked = PICKED.read().ok().and_then(|picked| picked.clone());
    match picked {
        Some(minecraft) => Ok(paths::data_dir()?.join("instances").join(folder_of(&minecraft))),
        None => vision_dir(),
    }
}

fn folder_of(minecraft: &str) -> String {
    let safe: String = minecraft
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' })
        .collect();
    format!("Horizon {}", if safe.is_empty() { "other" } else { &safe })
}

/// A game without a word about its window (an older Horizon) counts as started after this long
const PATIENCE: Duration = Duration::from_secs(25);

impl Launcher {
    /// Runs the game from download to exit, straight into `world` (a folder of `saves`) if one is
    /// given. Progress and stages go to the event bus under `id`, which [`sessions::fresh`] gave
    pub async fn play(&self, id: i64, settings: &Settings, world: Option<&str>) -> EngineResult<()> {
        let result = self.run(id, settings, world).await;
        self.events.game_stage(id, LaunchStage::Exited);
        result
    }

    async fn run(&self, id: i64, settings: &Settings, world: Option<&str>) -> EngineResult<()> {
        let stage = |stage| self.events.game_stage(id, stage);
        stage(LaunchStage::Checking);
        if !horizon::supported() {
            return Err(EngineError::Unsupported);
        }
        let account = self
            .auth
            .default_account_for_launch()
            .await?
            .filter(vision_auth::MinecraftAccount::is_microsoft)
            .ok_or(EngineError::NoAccount)?;
        // Horizon needs a live session, unlike Java's offline play
        if account.needs_sign_in() || account.access_token.is_empty() {
            return Err(EngineError::SignedOut(account.username));
        }

        let progress = GroupedProgressSession::start(&self.events, "Getting Minecraft ready");
        stage(LaunchStage::Downloading);
        let engine = self.prepare(&progress, &settings.version).await?;
        progress.finish();

        stage(LaunchStage::Launching);
        let game_dir = instance_dir()?;
        std::fs::create_dir_all(&game_dir)?;
        horizon_mods::retire(&game_dir);
        run_hook("pre-launch", &settings.pre_launch, &game_dir).await?;

        let mut world = world;
        let mut crash = None;
        let status = loop {
            let status = self
                .start(
                    id,
                    settings,
                    &engine,
                    &account,
                    &game_dir,
                    world,
                    crash.is_some(),
                )
                .await?;
            tracing::info!(%status, "the game closed");
            let next = again(&game_dir);
            if status.success() || next.is_none() || next == crash {
                break status;
            }
            // Vision's crash screen, which has the way back into the world, comes first
            tracing::info!("the game crashed and is started again");
            (crash, world) = (next, None);
        };
        run_hook("post-exit", &settings.post_exit, &game_dir).await?;
        if status.success() {
            Ok(())
        } else {
            Err(EngineError::Crashed(status))
        }
    }

    /// Runs the prepared game until it closes. `again` is after a crash, whose output stays in
    /// the log
    #[allow(clippy::too_many_arguments)]
    async fn start(
        &self,
        id: i64,
        settings: &Settings,
        engine: &horizon::HorizonLaunch,
        account: &vision_auth::MinecraftAccount,
        game_dir: &Path,
        world: Option<&str>,
        again: bool,
    ) -> EngineResult<std::process::ExitStatus> {
        let mut command = game_command(&settings.wrapper, &engine.client);
        for (key, value) in settings.environment_pairs() {
            command.env(key, value);
        }
        let log = std::fs::File::options()
            .create(true)
            .write(true)
            .append(again)
            .truncate(!again)
            .open(sessions::log_of(id)?)?;
        let ready = sessions::ready_of(id)?;
        let _ = std::fs::remove_file(&ready);
        command.env("VISION_READY_FILE", &ready);
        // Who else can play: the game asks this program (`hand.rs`)
        if let Ok(launcher) = std::env::current_exe() {
            command.env("VISION_LAUNCHER", launcher);
        }
        if let Some(icon) = minecraft_icon() {
            command.env("VISION_WINDOW_ICON", icon);
        }
        command
            .args(engine.args(
                game_dir,
                game_dir,
                settings.width.max(320),
                settings.height.max(240),
                settings.fullscreen,
            ))
            .args(
                world
                    .into_iter()
                    .flat_map(|world| ["--quickPlaySingleplayer", world]),
            )
            .current_dir(game_dir)
            .stdin(Stdio::piped())
            .stdout(log.try_clone()?)
            .stderr(log);
        detach(&mut command);
        tracing::info!(horizon = %engine.version, "starting the game");
        let mut child = command
            .spawn()
            .map_err(|err| EngineError::Spawn(err.to_string()))?;
        horizon::write_session(&mut child, &horizon::session_json(account)).await;
        let mut session = Session {
            id,
            profile: if settings.version.is_empty() {
                "Vision, newest".to_owned()
            } else {
                format!("Horizon {}", settings.version)
            },
            pid: child.id().unwrap_or_default(),
            program: engine.client.clone(),
            ready: false,
            ended: false,
            error: None,
        };
        session.save()?;

        // Only a game whose window is open has started
        let began = Instant::now();
        let early = loop {
            if ready.exists() || began.elapsed() > PATIENCE {
                break None;
            }
            if let Ok(status) = tokio::time::timeout(Duration::from_millis(120), child.wait()).await {
                break Some(status?);
            }
        };
        let status = match early {
            Some(status) => status,
            None => {
                session.ready = true;
                session.save()?;
                self.events.game_stage(id, LaunchStage::Running);
                child.wait().await?
            }
        };
        session.ended = true;
        session.error = (!status.success()).then(|| status.to_string());
        session.save()?;
        if early.is_some() && !status.success() && !again {
            return Err(EngineError::NotStarted(status));
        }
        Ok(status)
    }

    /// The build of Horizon named `tag`; none is Vision
    async fn find_version(&self, tag: &str) -> EngineResult<Option<Version>> {
        if tag.is_empty() {
            return Ok(None);
        }
        if let Some(version) = versions::known().into_iter().find(|version| version.tag == tag) {
            return Ok(Some(version));
        }
        let all = self.versions().await?;
        let found = all.into_iter().find(|version| version.tag == tag);
        found.map(Some).ok_or(EngineError::VersionGone)
    }

    async fn prepare(
        &self,
        progress: &GroupedProgressSession,
        version: &str,
    ) -> EngineResult<horizon::HorizonLaunch> {
        let ctx = self.mc();
        let wanted = self.find_version(version).await?;
        let build = horizon::install(&self.net, &self.events, progress, wanted.as_ref()).await?;
        let (info, updated) = {
            let mut metadata = self.metadata.lock().await;
            let (version, _, updated) =
                resolve_minecraft_version(&mut metadata, &ctx, build.minecraft()).await?;
            let info = download_version_info(
                &ctx,
                Some(progress),
                &version,
                vision_common::domain::GameLoader::Vanilla,
                None,
                false,
            )
            .await?;
            (info, updated)
        };

        // Horizon runs without Java; only preparing its resources needs one
        let major = info
            .java_version
            .as_ref()
            .map_or(25, |java| java.major_version);
        let java = self
            .java
            .prepare(major, true, true, true, Some(progress))
            .await?;

        let missing =
            tokio::task::block_in_place(|| game_files_missing(&info, &java.os_arch, updated))?;
        if missing {
            download_minecraft(
                &ctx,
                progress,
                &info,
                &java.os_arch,
                updated,
                false,
                NativesMode::Extract,
            )
            .await?;
        }

        horizon::prepare(
            &self.net,
            progress,
            &build,
            &info,
            Path::new(&java.absolute_path),
        )
        .await
    }
}

/// Minecraft's own icon for its window, out of the assets Mojang sent this player. The game has
/// Vision's without it
fn minecraft_icon() -> Option<PathBuf> {
    let indexes = std::fs::read_dir(paths::assets_index_dir().ok()?).ok()?;
    let objects = paths::assets_object_dir().ok()?;
    indexes.flatten().find_map(|index| {
        let index: serde_json::Value = serde_json::from_slice(&std::fs::read(index.path()).ok()?).ok()?;
        let hash = index["objects"]["icons/icon_256x256.png"]["hash"].as_str()?;
        let path = objects.join(hash.get(..2)?).join(hash);
        path.is_file().then_some(path)
    })
}

/// When the crash was that the game wants to be started again after (Vision's Crash Screen). The
/// game itself counts them, and stops asking after a few
fn again(game_dir: &Path) -> Option<u64> {
    let note = std::fs::read(game_dir.join("vision").join("last-crash.json")).ok()?;
    let note: serde_json::Value = serde_json::from_slice(&note).ok()?;
    note["again"].as_bool()?.then(|| note["at"].as_u64())?
}

/// `client`, or the wrapper command with `client` as its last argument
fn game_command(wrapper: &str, client: &Path) -> Command {
    let mut words = wrapper.split_whitespace();
    match words.next() {
        Some(program) => {
            let mut command = Command::new(program);
            command.args(words).arg(client);
            command
        }
        None => Command::new(client),
    }
}

/// Lets the game outlive the launcher
fn detach(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.as_std_mut().process_group(0);
    }
    #[cfg(windows)]
    {
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
}

async fn run_hook(name: &'static str, hook: &str, dir: &Path) -> EngineResult<()> {
    let hook = hook.trim();
    if hook.is_empty() {
        return Ok(());
    }
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("cmd");
        // Passed on untouched: cmd reads quotes its own way
        command.arg("/C").raw_arg(hook);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = Command::new("sh");
        command.args(["-c", hook]);
        command
    };
    process::no_window(command.as_std_mut());
    let output = command
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|err| EngineError::Hook(name, err.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    Err(EngineError::Hook(
        name,
        if said.is_empty() {
            output.status.to_string()
        } else {
            said
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(command: &Command) -> Vec<String> {
        let command = command.as_std();
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_wrapper_goes_before_the_game() {
        let client = Path::new("horizon-client");
        assert_eq!(words(&game_command("", client)), ["horizon-client"]);
        assert_eq!(
            words(&game_command("gamescope -f --", client)),
            ["gamescope", "-f", "--", "horizon-client"]
        );
    }

    #[test]
    fn a_crash_says_whether_to_start_again() {
        let dir = std::env::temp_dir().join(format!("vision-again-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("vision")).unwrap();
        assert_eq!(again(&dir), None);
        let note = |text: &str| std::fs::write(dir.join("vision/last-crash.json"), text).unwrap();
        note(r#"{"at":7,"again":true}"#);
        assert_eq!(again(&dir), Some(7));
        note(r#"{"at":7,"again":false}"#);
        assert_eq!(again(&dir), None);
        note("half a no");
        assert_eq!(again(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Downloads Minecraft and Horizon for real (over 1 GB) and prepares them, everything Play
    /// does before it needs an account:
    /// (`VISION_VERSION` for a build of Horizon by its tag)
    /// `VISION_DATA_DIR=<folder> cargo test -p vision_engine -- --ignored --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "downloads the game"]
    async fn the_game_can_be_prepared() {
        let dir = std::env::var_os("VISION_DATA_DIR").expect("VISION_DATA_DIR");
        paths::set_launcher_dir(dir.into());
        let (launcher, mut events) = Launcher::load().await.unwrap();
        tokio::spawn(async move { while events.recv().await.is_some() {} });
        let progress = GroupedProgressSession::start(&launcher.events, "test");
        let engine = launcher
            .prepare(&progress, &std::env::var("VISION_VERSION").unwrap_or_default())
            .await
            .unwrap();
        assert!(engine.client.is_file());
        assert!(engine.resources.is_dir());
        println!("Vision {} is ready", engine.version);
    }

    #[tokio::test]
    async fn a_failing_hook_says_why() {
        let dir = std::env::temp_dir();
        assert!(run_hook("pre-launch", "  ", &dir).await.is_ok());
        assert!(run_hook("pre-launch", "exit 0", &dir).await.is_ok());
        let err = run_hook("pre-launch", "exit 3", &dir).await.unwrap_err();
        assert!(err.to_string().contains("pre-launch"), "{err}");
    }
}
