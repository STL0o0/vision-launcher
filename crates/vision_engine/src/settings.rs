//! What the player can change. Every field here does something: a setting arrives together with
//! the feature it controls.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vision_common::paths;

use crate::java_store::write_json;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhilePlaying {
    #[default]
    KeepVisible,
    Minimize,
    Close,
}

impl WhilePlaying {
    pub const ALL: [Self; 3] = [Self::KeepVisible, Self::Minimize, Self::Close];
}

impl std::fmt::Display for WhilePlaying {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::KeepVisible => "Keep visible",
            Self::Minimize => "Minimize while playing",
            Self::Close => "Close completely",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub start_maximized: bool,
    /// Looks for a newer Vision when the launcher opens, and installs it
    pub auto_update: bool,
    /// Pages glide in and buttons move
    pub animations: bool,
    pub while_playing: WhilePlaying,
    pub mode: Mode,
    /// `#RRGGBB`
    pub accent: String,
    pub fullscreen: bool,
    pub width: u32,
    pub height: u32,
    /// Vision's sprint toggle and so on
    pub vision_mods: bool,
    /// `KEY=value` pairs separated by spaces
    pub environment: String,
    pub pre_launch: String,
    pub wrapper: String,
    pub post_exit: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_maximized: false,
            auto_update: true,
            animations: true,
            while_playing: WhilePlaying::default(),
            mode: Mode::default(),
            accent: "#2B4BFF".to_owned(),
            fullscreen: false,
            width: 1280,
            height: 720,
            vision_mods: true,
            environment: String::new(),
            pre_launch: String::new(),
            wrapper: String::new(),
            post_exit: String::new(),
        }
    }
}

impl Settings {
    /// The saved settings, or the defaults. A damaged file is set aside, not overwritten
    #[must_use]
    pub fn load() -> Self {
        paths::settings_file().map_or_else(|_| Self::default(), |path| Self::load_from(&path))
    }

    fn load_from(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_else(|err| {
            let aside = path.with_extension("json.corrupt");
            tracing::warn!(%err, aside = %aside.display(), "settings are damaged; using defaults");
            let _ = std::fs::rename(path, aside);
            Self::default()
        })
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path: PathBuf = paths::settings_file().map_err(std::io::Error::other)?;
        write_json(&path, self)
    }

    /// The `KEY=value` pairs of [`Self::environment`]
    pub fn environment_pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.environment
            .split_whitespace()
            .filter_map(|pair| pair.split_once('='))
            .filter(|(key, _)| !key.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vision-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("settings.json")
    }

    #[test]
    fn saved_settings_come_back() {
        let path = scratch("roundtrip");
        let settings = Settings {
            width: 1920,
            while_playing: WhilePlaying::Close,
            ..Settings::default()
        };
        write_json(&path, &settings).unwrap();
        assert_eq!(Settings::load_from(&path), settings);
    }

    #[test]
    fn missing_fields_take_their_default() {
        let path = scratch("partial");
        std::fs::write(&path, r#"{"fullscreen": true, "from_the_future": 1}"#).unwrap();
        let expected = Settings {
            fullscreen: true,
            ..Settings::default()
        };
        assert_eq!(Settings::load_from(&path), expected);
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let path = scratch("damaged");
        std::fs::write(&path, "{oops").unwrap();
        assert_eq!(Settings::load_from(&path), Settings::default());
        assert_eq!(
            std::fs::read_to_string(path.with_extension("json.corrupt")).unwrap(),
            "{oops"
        );
    }

    #[test]
    fn only_key_value_pairs_reach_the_game() {
        let settings = Settings {
            environment: "A=1  B=x=y nope =z".to_owned(),
            ..Settings::default()
        };
        let pairs: Vec<_> = settings.environment_pairs().collect();
        assert_eq!(pairs, [("A", "1"), ("B", "x=y")]);
    }
}
