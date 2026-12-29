//! Keeps Vision up to date from its own GitHub releases. One release holds the launcher and the
//! engine; each is only downloaded when it differs from the installed one, and only used when it
//! has the checksum GitHub lists for it.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vision_events::{EventBus, GroupedProgressSession};
use vision_net::RequestClient;

use crate::horizon::{VISION_BUILD, fetch_archive, find_program, unpack};
use crate::java_store::write_json;
use crate::{EngineError, EngineResult};

const RELEASES: &str =
    "https://api.github.com/repos/saifothelegend/vision-launcher/releases/latest";
const LAUNCHER: &str = "vision-windows-x64.exe";
const ENGINE: &str = "vision-engine-windows-x64.zip";
/// Beside the engine: which release it came from
const RECORD: &str = "vision-release.json";

/// This launcher's own version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where releases are looked up. A debug build can be pointed at a test server
pub(crate) fn feed() -> String {
    if cfg!(debug_assertions)
        && let Ok(feed) = std::env::var("VISION_UPDATE_FEED")
    {
        return feed;
    }
    RELEASES.to_owned()
}

#[derive(Debug, Clone, Deserialize)]
struct Asset {
    name: String,
    size: u64,
    /// `sha256:…`, worked out by GitHub when the file was uploaded
    digest: Option<String>,
    browser_download_url: String,
}

impl Asset {
    fn sha256(&self) -> Option<String> {
        let hex = self.digest.as_deref()?.strip_prefix("sha256:")?;
        (hex.len() == 64).then(|| hex.to_ascii_lowercase())
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    version: String,
    #[serde(default)]
    sha256: String,
}

/// A newer release, and which parts of it are news here
#[derive(Debug, Clone)]
pub struct Update {
    pub version: String,
    launcher: Option<Asset>,
    engine: Option<Asset>,
}

impl Update {
    /// Whether Vision has to start again to use it
    #[must_use]
    pub const fn needs_restart(&self) -> bool {
        self.launcher.is_some()
    }
}

fn number(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(str::parse);
    let all = [parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?];
    parts.next().is_none().then_some(all)
}

fn newer(version: &str, than: &str) -> bool {
    match (number(version), number(than)) {
        (Some(version), Some(than)) => version > than,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// The engine in releases is built for processors from about 2013 on
fn engine_runs_here() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("fma")
    }
    #[cfg(not(target_arch = "x86_64"))]
    false
}

fn record(build: &Path) -> Record {
    std::fs::read(build.join(RECORD))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// The installed engine's release, `None` when it came from somewhere else
pub(crate) fn engine_version(builds: &Path) -> Option<String> {
    let version = record(&builds.join(VISION_BUILD)).version;
    number(&version).map(|_| version)
}

/// Looks at the latest release. `None` when there is nothing newer, or no release at all
pub(crate) async fn check(
    net: &RequestClient,
    feed: &str,
    builds: &Path,
    running: &str,
) -> EngineResult<Option<Update>> {
    if !cfg!(windows) || !cfg!(target_arch = "x86_64") {
        return Ok(None);
    }
    let failed = |err: reqwest::Error| EngineError::Update(err.to_string());
    let answer = net
        .http()
        .get(feed)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(failed)?;
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let answer = answer.error_for_status().map_err(failed)?;
    let release: Release = serde_json::from_slice(&answer.bytes().await.map_err(failed)?)?;
    Ok(news(&release, builds, running))
}

fn news(release: &Release, builds: &Path, running: &str) -> Option<Update> {
    let version = release.tag_name.trim_start_matches('v').to_owned();
    let asset = |name| release.assets.iter().find(|asset| asset.name == name).cloned();
    let build = builds.join(VISION_BUILD);
    let here = record(&build);
    let missing = find_program(&build, "horizon-client").is_err();
    let engine = asset(ENGINE).filter(|asset| {
        engine_runs_here()
            && (missing
                || newer(&version, &here.version)
                    && asset.sha256().is_none_or(|sha256| sha256 != here.sha256))
    });
    let launcher = asset(LAUNCHER).filter(|_| newer(&version, running));
    (launcher.is_some() || engine.is_some()).then_some(Update {
        version,
        launcher,
        engine,
    })
}

/// Downloads what `update` has and puts it in place: the engine under `builds`, and the launcher
/// over `exe`. The game must not be running
pub(crate) async fn install(
    net: &RequestClient,
    events: &EventBus,
    progress: &GroupedProgressSession,
    update: &Update,
    builds: &Path,
    exe: Option<&Path>,
) -> EngineResult<()> {
    let downloads = builds.with_file_name("downloads");
    if let Some(asset) = &update.engine {
        let archive = downloads.join(ENGINE);
        let sha256 = get(net, events, progress, asset, &archive).await?;
        let staging = builds.join(format!("{VISION_BUILD}.partial"));
        unpack(&archive, &staging).await?;
        let _ = polyio::remove_file(&archive).await;
        // A build without the game in it would leave nothing to play
        find_program(&staging, "horizon-client")?;
        find_program(&staging, "horizon-prepare")?;
        write_json(
            &staging.join(RECORD),
            &Record {
                version: update.version.clone(),
                sha256,
            },
        )?;
        swap_engine(&staging, &builds.join(VISION_BUILD))?;
        tracing::info!(version = %update.version, "updated the engine");
    }
    if let (Some(asset), Some(exe)) = (&update.launcher, exe) {
        let new = exe.with_extension("new");
        get(net, events, progress, asset, &new).await?;
        swap_launcher(&new, exe)?;
        tracing::info!(version = %update.version, "updated the launcher");
    }
    Ok(())
}

async fn get(
    net: &RequestClient,
    events: &EventBus,
    progress: &GroupedProgressSession,
    asset: &Asset,
    to: &Path,
) -> EngineResult<String> {
    let sha256 = asset.sha256().ok_or_else(|| {
        EngineError::Update(format!("GitHub lists no checksum for {}", asset.name))
    })?;
    fetch_archive(
        net,
        events,
        progress,
        &asset.browser_download_url,
        asset.size,
        &sha256,
        to,
    )
    .await?;
    Ok(sha256)
}

/// Puts the unpacked engine where the old one is. What the old one worked out from the player's
/// own Minecraft files moves along when both play the same version of it
fn swap_engine(new: &Path, place: &Path) -> EngineResult<()> {
    let old = place.with_extension("old");
    if old.exists() {
        std::fs::remove_dir_all(&old)?;
    }
    if !place.exists() {
        return Ok(std::fs::rename(new, place)?);
    }
    std::fs::rename(place, &old).map_err(|err| {
        EngineError::Update(format!("the engine is still in use, close the game first ({err})"))
    })?;
    if let Err(err) = std::fs::rename(new, place) {
        std::fs::rename(&old, place)?;
        return Err(err.into());
    }
    keep_prepared(&old, place);
    // What can't be removed now is found by the storage page's clean-up
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

fn keep_prepared(old: &Path, new: &Path) {
    let folder = |build: &Path| {
        let program = find_program(build, "horizon-prepare").ok()?;
        Some(program.parent()?.to_owned())
    };
    let (Some(old), Some(new)) = (folder(old), folder(new)) else {
        return;
    };
    let lock = |dir: &Path| std::fs::read(dir.join("research-lock.json")).ok();
    let (from, to) = (old.join(".local"), new.join(".local"));
    if lock(&old).is_some()
        && lock(&old) == lock(&new)
        && !to.exists()
        && let Err(err) = std::fs::rename(from, to)
    {
        tracing::warn!(%err, "the prepared files are made again");
    }
}

fn leftover(exe: &Path) -> PathBuf {
    exe.with_extension("old")
}

/// Windows lets a running program be renamed but not replaced
fn swap_launcher(new: &Path, exe: &Path) -> EngineResult<()> {
    let old = leftover(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old)?;
    if let Err(err) = std::fs::rename(new, exe) {
        std::fs::rename(&old, exe)?;
        return Err(err.into());
    }
    Ok(())
}

/// Removes the launcher that an update replaced
pub fn tidy() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(leftover(&exe));
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};

    use sha2::Digest as _;
    use vision_net::NetConfig;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vision-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn asset(name: &str, digest: Option<&str>) -> Asset {
        Asset {
            name: name.to_owned(),
            size: 1,
            digest: digest.map(|hex| format!("sha256:{hex}")),
            browser_download_url: String::new(),
        }
    }

    fn engine_at(build: &Path, what: &str, lock: &str) {
        let dir = build.join("engine");
        std::fs::create_dir_all(&dir).unwrap();
        let exe = std::env::consts::EXE_SUFFIX;
        std::fs::write(dir.join(format!("horizon-client{exe}")), what).unwrap();
        std::fs::write(dir.join(format!("horizon-prepare{exe}")), what).unwrap();
        std::fs::write(dir.join("research-lock.json"), lock).unwrap();
    }

    fn hex(bytes: &[u8]) -> String {
        sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Answers each path with its bytes, 404 for the rest
    fn serve(files: Vec<(String, Vec<u8>)>, listener: std::net::TcpListener) {
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut asked = [0; 4096];
                let read = stream.read(&mut asked).unwrap_or(0);
                let asked = String::from_utf8_lossy(&asked[..read]).into_owned();
                let path = asked.split(' ').nth(1).unwrap_or_default().to_owned();
                let head = |code: &str, size: usize| {
                    format!("HTTP/1.1 {code}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n")
                };
                let found = files.iter().find(|(name, _)| *name == path);
                let (code, body) = found.map_or(("404 Not Found", &[][..]), |f| ("200 OK", &f.1));
                let _ = stream.write_all(head(code, body.len()).as_bytes());
                if !asked.starts_with("HEAD") {
                    let _ = stream.write_all(body);
                }
            }
        });
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(!newer("0.2.0", "0.2.0") && !newer("0.1.9", "0.2.0"));
        assert!(newer("0.1.0", "") && !newer("nightly", "0.1.0") && !newer("1.2", "0.1.0"));
    }

    #[test]
    fn only_what_changed_is_news() {
        let builds = scratch("news");
        let sums = [&"a".repeat(64), &"b".repeat(64)];
        let release = Release {
            tag_name: "v0.2.0".to_owned(),
            assets: vec![asset(LAUNCHER, Some(sums[0])), asset(ENGINE, Some(sums[1]))],
        };
        let build = builds.join(VISION_BUILD);
        engine_at(&build, "old", "");
        let write = |version: &str, sha256: &str| {
            let (version, sha256) = (version.to_owned(), sha256.to_owned());
            write_json(&build.join(RECORD), &Record { version, sha256 }).unwrap();
        };
        write("0.1.0", "");
        let update = news(&release, &builds, "0.1.0").unwrap();
        assert!(update.needs_restart());
        assert_eq!(update.engine.is_some(), engine_runs_here());
        write("0.1.0", sums[1]);
        assert!(news(&release, &builds, "0.1.0").unwrap().engine.is_none(), "the same file");
        assert!(news(&release, &builds, "0.2.0").is_none());
        std::fs::remove_dir_all(&build).unwrap();
        let first = news(&release, &builds, "0.2.0");
        assert_eq!(first.is_some(), engine_runs_here(), "without an engine it is always news");
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_release_is_downloaded_checked_and_put_in_place() {
        let dir = scratch("whole");
        let builds = dir.join("builds");
        let build = builds.join(VISION_BUILD);
        engine_at(&build, "old", "26");
        std::fs::create_dir_all(build.join("engine/.local")).unwrap();
        std::fs::write(build.join("engine/.local/made"), "kept").unwrap();
        let exe = dir.join("vision.exe");
        std::fs::write(&exe, "old").unwrap();

        engine_at(&dir.join("new"), "new", "26");
        let zip = dir.join("engine.zip");
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/tar.exe");
        let made = std::process::Command::new(tar)
            .args(["-a", "-cf"])
            .arg(&zip)
            .arg("-C")
            .arg(dir.join("new"))
            .arg("engine")
            .status()
            .unwrap();
        assert!(made.success());
        let zip = std::fs::read(zip).unwrap();

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let listed = |name: &str, path: &str, bytes: &[u8], digest: String| {
            serde_json::json!({"name": name, "size": bytes.len(), "digest": digest,
                "browser_download_url": format!("{base}{path}")})
        };
        let release = |launcher: String| {
            serde_json::json!({"tag_name": "v9.0.0", "assets": [
                listed(LAUNCHER, "/exe", b"new", launcher),
                listed(ENGINE, "/zip", &zip, format!("sha256:{}", hex(&zip)))]})
            .to_string()
            .into_bytes()
        };
        serve(
            vec![
                ("/good".to_owned(), release(format!("sha256:{}", hex(b"new")))),
                ("/bad".to_owned(), release(format!("sha256:{}", hex(b"other")))),
                ("/exe".to_owned(), b"new".to_vec()),
                ("/zip".to_owned(), zip.clone()),
            ],
            listener,
        );

        let net = RequestClient::new(NetConfig::default()).unwrap();
        let (events, _receiver) = EventBus::channel();
        let progress = GroupedProgressSession::start(&events, "test");
        let none = check(&net, &format!("{base}/none"), &builds, "0.1.0").await.unwrap();
        assert!(none.is_none(), "no release yet is not a failure");

        let bad = check(&net, &format!("{base}/bad"), &builds, "0.1.0").await.unwrap().unwrap();
        let tried = install(&net, &events, &progress, &bad, &builds, Some(&exe)).await;
        assert!(tried.is_err(), "a launcher with another checksum is refused");
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "old");

        let good = check(&net, &format!("{base}/good"), &builds, "0.1.0").await.unwrap().unwrap();
        install(&net, &events, &progress, &good, &builds, Some(&exe)).await.unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(leftover(&exe)).unwrap(), "old");
        if engine_runs_here() {
            let client = find_program(&build, "horizon-client").unwrap();
            assert_eq!(std::fs::read_to_string(client).unwrap(), "new");
            let kept = std::fs::read_to_string(build.join("engine/.local/made")).unwrap();
            assert_eq!(kept, "kept", "what was made from the game's files moves along");
            assert_eq!(engine_version(&builds).as_deref(), Some("9.0.0"));
        }
        let again = check(&net, &format!("{base}/good"), &builds, "9.0.0").await.unwrap();
        assert!(again.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
