//! Making a scene for Vision's lobby of where the player is: a picture all round their eyes
//! (`gfx::cube_capture`), and the direction in which they can stand on the ground in it.
use super::{Game, Screen, vision_hub::with, vision_menus::front};
use horizon_client::{
    camera::wrap_degrees,
    gfx::cube_capture::{self, CubeCapture},
};
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use vision_client::{
    PREFERENCES,
    screens::scenes::{FOV, Making, PITCH, Scene, Scenes, View},
};

/// A side in pixels: what the lobby shows of one is as sharp as a 1080p window.
const SIDE: u32 = 2048;
/// How far the player stands from the camera, in blocks.
const AWAY: f64 = 3.4;
/// How far their ground may be under the camera: they'd stand below the picture's edge.
const DEEP: f64 = 2.7;
/// The free view behind them that counts.
const FAR: i32 = 24;

/// Where a scene looks, and how it stands to its ground.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    yaw: f32,
    height: f64,
    /// How good it is.
    worth: f64,
}

/// The best of eight directions from `eye` to stand in: ground to stand on, room for the player,
/// a free way to them and as much to see behind them as there is. `solid` tells of a block's
/// place whether something is in the way there.
fn best(eye: [f64; 3], yaw: f32, solid: impl Fn([i32; 3]) -> bool) -> Option<Spot> {
    let at = |ahead: f64, turn: f32, y: f64| {
        let (sin, cos) = f64::from(turn).to_radians().sin_cos();
        [eye[0] - sin * ahead, y, eye[2] + cos * ahead].map(|v| v.floor() as i32)
    };
    (0..8)
        .filter_map(|i| {
            let turn = i as f32 * 45.0;
            let feet = (0..5).map(|k| eye[1].floor() as i32 - k).find(|&y| {
                let place = at(AWAY, turn, f64::from(y));
                let up = |d: i32| [place[0], place[1] + d, place[2]];
                solid(up(-1)) && !solid(up(0)) && !solid(up(1))
            })?;
            let height = eye[1] - f64::from(feet);
            if height > DEEP {
                return None;
            }
            // Nothing between the camera and them.
            let mut way = (1..=8).map(|k| f64::from(k) * AWAY / 8.0);
            if way.any(|ahead| {
                solid(at(ahead, turn, eye[1])) || solid(at(ahead, turn, f64::from(feet) + 0.5))
            }) {
                return None;
            }
            let open = |up: f64| {
                let free =
                    |k: &i32| !solid(at(AWAY + f64::from(*k), turn, eye[1] + up * f64::from(*k)));
                (1..FAR).take_while(free).count() as f64
            };
            let turned = f64::from(wrap_degrees(turn - yaw).abs()) / 180.0;
            Some(Spot {
                yaw: turn,
                height,
                // A little for where the player looks: that is what they liked.
                worth: open(0.0) + open(0.25) + open(-0.03) - 14.0 * turned,
            })
        })
        .max_by(|a, b| a.worth.total_cmp(&b.worth))
}

/// A side no one sees, as a small file: it is there for the light at the edges only.
fn plain(side: &[u8]) -> Vec<u8> {
    let pixels = side.as_chunks::<4>().0;
    let mut sum = [0u64; 4];
    for pixel in pixels {
        for (sum, v) in sum.iter_mut().zip(pixel) {
            *sum += u64::from(*v);
        }
    }
    let mean = sum.map(|v| (v / pixels.len().max(1) as u64) as u8);
    mean.repeat(pixels.len())
}

/// Writes a finished capture as the scene `about`, for a worker thread.
pub(in crate::game) fn write(
    faces: CubeCapture,
    root: PathBuf,
    about: Scene,
) -> Result<String, String> {
    let look = (about.yaw, PITCH);
    // As wide as the widest screens there are.
    let (_, seen) = cube_capture::look(&faces, look, FOV, [128, 36]);
    let (small, _) = cube_capture::look(&faces, look, FOV, [480, 270]);
    let small = cube_capture::png([480, 270], &small)?;
    let sides: Result<Vec<_>, String> = faces
        .faces
        .iter()
        .zip(seen)
        .map(|(side, seen)| {
            let size = [faces.size; 2];
            if seen {
                cube_capture::png(size, side)
            } else {
                cube_capture::png(size, &plain(side))
            }
        })
        .collect();
    Scenes::write(&root, &about, &sides?, &small).map_err(|e| e.to_string())?;
    Ok(about.name)
}

impl Game<'_> {
    /// Whether a scene can be made here, for the pause screen.
    pub(super) fn vision_making(&self, last: Making) -> Making {
        match last {
            Making::Ready if self.vision_scene_spot().is_none() => {
                Making::No("There is no room to stand here: move a little".into())
            }
            other => other,
        }
    }

    fn vision_scene_spot(&self) -> Option<Spot> {
        if self.spectator() {
            return None;
        }
        let solid = |[x, y, z]: [i32; 3]| {
            let state = self.world.block(x, y, z);
            !self.world.is_air(state) && !self.block_collision_shape([x, y, z]).is_empty()
        };
        best(self.eye_position()?, self.yaw, solid)
    }

    pub(super) fn vision_scene_by_hand(&mut self) {
        self.vision_make_scene(true);
    }

    /// Takes a scene when the pause menu opens, as often as the player wants.
    pub(super) fn vision_scene_by_itself(&mut self) {
        front(|f| f.making = Making::Ready);
        let Some(minutes) = PREFERENCES.get().scene_every.minutes() else {
            return;
        };
        let newest = with(|v| v.scenes.list.iter().map(|s| s.made).max());
        let since = newest.and_then(|made| {
            let made = UNIX_EPOCH + Duration::from_secs(made);
            SystemTime::now().duration_since(made).ok()
        });
        if newest.is_none() || since.is_some_and(|s| s.as_secs() >= minutes * 60) {
            self.vision_make_scene(false);
        }
    }

    fn vision_make_scene(&mut self, by_hand: bool) {
        let Some(spot) = self.vision_scene_spot() else {
            return;
        };
        let place = self.vision_place();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let name = place
            .detail
            .rsplit("  ·  ")
            .next()
            .unwrap_or_default()
            .to_owned();
        let about = Scene {
            id: format!("{:x}", now.as_millis()),
            name: if name.is_empty() {
                place.name.clone()
            } else {
                name
            },
            world: place.name,
            detail: place.detail,
            made: now.as_secs(),
            favourite: false,
            by_hand,
            yaw: spot.yaw,
            away: AWAY as f32,
            height: spot.height as f32,
            bytes: 0,
            small: None,
            view: View::default(),
        };
        let root = with(|v| v.scenes.folder(""));
        match self.vision_scene_start(root, about, SIDE) {
            Ok(()) => {
                if by_hand {
                    front(|f| f.making = Making::Working);
                }
            }
            Err(error) if by_hand => front(|f| f.making = Making::Failed(error.to_string())),
            Err(error) => log::debug!("Vision: no scene: {error}"),
        }
    }

    /// The scene's files are written, or can't be.
    pub(in crate::game) fn vision_scene_done(
        &mut self,
        by_hand: bool,
        result: Result<String, String>,
    ) {
        if result.is_ok() {
            with(|v| v.scene_made());
        }
        if by_hand && self.screen == Screen::Paused {
            front(|f| {
                f.making = match result {
                    Ok(name) => Making::Done(name),
                    Err(error) => Making::Failed(error),
                };
            });
        } else if let Err(error) = result {
            log::warn!("Vision: could not make a scene: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat ground whose top is at 64, seen from a player's eyes.
    const EYE: [f64; 3] = [0.5, 65.62, 0.5];

    #[test]
    fn on_open_ground_the_scene_looks_where_the_player_does() {
        let spot = best(EYE, 92.0, |[_, y, _]| y < 64).unwrap();
        assert_eq!(spot.yaw, 90.0);
        assert!((spot.height - 1.62).abs() < 1e-6);
    }

    #[test]
    fn it_turns_away_from_a_wall_and_a_hole() {
        // A wall two blocks to the south, and no ground to the north.
        let world = |[_, y, z]: [i32; 3]| z >= 2 || y < 64 && z > -2;
        let spot = best(EYE, 0.0, world).unwrap();
        assert!(spot.yaw == 90.0 || spot.yaw == 270.0, "{spot:?}");
    }

    #[test]
    fn in_a_cell_there_is_no_scene() {
        let cell = |[x, y, z]: [i32; 3]| !(-1..=1).contains(&x) || !(-1..=1).contains(&z) || y < 64;
        assert_eq!(best(EYE, 0.0, cell), None);
    }

    #[test]
    fn a_scene_is_written_whole_with_what_shows_sharp() {
        let folder = std::env::temp_dir().join(format!("vision-scene-{}", std::process::id()));
        let side = |i: u8| {
            (0..32 * 32)
                .flat_map(|p| [i * 20, (p % 255) as u8, 9, 255])
                .collect()
        };
        let faces = CubeCapture {
            size: 32,
            center_yaw: 0.0,
            eye: [0.0; 3],
            faces: std::array::from_fn(|i| side(i as u8)),
        };
        let about = Scene {
            id: "a".into(),
            name: "Plains".into(),
            world: "World".into(),
            detail: "Overworld".into(),
            made: 5,
            favourite: false,
            by_hand: true,
            yaw: 90.0,
            away: 3.4,
            height: 1.62,
            bytes: 0,
            small: None,
            view: View::default(),
        };
        assert_eq!(write(faces, folder.clone(), about).unwrap(), "Plains");
        let scenes = Scenes::open(folder.clone(), 0);
        assert_eq!(scenes.list.len(), 1);
        assert_eq!(scenes.list[0].yaw, 90.0);
        let sides = scenes.sides("a").unwrap();
        // West is in front, north behind it at the side is not seen at all.
        assert!(sides[1].len() > sides[4].len());
        horizon_client::gfx::panorama::Faces::own(sides).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }
}
