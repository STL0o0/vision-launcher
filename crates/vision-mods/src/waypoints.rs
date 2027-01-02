//! Places the player wants to find again, marked in the world: one list for each world or server.
//! Vision's own.
use crate::keys;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use vision_config::{Category, Opt, keybind::Keybind, settings};

settings! {
    pub struct Waypoints in WAYPOINTS = ("waypoints", "Waypoints",
        "Marks places in the world with a name, a colour and how far they are. Their list is at the side of this menu.",
        Category::World, "enabled", icon = "globe") {
        enabled: bool = true => Opt::switch("Show them in the world"),
        key: Keybind = Keybind::key("key.keyboard.n") => Opt::keys("Create waypoint").about("Opens the list with a new one where you stand."),
        distance: bool = true => Opt::switch("Say how far").needs("enabled"),
        range: f32 = 0.0 => Opt::slider("Farthest", 0.0, 10000.0).step(100.0)
            .format(|v| if v == 0.0 { "Any distance".into() } else { format!("{v:.0} blocks") }).needs("enabled"),
    }
}

/// What a new one gets, in turns.
pub const INKS: [u32; 8] = [
    0xFF5B_8CFF, 0xFFFF_6B6B, 0xFF57_D98A, 0xFFFF_C247, 0xFFC0_7BFF, 0xFF45_D5E8, 0xFFFF_8ED0, 0xFFFF_FFFF,
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waypoint {
    pub id: u32,
    pub name: String,
    pub x: i32,
    /// Not everybody knows how high a place is.
    pub y: Option<i32>,
    pub z: i32,
    /// `minecraft:the_nether`.
    pub dimension: String,
    /// 0xAARRGGBB.
    pub colour: u32,
    #[serde(default = "yes")]
    pub shown: bool,
}

fn yes() -> bool {
    true
}

/// Where the player is, and in which world or server.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Here {
    /// Empty when they are in none.
    pub world: String,
    pub dimension: String,
    pub at: [f64; 3],
}

#[derive(Default)]
struct Book {
    folder: PathBuf,
    here: Here,
    all: Vec<Waypoint>,
    down: bool,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

fn lock() -> MutexGuard<'static, Option<Book>> {
    BOOK.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<T>(what: impl FnOnce(&mut Book) -> T) -> T {
    what(lock().get_or_insert_default())
}

/// A file's name for a world or a server: nothing in it can lead out of the folder.
fn file_name(world: &str) -> String {
    let safe: String = world
        .chars()
        .map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' })
        .take(80)
        .collect();
    // Two names that look alike as files are still two.
    let sum = world.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, b| {
        (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{}-{sum:016x}.json", safe.trim_matches('.'))
}

impl Book {
    fn file(&self) -> PathBuf {
        self.folder.join(file_name(&self.here.world))
    }

    fn stand(&mut self, folder: &Path, here: Here) {
        let moved = self.here.world != here.world || self.folder != folder;
        self.here = here;
        if moved {
            folder.clone_into(&mut self.folder);
            self.all = if self.here.world.is_empty() {
                Vec::new()
            } else {
                read(&self.file())
            };
        }
    }

    fn save(&self) {
        if self.here.world.is_empty() {
            return;
        }
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(&self.folder)?;
            let fresh = self.file().with_extension("new");
            std::fs::write(&fresh, serde_json::to_vec_pretty(&self.all)?)?;
            std::fs::rename(fresh, self.file())
        };
        if let Err(error) = write() {
            log::warn!("could not save the waypoints: {error}");
        }
    }

    fn add(&mut self, name: Option<String>, x: i32, y: Option<i32>, z: i32, dimension: String) -> u32 {
        let id = self.all.iter().map(|w| w.id).max().unwrap_or(0) + 1;
        self.all.push(Waypoint {
            id,
            name: name.unwrap_or_else(|| format!("Waypoint {id}")),
            x,
            y,
            z,
            dimension,
            colour: INKS[(id as usize - 1) % INKS.len()],
            shown: true,
        });
        self.save();
        id
    }
}

/// A damaged file is set aside and not written over.
fn read(file: &Path) -> Vec<Waypoint> {
    let Ok(bytes) = std::fs::read(file) else {
        return Vec::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|error| {
        log::warn!("the waypoints in {} are damaged: {error}", file.display());
        _ = std::fs::rename(file, file.with_extension("damaged"));
        Vec::new()
    })
}

/// A frame begins, with the player `here`. Whether the key for a new one was pressed.
pub fn frame(folder: &Path, here: Here) -> bool {
    let down = keys::down(&WAYPOINTS.get().key);
    with(|book| {
        book.stand(folder, here);
        let pressed = crate::looking::pressed(&mut book.down, down);
        pressed && !book.here.world.is_empty()
    })
}

pub fn here() -> Here {
    with(|book| book.here.clone())
}

pub fn all() -> Vec<Waypoint> {
    with(|book| book.all.clone())
}

/// A new one where the player stands.
pub fn add_here() -> u32 {
    with(|book| {
        let [x, y, z] = book.here.at.map(|v| v.floor() as i32);
        let dimension = book.here.dimension.clone();
        book.add(None, x, Some(y), z, dimension)
    })
}

/// A new one somewhere else, like a structure that was found.
pub fn add(name: &str, x: i32, y: Option<i32>, z: i32, dimension: &str) -> u32 {
    with(|book| book.add(Some(name.to_owned()), x, y, z, dimension.to_owned()))
}

pub fn change(id: u32, what: impl FnOnce(&mut Waypoint)) {
    with(|book| {
        if let Some(one) = book.all.iter_mut().find(|w| w.id == id) {
            let before = one.clone();
            what(one);
            if *one != before {
                book.save();
            }
        }
    });
}

pub fn delete(id: u32) {
    with(|book| {
        book.all.retain(|w| w.id != id);
        book.save();
    });
}

/// How far, without the height for one that has none.
pub fn far(one: &Waypoint, [x, y, z]: [f64; 3]) -> f64 {
    let dx = f64::from(one.x) + 0.5 - x;
    let dz = f64::from(one.z) + 0.5 - z;
    let dy = one.y.map_or(0.0, |own| f64::from(own) - y);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Nearer than this a waypoint is not marked.
const CLOSE: f64 = 3.0;

/// What stands at one in the world.
pub struct Mark {
    /// At the player's own height where the waypoint has none.
    pub at: [f64; 3],
    pub name: String,
    pub far: Option<String>,
    pub colour: u32,
}

pub fn marks() -> Vec<Mark> {
    let set = WAYPOINTS.get();
    if !set.enabled {
        return Vec::new();
    }
    with(|book| {
        let here = &book.here;
        let near = |w: &&Waypoint| {
            let away = far(w, here.at);
            // Its name would be all there is to see for somebody who stands on it.
            w.shown && away > CLOSE && w.dimension == here.dimension && (set.range == 0.0 || away <= f64::from(set.range))
        };
        let mark = |w: &Waypoint| Mark {
            at: [
                f64::from(w.x) + 0.5,
                w.y.map_or(here.at[1] + 1.6, |y| f64::from(y) + 1.5),
                f64::from(w.z) + 0.5,
            ],
            name: w.name.clone(),
            far: set.distance.then(|| format!("{:.0} m", far(w, here.at))),
            colour: w.colour,
        };
        book.all.iter().filter(near).map(mark).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(world: &str, dimension: &str) -> Here {
        Here {
            world: world.into(),
            dimension: dimension.into(),
            at: [10.9, 64.0, -3.2],
        }
    }

    #[test]
    fn every_world_has_its_own_and_they_come_back() {
        let dir = std::env::temp_dir().join(format!("vision-waypoints-{}", std::process::id()));
        let mut book = Book::default();
        book.stand(&dir, here("world-Home", "minecraft:overworld"));
        assert!(book.all.is_empty());
        book.add(None, 10, Some(64), -4, "minecraft:overworld".into());
        book.add(Some("Fortress".into()), 100, None, 200, "minecraft:the_nether".into());
        book.all[0].shown = false;
        book.save();
        let saved = book.all.clone();

        book.stand(&dir, here("server-play.example.com", "minecraft:overworld"));
        assert!(book.all.is_empty());
        let mut next = Book::default();
        next.stand(&dir, here("world-Home", "minecraft:overworld"));
        assert_eq!(next.all, saved);
        next.stand(&dir, here("", ""));
        next.add(None, 0, None, 0, String::new());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing is saved outside a world");

        std::fs::write(dir.join(file_name("world-Home")), "{").unwrap();
        next.stand(&dir, here("world-Home", "minecraft:overworld"));
        assert!(next.all.is_empty());
        assert!(dir.join(file_name("world-Home")).with_extension("damaged").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_place_without_a_height_is_measured_along_the_ground() {
        let mut one = Waypoint {
            id: 1,
            name: "x".into(),
            x: 3,
            y: None,
            z: 4,
            dimension: String::new(),
            colour: 0,
            shown: true,
        };
        assert_eq!(far(&one, [0.5, 500.0, 0.5]), 5.0);
        one.y = Some(0);
        assert_eq!(far(&one, [3.5, 12.0, 4.5]), 12.0);
    }

    #[test]
    fn no_name_leads_out_of_the_folder() {
        for name in ["../../evil", "a/b", "..", "play.example.com:25565"] {
            let file = file_name(name);
            assert!(!file.contains(['/', '\\', ':']) && !file.starts_with('.'), "{file}");
        }
        assert_ne!(file_name("a/b"), file_name("a_b"));
    }
}
