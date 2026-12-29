//! The camera's path through a clip: keys, how the camera moves between them, and what of it the
//! editor draws over the picture.
use serde::{Deserialize, Serialize};

pub const DEFAULT_FOV: f32 = 70.0;
pub const MIN_FOV: f32 = 5.0;
pub const MAX_FOV: f32 = 150.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Self::new([0.0; 3], 0.0, 0.0)
    }
}

impl Pose {
    pub const fn new([x, y, z]: [f64; 3], yaw: f32, pitch: f32) -> Self {
        Self {
            x,
            y,
            z,
            yaw,
            pitch,
            roll: 0.0,
            fov: DEFAULT_FOV,
        }
    }
    pub const fn at(&self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    /// The way the listener looks, then the way up for it: a leaning camera hears leaning.
    pub fn listener(&self) -> [f32; 6] {
        let (sy, cy) = self.yaw.to_radians().sin_cos();
        let (sp, cp) = self.pitch.to_radians().sin_cos();
        let (sr, cr) = self.roll.to_radians().sin_cos();
        [
            -sy * cp,
            -sp,
            cy * cp,
            -sy * sp * cr - cy * sr,
            cp * cr,
            cy * sp * cr - sy * sr,
        ]
    }
}

/// How the stretch after a key is timed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyEase {
    #[default]
    Auto,
    In,
    Out,
    InOut,
    Hold,
}

impl KeyEase {
    pub const ALL: [Self; 5] = [Self::Auto, Self::In, Self::Out, Self::InOut, Self::Hold];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Linear",
            Self::In => "Ease in",
            Self::Out => "Ease out",
            Self::InOut => "Ease in/out",
            Self::Hold => "Cut",
        }
    }
    fn apply(self, t: f64) -> f64 {
        let left = 1.0 - t;
        match self {
            Self::Auto => t,
            Self::In => t * t * t,
            Self::Out => 1.0 - left * left * left,
            Self::InOut if t < 0.5 => 4.0 * t * t * t,
            Self::InOut => 1.0 - 4.0 * left * left * left,
            Self::Hold => 0.0,
        }
    }
}

/// How the whole path runs through its keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraEase {
    #[default]
    Smooth,
    Momentum,
    Linear,
}

impl CameraEase {
    pub const ALL: [Self; 3] = [Self::Smooth, Self::Momentum, Self::Linear];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Smooth => "Smooth",
            Self::Momentum => "Momentum",
            Self::Linear => "Linear",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraKey {
    /// In the recording, not on the timeline.
    pub tick: i32,
    pub pose: Pose,
    /// The camera goes back to the player's own view here.
    pub player: bool,
    pub ease: KeyEase,
    /// How fast the camera comes in, carried over from the clip before ([`super::timeline::linked`]).
    #[serde(skip)]
    pub velocity: Option<Pose>,
}

impl CameraKey {
    pub fn new(tick: i32, pose: Pose) -> Self {
        Self {
            tick,
            pose,
            ..Self::default()
        }
    }
}

/// `keys` with `key` in the place of the one at its tick, if any.
pub fn with_key(keys: &[CameraKey], key: CameraKey) -> Vec<CameraKey> {
    let mut keys: Vec<_> = keys
        .iter()
        .copied()
        .filter(|k| k.tick != key.tick)
        .chain([key])
        .collect();
    keys.sort_by_key(|k| k.tick);
    keys
}

/// Where the camera is at `time`, none while it is the player's own. `view` is the player's view
/// now: with it the camera glides from and to it, without it it cuts.
pub fn pose_at(
    keys: &[CameraKey],
    ease: CameraEase,
    time: f64,
    view: Option<Pose>,
) -> Option<Pose> {
    if keys.is_empty() {
        return None;
    }
    let glides = |key: &CameraKey| view.is_some() && key.ease != KeyEase::Hold;
    let mut at = keys
        .iter()
        .rposition(|k| f64::from(k.tick) <= time)
        .unwrap_or(0);
    if keys[at].player {
        let next = keys.get(at + 1);
        if time < f64::from(keys[at].tick) || next.is_none_or(|n| n.player) || !glides(&keys[at]) {
            return None;
        }
        at += 1;
    }
    let mut start = keys[..at]
        .iter()
        .rposition(|k| k.player)
        .map_or(0, |i| i + 1);
    let mut end = keys[at..]
        .iter()
        .position(|k| k.player)
        .map_or(keys.len(), |i| at + i);
    if start > 0 && glides(&keys[start - 1]) {
        start -= 1;
    }
    if end < keys.len() && glides(&keys[end - 1]) {
        end += 1;
    }
    let path: Vec<CameraKey> = keys[start..end]
        .iter()
        .map(|k| match view {
            Some(pose) if k.player => CameraKey { pose, ..*k },
            _ => *k,
        })
        .collect();
    Some(along(&path, ease, time))
}

fn along(keys: &[CameraKey], ease: CameraEase, time: f64) -> Pose {
    let (first, last) = (&keys[0], &keys[keys.len() - 1]);
    if time <= f64::from(first.tick) {
        return first.pose;
    }
    if time >= f64::from(last.tick) {
        return last.pose;
    }
    let next = keys
        .iter()
        .position(|k| f64::from(k.tick) > time)
        .unwrap_or(keys.len() - 1);
    let index = next - 1;
    let (from, to) = (&keys[index], &keys[next]);
    let t = from
        .ease
        .apply((time - f64::from(from.tick)) / f64::from(to.tick - from.tick));
    match ease {
        CameraEase::Linear => {
            let mix = |a: f64, b: f64| a + (b - a) * t;
            let mix32 = |a: f32, b: f32| mix(f64::from(a), f64::from(b)) as f32;
            let (a, b) = (from.pose, to.pose);
            Pose {
                x: mix(a.x, b.x),
                y: mix(a.y, b.y),
                z: mix(a.z, b.z),
                yaw: mix32(a.yaw, a.yaw + wrap(b.yaw - a.yaw)),
                pitch: mix32(a.pitch, b.pitch),
                roll: mix32(a.roll, b.roll),
                fov: mix32(a.fov, b.fov),
            }
        }
        CameraEase::Smooth => smooth(keys, index, t, false),
        CameraEase::Momentum => smooth(keys, index, t, true),
    }
}

/// A Hermite curve through the keys. Without `keep_speed` the camera stands still at both ends.
fn smooth(keys: &[CameraKey], index: usize, t: f64, keep_speed: bool) -> Pose {
    let ticks: Vec<f64> = keys.iter().map(|k| f64::from(k.tick)).collect();
    let mut yaws = vec![f64::from(keys[0].pose.yaw)];
    for pair in keys.windows(2) {
        let turned = wrap(pair[1].pose.yaw - pair[0].pose.yaw);
        yaws.push(yaws[yaws.len() - 1] + f64::from(turned));
    }
    let entry = keys[0].velocity.filter(|_| keep_speed && !keys[0].player);
    let last = keys.len() - 1;
    let channel = |value: &dyn Fn(usize) -> f64, entering: Option<f64>| {
        let span = ticks[index + 1] - ticks[index];
        let tangent = |i: usize| {
            if let (0, Some(entering)) = (i, entering) {
                return entering * span;
            }
            if (i == 0 || i == last) && !keep_speed {
                return 0.0;
            }
            let (a, b) = (i.saturating_sub(1), (i + 1).min(last));
            (value(b) - value(a)) / (ticks[b] - ticks[a]) * span
        };
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * value(index)
            + (t3 - 2.0 * t2 + t) * tangent(index)
            + (-2.0 * t3 + 3.0 * t2) * value(index + 1)
            + (t3 - t2) * tangent(index + 1)
    };
    let of = |get: fn(&Pose) -> f64| channel(&|i| get(&keys[i].pose), entry.as_ref().map(get));
    Pose {
        x: of(|p| p.x),
        y: of(|p| p.y),
        z: of(|p| p.z),
        yaw: channel(&|i| yaws[i], entry.map(|e| f64::from(e.yaw))) as f32,
        pitch: of(|p| f64::from(p.pitch)) as f32,
        roll: of(|p| f64::from(p.roll)) as f32,
        fov: (of(|p| f64::from(p.fov)) as f32).clamp(MIN_FOV, MAX_FOV),
    }
}

/// How fast the camera goes just before `time`, a tick, times `scale`.
pub fn velocity(keys: &[CameraKey], ease: CameraEase, time: f64, scale: f64) -> Option<Pose> {
    const STEP: f64 = 0.01;
    let a = pose_at(keys, ease, time - 2.0 * STEP, None)?;
    let b = pose_at(keys, ease, time - STEP, None)?;
    let k = scale / STEP;
    let per = |change: f32| (f64::from(change) * k) as f32;
    Some(Pose {
        x: (b.x - a.x) * k,
        y: (b.y - a.y) * k,
        z: (b.z - a.z) * k,
        yaw: per(wrap(b.yaw - a.yaw)),
        pitch: per(b.pitch - a.pitch),
        roll: per(b.roll - a.roll),
        fov: per(b.fov - a.fov),
    })
}

/// An angle as the short way round, -180 to 180.
fn wrap(degrees: f32) -> f32 {
    (degrees % 360.0 + 540.0) % 360.0 - 180.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(tick: i32, x: f64) -> CameraKey {
        CameraKey::new(tick, Pose::new([x, 64.0, 0.0], 0.0, 0.0))
    }
    fn turned(tick: i32, yaw: f32) -> CameraKey {
        CameraKey::new(tick, Pose::new([0.0, 64.0, 0.0], yaw, 0.0))
    }
    fn player(tick: i32) -> CameraKey {
        CameraKey {
            player: true,
            ..key(tick, 0.0)
        }
    }
    fn eased(key: CameraKey, ease: KeyEase) -> CameraKey {
        CameraKey { ease, ..key }
    }
    fn x(keys: &[CameraKey], ease: CameraEase, time: f64) -> f64 {
        pose_at(keys, ease, time, None).unwrap().x
    }
    #[track_caller]
    fn near(a: f64, b: f64, by: f64) {
        assert!((a - b).abs() <= by, "{a} is not {b}");
    }

    #[test]
    fn no_keys_mean_no_path() {
        assert_eq!(pose_at(&[], CameraEase::Smooth, 5.0, None), None);
    }

    #[test]
    fn holds_before_the_first_and_after_the_last() {
        let keys = [key(10, 0.0), key(20, 10.0)];
        assert_eq!(x(&keys, CameraEase::Smooth, 0.0), 0.0);
        assert_eq!(x(&keys, CameraEase::Smooth, 30.0), 10.0);
    }

    #[test]
    fn passes_through_every_key() {
        let keys = [key(0, 0.0), key(10, 5.0), key(40, -3.0)];
        for ease in CameraEase::ALL {
            for k in &keys {
                near(x(&keys, ease, f64::from(k.tick)), k.pose.x, 1e-9);
            }
        }
    }

    #[test]
    fn eases_between_two_keys() {
        let keys = [key(0, 0.0), key(10, 10.0)];
        near(x(&keys, CameraEase::Linear, 5.0), 5.0, 1e-9);
        near(x(&keys, CameraEase::Smooth, 5.0), 5.0, 1e-9);
        near(x(&keys, CameraEase::Smooth, 1.0), 0.28, 1e-9);
    }

    #[test]
    fn momentum_keeps_its_speed_at_the_ends() {
        near(
            x(&[key(0, 0.0), key(10, 10.0)], CameraEase::Momentum, 1.0),
            1.0,
            1e-9,
        );
        let keys = [key(0, 0.0), key(10, 10.0), key(20, 30.0)];
        let speed = |t: f64| {
            (x(&keys, CameraEase::Momentum, t + 1e-4) - x(&keys, CameraEase::Momentum, t)) / 1e-4
        };
        near(speed(0.0), 1.0, 1e-3);
        near(speed(20.0 - 1e-4), 2.0, 1e-3);
    }

    #[test]
    fn a_keys_ease_shapes_the_stretch_after_it() {
        let at = |ease, time| {
            x(
                &[eased(key(0, 0.0), ease), key(10, 10.0)],
                CameraEase::Linear,
                time,
            )
        };
        assert_eq!(at(KeyEase::Hold, 9.9), 0.0);
        assert_eq!(at(KeyEase::Hold, 10.0), 10.0);
        near(at(KeyEase::In, 5.0), 1.25, 1e-9);
        near(at(KeyEase::Out, 5.0), 8.75, 1e-9);
        near(at(KeyEase::InOut, 5.0), 5.0, 1e-9);
        near(at(KeyEase::Auto, 5.0), 5.0, 1e-9);
    }

    #[test]
    fn yaw_takes_the_short_way_round() {
        let keys = [turned(0, 170.0), turned(10, -170.0)];
        for ease in [CameraEase::Linear, CameraEase::Smooth] {
            let yaw = pose_at(&keys, ease, 5.0, None).unwrap().yaw;
            near(f64::from(yaw), 180.0, 1e-4);
        }
    }

    #[test]
    fn a_key_replaces_the_one_at_its_tick() {
        let keys = with_key(&[key(20, 1.0), key(5, 2.0)], key(20, 9.0));
        assert_eq!(keys.iter().map(|k| k.tick).collect::<Vec<_>>(), [5, 20]);
        assert_eq!(keys[1].pose.x, 9.0);
    }

    #[test]
    fn a_player_key_cuts_to_the_players_view_until_the_next() {
        let keys = [
            key(0, 0.0),
            key(10, 10.0),
            player(20),
            key(30, 30.0),
            key(40, 40.0),
        ];
        assert_eq!(x(&keys, CameraEase::Smooth, 15.0), 10.0);
        assert_eq!(pose_at(&keys, CameraEase::Smooth, 20.0, None), None);
        assert_eq!(pose_at(&keys, CameraEase::Smooth, 29.0, None), None);
        near(x(&keys, CameraEase::Linear, 35.0), 35.0, 1e-9);
        let from_player = [player(5), key(10, 10.0)];
        assert_eq!(pose_at(&from_player, CameraEase::Smooth, 0.0, None), None);
    }

    #[test]
    fn eased_keys_glide_to_and_from_the_players_view() {
        let view = Some(Pose::new([100.0, 64.0, 0.0], 0.0, 0.0));
        let at = |keys: &[CameraKey], time| {
            pose_at(keys, CameraEase::Linear, time, view).map(|pose| pose.x)
        };
        for ease in [KeyEase::InOut, KeyEase::Auto] {
            let into = [eased(key(0, 0.0), ease), player(10)];
            near(at(&into, 5.0).unwrap(), 50.0, 1e-9);
            assert_eq!(at(&into, 10.0), None);
            near(
                at(&[eased(player(0), ease), key(10, 0.0)], 5.0).unwrap(),
                50.0,
                1e-9,
            );
        }
        assert_eq!(
            at(&[eased(key(0, 0.0), KeyEase::Hold), player(10)], 5.0),
            Some(0.0)
        );
        assert_eq!(
            at(&[eased(player(0), KeyEase::Hold), key(10, 0.0)], 5.0),
            None
        );
    }

    #[test]
    fn the_listener_faces_where_the_camera_looks_and_leans_with_it() {
        let facing = |yaw, pitch, roll| {
            Pose {
                roll,
                ..Pose::new([0.0; 3], yaw, pitch)
            }
            .listener()
        };
        for (got, want) in [
            (facing(0.0, 0.0, 0.0), [0.0, 0.0, 1.0, 0.0, 1.0, 0.0]),
            (facing(0.0, 90.0, 0.0), [0.0, -1.0, 0.0, 0.0, 0.0, 1.0]),
            (facing(0.0, 0.0, 90.0), [0.0, 0.0, 1.0, -1.0, 0.0, 0.0]),
        ] {
            for (a, b) in got.into_iter().zip(want) {
                near(f64::from(a), b, 1e-5);
            }
        }
    }
}
