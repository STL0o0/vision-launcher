//! What the launcher can change of the running Client's own settings while the game is closed. They
//! are the same files the game's menus write, so both always show the same.
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::{java_store::write_json, launch::vision_dir};

/// How the game looks, and whose menus it has
#[derive(Debug, Clone, PartialEq)]
pub struct Tweaks {
    /// How far the raised shield is lowered, from 0 to 0.5
    pub shield: f32,
    /// How far the flames are lowered, from 0 to 0.5
    pub fire: f32,
    pub full_bright: bool,
    pub wavy_capes: bool,
    pub skin_layers: bool,
    pub ambient: bool,
    pub motion_blur: bool,
    pub block_borders: bool,
    /// `lobby`, `classic` or `minecraft`
    pub main_menu: String,
    /// `full`, `spotlight`, `compact`, `classic` or `minecraft`
    pub pause_menu: String,
    pub planets: bool,
}

pub const MINECRAFT: &str = "minecraft";

impl Default for Tweaks {
    fn default() -> Self {
        Self {
            shield: 0.0,
            fire: 0.0,
            full_bright: false,
            wavy_capes: false,
            skin_layers: false,
            ambient: true,
            motion_blur: false,
            block_borders: false,
            main_menu: "lobby".to_owned(),
            pause_menu: "full".to_owned(),
            planets: true,
        }
    }
}

type Saved = Map<String, Value>;

fn file(game: &Path, module: &str) -> PathBuf {
    game.join("vision").join("config").join(format!("{module}.json"))
}

fn read(game: &Path, module: &str) -> Saved {
    let bytes = std::fs::read(file(game, module)).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Changes only the keys of `new`; everything else the game saved stays
fn write(game: &Path, module: &str, new: &[(&str, Value)]) -> std::io::Result<()> {
    let path = file(game, module);
    let mut saved: Saved = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Saved::new(),
        Err(err) => return Err(err),
    };
    for (key, value) in new {
        saved.insert((*key).to_owned(), value.clone());
    }
    write_json(&path, &saved)
}

/// A line of Minecraft's own options
fn option(game: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(game.join("options.txt")).ok()?;
    text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(':').map(str::to_owned))
}

fn set_option(game: &Path, key: &str, value: &str) -> std::io::Result<()> {
    let path = game.join("options.txt");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(err),
    };
    let ours = |line: &&str| line.strip_prefix(key).is_some_and(|rest| rest.starts_with(':'));
    let mut lines: Vec<&str> = text.lines().filter(|line| !ours(line)).collect();
    let line = format!("{key}:{value}");
    lines.push(&line);
    std::fs::create_dir_all(game)?;
    std::fs::write(path, lines.join("\n") + "\n")
}

impl Tweaks {
    /// As the game saved them, or as it starts
    #[must_use]
    pub fn load() -> Self {
        vision_dir().map_or_else(|_| Self::default(), |game| Self::load_from(&game))
    }

    fn load_from(game: &Path) -> Self {
        let base = Self::default();
        let on = |module: &str| read(game, module).get("enabled").and_then(Value::as_bool) == Some(true);
        let overlays = read(game, "overlays");
        let lowered = |key: &str| {
            let on = overlays.get("enabled").and_then(Value::as_bool) == Some(true);
            let value = overlays.get(key).and_then(Value::as_f64).filter(|_| on);
            value.map_or(0.0, |value| (value as f32).clamp(0.0, 0.5))
        };
        let menus = read(game, "vision");
        let word = |key: &str, base: String| menus.get(key).and_then(Value::as_str).map_or(base, str::to_owned);
        Self {
            shield: lowered("shield"),
            fire: lowered("fire"),
            full_bright: on("full_bright"),
            wavy_capes: on("capes"),
            skin_layers: on("skin_layers"),
            ambient: option(game, "ao").is_none_or(|ao| ao.trim_matches('"') != "false"),
            motion_blur: on("motion_blur"),
            block_borders: on("block_overlay"),
            main_menu: word("main", base.main_menu),
            pause_menu: word("pause_style", base.pause_menu),
            planets: menus.get("planets").and_then(Value::as_bool).unwrap_or(base.planets),
        }
    }

    /// Writes what is different from `before`, and nothing else. The game must be closed
    pub fn save(&self, before: &Self) -> std::io::Result<()> {
        let game = vision_dir().map_err(std::io::Error::other)?;
        self.save_to(&game, before)
    }

    fn save_to(&self, game: &Path, before: &Self) -> std::io::Result<()> {
        if (self.shield, self.fire) != (before.shield, before.fire) {
            // The mod stays on: the player may use its other parts
            let mut new = vec![("shield", json!(self.shield)), ("fire", json!(self.fire))];
            if self.shield > 0.0 || self.fire > 0.0 {
                new.push(("enabled", json!(true)));
            }
            write(game, "overlays", &new)?;
        }
        for (module, now, then) in [
            ("full_bright", self.full_bright, before.full_bright),
            ("capes", self.wavy_capes, before.wavy_capes),
            ("skin_layers", self.skin_layers, before.skin_layers),
            ("motion_blur", self.motion_blur, before.motion_blur),
        ] {
            if now != then {
                write(game, module, &[("enabled", json!(now))])?;
            }
        }
        if self.block_borders != before.block_borders {
            let mut new = vec![("enabled", json!(self.block_borders))];
            // It starts with Minecraft's own thin line, which shows no difference
            if self.block_borders && !read(game, "block_overlay").contains_key("mode") {
                new.push(("mode", json!("full")));
            }
            write(game, "block_overlay", &new)?;
        }
        if self.ambient != before.ambient {
            set_option(game, "ao", if self.ambient { "true" } else { "false" })?;
        }
        let mut menus = Vec::new();
        if self.main_menu != before.main_menu {
            menus.push(("main", json!(self.main_menu)));
        }
        if self.pause_menu != before.pause_menu {
            menus.push(("pause_style", json!(self.pause_menu)));
        }
        if self.planets != before.planets {
            menus.push(("planets", json!(self.planets)));
        }
        if !menus.is_empty() {
            write(game, "vision", &menus)?;
        }
        Ok(())
    }

    /// Every menu that has both kinds, as Minecraft's or as Vision's. A style of Vision's that was
    /// picked stays
    pub fn all_menus(&mut self, vision: bool) {
        self.set_main(vision);
        self.set_pause(vision);
        self.planets = vision;
    }

    pub fn set_main(&mut self, vision: bool) {
        one(&mut self.main_menu, vision, "lobby");
    }

    pub fn set_pause(&mut self, vision: bool) {
        one(&mut self.pause_menu, vision, "full");
    }
}

fn one(style: &mut String, vision: bool, usual: &str) {
    if !vision {
        *style = MINECRAFT.to_owned();
    } else if style == MINECRAFT {
        *style = usual.to_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_written() {
        let game = std::env::temp_dir().join(format!("vision-tweaks-{}", std::process::id()));
        let config = game.join("vision/config");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("vision.json"), r#"{"font":"Geist","pause_style":"compact"}"#).unwrap();
        std::fs::write(game.join("options.txt"), "fov:0.5\nao:true\naoMore:1\n").unwrap();
        let before = Tweaks::load_from(&game);
        assert_eq!(before, Tweaks { pause_menu: "compact".to_owned(), ..Tweaks::default() });

        let mut now = Tweaks { fire: 0.3, full_bright: true, ambient: false, ..before.clone() };
        now.set_main(false);
        now.set_pause(true);
        now.save_to(&game, &before).unwrap();
        assert_eq!(Tweaks::load_from(&game), now);
        assert_eq!(now.pause_menu, "compact", "Vision's style stays");
        let menus = std::fs::read_to_string(config.join("vision.json")).unwrap();
        assert!(menus.contains("Geist") && !menus.contains("planets"));
        assert!(!config.join("capes.json").exists());
        let options = std::fs::read_to_string(game.join("options.txt")).unwrap();
        assert_eq!(options, "fov:0.5\naoMore:1\nao:false\n");

        // Turned off again, the shield and the flames are where Minecraft has them
        let back = Tweaks { fire: 0.0, ..now.clone() };
        back.save_to(&game, &now).unwrap();
        assert_eq!(Tweaks::load_from(&game), back);
        // A damaged file is not written over
        std::fs::write(config.join("capes.json"), "{").unwrap();
        assert!(Tweaks { wavy_capes: true, ..back.clone() }.save_to(&game, &back).is_err());
        std::fs::remove_dir_all(&game).unwrap();
    }

    #[test]
    fn all_menus_at_once() {
        let mut tweaks = Tweaks::default();
        tweaks.all_menus(false);
        assert_eq!((tweaks.main_menu.as_str(), tweaks.pause_menu.as_str(), tweaks.planets), (MINECRAFT, MINECRAFT, false));
        tweaks.all_menus(true);
        assert_eq!(tweaks, Tweaks::default());
    }
}
