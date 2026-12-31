//! The versions there are to play: Vision, and every build of Horizon that still has its files.
//!
//! Horizon publishes one signed list of them. It counts only when one of the release keys that
//! Vision knows signed it, and a download only when it has the SHA-256 that the list gives it.
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;

use crate::horizon::{ARCHIVE, builds_dir, get_bytes, horizon, horizon_dir, signed_by_horizon};
use crate::{EngineResult, Launcher};

const LIST: &str = "https://dl.playhorizon.dev/dist/releases.json";
/// Where the files are if the list should not say
const BASE: &str = "https://dl.playhorizon.dev/{tag}/{file}";
/// A list is a few dozen kilobytes
const MOST: usize = 4 << 20;

/// A build of Horizon
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// Its id, which is also its folder's name: `nightly-2026-12-30-66610a2`
    pub tag: String,
    /// The Minecraft version it plays, if Horizon says so
    pub minecraft: String,
    pub size: u64,
    pub installed: bool,
    pub(crate) url: String,
    pub(crate) sha256: String,
}

impl Version {
    /// A build that is there already, or that no one can download
    #[must_use]
    pub fn named(tag: &str, minecraft: &str, installed: bool) -> Self {
        Self {
            tag: tag.to_owned(),
            minecraft: minecraft.to_owned(),
            size: 0,
            installed,
            url: String::new(),
            sha256: String::new(),
        }
    }

    /// `30 December 2026`, or the tag where it has no date
    #[must_use]
    pub fn date(&self) -> String {
        date(&self.tag).unwrap_or_else(|| self.tag.clone())
    }
}

/// What a version is called: `30 December 2026` for a nightly's tag
#[must_use]
pub fn date(tag: &str) -> Option<String> {
    let date = tag.strip_prefix("nightly-")?.get(..10)?;
    let date = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    Some(date.format("%-d %B %Y").to_string())
}

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signatures: Vec<String>,
}

#[derive(Deserialize)]
struct List {
    role: String,
    #[serde(default)]
    bases: Vec<String>,
    tags: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    tag: String,
    #[serde(default)]
    minecraft: Option<String>,
    #[serde(default)]
    files: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    name: String,
    sha256: String,
    size: u64,
}

/// A tag becomes a folder's name and a part of an address
fn harmless(tag: &str) -> bool {
    tag.starts_with(|c: char| c.is_ascii_alphanumeric())
        && tag.len() < 100
        && tag.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// The builds in a signed list that have `archive`, the newest first
fn read(bytes: &[u8], archive: &str) -> EngineResult<Vec<Version>> {
    if bytes.len() > MOST {
        return Err(horizon("Horizon's list of versions is far too big".to_owned()));
    }
    let envelope: Envelope = serde_json::from_slice(bytes)?;
    let payload = STANDARD
        .decode(&envelope.payload)
        .map_err(|err| horizon(format!("Horizon's list of versions is damaged: {err}")))?;
    let mut message = b"horizon dist v2 releases\n".to_vec();
    message.extend_from_slice(&payload);
    if !signed_by_horizon(&message, envelope.signatures.iter().map(String::as_str)) {
        return Err(horizon(
            "Horizon's list of versions is not signed by Horizon, so it was not used".to_owned(),
        ));
    }
    let list: List = serde_json::from_slice(&payload)?;
    if list.role != "releases" {
        return Err(horizon("this is not Horizon's list of versions".to_owned()));
    }
    let base = list
        .bases
        .iter()
        .find(|base| base.starts_with("https://"))
        .map_or(BASE, String::as_str);
    let mut versions: Vec<Version> = list
        .tags
        .into_iter()
        .filter(|tag| tag.tag.starts_with("nightly-") || tag.tag.starts_with('v'))
        .filter(|tag| harmless(&tag.tag))
        .filter_map(|tag| {
            let file = tag.files.into_iter().find(|file| file.name == archive)?;
            Some(Version {
                url: base.replace("{tag}", &tag.tag).replace("{file}", archive),
                sha256: file.sha256.to_ascii_lowercase(),
                size: file.size,
                minecraft: tag.minecraft.unwrap_or_default(),
                installed: false,
                tag: tag.tag,
            })
        })
        .collect();
    // Nightlies are named by their day; the list has those of one day in order
    versions.sort_by(|a, b| {
        let day = |version: &Version| version.tag.get(..18).map(str::to_owned);
        day(b).cmp(&day(a))
    });
    Ok(versions)
}

fn kept() -> EngineResult<PathBuf> {
    Ok(horizon_dir()?.join("versions.json"))
}

/// What the last list said, for a start without the internet
#[must_use]
pub fn known() -> Vec<Version> {
    let Some(archive) = ARCHIVE else {
        return Vec::new();
    };
    let list = kept()
        .and_then(|path| Ok(std::fs::read(path)?))
        .and_then(|bytes| read(&bytes, archive));
    list.map(marked).unwrap_or_default()
}

fn marked(mut versions: Vec<Version>) -> Vec<Version> {
    if let Ok(builds) = builds_dir() {
        for version in &mut versions {
            version.installed = builds.join(&version.tag).is_dir();
        }
    }
    versions
}

impl Launcher {
    /// Every build of Horizon for this computer, the newest first
    pub async fn versions(&self) -> EngineResult<Vec<Version>> {
        let archive = ARCHIVE.ok_or(crate::EngineError::Unsupported)?;
        let bytes = get_bytes(&self.net, LIST).await?;
        let versions = read(&bytes, archive)?;
        let path = kept()?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, &bytes)?;
        Ok(marked(versions))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nightly_is_called_by_its_day() {
        assert_eq!(
            date("nightly-2026-12-05-66610a2").as_deref(),
            Some("5 December 2026")
        );
        assert_eq!(date("v2026.10.13"), None);
        assert_eq!(date("nightly-soon"), None);
    }

    #[test]
    fn a_list_horizon_did_not_sign_is_refused() {
        let payload = STANDARD.encode(r#"{"role":"releases","tags":[]}"#);
        let list = serde_json::json!({ "payload": payload, "signatures": [STANDARD.encode([7; 64])] });
        assert!(read(list.to_string().as_bytes(), "horizon-windows-x64.zip").is_err());
    }

    #[test]
    fn only_harmless_names_become_folders() {
        assert!(harmless("nightly-2026-12-30-66610a2"));
        for bad in ["", "..", "a/b", "a\\b", "nightly-%2e", ".hidden"] {
            assert!(!harmless(bad), "{bad}");
        }
    }

    /// Asks Horizon for its real list: `cargo test -p vision_engine real_list -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "goes online"]
    async fn the_real_list_reads() {
        let bytes = reqwest::get(LIST).await.unwrap().bytes().await.unwrap();
        for archive in ["horizon-windows-x64.zip", "horizon-linux-x86_64.tar.gz"] {
            let versions = read(&bytes, archive).unwrap();
            assert!(versions.len() > 5);
            for version in versions {
                println!("{} {} {} {}", version.tag, version.minecraft, version.date(), version.size);
            }
        }
    }
}
