//! Pressing Play: account, game files, Java for the preparation, Horizon, then the game itself
use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::process::Command;
use vision_common::{paths, process};
use vision_events::{GroupedProgressSession, LaunchStage};
use vision_mc::{
    NativesMode, download_minecraft, download_version_info, game_files_missing,
    resolve_minecraft_version,
};

use crate::{EngineError, EngineResult, Launcher, Settings, horizon, horizon_mods};

/// The one instance's id on the event bus
pub const INSTANCE: i64 = 1;

/// Worlds, options and screenshots
pub fn instance_dir() -> EngineResult<PathBuf> {
    Ok(paths::data_dir()?.join("instances").join("Horizon"))
}

pub fn log_file() -> EngineResult<PathBuf> {
    Ok(instance_dir()?.join("game-output.log"))
}

impl Launcher {
    /// Runs the game from download to exit. Progress and stages go to the event bus
    pub async fn play(&self, settings: &Settings) -> EngineResult<()> {
        let result = self.run(settings).await;
        self.events.game_stage(INSTANCE, LaunchStage::Exited);
        result
    }

    async fn run(&self, settings: &Settings) -> EngineResult<()> {
        let stage = |stage| self.events.game_stage(INSTANCE, stage);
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
        let engine = self.prepare(&progress).await?;
        progress.finish();

        stage(LaunchStage::Launching);
        let game_dir = instance_dir()?;
        std::fs::create_dir_all(&game_dir)?;
        if settings.vision_mods {
            horizon_mods::install(&game_dir);
        }
        run_hook("pre-launch", &settings.pre_launch, &game_dir).await?;

        let mut command = game_command(&settings.wrapper, &engine.client);
        for (key, value) in settings.environment_pairs() {
            command.env(key, value);
        }
        let log = std::fs::File::create(log_file()?)?;
        command
            .args(engine.args(
                &game_dir,
                &game_dir,
                settings.width.max(320),
                settings.height.max(240),
                settings.fullscreen,
            ))
            .current_dir(&game_dir)
            .stdin(Stdio::piped())
            .stdout(log.try_clone()?)
            .stderr(log);
        detach(&mut command);
        tracing::info!(horizon = %engine.version, "starting the game");
        let mut child = command
            .spawn()
            .map_err(|err| EngineError::Spawn(err.to_string()))?;
        horizon::write_session(&mut child, &horizon::session_json(&account)).await;
        stage(LaunchStage::Running);

        let status = child.wait().await?;
        tracing::info!(%status, "the game closed");
        run_hook("post-exit", &settings.post_exit, &game_dir).await?;
        if status.success() {
            Ok(())
        } else {
            Err(EngineError::Crashed(status))
        }
    }

    async fn prepare(
        &self,
        progress: &GroupedProgressSession,
    ) -> EngineResult<horizon::HorizonLaunch> {
        let ctx = self.mc();
        let build = horizon::install(&self.net, &self.events, progress).await?;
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

    /// Downloads Minecraft and Horizon for real (over 1 GB) and prepares them, everything Play
    /// does before it needs an account:
    /// `VISION_DATA_DIR=<folder> cargo test -p vision_engine -- --ignored --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "downloads the game"]
    async fn the_game_can_be_prepared() {
        let dir = std::env::var_os("VISION_DATA_DIR").expect("VISION_DATA_DIR");
        paths::set_launcher_dir(dir.into());
        let (launcher, mut events) = Launcher::load().await.unwrap();
        tokio::spawn(async move { while events.recv().await.is_some() {} });
        let progress = GroupedProgressSession::start(&launcher.events, "test");
        let engine = launcher.prepare(&progress).await.unwrap();
        assert!(engine.client.is_file());
        assert!(engine.resources.is_dir());
        println!("Horizon {} is ready", engine.version);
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
