//! The places kept for the lobby: each a folder with a picture of all round it and where the
//! player stands in it. Vision's own camp is there from the start.
use super::{Stand, kit::REST};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::LazyLock,
};
use vision_hud::photo::{Photo, Ready};

/// What each scene's folder holds, besides the six sides `0.png` to `5.png`.
const ABOUT: &str = "scene.json";
pub const SMALL: &str = "small.png";

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// Its folder's name.
    pub id: String,
    pub name: String,
    /// The world or server it is from.
    pub world: String,
    /// The dimension, or whatever else says where.
    pub detail: String,
    /// Seconds since 1970.
    pub made: u64,
    pub favourite: bool,
    /// The player asked for it, rather than the game taking it by itself.
    pub by_hand: bool,
    /// Where the camera looks, in degrees as the game turns.
    pub yaw: f32,
    /// How far the player stands from it and how high it is over their feet, in blocks.
    pub away: f32,
    pub height: f32,
    pub bytes: u64,
    pub small: Option<Photo>,
    pub view: View,
}

/// How a scene is looked at. The player's own all have the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// How high the camera sees and how far down it looks, in degrees.
    pub fov: f32,
    pub pitch: f32,
    /// Where across the screen the player stands, 0 to 1.
    pub across: f32,
    /// How they are turned.
    pub turn: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            fov: FOV,
            pitch: PITCH,
            across: 0.5,
            turn: REST,
        }
    }
}

/// The scene that comes with the game: a camp under cherry trees.
pub const CAMP: &str = "camp";
static CAMP_SCENE: LazyLock<Scene> = LazyLock::new(|| Scene {
    id: CAMP.into(),
    name: "The camp".into(),
    world: "Vision".into(),
    detail: String::new(),
    made: 0,
    favourite: false,
    by_hand: true,
    yaw: 94.0,
    away: 3.4,
    height: 1.5,
    bytes: 0,
    small: Photo::load(include_bytes!("camp/small.jpg"), READY),
    view: View {
        fov: 58.0,
        pitch: -4.0,
        across: 0.81,
        // Towards the fire.
        turn: 152.0,
    },
});

/// How the small pictures are made ready.
const READY: Ready = Ready {
    most: 480,
    round: 0.06,
    smooth: true,
};

/// The six sides' files of the scene `id` in `folder`. Not for the frame's thread.
pub fn sides(folder: &Path, id: &str) -> io::Result<Vec<Vec<u8>>> {
    if id == CAMP {
        let own: [&[u8]; 6] = [
            include_bytes!("camp/0.png"),
            include_bytes!("camp/1.png"),
            include_bytes!("camp/2.png"),
            include_bytes!("camp/3.png"),
            include_bytes!("camp/4.png"),
            include_bytes!("camp/5.png"),
        ];
        return Ok(own.map(<[u8]>::to_vec).into());
    }
    (0..6)
        .map(|i| fs::read(folder.join(format!("{i}.png"))))
        .collect()
}

/// How the scene of where the player is comes along.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Making {
    #[default]
    Ready,
    /// None can be made here, and why.
    No(String),
    Working,
    Done(String),
    Failed(String),
}

/// How high the lobby's camera sees, in degrees, and how far down it looks.
pub const FOV: f32 = 50.0;
pub const PITCH: f32 = 3.0;

impl Scene {
    fn read(folder: &Path) -> Option<Self> {
        let id = folder.file_name()?.to_str()?.to_owned();
        let about: Value = serde_json::from_slice(&fs::read(folder.join(ABOUT)).ok()?).ok()?;
        let text = |key: &str| about[key].as_str().unwrap_or_default().to_owned();
        let number = |key: &str, or: f64| {
            let n = about[key].as_f64().filter(|n| n.is_finite());
            n.unwrap_or(or) as f32
        };
        if !(0..6).all(|i| folder.join(format!("{i}.png")).is_file()) {
            return None;
        }
        let small = fs::read(folder.join(SMALL)).ok();
        Some(Self {
            id,
            name: text("name"),
            world: text("world"),
            detail: text("detail"),
            made: about["made"].as_u64().unwrap_or(0),
            favourite: about["favourite"] == true,
            by_hand: about["by_hand"] == true,
            yaw: number("yaw", 0.0),
            away: number("away", 3.4).clamp(1.0, 16.0),
            height: number("height", 1.6).clamp(-4.0, 8.0),
            bytes: fs::read_dir(folder)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|f| f.metadata().ok())
                .map(|m| m.len())
                .sum(),
            small: small.and_then(|bytes| Photo::load(&bytes, READY)),
            view: View::default(),
        })
    }

    pub fn about(&self) -> Vec<u8> {
        let about = json!({
            "name": self.name,
            "world": self.world,
            "detail": self.detail,
            "made": self.made,
            "favourite": self.favourite,
            "by_hand": self.by_hand,
            "yaw": self.yaw,
            "away": self.away,
            "height": self.height,
        });
        format!("{about:#}\n").into_bytes()
    }

    /// Where the player's feet are on the screen: ahead of the camera, on the ground.
    pub fn stand(&self) -> Stand {
        let pitch = self.view.pitch.to_radians();
        let half = (self.view.fov / 2.0).to_radians().tan();
        // Ahead along the ground, and how far the feet are under the camera.
        let (ahead, under) = (self.away, self.height);
        let deep = ahead * pitch.cos() + under * pitch.sin();
        let down = under * pitch.cos() - ahead * pitch.sin();
        Stand {
            across: self.view.across,
            turn: self.view.turn,
            down: 0.5 + down / (deep * half * 2.0),
            block: 1.0 / (deep * half * 2.0),
        }
    }
}

/// Every scene there is, the newest first.
#[derive(Default)]
pub struct Scenes {
    root: PathBuf,
    pub list: Vec<Scene>,
    /// What a random choice came to, until the game is started again.
    dice: u64,
}

impl Scenes {
    pub fn open(root: PathBuf, dice: u64) -> Self {
        let mut scenes = Self {
            root,
            list: Vec::new(),
            dice,
        };
        scenes.reload();
        scenes
    }

    pub fn reload(&mut self) {
        let folders = fs::read_dir(&self.root).into_iter().flatten().flatten();
        self.list = folders.filter_map(|f| Scene::read(&f.path())).collect();
        self.list
            .sort_by(|a, b| b.made.cmp(&a.made).then_with(|| b.id.cmp(&a.id)));
    }

    pub fn folder(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    /// The six sides' files of a scene.
    pub fn sides(&self, id: &str) -> io::Result<Vec<Vec<u8>>> {
        sides(&self.folder(id), id)
    }

    pub fn get(&self, id: &str) -> Option<&Scene> {
        if id == CAMP {
            return Some(&CAMP_SCENE);
        }
        self.list.iter().find(|s| s.id == id)
    }

    /// The scene that `choice` means: one's id, "" for the camp, "newest" or "random". The camp is
    /// there when there is no other.
    pub fn chosen(&self, choice: &str) -> Option<&Scene> {
        let found = match choice {
            "game" => return None,
            "newest" => self.list.first(),
            "random" => {
                let liked: Vec<&Scene> = self.list.iter().filter(|s| s.favourite).collect();
                let of: Vec<&Scene> = if liked.is_empty() {
                    self.list.iter().collect()
                } else {
                    liked
                };
                of.get((self.dice % of.len().max(1) as u64) as usize)
                    .copied()
            }
            id => self.get(id),
        };
        found.or(Some(&CAMP_SCENE))
    }

    /// Writes a scene. Called away from the frame's thread.
    pub fn write(root: &Path, scene: &Scene, sides: &[Vec<u8>], small: &[u8]) -> io::Result<()> {
        // Whole or not at all: it gets its name when everything is in it.
        let (making, folder) = (root.join(format!(".{}", scene.id)), root.join(&scene.id));
        fs::create_dir_all(&making)?;
        for (i, side) in sides.iter().enumerate() {
            fs::write(making.join(format!("{i}.png")), side)?;
        }
        fs::write(making.join(SMALL), small)?;
        fs::write(making.join(ABOUT), scene.about())?;
        fs::rename(making, folder)
    }

    fn change(&mut self, id: &str, what: impl FnOnce(&mut Scene)) {
        let folder = self.folder(id);
        if let Some(scene) = self.list.iter_mut().find(|s| s.id == id) {
            what(scene);
            if let Err(error) = fs::write(folder.join(ABOUT), scene.about()) {
                log::warn!("Vision: could not keep the scene {id}: {error}");
            }
        }
    }

    pub fn rename(&mut self, id: &str, name: &str) {
        let name: String = name.trim().chars().take(48).collect();
        if !name.is_empty() {
            self.change(id, |s| s.name = name);
        }
    }

    pub fn like(&mut self, id: &str) {
        self.change(id, |s| s.favourite = !s.favourite);
    }

    pub fn delete(&mut self, id: &str) {
        // Only what is known to be a scene is ever deleted.
        if !self.list.iter().any(|s| s.id == id) {
            return;
        }
        if let Err(error) = fs::remove_dir_all(self.folder(id)) {
            log::warn!("Vision: could not delete the scene {id}: {error}");
        }
        self.list.retain(|s| s.id != id);
    }

    /// Deletes the oldest scenes the game took by itself until `most` of them are left, but not
    /// a favourite or the one in use. 0 keeps them all.
    pub fn prune(&mut self, most: usize, used: &str) {
        if most == 0 {
            return;
        }
        let own = |s: &&Scene| !s.by_hand && !s.favourite && s.id != used;
        let old: Vec<String> = self
            .list
            .iter()
            .filter(own)
            .skip(most)
            .map(|s| s.id.clone())
            .collect();
        for id in old {
            self.delete(&id);
        }
    }
}

/// "3.4 MB".
pub fn size(bytes: u64) -> String {
    if bytes < 1 << 20 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{:.1} MB", bytes as f64 / f64::from(1 << 20))
    }
}
