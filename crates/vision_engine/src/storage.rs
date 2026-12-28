//! How much disk space Vision uses, and what can be freed
use std::path::{Path, PathBuf};

use vision_common::paths;

use crate::{EngineResult, horizon, instance_dir};

#[derive(Debug, Clone, Default)]
pub struct Usage {
    /// Label and bytes, largest first
    pub parts: Vec<(&'static str, u64)>,
    /// Old Horizon builds: safe to delete
    pub reclaimable: u64,
}

pub async fn measure() -> EngineResult<Usage> {
    let data = paths::data_dir()?;
    let folders: Vec<(&'static str, PathBuf)> = vec![
        ("Worlds and game data", instance_dir()?),
        ("Horizon engine", data.join("metadata").join("horizon")),
        ("Game assets", paths::assets_dir()?),
        ("Game libraries", paths::libraries_dir()?),
        ("Minecraft versions", paths::versions_dir()?),
        ("Java runtimes", paths::java_dir()?),
    ];
    tokio::task::spawn_blocking(move || {
        let mut parts: Vec<_> = folders
            .into_iter()
            .map(|(label, dir)| (label, size_of(&dir)))
            .filter(|(_, bytes)| *bytes > 0)
            .collect();
        parts.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        Usage {
            parts,
            reclaimable: horizon::old_builds().iter().map(|dir| size_of(dir)).sum(),
        }
    })
    .await
    .map_err(|err| std::io::Error::other(err).into())
}

/// Deletes Horizon builds that are no longer used
pub async fn clean_up() -> EngineResult<()> {
    for dir in horizon::old_builds() {
        tokio::fs::remove_dir_all(dir).await?;
    }
    Ok(())
}

/// Bytes under `dir`, not following links
fn size_of(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => size_of(&entry.path()),
            Ok(meta) if meta.is_file() => meta.len(),
            _ => 0,
        })
        .sum()
}

#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::format_bytes;

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(format_bytes(12), "12 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
    }
}
