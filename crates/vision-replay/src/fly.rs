//! The free camera: flies as a spectator does, with inertia, tilt and zoom.
use crate::camera::{MAX_FOV, MIN_FOV, Pose};

const SPECTATOR_FLYING_SPEED: f64 = 0.05;
const FLYING_SPEED_STEP: f64 = 0.005;
const MAX_FLYING_SPEED: f64 = 0.2;
const INPUT_SCALE: f64 = 0.98;
const VERTICAL_IMPULSE: f64 = 3.0;
const BOOST: f64 = 2.0;
const MAX_FRAME_SECONDS: f64 = 0.1;
const TILT_DEGREES_PER_SECOND: f64 = 45.0;
const ZOOM_DEGREES_PER_SECOND: f64 = 30.0;
const TICKS_PER_SECOND: f64 = 20.0;
const HORIZONTAL_DRAG: f64 = 0.91;
const VERTICAL_DRAG: f64 = 0.6;
const STILL: f64 = 1e-3;
/// Half the box the camera is in for `free_camera_collision`.
pub const RADIUS: f64 = 0.1;

/// Vanilla's mouse sensitivity, 0 to 1, as degrees for a pixel.
pub fn degrees_per_pixel(sensitivity: f32) -> f32 {
    let scale = sensitivity * 0.6 + 0.2;
    scale * scale * scale * 8.0 * 0.15
}

/// What is held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub boost: bool,
    pub tilt_left: bool,
    pub tilt_right: bool,
    pub zoom_in: bool,
    pub zoom_out: bool,
}

#[derive(Clone, Debug)]
pub struct Fly {
    pub pose: Pose,
    start_fov: f32,
    velocity: [f64; 3],
}

/// The flying speed, which outlives a flight.
#[derive(Clone, Copy, Debug)]
pub struct Speed(f64);

impl Default for Speed {
    fn default() -> Self {
        Self(SPECTATOR_FLYING_SPEED)
    }
}

impl Speed {
    pub fn change(&mut self, steps: f32) {
        self.0 = (self.0 + f64::from(steps) * FLYING_SPEED_STEP).clamp(0.0, MAX_FLYING_SPEED);
    }
    /// Blocks a second at full tilt.
    pub fn blocks_per_second(self) -> f64 {
        self.0 * INPUT_SCALE / (1.0 - HORIZONTAL_DRAG) * TICKS_PER_SECOND
    }
    fn vertical(self) -> f64 {
        self.0 * VERTICAL_IMPULSE / (1.0 - VERTICAL_DRAG) * TICKS_PER_SECOND
    }
}

impl Fly {
    pub fn from(pose: Pose) -> Self {
        Self {
            pose,
            start_fov: pose.fov,
            velocity: [0.0; 3],
        }
    }
    pub fn look(&mut self, dx: f32, dy: f32, degrees_per_pixel: f32) {
        let pitch = self.pose.pitch;
        self.pose.yaw += dx * degrees_per_pixel;
        self.pose.pitch = (pitch + dy * degrees_per_pixel).clamp(pitch.min(-90.0), pitch.max(90.0));
    }
    pub fn zoom(&mut self, steps: f32) {
        self.pose.fov = (self.pose.fov + steps * 2.0).clamp(MIN_FOV, MAX_FOV);
    }
    pub fn roll(&mut self, degrees: f32) {
        self.pose.roll += degrees;
    }
    pub fn reset_lens(&mut self) {
        self.pose.roll = 0.0;
        self.pose.fov = self.start_fov;
    }

    /// One frame of flying. `collide` answers how far of a move is free.
    pub fn advance(
        &mut self,
        held: Held,
        speed: Speed,
        seconds: f64,
        collide: impl FnOnce([f64; 3], [f64; 3]) -> [f64; 3],
    ) {
        let seconds = seconds.min(MAX_FRAME_SECONDS);
        let still = self.velocity.iter().all(|v| v.abs() < STILL);
        if seconds <= 0.0 || held == Held::default() && still {
            return;
        }
        let axis = |plus: bool, minus: bool| f64::from(i8::from(plus) - i8::from(minus));
        let boost = if held.boost { BOOST } else { 1.0 };
        let forward = axis(held.forward, held.back);
        let right = axis(held.right, held.left);
        let target = speed.blocks_per_second() * boost / forward.hypot(right).max(1.0);
        let (sin, cos) = f64::from(self.pose.yaw).to_radians().sin_cos();
        let goals = [
            ((-sin * forward - cos * right) * target, HORIZONTAL_DRAG),
            (axis(held.up, held.down) * speed.vertical(), VERTICAL_DRAG),
            ((cos * forward - sin * right) * target, HORIZONTAL_DRAG),
        ];
        let mut wanted = [0.0; 3];
        for (i, (goal, drag)) in goals.into_iter().enumerate() {
            (self.velocity[i], wanted[i]) = glide(self.velocity[i], goal, drag, seconds);
        }
        let moved = collide(self.pose.at(), wanted);
        for i in 0..3 {
            if moved[i] != wanted[i] {
                self.velocity[i] = 0.0;
            }
        }
        self.pose.x += moved[0];
        self.pose.y += moved[1];
        self.pose.z += moved[2];
        let tilt = axis(held.tilt_right, held.tilt_left) * TILT_DEGREES_PER_SECOND;
        self.pose.roll += (tilt * seconds * boost) as f32;
        let zoom = axis(held.zoom_out, held.zoom_in) * ZOOM_DEGREES_PER_SECOND;
        self.pose.fov = (self.pose.fov + (zoom * seconds * boost) as f32).clamp(MIN_FOV, MAX_FOV);
    }
}

/// The speed after `seconds` on the way to `goal`, and how far that went: vanilla's drag a tick,
/// at any frame rate.
fn glide(velocity: f64, goal: f64, drag: f64, seconds: f64) -> (f64, f64) {
    let rate = -drag.ln() * TICKS_PER_SECOND;
    let fade = (-rate * seconds).exp();
    let off = velocity - goal;
    (
        goal + off * fade,
        goal * seconds + off * (1.0 - fade) / rate,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_follows_vanillas_sensitivity_curve() {
        for (sensitivity, degrees) in [(0.0, 0.0096), (0.5, 0.15), (1.0, 0.6144)] {
            let got = degrees_per_pixel(sensitivity);
            assert!((got - degrees).abs() < 1e-5, "{got} is not {degrees}");
        }
    }

    #[test]
    fn a_flight_is_the_same_at_any_frame_rate_and_stops_at_a_wall() {
        let held = Held {
            forward: true,
            ..Held::default()
        };
        let fly = |frames: u32| {
            let mut fly = Fly::from(Pose::default());
            for _ in 0..frames {
                fly.advance(held, Speed::default(), 1.0 / f64::from(frames), |_, d| d);
            }
            fly.pose
        };
        let (slow, fast) = (fly(20), fly(500));
        assert!((slow.z - fast.z).abs() < 1e-6 && slow.z > 5.0, "{slow:?}");
        let mut blocked = Fly::from(Pose::default());
        blocked.advance(held, Speed::default(), 0.05, |_, [x, y, _]| [x, y, 0.0]);
        assert_eq!((blocked.pose.z, blocked.velocity[2]), (0.0, 0.0));
    }
}
