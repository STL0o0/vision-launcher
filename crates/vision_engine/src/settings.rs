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
            Self::KeepVisible => "Keep Launcher open",
            Self::Minimize => "Minimize Launcher",
            Self::Close => "Close Launcher",
        })
    }
}

/// What the launcher opens with
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartPage {
    #[default]
    Home,
    Worlds,
    Versions,
}

impl StartPage {
    pub const ALL: [Self; 3] = [Self::Home, Self::Worlds, Self::Versions];
}

impl std::fmt::Display for StartPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Home => "Home",
            Self::Worlds => "All worlds",
            Self::Versions => "Versions",
        })
    }
}

/// Where the launcher's window was
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The build of Horizon to play, by its tag; empty is Vision
    pub version: String,
    /// The Minecraft version it plays
    pub version_minecraft: String,
    pub start_maximized: bool,
    /// Looks for a newer Vision when the launcher opens, and installs it
    pub auto_update: bool,
    /// Pages glide in and buttons move
    pub animations: bool,
    pub while_playing: WhilePlaying,
    /// More than one game at a time
    pub many_games: bool,
    pub start_page: StartPage,
    pub remember_window: bool,
    pub place: Option<Place>,
    /// The size of everything in the launcher, in percent
    pub scale: u32,
    /// Quick Setup was finished or skipped
    pub set_up: bool,
    /// Shows how many launchers are open
    pub show_count: bool,
    /// Lets this one be counted
    pub be_counted: bool,
    /// Sends a report when something crashes
    pub crash_reports: bool,
    pub fullscreen: bool,
    pub width: u32,
    pub height: u32,
    /// `KEY=value` pairs separated by spaces
    pub environment: String,
    pub pre_launch: String,
    pub wrapper: String,
    pub post_exit: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: String::new(),
            version_minecraft: String::new(),
            start_maximized: false,
            auto_update: true,
            animations: true,
            while_playing: WhilePlaying::default(),
            many_games: false,
            start_page: StartPage::default(),
            remember_window: true,
            place: None,
            scale: 100,
            set_up: false,
            show_count: true,
            be_counted: false,
            crash_reports: false,
            fullscreen: false,
            width: 1280,
            height: 720,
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
        let read = serde_json::from_slice::<serde_json::Value>(&bytes).and_then(|mut saved| {
            // Somebody who used Vision before there was a Quick Setup doesn't need one
            if let Some(saved) = saved.as_object_mut() {
                saved.entry("set_up").or_insert(true.into());
            }
            serde_json::from_value(saved)
        });
        read.unwrap_or_else(|err| {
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
            // A file from before Quick Setup: nobody who knows Vision is asked again
            set_up: true,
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
