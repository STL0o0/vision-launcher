//! Runs Minecraft on Horizon (<https://github.com/horizon-rust/horizon>, MIT), the
//! Rust rewrite of Minecraft: Java Edition, instead of the JVM.
//!
//! Follows Horizon's Launch API for other launchers (`docs/api/launch-guide.md`):
//! install a signed build, prepare its resources from the player's own game files
//! (the ones this launcher already downloaded), then start
//! `horizon-client` with the session on standard input.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use base64::Engine as _;
use chrono::{DateTime, Utc};
use interfrost::api::minecraft::{DownloadType, VersionInfo};
use serde::{Deserialize, Serialize};
use sha2::Digest as _;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use vision_auth::MinecraftAccount;
use vision_common::paths;
use vision_events::{EventBus, GroupedProgressChild, GroupedProgressSession, TaskCategory};
use vision_net::{RequestClient, ResponseNotifyOptions, ResponseOptions};

use crate::{EngineError, EngineResult, update, versions::Version};

const NIGHTLY_RELEASE: &str =
    "https://api.github.com/repos/horizon-rust/horizon/releases/tags/nightly";
const MOJANG_MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// Horizon's release keys, from `crates/horizon-release-sign/release-keys.txt`
const RELEASE_KEYS: [&str; 2] = [
    "MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw=",
    "m++JJAsVOqwwVfOArWR4yvwctB7mxJbeapvFs2ZcUfw=",
];

/// How long an installed build is used before asking GitHub for a newer nightly
const RECHECK: Duration = Duration::from_secs(6 * 60 * 60);

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub(crate) const ARCHIVE: Option<&str> = Some("horizon-windows-x64.zip");
#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
pub(crate) const ARCHIVE: Option<&str> = Some("horizon-windows-arm64.zip");
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const ARCHIVE: Option<&str> = Some("horizon-linux-x86_64.tar.gz");
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub(crate) const ARCHIVE: Option<&str> = Some("horizon-macos-arm64.zip");
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub(crate) const ARCHIVE: Option<&str> = Some("horizon-macos-x64.zip");
#[cfg(not(any(
    all(
        target_os = "windows",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ),
    all(target_os = "linux", target_arch = "x86_64"),
    all(
        target_os = "macos",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ),
)))]
pub(crate) const ARCHIVE: Option<&str> = None;

/// The build with Vision's own interface, made from our copy of Horizon's source
/// (`tools/install-engine.ps1`). While its folder exists it is the one played, and never updated
/// from Horizon's nightlies: those have Minecraft's own menus
pub const VISION_BUILD: &str = "vision";

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };

/// A Horizon build ready to start, with resources prepared for it
#[derive(Debug, Clone)]
pub struct HorizonLaunch {
    pub client: PathBuf,
    pub resources: PathBuf,
    pub version: String,
}

impl HorizonLaunch {
    /// `horizon-client`'s arguments for one cluster; the session goes on stdin
    pub fn args(
        &self,
        game_dir: &Path,
        home: &Path,
        width: u32,
        height: u32,
        fullscreen: bool,
    ) -> Vec<String> {
        let mut args = vec![
            "--resources".to_owned(),
            self.resources.display().to_string(),
            "--game-dir".to_owned(),
            game_dir.display().to_string(),
            "--home".to_owned(),
            home.display().to_string(),
            "--width".to_owned(),
            width.to_string(),
            "--height".to_owned(),
            height.to_string(),
        ];
        if fullscreen {
            args.push("--fullscreen".to_owned());
        }
        args.push("--session-stdin".to_owned());
        args
    }
}

/// The session JSON of `docs/api/launch.md`, written to the game's stdin
pub fn session_json(account: &MinecraftAccount) -> String {
    serde_json::json!({
        "name": account.username,
        "uuid": account.id.simple().to_string(),
        "access_token": account.access_token,
        "user_type": "msa",
    })
    .to_string()
}

/// Hands the session over and closes stdin so the token never touches disk or argv
pub async fn write_session(child: &mut tokio::process::Child, session: &str) {
    if let Some(mut stdin) = child.stdin.take() {
        if let Err(err) = stdin.write_all(session.as_bytes()).await {
            tracing::warn!(error = %err, "could not hand the session to Horizon");
        }
        drop(stdin);
    }
}

/// Whether Horizon publishes a build for this computer
#[must_use]
pub fn supported() -> bool {
    ARCHIVE.is_some()
}

/// The Minecraft version the installed build plays, `None` before the first install
#[must_use]
pub fn minecraft_version() -> Option<String> {
    read_current()?.minecraft
}

/// Whether Vision's own engine is installed, and the Minecraft version it played last
#[must_use]
pub fn vision() -> (bool, Option<String>) {
    let there = builds_dir().is_ok_and(|builds| builds.join(VISION_BUILD).is_dir());
    let current = read_current();
    let played = current.and_then(|current| {
        let ours = current.build == VISION_BUILD;
        if ours { current.minecraft } else { current.vision }
    });
    (there, played)
}

/// The installed build's name, `None` before the first launch
#[must_use]
pub fn installed_build() -> Option<String> {
    let current = read_current()?;
    horizon_dir()
        .ok()?
        .join("builds")
        .join(&current.build)
        .is_dir()
        .then_some(current.build)
}

/// An installed build, and the Minecraft version it says it plays
pub struct Build {
    dir: PathBuf,
    api: LaunchApi,
}

impl Build {
    #[must_use]
    pub fn minecraft(&self) -> &str {
        &self.api.minecraft
    }
}

/// Installs or updates the build. This comes before any game download: nightlies move to new
/// Minecraft versions, so only the build itself knows which files it needs. `wanted` is a build of
/// Horizon the player picked; without one it is Vision
pub async fn install(
    requester: &RequestClient,
    events: &EventBus,
    progress: &GroupedProgressSession,
    wanted: Option<&Version>,
) -> EngineResult<Build> {
    let dir = match wanted {
        Some(version) => ensure_version(requester, events, progress, version).await?,
        None => ensure_build(requester, events, progress).await?,
    };
    let api: LaunchApi =
        run_json(&find_program(&dir, "horizon-prepare")?, &["--launch-api"]).await?;
    remember_pin(&api);
    Ok(Build { dir, api })
}

/// Folders of builds that are no longer the current one, and unfinished unpacks
#[must_use]
pub fn old_builds() -> Vec<PathBuf> {
    let (Some(current), Ok(root)) = (read_current(), horizon_dir()) else {
        return Vec::new();
    };
    std::fs::read_dir(root.join("builds"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            name != *current.build && name != *VISION_BUILD
        })
        .map(|entry| entry.path())
        .collect()
}

/// Prepares the resources of `build` from the downloaded game, and returns what to start
pub async fn prepare(
    requester: &RequestClient,
    progress: &GroupedProgressSession,
    build: &Build,
    version_info: &VersionInfo,
    java_path: &Path,
) -> EngineResult<HorizonLaunch> {
    let mc_version = build.minecraft();
    let client = find_program(&build.dir, "horizon-client")?;
    let preparer = find_program(&build.dir, "horizon-prepare")?;

    let root = horizon_dir()?;
    // What one build prepared another one can't use: a picked Horizon keeps its own
    let resources = if build.dir.join(OWN_RESOURCES).is_file() {
        build.dir.join("prepared")
    } else {
        root.join("prepared")
    };
    polyio::create_dir_all(&resources).await?;

    // It reads thousands of files: without a name of its own this looks like a download that stands still
    let checking = progress.child("Checking the game's files", 1, TaskCategory::Packages);
    let check = quiet(&preparer)
        .arg("--check")
        .arg("--output")
        .arg(&resources)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|err| horizon(format!("could not run horizon-prepare: {err}")))?;
    checking.finish();
    if !check.status.success() {
        tracing::info!(
            gaps = %String::from_utf8_lossy(&check.stdout),
            "Horizon resources are missing or outdated; preparing"
        );
        // The version file this Horizon build pinned, when its lock names it: Mojang's current
        // one may be a republished copy with other library versions
        let version_json = match pinned_sha1_of(&preparer) {
            Some(pinned) => pinned_version_json(requester, &root, mc_version, &pinned).await?,
            None => mojang_version_json(requester, &root, mc_version).await?,
        };
        let server_jar = server_jar(requester, &root, mc_version, version_info).await?;
        let client_jar = paths::versions_dir()?
            .join(mc_version)
            .join(format!("{mc_version}.jar"));
        let java_home = java_path
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| horizon("could not find the Java home".to_owned()))?;

        let child = progress.child("Preparing Vision", 1000, TaskCategory::Packages);
        let inputs = PrepareInputs {
            preparer: &preparer,
            server_jar: &server_jar,
            client_jar: &client_jar,
            java_home,
            output: &resources,
        };
        ensure_libraries(requester, &version_json).await?;
        if let Err(detail) = run_prepare(&inputs, &version_json, &child).await {
            // Mojang republished the version file after this Horizon build pinned it: Horizon
            // names the copy it knows, so fetch that one (checked by its sha1) and try again
            let Some(pinned) = pinned_manifest_sha1(&detail) else {
                return Err(horizon(format!("preparing resources failed: {detail}")));
            };
            tracing::info!(%pinned, "Horizon wants its pinned version file; fetching it");
            let pinned_json = pinned_version_json(requester, &root, mc_version, &pinned).await?;
            ensure_libraries(requester, &pinned_json).await?;
            run_prepare(&inputs, &pinned_json, &child)
                .await
                .map_err(|detail| horizon(format!("preparing resources failed: {detail}")))?;
        }
        child.finish();
    }

    Ok(HorizonLaunch {
        client,
        resources,
        version: build.api.horizon.clone(),
    })
}

/// What every `horizon-prepare --prepare` run of one launch shares
struct PrepareInputs<'a> {
    preparer: &'a Path,
    server_jar: &'a Path,
    client_jar: &'a Path,
    java_home: &'a Path,
    output: &'a Path,
}

/// Runs `horizon-prepare --prepare`, reporting its progress; the error is Horizon's own message
async fn run_prepare(
    inputs: &PrepareInputs<'_>,
    version_json: &Path,
    child: &GroupedProgressChild,
) -> Result<(), String> {
    let mut command = quiet(inputs.preparer);
    command
        .arg("--prepare")
        .arg("--server-jar")
        .arg(inputs.server_jar)
        .arg("--version-json")
        .arg(version_json)
        .arg("--client-jar")
        .arg(inputs.client_jar)
        .arg("--libraries-dir")
        .arg(paths::libraries_dir().map_err(|err| err.to_string())?)
        .arg("--assets-dir")
        .arg(paths::assets_dir().map_err(|err| err.to_string())?)
        .arg("--java-home")
        .arg(inputs.java_home)
        .arg("--output")
        .arg(inputs.output)
        .args(["--complete", "--progress", "json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut process = command
        .spawn()
        .map_err(|err| format!("could not run horizon-prepare: {err}"))?;

    // Read beside the other one: a program waits for good once a pipe that nobody reads is full
    let mut stderr = process.stderr.take().expect("piped stderr");
    let said = tokio::spawn(async move {
        let mut said = Vec::new();
        let _ = stderr.read_to_end(&mut said).await;
        said
    });
    let stdout = process.stdout.take().expect("piped stdout");
    let mut lines = BufReader::new(stdout).lines();
    let mut failure = None;
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(event) = serde_json::from_str::<PrepareEvent>(&line) else {
            continue;
        };
        if let Some(fraction) = event.fraction {
            child.set_progress((fraction.clamp(0.0, 1.0) * 1000.0) as u64, Some(1000));
        }
        if let Some(message) = event.message {
            tracing::info!("horizon-prepare: {message}");
        }
        if let Some(error) = event.error {
            failure = Some(error);
        }
    }
    let status = process.wait().await.map_err(|err| format!("horizon-prepare stopped: {err}"))?;
    let said = said.await.unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    Err(failure.unwrap_or_else(|| {
        String::from_utf8_lossy(&said)
            .lines()
            .last()
            .unwrap_or("unknown error")
            .to_owned()
    }))
}

/// Downloads the libraries Mojang's version file lists for this system that aren't in the
/// launcher's libraries folder yet: Horizon checks them all, and Vision's own launch list can
/// leave some out (`lwjgl-freetype`)
async fn ensure_libraries(requester: &RequestClient, version_json: &Path) -> EngineResult<()> {
    let text = tokio::fs::read_to_string(version_json).await?;
    let json: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| horizon(format!("the version file isn't JSON: {err}")))?;
    let libraries = paths::libraries_dir()?;
    for (path, url, sha1) in wanted_libraries(&json, std::env::consts::OS) {
        let dest = libraries.join(&path);
        if dest.is_file() {
            continue;
        }
        tracing::info!(%path, "downloading a library Horizon needs");
        let bytes = get_bytes(requester, &url).await?;
        if sha1_hex(&bytes) != sha1 {
            return Err(horizon(format!("the library {path} failed its checksum")));
        }
        polyio::create_dir_all(dest.parent().expect("has a parent")).await?;
        tokio::fs::write(&dest, &bytes).await?;
    }
    Ok(())
}

/// Each library artifact of `json` that applies on `os` (Rust's name for it): its path under the
/// libraries folder, its address and its sha1. Only Mojang's own host is fetched from
fn wanted_libraries(json: &serde_json::Value, os: &str) -> Vec<(String, String, String)> {
    let os = match os {
        "macos" => "osx",
        other => other,
    };
    let applies = |library: &serde_json::Value| {
        let Some(rules) = library.get("rules").and_then(|r| r.as_array()) else {
            return true;
        };
        let mut allowed = false;
        for rule in rules {
            let matches = rule
                .get("os")
                .and_then(|o| o.get("name"))
                .and_then(|n| n.as_str())
                .is_none_or(|name| name == os);
            if matches {
                allowed = rule.get("action").and_then(|a| a.as_str()) == Some("allow");
            }
        }
        allowed
    };
    json.get("libraries")
        .and_then(|l| l.as_array())
        .into_iter()
        .flatten()
        .filter(|library| applies(library))
        .filter_map(|library| {
            let artifact = library.get("downloads")?.get("artifact")?;
            let path = artifact.get("path")?.as_str()?;
            let url = artifact.get("url")?.as_str()?;
            let sha1 = artifact.get("sha1")?.as_str()?;
            (url.starts_with("https://libraries.minecraft.net/")
                && !path.split('/').any(|part| part == ".." || part.is_empty()))
            .then(|| (path.to_owned(), url.to_owned(), sha1.to_ascii_lowercase()))
        })
        .collect()
}

const PISTON_PACKAGES: &str = "https://piston-meta.mojang.com/v1/packages/";

/// The sha1 of the version file Horizon pinned, when `detail` is Horizon refusing a republished
/// one: it names Mojang's address for its own copy, whose path is that sha1
fn pinned_manifest_sha1(detail: &str) -> Option<String> {
    if !detail.contains("version file Horizon knows") {
        return None;
    }
    let rest = &detail[detail.find(PISTON_PACKAGES)? + PISTON_PACKAGES.len()..];
    let sha1 = rest.get(..40)?;
    (sha1.bytes().all(|b| b.is_ascii_hexdigit()) && rest[40..].starts_with('/'))
        .then(|| sha1.to_ascii_lowercase())
}

/// The version file sha1 the build's `research-lock.json` pins (`minecraft.manifest_sha1`),
/// beside `horizon-prepare`
fn pinned_sha1_of(preparer: &Path) -> Option<String> {
    let text = std::fs::read_to_string(preparer.parent()?.join("research-lock.json")).ok()?;
    lock_manifest_sha1(&text)
}

fn lock_manifest_sha1(lock: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(lock).ok()?;
    let sha1 = json.get("minecraft")?.get("manifest_sha1")?.as_str()?;
    (sha1.len() == 40 && sha1.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| sha1.to_ascii_lowercase())
}

/// Mojang's copy of the version file with sha1 `pinned`, kept beside the current one
async fn pinned_version_json(
    requester: &RequestClient,
    root: &Path,
    mc_version: &str,
    pinned: &str,
) -> EngineResult<PathBuf> {
    let path = root
        .join("game")
        .join(format!("{mc_version}-{pinned}.json"));
    if path.is_file() {
        return Ok(path);
    }
    let url = format!("{PISTON_PACKAGES}{pinned}/{mc_version}.json");
    let bytes = get_bytes(requester, &url).await?;
    if sha1_hex(&bytes) != pinned {
        return Err(horizon(format!(
            "Mojang's pinned {mc_version} version file failed its checksum"
        )));
    }
    polyio::create_dir_all(path.parent().expect("has a parent")).await?;
    tokio::fs::write(&path, &bytes).await?;
    Ok(path)
}

/// A helper program that never flashes a console window
fn quiet(program: &Path) -> Command {
    let mut command = Command::new(program);
    vision_common::process::no_window(command.as_std_mut());
    command
}

pub(crate) fn horizon(message: String) -> EngineError {
    EngineError::Horizon(message)
}

pub(crate) fn horizon_dir() -> EngineResult<PathBuf> {
    Ok(paths::data_dir()?.join("metadata").join("horizon"))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Current {
    build: String,
    checked_at: Option<DateTime<Utc>>,
    minecraft: Option<String>,
    /// The Minecraft version of Vision while a build of Horizon is the one played
    #[serde(default)]
    vision: Option<String>,
}

fn read_current() -> Option<Current> {
    let path = horizon_dir().ok()?.join("current.json");
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn write_current(current: &Current) {
    let Ok(dir) = horizon_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(bytes) = serde_json::to_vec_pretty(current) {
        let _ = std::fs::write(dir.join("current.json"), bytes);
    }
}

fn remember_pin(api: &LaunchApi) {
    if let Some(mut current) = read_current() {
        current.minecraft = Some(api.minecraft.clone());
        write_current(&current);
    }
}

#[derive(Deserialize)]
struct LaunchApi {
    #[serde(default)]
    horizon: String,
    minecraft: String,
}

#[derive(Deserialize)]
struct PrepareEvent {
    message: Option<String>,
    fraction: Option<f64>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    id: u64,
    name: String,
    #[serde(default)]
    size: u64,
    browser_download_url: String,
}

async fn first_engine(
    requester: &RequestClient,
    events: &EventBus,
    progress: &GroupedProgressSession,
    builds: &Path,
) -> EngineResult<()> {
    let update = update::check(requester, &update::feed(), builds, update::VERSION).await?;
    match update {
        Some(update) => {
            update::install(requester, events, progress, &update, builds, None).await
        }
        None => Ok(()),
    }
}

/// Where the builds are installed
pub(crate) fn builds_dir() -> EngineResult<PathBuf> {
    Ok(horizon_dir()?.join("builds"))
}

/// A mark in the folder of a build of Horizon that the player picked
const OWN_RESOURCES: &str = "vision-picked";

/// The folder of a build of Horizon, downloaded if it is not there yet
async fn ensure_version(
    requester: &RequestClient,
    events: &EventBus,
    progress: &GroupedProgressSession,
    version: &Version,
) -> EngineResult<PathBuf> {
    let builds = builds_dir()?;
    let dir = builds.join(&version.tag);
    if find_program(&dir, "horizon-client").is_err() {
        let archive = ARCHIVE.ok_or_else(|| horizon("no build for this computer".to_owned()))?;
        let path = horizon_dir()?.join("downloads").join(archive);
        fetch_archive(requester, events, progress, &version.url, version.size, &version.sha256, &path)
            .await?;
        let staging = builds.join(format!("{}.partial", version.tag));
        unpack(&path, &staging).await?;
        tokio::fs::write(staging.join(OWN_RESOURCES), b"").await?;
        if dir.is_dir() {
            polyio::remove_dir_all(&dir).await?;
        }
        tokio::fs::rename(&staging, &dir).await?;
        let _ = polyio::remove_file(&path).await;
        tracing::info!(build = %version.tag, "installed a picked Horizon");
    }
    write_current(&Current {
        build: version.tag.clone(),
        checked_at: None,
        minecraft: Some(version.minecraft.clone()).filter(|minecraft| !minecraft.is_empty()),
        vision: vision().1,
    });
    Ok(dir)
}

/// The installed build's folder, updated from the signed nightly at most every [`RECHECK`]
async fn ensure_build(
    requester: &RequestClient,
    events: &EventBus,
    progress: &GroupedProgressSession,
) -> EngineResult<PathBuf> {
    let root = horizon_dir()?;
    let builds = root.join("builds");
    let current = read_current();
    let ours = builds.join(VISION_BUILD);
    // Vision's own engine first; Horizon's nightly, with the game's plain menus, only where
    // there is none
    if find_program(&ours, "horizon-client").is_err()
        && let Err(err) = first_engine(requester, events, progress, &builds).await
    {
        tracing::warn!(error = %err, "could not get Vision's engine; using Horizon's");
    }
    if find_program(&ours, "horizon-client").is_ok() {
        write_current(&Current {
            build: VISION_BUILD.to_owned(),
            checked_at: None,
            minecraft: vision().1,
            vision: None,
        });
        return Ok(ours);
    }
    let installed = current
        .as_ref()
        .map(|current| builds.join(&current.build))
        .filter(|dir| dir.is_dir());

    if let (Some(dir), Some(current)) = (&installed, &current)
        && let Some(checked) = current.checked_at
        && (Utc::now() - checked)
            .to_std()
            .is_ok_and(|age| age < RECHECK)
    {
        return Ok(dir.clone());
    }

    let release: Release = match get_json(requester, NIGHTLY_RELEASE).await {
        Ok(release) => release,
        Err(err) => {
            if let Some(dir) = installed {
                tracing::warn!(error = %err, "could not check for a newer Horizon; using the installed one");
                return Ok(dir);
            }
            return Err(err);
        }
    };

    let archive_name = ARCHIVE.ok_or_else(|| horizon("no build for this computer".to_owned()))?;
    let find = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .ok_or_else(|| horizon(format!("the nightly release has no {name}")))
    };
    let archive = find(archive_name)?;
    let build_name = format!("nightly-{}", archive.id);
    let build_dir = builds.join(&build_name);

    if !build_dir.is_dir() {
        let sums = get_bytes(requester, &find("SHA256SUMS")?.browser_download_url).await?;
        let signature = get_bytes(requester, &find("SHA256SUMS.sig")?.browser_download_url).await?;
        let expected = verified_sum(&sums, &signature, archive_name)?;

        let archive_path = root.join("downloads").join(archive_name);
        let url = &archive.browser_download_url;
        fetch_archive(requester, events, progress, url, archive.size, &expected, &archive_path)
            .await?;
        let staging = builds.join(format!("{build_name}.partial"));
        unpack(&archive_path, &staging).await?;
        tokio::fs::rename(&staging, &build_dir).await?;
        let _ = polyio::remove_file(&archive_path).await;
        tracing::info!(build = %build_name, "installed Horizon");

        // Keep the build that was playing until the new one has started once
        if let Some(old) = current.as_ref().map(|current| &current.build)
            && let Ok(mut entries) = tokio::fs::read_dir(&builds).await
        {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let name = entry.file_name().to_string_lossy().into_owned();
                // Only what this very function installed: a picked Horizon and Vision stay
                let ours = name
                    .strip_prefix("nightly-")
                    .is_some_and(|id| id.bytes().all(|b| b.is_ascii_digit()));
                if ours && name != build_name && &name != old {
                    let _ = polyio::remove_dir_all(entry.path()).await;
                }
            }
        }
    }

    write_current(&Current {
        build: build_name,
        checked_at: Some(Utc::now()),
        minecraft: current.and_then(|current| current.minecraft),
        vision: None,
    });
    Ok(build_dir)
}

/// Downloads `url` to `to`, which is only left there when it has the SHA-256 `expected`
pub(crate) async fn fetch_archive(
    requester: &RequestClient,
    events: &EventBus,
    progress: &GroupedProgressSession,
    url: &str,
    size: u64,
    expected: &str,
    to: &Path,
) -> EngineResult<()> {
    if let Some(folder) = to.parent() {
        polyio::create_dir_all(folder).await?;
    }
    let child = progress.child("Downloading Vision", size, TaskCategory::Packages);
    let request = reqwest::Request::new(reqwest::Method::GET, url.parse()?);
    let options = ResponseOptions {
        notify: Some(ResponseNotifyOptions::grouped(child.clone())),
    };
    requester.download_file(request, to, options, events).await?;
    child.finish();
    if sha256_file(to).await? != expected {
        let _ = polyio::remove_file(to).await;
        return Err(horizon(format!(
            "{} does not match its checksum, so it was not installed",
            to.file_name().unwrap_or_default().display()
        )));
    }
    Ok(())
}

/// Unpacks `archive` into the folder `into`, made anew
pub(crate) async fn unpack(archive: &Path, into: &Path) -> EngineResult<()> {
    let _ = polyio::remove_dir_all(into).await;
    polyio::create_dir_all(into).await?;
    // bsdtar on Windows and macOS reads zip, and Linux builds are tar.gz
    let status = quiet(&tar_program())
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::null())
        .status()
        .await
        .map_err(|err| horizon(format!("could not unpack the build: {err}")))?;
    if !status.success() {
        return Err(horizon("could not unpack the build".to_owned()));
    }
    Ok(())
}

/// Windows' own bsdtar, which reads zip; a GNU tar earlier on the PATH (Git's) can't
fn tar_program() -> PathBuf {
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        let tar = PathBuf::from(root).join("System32").join("tar.exe");
        if tar.is_file() {
            return tar;
        }
    }
    PathBuf::from("tar")
}

/// Whether one of the `signatures`, in base64, is by a release key of Horizon's
pub(crate) fn signed_by_horizon<'a>(
    message: &[u8],
    signatures: impl Iterator<Item = &'a str>,
) -> bool {
    let decode = |text: &str| base64::engine::general_purpose::STANDARD.decode(text.trim()).ok();
    let keys: Vec<Vec<u8>> = RELEASE_KEYS.iter().filter_map(|key| decode(key)).collect();
    signatures.filter_map(decode).any(|signature| {
        keys.iter().any(|key| {
            ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
                .verify(message, &signature)
                .is_ok()
        })
    })
}

/// Checks `SHA256SUMS.sig` against Horizon's keys and returns the archive's SHA-256
fn verified_sum(sums: &[u8], signature: &[u8], archive: &str) -> EngineResult<String> {
    let mut message = b"horizon release nightly\n".to_vec();
    message.extend_from_slice(sums);

    if !signed_by_horizon(&message, String::from_utf8_lossy(signature).lines()) {
        return Err(horizon(
            "the nightly's checksums are not signed by Horizon's release key, so it was not installed".to_owned(),
        ));
    }

    String::from_utf8_lossy(sums)
        .lines()
        .find_map(|line| {
            let (hex, name) = line.split_once(' ')?;
            let name = name.trim_start_matches([' ', '*']);
            (name == archive && hex.len() == 64).then(|| hex.to_ascii_lowercase())
        })
        .ok_or_else(|| horizon(format!("SHA256SUMS does not list {archive}")))
}

async fn sha256_file(path: &Path) -> EngineResult<String> {
    let bytes = tokio::fs::read(path).await?;
    let digest = tokio::task::spawn_blocking(move || sha2::Sha256::digest(&bytes))
        .await
        .map_err(|err| horizon(err.to_string()))?;
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn sha1_hex(bytes: &[u8]) -> String {
    sha1::Sha1::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `horizon-client` and `horizon-prepare` sit at the archive's top or one folder down
pub(crate) fn find_program(build: &Path, name: &str) -> EngineResult<PathBuf> {
    let file = format!("{name}{EXE}");
    let direct = build.join(&file);
    if direct.is_file() {
        return Ok(direct);
    }
    std::fs::read_dir(build)?
        .filter_map(Result::ok)
        .map(|entry| entry.path().join(&file))
        .find(|path| path.is_file())
        .ok_or_else(|| horizon(format!("the installed build has no {file}")))
}

async fn run_json<T: for<'de> Deserialize<'de>>(program: &Path, args: &[&str]) -> EngineResult<T> {
    let output = quiet(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|err| horizon(format!("could not run {}: {err}", program.display())))?;
    if !output.status.success() {
        return Err(horizon(format!(
            "{} failed: {}",
            program.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

pub(crate) async fn get_bytes(requester: &RequestClient, url: &str) -> EngineResult<bytes::Bytes> {
    let request = reqwest::Request::new(reqwest::Method::GET, url.parse()?);
    let response = requester.send(request).await?;
    let status = response.status();
    if !status.is_success() {
        return Err(horizon(format!("{url} answered {status}")));
    }
    Ok(response
        .bytes()
        .await
        .map_err(vision_net::RequestError::from)?)
}

async fn get_json<T: for<'de> Deserialize<'de>>(
    requester: &RequestClient,
    url: &str,
) -> EngineResult<T> {
    let request = reqwest::Request::new(reqwest::Method::GET, url.parse()?);
    Ok(requester.send_as(request).await?)
}

/// Mojang's own version JSON: Horizon checks it against its pins, so not a mirror's copy
async fn mojang_version_json(
    requester: &RequestClient,
    root: &Path,
    mc_version: &str,
) -> EngineResult<PathBuf> {
    #[derive(Deserialize)]
    struct Manifest {
        versions: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        id: String,
        url: String,
        sha1: String,
    }

    let path = root.join("game").join(format!("{mc_version}.json"));
    if path.is_file() {
        return Ok(path);
    }
    let manifest: Manifest = get_json(requester, MOJANG_MANIFEST).await?;
    let entry = manifest
        .versions
        .into_iter()
        .find(|entry| entry.id == mc_version)
        .ok_or_else(|| horizon(format!("Mojang lists no version {mc_version}")))?;
    let bytes = get_bytes(requester, &entry.url).await?;
    if sha1_hex(&bytes) != entry.sha1.to_ascii_lowercase() {
        return Err(horizon(format!(
            "the {mc_version} version file failed its checksum"
        )));
    }
    polyio::create_dir_all(path.parent().expect("has a parent")).await?;
    tokio::fs::write(&path, &bytes).await?;
    Ok(path)
}

/// The server jar the first preparation needs, downloaded for the signed-in owner
async fn server_jar(
    requester: &RequestClient,
    root: &Path,
    mc_version: &str,
    version_info: &VersionInfo,
) -> EngineResult<PathBuf> {
    let path = root.join("game").join(format!("{mc_version}-server.jar"));
    let download = version_info
        .downloads
        .get(&DownloadType::Server)
        .ok_or_else(|| horizon(format!("{mc_version} has no server download")))?;
    if let Ok(existing) = tokio::fs::read(&path).await
        && sha1_hex(&existing) == download.sha1.to_ascii_lowercase()
    {
        return Ok(path);
    }
    let bytes = get_bytes(requester, &download.url).await?;
    if sha1_hex(&bytes) != download.sha1.to_ascii_lowercase() {
        return Err(horizon(format!(
            "the {mc_version} server jar failed its checksum"
        )));
    }
    polyio::create_dir_all(path.parent().expect("has a parent")).await?;
    tokio::fs::write(&path, &bytes).await?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_lock_names_the_pinned_version_file() {
        let lock = r#"{"minecraft": {"manifest_sha1": "11F1AEFE473EEFBA0AF62E3286C33B692807B2EB", "client_sha1": "x"}}"#;
        assert_eq!(
            lock_manifest_sha1(lock).as_deref(),
            Some("11f1aefe473eefba0af62e3286c33b692807b2eb")
        );
        assert_eq!(
            lock_manifest_sha1(r#"{"minecraft": {"manifest_sha1": "../x"}}"#),
            None
        );
        assert_eq!(lock_manifest_sha1("not json"), None);
    }

    #[test]
    fn only_this_systems_libraries_are_fetched() {
        let json = serde_json::json!({"libraries": [
            {"name": "a", "downloads": {"artifact": {"path": "org/a/a.jar", "sha1": "AA", "url": "https://libraries.minecraft.net/org/a/a.jar"}}},
            {"name": "b", "rules": [{"action": "allow", "os": {"name": "linux"}}],
             "downloads": {"artifact": {"path": "org/b/b.jar", "sha1": "bb", "url": "https://libraries.minecraft.net/org/b/b.jar"}}},
            {"name": "c", "rules": [{"action": "allow", "os": {"name": "windows"}}],
             "downloads": {"artifact": {"path": "org/c/c.jar", "sha1": "cc", "url": "https://libraries.minecraft.net/org/c/c.jar"}}},
            {"name": "d", "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "windows"}}],
             "downloads": {"artifact": {"path": "org/d/d.jar", "sha1": "dd", "url": "https://libraries.minecraft.net/org/d/d.jar"}}},
            {"name": "e", "downloads": {"artifact": {"path": "../e.jar", "sha1": "ee", "url": "https://libraries.minecraft.net/e.jar"}}},
            {"name": "f", "downloads": {"artifact": {"path": "org/f.jar", "sha1": "ff", "url": "https://example.com/f.jar"}}}
        ]});
        let paths: Vec<_> = wanted_libraries(&json, "windows")
            .into_iter()
            .map(|l| l.0)
            .collect();
        assert_eq!(paths, ["org/a/a.jar", "org/c/c.jar"]);
        assert_eq!(wanted_libraries(&json, "windows")[0].2, "aa");
        let linux: Vec<_> = wanted_libraries(&json, "linux")
            .into_iter()
            .map(|l| l.0)
            .collect();
        assert_eq!(linux, ["org/a/a.jar", "org/b/b.jar", "org/d/d.jar"]);
    }

    #[test]
    fn a_republished_version_file_names_horizons_own() {
        let detail = r"C:\v\26.3.json is not a 26.3 version file Horizon knows (sha1 a49f7d618fe9028d0a983d6dc24c8194b0e5dfb7): your launcher may have rewritten it, or Mojang republished it. Prepare from the Horizon launcher, which downloads Mojang's own, or save https://piston-meta.mojang.com/v1/packages/11f1aefe473eefba0af62e3286c33b692807b2eb/26.3.json as C:\b\manifest.json and prepare again.";
        assert_eq!(
            pinned_manifest_sha1(detail).as_deref(),
            Some("11f1aefe473eefba0af62e3286c33b692807b2eb")
        );
        assert_eq!(pinned_manifest_sha1("Missing C:\\v\\26.3.json."), None);
        assert_eq!(
            pinned_manifest_sha1(
                "version file Horizon knows https://piston-meta.mojang.com/v1/packages/nothex/26.3.json"
            ),
            None
        );
    }

    use super::*;

    #[test]
    fn unsigned_sums_are_refused() {
        let sums = b"0000000000000000000000000000000000000000000000000000000000000000  horizon-windows-x64.zip\n";
        assert!(verified_sum(sums, b"bm90IGEgc2lnbmF0dXJl", "horizon-windows-x64.zip").is_err());
    }

    #[test]
    fn release_keys_are_ed25519() {
        for key in RELEASE_KEYS {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(key)
                .unwrap();
            assert_eq!(bytes.len(), 32);
        }
    }
}
