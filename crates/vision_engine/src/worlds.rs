//! The saved worlds and screenshots of the game, read from its folder
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::{EngineResult, instance_dir};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
    Hardcore,
}

impl GameMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Survival => "Survival",
            Self::Creative => "Creative",
            Self::Adventure => "Adventure",
            Self::Spectator => "Spectator",
            Self::Hardcore => "Hardcore",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct World {
    /// The folder's name, which is what the game opens it by
    pub folder: String,
    pub name: String,
    pub mode: GameMode,
    /// The Minecraft version that saved it
    pub version: String,
    /// Milliseconds since 1970, 0 if it was never played
    pub last_played: i64,
    pub path: PathBuf,
}

/// The saved worlds, last played first. One that can't be read is left out
pub fn worlds() -> EngineResult<Vec<World>> {
    Ok(worlds_in(&instance_dir()?.join("saves")))
}

fn worlds_in(saves: &Path) -> Vec<World> {
    let Ok(entries) = std::fs::read_dir(saves) else {
        return Vec::new();
    };
    let mut worlds: Vec<World> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let bytes = std::fs::read(path.join("level.dat")).ok()?;
            let folder = entry.file_name().into_string().ok()?;
            let world = read_level(&bytes, folder, path);
            if world.is_none() {
                tracing::warn!(folder = ?entry.file_name(), "could not read a world's level.dat");
            }
            world
        })
        .collect();
    worlds.sort_by_key(|world| std::cmp::Reverse(world.last_played));
    worlds
}

/// The newest screenshots first
pub fn screenshots(most: usize) -> EngineResult<Vec<PathBuf>> {
    let Ok(entries) = std::fs::read_dir(instance_dir()?.join("screenshots")) else {
        return Ok(Vec::new());
    };
    let mut shots: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        })
        .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
        .collect();
    shots.sort_by(|a, b| b.cmp(a));
    Ok(shots.into_iter().take(most).map(|(_, path)| path).collect())
}

/// How much a decompressed level.dat may hold: far over any real one
const MOST_LEVEL_BYTES: u64 = 64 << 20;

fn read_level(bytes: &[u8], folder: String, path: PathBuf) -> Option<World> {
    let mut data = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .take(MOST_LEVEL_BYTES)
        .read_to_end(&mut data)
        .ok()?;
    let mut level = Level::default();
    let mut nbt = Nbt { data: &data, at: 0 };
    if nbt.byte()? != COMPOUND {
        return None;
    }
    nbt.string()?;
    nbt.compound("", 0, &mut |path, value| level.take(path, value))?;
    Some(World {
        name: level
            .name
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| folder.clone()),
        folder,
        mode: match (level.hardcore, level.mode) {
            (true, _) => GameMode::Hardcore,
            (_, 1) => GameMode::Creative,
            (_, 2) => GameMode::Adventure,
            (_, 3) => GameMode::Spectator,
            _ => GameMode::Survival,
        },
        version: level.version.unwrap_or_default(),
        last_played: level.last_played,
        path,
    })
}

#[derive(Default)]
struct Level {
    name: Option<String>,
    version: Option<String>,
    mode: i64,
    hardcore: bool,
    last_played: i64,
}

impl Level {
    fn take(&mut self, path: &str, value: Value) {
        match (path, value) {
            ("/Data/LevelName", Value::Text(text)) => self.name = Some(text),
            ("/Data/Version/Name", Value::Text(text)) => self.version = Some(text),
            ("/Data/GameType", Value::Number(mode)) => self.mode = mode,
            ("/Data/LastPlayed", Value::Number(at)) => self.last_played = at,
            // Where it is since 26.x, and where it was before
            ("/Data/difficulty_settings/hardcore" | "/Data/hardcore", Value::Number(on)) => {
                self.hardcore |= on != 0;
            }
            _ => {}
        }
    }
}

enum Value {
    Number(i64),
    Text(String),
}

const LIST: u8 = 9;
const COMPOUND: u8 = 10;
/// Minecraft's own limit of nesting
const DEEPEST: usize = 512;

/// Minecraft's binary tag format, as far as finding single values in it needs
struct Nbt<'a> {
    data: &'a [u8],
    at: usize,
}

impl Nbt<'_> {
    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let bytes = self.data.get(self.at..self.at.checked_add(count)?)?;
        self.at += count;
        Some(bytes)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    /// A big-endian whole number of `size` bytes
    fn number(&mut self, size: usize) -> Option<i64> {
        let bytes = self.take(size)?;
        let first = i64::from(bytes[0] as i8);
        Some(
            bytes[1..]
                .iter()
                .fold(first, |sum, &byte| sum << 8 | i64::from(byte)),
        )
    }

    fn length(&mut self) -> Option<usize> {
        usize::try_from(self.number(4)?).ok()
    }

    fn string(&mut self) -> Option<String> {
        let length = self.number(2)? as u16;
        Some(String::from_utf8_lossy(self.take(length.into())?).into_owned())
    }

    fn compound(
        &mut self,
        path: &str,
        depth: usize,
        found: &mut dyn FnMut(&str, Value),
    ) -> Option<()> {
        loop {
            let tag = self.byte()?;
            if tag == 0 {
                return Some(());
            }
            let path = format!("{path}/{}", self.string()?);
            self.value(tag, &path, depth + 1, found)?;
        }
    }

    fn value(
        &mut self,
        tag: u8,
        path: &str,
        depth: usize,
        found: &mut dyn FnMut(&str, Value),
    ) -> Option<()> {
        if depth > DEEPEST {
            return None;
        }
        match tag {
            1..=4 => {
                let number = self.number(1 << (tag - 1))?;
                found(path, Value::Number(number));
            }
            5 | 6 => {
                self.take(if tag == 5 { 4 } else { 8 })?;
            }
            7 | 11 | 12 => {
                let size = match tag {
                    7 => 1,
                    11 => 4,
                    _ => 8,
                };
                let bytes = self.length()?.checked_mul(size)?;
                self.take(bytes)?;
            }
            8 => {
                let text = self.string()?;
                found(path, Value::Text(text));
            }
            LIST => {
                let tag = self.byte()?;
                let count = self.length()?;
                // A list of nothing may have any length, and reads no bytes
                if tag != 0 {
                    for _ in 0..count {
                        self.value(tag, "[]", depth + 1, found)?;
                    }
                }
            }
            COMPOUND => self.compound(path, depth, found)?,
            _ => return None,
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn named(tag: u8, name: &str, value: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        out.extend((name.len() as u16).to_be_bytes());
        out.extend(name.as_bytes());
        out.extend(value);
        out
    }

    fn text(value: &str) -> Vec<u8> {
        let mut out = (value.len() as u16).to_be_bytes().to_vec();
        out.extend(value.as_bytes());
        out
    }

    fn zipped(data: &[u8]) -> Vec<u8> {
        let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        out.write_all(data).unwrap();
        out.finish().unwrap()
    }

    fn level(hardcore: u8) -> Vec<u8> {
        let version = [named(8, "Name", &text("26.4.1")), vec![0]].concat();
        let settings = [named(1, "hardcore", &[hardcore]), vec![0]].concat();
        // A list of compounds before the values that count, one of them with a misleading name
        let list = [
            vec![10],
            1i32.to_be_bytes().to_vec(),
            named(8, "LevelName", &text("no")),
            vec![0],
        ];
        let data = [
            named(9, "things", &list.concat()),
            named(11, "ints", &[0, 0, 0, 1, 9, 9, 9, 9]),
            named(8, "LevelName", &text("My World")),
            named(3, "GameType", &1i32.to_be_bytes()),
            named(4, "LastPlayed", &1_798_457_948_807i64.to_be_bytes()),
            named(10, "Version", &version),
            named(10, "difficulty_settings", &settings),
            vec![0],
        ];
        zipped(&[named(10, "", &named(10, "Data", &data.concat())), vec![0]].concat())
    }

    #[test]
    fn a_level_file_says_what_its_world_is() {
        let read = |bytes: &[u8]| read_level(bytes, "folder".to_owned(), PathBuf::new());
        let world = read(&level(0)).unwrap();
        assert_eq!(world.name, "My World");
        assert_eq!(world.version, "26.4.1");
        assert_eq!(world.mode, GameMode::Creative);
        assert_eq!(world.last_played, 1_798_457_948_807);
        assert_eq!(read(&level(1)).unwrap().mode, GameMode::Hardcore);
        assert_eq!(read(b"not a level"), None);
        assert_eq!(read(&zipped(&[10, 0, 0, 10, 0, 1])), None, "cut short");
    }

    #[test]
    fn worlds_are_listed_last_played_first_and_broken_ones_left_out() {
        let saves = std::env::temp_dir().join(format!("vision-worlds-{}", std::process::id()));
        for (folder, bytes) in [("good", level(0)), ("broken", vec![1, 2, 3])] {
            std::fs::create_dir_all(saves.join(folder)).unwrap();
            std::fs::write(saves.join(folder).join("level.dat"), bytes).unwrap();
        }
        let folders: Vec<_> = worlds_in(&saves)
            .into_iter()
            .map(|world| world.folder)
            .collect();
        assert_eq!(folders, ["good"]);
        assert!(worlds_in(&saves.join("missing")).is_empty());
        std::fs::remove_dir_all(&saves).unwrap();
    }
}
