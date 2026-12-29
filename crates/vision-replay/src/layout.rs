//! Where things are: on the timeline, titles over the picture, and the camera's path in it.
use crate::{
    camera::{CameraEase, CameraKey, KeyEase, Pose, pose_at},
    timeline::{Clip, Title, drop_slot, starts},
};
use vision_hud::canvas::Rect;

pub const RULER: f32 = 16.0;
pub const TITLE_LANE: f32 = 20.0;
pub const CAMERA_LANE: f32 = 16.0;
pub const GRIP: f32 = 22.0;
const EDGE_GRAB: f32 = 6.0;
const KEY_GRAB: f32 = 6.0;

/// A camera key: of which clip, and which of its keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyRef {
    pub clip: usize,
    pub key: usize,
}

/// What of the timeline is at a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Ruler,
    Edge(usize, bool),
    /// The top of a clip, which it is moved by.
    Grip(usize),
    Body(usize),
    Title(usize),
    TitleEdge(usize, bool),
    Key(KeyRef),
}

impl Hit {
    pub fn clip(self) -> Option<usize> {
        match self {
            Self::Edge(i, _) | Self::Grip(i) | Self::Body(i) => Some(i),
            Self::Key(key) => Some(key.clip),
            _ => None,
        }
    }
    pub fn title(self) -> Option<usize> {
        match self {
            Self::Title(i) | Self::TitleEdge(i, _) => Some(i),
            _ => None,
        }
    }
}

/// The timeline's lanes, from its top left at (0, 0), at so many pixels a tick.
pub struct Lanes<'a> {
    pub clips: &'a [Clip],
    pub titles: &'a [Title],
    pub per_tick: f32,
    starts: Vec<i32>,
}

impl<'a> Lanes<'a> {
    pub const CAMERA_TOP: f32 = RULER + TITLE_LANE;
    pub const CLIP_TOP: f32 = Self::CAMERA_TOP + CAMERA_LANE;

    pub fn new(clips: &'a [Clip], titles: &'a [Title], per_tick: f32) -> Self {
        Self {
            clips,
            titles,
            per_tick,
            starts: starts(clips),
        }
    }
    pub fn key_x(&self, clip: usize, tick: i32) -> f32 {
        (self.starts[clip] + self.clips[clip].timeline_offset(tick)) as f32 * self.per_tick
    }
    pub fn left(&self, index: usize) -> f32 {
        self.starts[index] as f32 * self.per_tick
    }
    pub fn right(&self, index: usize) -> f32 {
        (self.starts[index] + self.clips[index].duration()) as f32 * self.per_tick
    }
    pub fn time_at(&self, x: f32) -> i32 {
        (x / self.per_tick) as i32
    }
    /// Where a cut by the blade at this point goes, when there is something to cut.
    pub fn cut_x(&self, at: (f32, f32)) -> Option<f32> {
        let Hit::Body(index) = self.hit(at) else {
            return None;
        };
        let clip = &self.clips[index];
        let cut = clip.source_tick(self.time_at(at.0) - self.starts[index]);
        (cut > clip.start && cut < clip.end).then(|| self.key_x(index, cut))
    }
    pub fn slot_at(&self, x: f32) -> usize {
        let middle = |i| f32::midpoint(self.left(i), self.right(i));
        drop_slot((0..self.clips.len()).map(middle), x)
    }

    pub fn hit(&self, (x, y): (f32, f32)) -> Hit {
        if y < RULER {
            return Hit::Ruler;
        }
        if (Self::CAMERA_TOP..Self::CLIP_TOP).contains(&y) {
            let mut best = (KEY_GRAB, Hit::Ruler);
            for (clip, c) in self.clips.iter().enumerate() {
                for (key, k) in c.camera.iter().enumerate() {
                    let away = (self.key_x(clip, k.tick) - x).abs();
                    if (c.start..=c.end).contains(&k.tick) && away <= best.0 {
                        best = (away, Hit::Key(KeyRef { clip, key }));
                    }
                }
            }
            return best.1;
        }
        if y < Self::CLIP_TOP {
            for (i, title) in self.titles.iter().enumerate().rev() {
                let (left, right) = (
                    title.start as f32 * self.per_tick,
                    title.end as f32 * self.per_tick,
                );
                if (left..=right).contains(&x) {
                    let edge = edge(left, right, x);
                    return edge.map_or(Hit::Title(i), |end| Hit::TitleEdge(i, end));
                }
            }
            return Hit::Ruler;
        }
        for i in (0..self.clips.len()).rev() {
            let (left, right) = (self.left(i), self.right(i));
            if !(left..=right).contains(&x) {
                continue;
            }
            return match edge(left, right, x) {
                Some(end) => Hit::Edge(i, end),
                None if y < Self::CLIP_TOP + GRIP => Hit::Grip(i),
                None => Hit::Body(i),
            };
        }
        Hit::Ruler
    }
}

/// Which end of something `x` grabs.
fn edge(left: f32, right: f32, x: f32) -> Option<bool> {
    let grab = EDGE_GRAB.min((right - left) / 3.0);
    if x - left < grab {
        Some(false)
    } else {
        (right - x < grab).then_some(true)
    }
}

/// The space round a title's text, in the text's own pixels.
pub const TITLE_PAD: f32 = 3.0;
/// How high a line of the game's font is.
pub const TITLE_LINE: f32 = 9.0;
const TITLE_MOST: f32 = 0.9;

/// A title's box as parts of the picture, and how big a pixel of its text is as a part of the
/// picture's height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBox {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

impl TitleBox {
    pub fn new([x, y, height]: [f32; 3], aspect: f32, text: f32) -> Self {
        let scale = (height / TITLE_LINE).min(aspect * TITLE_MOST / (text + TITLE_PAD * 2.0));
        let w = (text + TITLE_PAD * 2.0) * scale / aspect;
        let h = (TITLE_LINE + TITLE_PAD * 2.0) * scale;
        Self {
            left: (x - w / 2.0).clamp(0.0, (1.0 - w).max(0.0)),
            top: (y - h / 2.0).clamp(0.0, (1.0 - h).max(0.0)),
            width: w,
            height: h,
            scale,
        }
    }
    pub fn middle(&self) -> (f32, f32) {
        (self.left + self.width / 2.0, self.top + self.height / 2.0)
    }
    pub fn corners(&self) -> [(f32, f32); 4] {
        let (right, bottom) = (self.left + self.width, self.top + self.height);
        [
            (self.left, self.top),
            (right, self.top),
            (self.left, bottom),
            (right, bottom),
        ]
    }
    pub fn holds(&self, (x, y): (f32, f32)) -> bool {
        (self.left..=self.left + self.width).contains(&x)
            && (self.top..=self.top + self.height).contains(&y)
    }
    /// The lines of it that others are aligned with.
    pub fn lines(&self) -> ([f32; 3], [f32; 3]) {
        let ((x, y), [first, .., last]) = (self.middle(), self.corners());
        ([first.0, x, last.0], [first.1, y, last.1])
    }
    /// The box in a picture shown at `rect`.
    pub fn on(&self, [x, y, w, h]: Rect) -> Rect {
        [
            x + self.left * w,
            y + self.top * h,
            self.width * w,
            self.height * h,
        ]
    }
}

/// Moves the middle of something `half` wide to the nearest line of `targets` within `reach` of
/// its middle or an edge. That line, if any.
pub fn snap(middle: f32, half: f32, targets: &[f32], reach: f32) -> (f32, Option<f32>) {
    let mut best: Option<(f32, f32)> = None;
    for target in targets {
        for part in [-half, 0.0, half] {
            let gap = target - (middle + part);
            if gap.abs() <= reach && best.is_none_or(|b| gap.abs() < b.0.abs()) {
                best = Some((gap, *target));
            }
        }
    }
    (middle + best.map_or(0.0, |b| b.0), best.map(|b| b.1))
}

const NEAR: f64 = 0.05;
const MOST_STEPS: i32 = 200;

/// A point of the camera's path, and when it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathPoint {
    pub at: [f64; 3],
    pub time: f64,
}

impl PathPoint {
    pub fn speed_to(&self, to: &Self) -> f64 {
        let far: f64 = (0..3).map(|i| (to.at[i] - self.at[i]).powi(2)).sum();
        far.sqrt() / (to.time - self.time)
    }
}

/// The camera's path, broken where it cuts.
pub fn path_runs(keys: &[CameraKey], ease: CameraEase) -> Vec<Vec<PathPoint>> {
    let mut runs = Vec::new();
    let mut run: Vec<PathPoint> = Vec::new();
    let mut flush = |run: &mut Vec<PathPoint>| {
        let done = std::mem::take(run);
        if done.len() > 1 {
            runs.push(done);
        }
    };
    let near_player = |time: f64| {
        let away = |k: &&CameraKey| (f64::from(k.tick) - time).abs();
        let players = keys.iter().filter(|k| k.player);
        players
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .map(|k| k.pose)
    };
    for pair in keys.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if a.ease == KeyEase::Hold {
            flush(&mut run);
            continue;
        }
        let steps = ((b.tick - a.tick) * 2).clamp(4, MOST_STEPS);
        for i in i32::from(!run.is_empty())..=steps {
            let part = f64::from(i) / f64::from(steps);
            let time = f64::from(a.tick) + f64::from(b.tick - a.tick) * part;
            match pose_at(keys, ease, time, near_player(time)) {
                Some(pose) => run.push(PathPoint {
                    at: pose.at(),
                    time,
                }),
                None => flush(&mut run),
            }
        }
    }
    flush(&mut run);
    runs
}

/// Puts the world on a picture `width` by `height` that shows what `eye` sees.
pub struct PathView {
    eye: [f64; 3],
    /// Right, up, forward.
    axes: [[f64; 3]; 3],
    size: (f64, f64),
    scale: f64,
}

impl PathView {
    pub fn new(eye: &Pose, (width, height): (f32, f32)) -> Self {
        let [fx, fy, fz, ux, uy, uz] = eye.listener().map(f64::from);
        let (f, u) = ([fx, fy, fz], [ux, uy, uz]);
        let r = [
            f[1] * u[2] - f[2] * u[1],
            f[2] * u[0] - f[0] * u[2],
            f[0] * u[1] - f[1] * u[0],
        ];
        let height = f64::from(height);
        Self {
            eye: eye.at(),
            axes: [r, u, f],
            size: (f64::from(width), height),
            scale: height / 2.0 / (f64::from(eye.fov) / 2.0).to_radians().tan(),
        }
    }
    fn seen(&self, at: [f64; 3]) -> [f64; 3] {
        self.axes
            .map(|axis| (0..3).map(|i| (at[i] - self.eye[i]) * axis[i]).sum())
    }
    fn screen(&self, [x, y, z]: [f64; 3]) -> (f32, f32) {
        (
            (self.size.0 / 2.0 + x / z * self.scale) as f32,
            (self.size.1 / 2.0 - y / z * self.scale) as f32,
        )
    }
    pub fn point(&self, at: [f64; 3]) -> Option<(f32, f32)> {
        let seen = self.seen(at);
        (seen[2] > NEAR).then(|| self.screen(seen))
    }
    /// The part of a line that is in front of the eye.
    pub fn line(&self, a: [f64; 3], b: [f64; 3]) -> Option<[(f32, f32); 2]> {
        let (mut a, mut b) = (self.seen(a), self.seen(b));
        if a[2] <= NEAR && b[2] <= NEAR {
            return None;
        }
        let cut = |behind: [f64; 3], front: [f64; 3]| {
            let t = (NEAR - behind[2]) / (front[2] - behind[2]);
            [0, 1, 2].map(|i| behind[i] + (front[i] - behind[i]) * t)
        };
        if a[2] <= NEAR {
            a = cut(a, b);
        } else if b[2] <= NEAR {
            b = cut(b, a);
        }
        Some([self.screen(a), self.screen(b)])
    }
}

/// Blue for the slowest to red for the fastest.
pub fn speed_colour(part: f64) -> u32 {
    let hue = (1.0 - part.clamp(0.0, 1.0)) as f32 * 240.0;
    let channel = |n: f32| {
        let k = (n + hue / 60.0) % 6.0;
        let v = 1.0 - 0.85 * k.min(4.0 - k).clamp(0.0, 1.0);
        (v * 255.0).round() as u32
    };
    0xFF00_0000 | channel(5.0) << 16 | channel(3.0) << 8 | channel(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clips() -> Vec<Clip> {
        vec![Clip::new("a", 0, 100), Clip::new("b", 50, 150)]
    }

    #[test]
    fn a_clip_is_grabbed_by_its_parts() {
        let clips = clips();
        let lanes = Lanes::new(&clips, &[], 2.0);
        let top = Lanes::CLIP_TOP;
        assert_eq!(lanes.hit((100.0, 3.0)), Hit::Ruler);
        assert_eq!(lanes.hit((100.0, top + 3.0)), Hit::Grip(0));
        assert_eq!(lanes.hit((100.0, top + 40.0)), Hit::Body(0));
        assert_eq!(lanes.hit((2.0, top + 40.0)), Hit::Edge(0, false));
        // Where two clips meet the later one is grabbed, just before it the earlier one.
        assert_eq!(lanes.hit((201.0, top + 40.0)), Hit::Edge(1, false));
        assert_eq!(lanes.hit((197.0, top + 40.0)), Hit::Edge(0, true));
        assert_eq!(lanes.hit((500.0, top + 40.0)), Hit::Ruler);
    }

    #[test]
    fn short_clips_keep_a_body() {
        let clips = vec![Clip::new("a", 0, 9)];
        let lanes = Lanes::new(&clips, &[], 1.0);
        assert_eq!(lanes.hit((4.5, Lanes::CLIP_TOP + 40.0)), Hit::Body(0));
    }

    #[test]
    fn titles_and_keys_have_lanes_of_their_own() {
        let mut clips = clips();
        clips[1].camera = vec![
            CameraKey::new(60, Pose::default()),
            CameraKey::new(400, Pose::default()),
        ];
        let titles = [Title::new("a", 10, 60), Title::new("b", 40, 80)];
        let lanes = Lanes::new(&clips, &titles, 2.0);
        assert_eq!(lanes.hit((100.0, RULER + 2.0)), Hit::Title(1));
        assert_eq!(lanes.hit((21.0, RULER + 2.0)), Hit::TitleEdge(0, false));
        let y = Lanes::CAMERA_TOP + 4.0;
        assert_eq!(lanes.hit((223.0, y)), Hit::Key(KeyRef { clip: 1, key: 0 }));
        assert_eq!(lanes.hit((240.0, y)), Hit::Ruler);
    }

    #[test]
    fn the_blade_cuts_only_inside_a_clip() {
        let clips = clips();
        let lanes = Lanes::new(&clips, &[], 2.0);
        assert_eq!(lanes.cut_x((101.0, Lanes::CLIP_TOP + 40.0)), Some(100.0));
        assert_eq!(lanes.cut_x((101.0, 2.0)), None);
        assert_eq!((lanes.slot_at(90.0), lanes.slot_at(110.0)), (0, 1));
    }

    #[test]
    fn a_title_stays_in_the_picture() {
        let b = TitleBox::new([0.0, 1.0, 0.09], 2.0, 94.0);
        assert!((b.scale - 0.01).abs() < 1e-6);
        assert!(b.left == 0.0 && (b.width - 0.5).abs() < 1e-6);
        assert!((b.top + b.height - 1.0).abs() < 1e-6);
        // A long one is made smaller.
        let long = TitleBox::new([0.5, 0.5, 0.09], 1.0, 994.0);
        assert!((long.width - 0.9).abs() < 1e-5);
    }

    #[test]
    fn a_title_snaps_to_the_nearest_line() {
        assert_eq!(snap(0.49, 0.1, &[0.0, 0.5, 1.0], 0.02), (0.5, Some(0.5)));
        let (at, line) = snap(0.105, 0.1, &[0.0, 0.5, 1.0], 0.02);
        assert!((at - 0.1).abs() < 1e-6 && line == Some(0.0));
        assert_eq!(snap(0.3, 0.1, &[0.0, 0.5], 0.02), (0.3, None));
    }

    #[test]
    fn a_path_breaks_at_a_cut() {
        let key = |tick, x| CameraKey::new(tick, Pose::new([x, 0.0, 0.0], 0.0, 0.0));
        let mut keys = vec![key(0, 0.0), key(10, 10.0), key(20, 20.0)];
        assert_eq!(path_runs(&keys, CameraEase::Linear).len(), 1);
        let run = &path_runs(&keys, CameraEase::Linear)[0];
        assert!((run[0].speed_to(&run[1]) - 1.0).abs() < 1e-6);
        keys[0].ease = KeyEase::Hold;
        let runs = path_runs(&keys, CameraEase::Linear);
        assert_eq!((runs.len(), runs[0][0].time), (1, 10.0));
    }

    #[test]
    fn what_is_ahead_is_in_the_middle_of_the_picture() {
        let view = PathView::new(&Pose::new([0.0; 3], 0.0, 0.0), (200.0, 100.0));
        // South, which is where a yaw of 0 looks.
        let (x, y) = view.point([0.0, 0.0, 5.0]).unwrap();
        assert!((x - 100.0).abs() < 1e-3 && (y - 50.0).abs() < 1e-3);
        // West is right of it, and up is up.
        let (x, y) = view.point([-1.0, 1.0, 5.0]).unwrap();
        assert!(x > 100.0 && y < 50.0);
        assert_eq!(view.point([0.0, 0.0, -5.0]), None);
        assert!(view.line([0.0, 0.0, -5.0], [0.0, 0.0, 5.0]).is_some());
        assert!(view.line([0.0, 0.0, -5.0], [0.0, 0.0, -1.0]).is_none());
    }

    #[test]
    fn slow_is_blue_and_fast_is_red() {
        assert_eq!(speed_colour(0.0), 0xFF26_26FF);
        assert_eq!(speed_colour(1.0), 0xFFFF_2626);
    }
}
