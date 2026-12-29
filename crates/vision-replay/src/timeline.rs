//! What the editor puts together: clips of recordings in a row, titles over them, and the edits.
//! Clips are immutable values in a list; every edit answers a new list.
use crate::{
    camera::{self, CameraEase, CameraKey},
    file::Clip as Span,
};
use serde::{Deserialize, Serialize};

pub const TICKS_PER_SECOND: i32 = 20;
pub const MIN_FRAME_RATE: i32 = 24;
pub const MAX_FRAME_RATE: i32 = 9999;
/// Above this a player's screen hardly shows more.
pub const SMOOTH_FRAME_RATE: i32 = 120;
pub const SPEEDS: [f32; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];
pub const DEFAULT_TITLE_HEIGHT: f32 = 0.06;
pub const TITLE_HEIGHTS: (f32, f32) = (0.02, 0.25);
const MIN_CLIP_TICKS: i32 = 1;

/// A stretch of a recording on the timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Clip {
    pub file: String,
    /// Ticks of the recording.
    pub start: i32,
    pub end: i32,
    pub speed: f32,
    /// Ticks of the timeline, as the other two.
    pub fade_in: i32,
    pub fade_out: i32,
    /// How far the next clip begins under the end of this one.
    pub crossfade: i32,
    pub camera: Vec<CameraKey>,
    pub camera_ease: CameraEase,
    /// Motion blur leaves this clip out.
    pub skip_blur: bool,
}

impl Default for Clip {
    fn default() -> Self {
        Self::new("", 0, 0)
    }
}

impl Clip {
    pub fn new(file: impl Into<String>, start: i32, end: i32) -> Self {
        Self {
            file: file.into(),
            start,
            end,
            speed: 1.0,
            fade_in: 0,
            fade_out: 0,
            crossfade: 0,
            camera: Vec::new(),
            camera_ease: CameraEase::Smooth,
            skip_blur: false,
        }
    }
    /// In the recording.
    pub const fn length(&self) -> i32 {
        self.end - self.start
    }
    pub fn last_playable(&self) -> i32 {
        (self.end - 1).max(self.start)
    }
    /// On the timeline.
    pub fn duration(&self) -> i32 {
        if self.speed == 1.0 {
            self.length()
        } else {
            (f64::from(self.length()) / f64::from(self.speed)).ceil() as i32
        }
    }
    pub fn source_tick(&self, offset: i32) -> i32 {
        let passed = (f64::from(offset) * f64::from(self.speed)) as i32;
        self.start + passed.clamp(0, self.length().max(0))
    }
    pub fn timeline_offset(&self, tick: i32) -> i32 {
        let passed = (f64::from(tick - self.start) / f64::from(self.speed)) as i32;
        passed.clamp(0, self.duration().max(0))
    }
    pub fn shown_camera(&self) -> impl Iterator<Item = &CameraKey> {
        self.camera
            .iter()
            .filter(|k| (self.start..=self.end).contains(&k.tick))
    }
    /// As read from a project file: nothing in it breaks the arithmetic above.
    fn sane(mut self) -> Self {
        if !SPEEDS.contains(&self.speed) {
            self.speed = 1.0;
        }
        self.end = self.end.max(self.start);
        self.camera.sort_by_key(|k| k.tick);
        self.camera.dedup_by_key(|k| k.tick);
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleBackground {
    #[default]
    Box,
    Rounded,
    None,
}

impl TitleBackground {
    pub const ALL: [Self; 3] = [Self::Box, Self::Rounded, Self::None];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Box => "Box",
            Self::Rounded => "Rounded",
            Self::None => "None",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Title {
    pub text: String,
    pub start: i32,
    pub end: i32,
    /// The middle of it, of the picture's width and height.
    pub x: f32,
    pub y: f32,
    /// Of the picture's.
    pub height: f32,
    pub background: TitleBackground,
    /// 0xAARRGGBB.
    pub color: u32,
}

impl Default for Title {
    fn default() -> Self {
        Self::new("", 0, 0)
    }
}

impl Title {
    pub fn new(text: impl Into<String>, start: i32, end: i32) -> Self {
        Self {
            text: text.into(),
            start,
            end,
            x: 0.5,
            y: 0.9,
            height: DEFAULT_TITLE_HEIGHT,
            background: TitleBackground::Box,
            color: 0xFFFF_FFFF,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub clips: Vec<Clip>,
    pub titles: Vec<Title>,
    /// The part of the timeline that is exported; all of it when none.
    pub range: Option<Span>,
}

impl Project {
    pub fn sane(mut self) -> Self {
        self.clips = self.clips.into_iter().map(Clip::sane).collect();
        self
    }
}

pub fn export_range(project: &Project) -> Span {
    let total = total(&project.clips);
    let all = Span::new(0, total);
    let Some(range) = project.range else {
        return all;
    };
    let range = Span::new(range.start.clamp(0, total), range.end.clamp(0, total));
    if range.start < range.end { range } else { all }
}

/// The project with only what is exported.
pub fn cropped(project: &Project) -> Project {
    let clips = &project.clips;
    let range = export_range(project);
    let (Some(first), Some(last)) = (locate(clips, range.start), locate(clips, range.end - 1))
    else {
        return project.clone();
    };
    if range == Span::new(0, total(clips)) {
        return project.clone();
    }
    let starts = starts(clips);
    let kept = (first.index..=last.index).map(|i| {
        let clip = &clips[i];
        let from = if i == first.index {
            range.start - starts[i]
        } else {
            0
        };
        let to = if i == last.index {
            range.end - starts[i]
        } else {
            clip.duration()
        };
        let whole = to >= clip.duration();
        Clip {
            start: clip.source_tick(from),
            end: clip.source_tick(to),
            fade_in: if from == 0 { clip.fade_in } else { 0 },
            fade_out: if whole { clip.fade_out } else { 0 },
            crossfade: if whole { clip.crossfade } else { 0 },
            ..clip.clone()
        }
    });
    let titles = project
        .titles
        .iter()
        .filter(|t| t.end > range.start && t.start < range.end)
        .map(|t| Title {
            start: t.start.max(range.start) - range.start,
            end: t.end.min(range.end) - range.start,
            ..t.clone()
        });
    Project {
        clips: kept.filter(|c| c.length() > 0).collect(),
        titles: titles.collect(),
        range: None,
    }
}

/// A place on the timeline: which clip, and how far into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Located {
    pub index: usize,
    pub offset: i32,
}

/// How long clip `index` and the next one show at once.
pub fn overlap(clips: &[Clip], index: usize) -> i32 {
    match clips.get(index..) {
        Some([clip, next, ..]) => clip
            .crossfade
            .min(clip.duration() / 2)
            .min(next.duration() / 2),
        _ => 0,
    }
}

pub fn starts(clips: &[Clip]) -> Vec<i32> {
    let mut at = 0;
    clips
        .iter()
        .enumerate()
        .map(|(i, clip)| {
            let start = at;
            at += clip.duration() - overlap(clips, i);
            start
        })
        .collect()
}

pub fn total(clips: &[Clip]) -> i32 {
    start_time(clips, clips.len())
}

/// Where clip `index` begins, or the end of the timeline.
pub fn start_time(clips: &[Clip], index: usize) -> i32 {
    match starts(clips).get(index) {
        Some(start) => *start,
        None => clips
            .last()
            .map_or(0, |last| starts(clips)[clips.len() - 1] + last.duration()),
    }
}

pub fn locate(clips: &[Clip], time: i32) -> Option<Located> {
    let starts = starts(clips);
    let last = clips.len().checked_sub(1)?;
    let index = (0..last).find(|i| time < starts[i + 1]).unwrap_or(last);
    let mut offset = (time - starts[index]).max(0);
    if index == last {
        offset = offset.min(clips[last].duration());
    }
    Some(Located { index, offset })
}

/// The clip under `time` in two there.
pub fn split(clips: &[Clip], time: i32) -> Vec<Clip> {
    let mut out = clips.to_vec();
    let Some(at) = locate(clips, time) else {
        return out;
    };
    let clip = &clips[at.index];
    let cut = clip.source_tick(at.offset);
    if cut <= clip.start || cut >= clip.end {
        return out;
    }
    out[at.index] = Clip {
        end: cut,
        fade_out: 0,
        crossfade: 0,
        ..clip.clone()
    };
    out.insert(
        at.index + 1,
        Clip {
            start: cut,
            fade_in: 0,
            ..clip.clone()
        },
    );
    out
}

/// The camera keys that move clip `index`: its own, those of the clips it was cut from, and the
/// speed the clip before hands over when both keep their momentum.
pub fn linked(clips: &[Clip], index: usize) -> Vec<CameraKey> {
    let joined =
        |i: usize| clips[i].file == clips[i + 1].file && clips[i].end == clips[i + 1].start;
    let (mut first, mut last) = (index, index);
    while first > 0 && joined(first - 1) {
        first -= 1;
    }
    while last + 1 < clips.len() && joined(last) {
        last += 1;
    }
    let clip = &clips[index];
    let span = clips[first].start..=clips[last].end;
    let mut keys = if first == last {
        clip.camera.clone()
    } else {
        let mut keys: Vec<CameraKey> = clip.shown_camera().copied().collect();
        let others = (first..=last).filter(|i| *i != index);
        let others = others.flat_map(|i| clips[i].shown_camera());
        let outside = clip.camera.iter().filter(|k| !span.contains(&k.tick));
        for key in others.chain(outside) {
            if !keys.iter().any(|k| k.tick == key.tick) {
                keys.push(*key);
            }
        }
        keys.sort_by_key(|k| k.tick);
        keys
    };
    let momentum = CameraEase::Momentum;
    let Some(before) = first.checked_sub(1).map(|i| &clips[i]) else {
        return keys;
    };
    if before.camera_ease != momentum || clip.camera_ease != momentum {
        return keys;
    }
    let Some(head) = keys.first_mut() else {
        return keys;
    };
    if head.player || head.tick < *span.start() {
        return keys;
    }
    let before_keys = linked(clips, first - 1);
    if let Some(end) = before_keys.last() {
        let exit = f64::from(before.end.min(end.tick));
        let scale = f64::from(before.speed) / f64::from(clips[first].speed);
        head.velocity = camera::velocity(&before_keys, momentum, exit, scale);
    }
    keys
}

/// `clip` without `spans` of its recording: what "Cut menus" does.
pub fn without(clip: &Clip, spans: &[Span]) -> Vec<Clip> {
    let mut spans = spans.to_vec();
    spans.sort_by_key(|s| s.start);
    let mut pieces = Vec::new();
    let mut cursor = clip.start;
    for span in spans {
        if span.end <= cursor || span.start >= clip.end {
            continue;
        }
        if span.start > cursor {
            pieces.push(Span::new(cursor, span.start));
        }
        cursor = cursor.max(span.end);
    }
    if cursor < clip.end {
        pieces.push(Span::new(cursor, clip.end));
    }
    let last = pieces.len().saturating_sub(1);
    let piece = |(i, piece): (usize, Span)| Clip {
        start: piece.start,
        end: piece.end,
        fade_in: if i == 0 { clip.fade_in } else { 0 },
        fade_out: if i == last { clip.fade_out } else { 0 },
        crossfade: if i == last { clip.crossfade } else { 0 },
        ..clip.clone()
    };
    pieces.into_iter().enumerate().map(piece).collect()
}

/// `items` with the one at `from` put in before what is at `slot`.
pub fn moved<T: Clone>(items: &[T], from: usize, slot: usize) -> Vec<T> {
    let mut items = items.to_vec();
    let target = if slot > from { slot - 1 } else { slot };
    let item = items.remove(from);
    items.insert(target.min(items.len()), item);
    items
}

pub fn edit_before(clips: &[Clip], time: i32) -> i32 {
    let before = starts(clips).into_iter().rev().find(|s| *s < time);
    before.unwrap_or(0)
}

pub fn edit_after(clips: &[Clip], time: i32) -> i32 {
    let after = starts(clips).into_iter().find(|s| *s > time);
    after.unwrap_or_else(|| total(clips))
}

/// Which slot a drag at `x` drops into, by the middles of what is there.
pub fn drop_slot(middles: impl IntoIterator<Item = f32>, x: f32) -> usize {
    middles.into_iter().filter(|m| *m <= x).count()
}

/// Clip `index` begins at `tick` of its recording, which begins at `first`.
pub fn trim_start(clips: &[Clip], index: usize, tick: i32, first: i32) -> Vec<Clip> {
    let mut clips = clips.to_vec();
    let clip = &mut clips[index];
    clip.start = tick.max(first).min(clip.end - MIN_CLIP_TICKS);
    clips
}

/// Clip `index` ends at `tick` of its recording, which ends at `last`.
pub fn trim_end(clips: &[Clip], index: usize, tick: i32, last: i32) -> Vec<Clip> {
    let mut clips = clips.to_vec();
    let clip = &mut clips[index];
    clip.end = tick.min(last).max(clip.start + MIN_CLIP_TICKS);
    clips
}

/// How black the picture is at `time`, 0 to 1.
pub fn fade_amount(clips: &[Clip], time: i32) -> f32 {
    let Some(at) = locate(clips, time) else {
        return 0.0;
    };
    let clip = &clips[at.index];
    let dark = |left: i32, fade: i32| {
        if left < fade {
            1.0 - left as f32 / fade as f32
        } else {
            0.0
        }
    };
    dark(at.offset, clip.fade_in)
        .max(dark(clip.duration() - at.offset, clip.fade_out))
        .clamp(0.0, 1.0)
}

pub fn titles_at(titles: &[Title], time: i32) -> impl Iterator<Item = &Title> {
    titles
        .iter()
        .filter(move |t| (t.start..t.end).contains(&time))
}

/// The projects before and after this one.
#[derive(Clone, Debug, Default)]
pub struct History {
    undo: Vec<Project>,
    redo: Vec<Project>,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// A recording was deleted: no undo brings its clips back.
    pub fn forget(&mut self, file: &str) {
        for project in self.undo.iter_mut().chain(&mut self.redo) {
            project.clips.retain(|c| c.file != file);
        }
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn push(&mut self, project: Project) {
        self.undo.push(project);
        self.redo.clear();
    }
    pub fn undo(&mut self, current: Project) -> Option<Project> {
        let project = self.undo.pop()?;
        self.redo.push(current);
        Some(project)
    }
    pub fn redo(&mut self, current: Project) -> Option<Project> {
        let project = self.redo.pop()?;
        self.undo.push(current);
        Some(project)
    }
}

pub fn format_time(ticks: i32) -> String {
    let seconds = ticks / TICKS_PER_SECOND;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn format_timecode(ticks: i32) -> String {
    let hundredths = ticks % TICKS_PER_SECOND * 100 / TICKS_PER_SECOND;
    format!("{}.{hundredths:02}", format_time(ticks))
}

pub fn format_speed(speed: f32) -> String {
    format!("{}×", speed.to_string().trim_start_matches('0'))
}

pub fn clamp_frame_rate(fps: i32) -> i32 {
    fps.clamp(MIN_FRAME_RATE, MAX_FRAME_RATE)
}

/// A frame of the shape `wide`:`tall` whose short edge is `short`; encoders need even sizes.
pub fn frame_size(wide: i32, tall: i32, short: i32) -> (i32, i32) {
    let scale = f64::from(short) / f64::from(wide.min(tall));
    let even = |side: i32| (f64::from(side) * scale / 2.0).round() as i32 * 2;
    (even(wide), even(tall))
}

/// The part of the window's width an export of another shape shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub u0: f32,
    pub u1: f32,
    pub aspect: f32,
}

pub fn preview_crop(window: f32, export: f32) -> Crop {
    if export >= window {
        return Crop {
            u0: 0.0,
            u1: 1.0,
            aspect: window,
        };
    }
    let margin = (1.0 - export / window) / 2.0;
    Crop {
        u0: margin,
        u1: 1.0 - margin,
        aspect: export,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Pose, pose_at};

    fn a() -> Clip {
        Clip::new("a", 100, 200)
    }
    fn b() -> Clip {
        Clip::new("b", 0, 50)
    }
    fn c() -> Clip {
        Clip::new("a", 300, 340)
    }
    fn fast(speed: f32) -> Clip {
        Clip { speed, ..a() }
    }
    fn at(index: usize, offset: i32) -> Option<Located> {
        Some(Located { index, offset })
    }

    #[test]
    fn a_time_is_in_a_clip() {
        let clips = [a(), b()];
        for (time, place) in [
            (0, at(0, 0)),
            (100, at(1, 0)),
            (149, at(1, 49)),
            (150, at(1, 50)),
        ] {
            assert_eq!(locate(&clips, time), place);
        }
        assert_eq!(locate(&[], 0), None);
    }

    #[test]
    fn splitting_cuts_the_clip_under_the_playhead() {
        let halves = [Clip::new("a", 100, 140), Clip::new("a", 140, 200), b()];
        assert_eq!(split(&[a(), b()], 40), halves);
        assert_eq!(total(&halves), 150);
        // Never into nothing.
        assert_eq!(split(&[a()], 0), [a()]);
        assert_eq!(split(&[a()], 100), [a()]);
        assert_eq!(
            split(&[a()], 1),
            [Clip::new("a", 100, 101), Clip::new("a", 101, 200)]
        );
        assert_eq!(
            split(&[a()], 99),
            [Clip::new("a", 100, 199), Clip::new("a", 199, 200)]
        );
        let whole = Clip {
            fade_in: 10,
            fade_out: 10,
            crossfade: 20,
            ..fast(2.0)
        };
        let left = Clip {
            end: 120,
            fade_out: 0,
            crossfade: 0,
            ..whole.clone()
        };
        let right = Clip {
            start: 120,
            fade_in: 0,
            ..whole.clone()
        };
        assert_eq!(split(&[whole], 10), [left, right]);
    }

    #[test]
    fn cropping_keeps_only_what_is_exported() {
        let title = Title::new("t", 90, 130);
        let first = Clip {
            fade_in: 5,
            fade_out: 5,
            ..a()
        };
        let second = Clip { fade_out: 5, ..b() };
        let ranged = |start, end| Project {
            clips: vec![first.clone(), second.clone()],
            titles: vec![title.clone()],
            range: Some(Span::new(start, end)),
        };
        let out = cropped(&ranged(80, 120));
        let tail = Clip {
            fade_out: 5,
            ..Clip::new("a", 180, 200)
        };
        assert_eq!(out.clips, [tail, Clip::new("b", 0, 20)]);
        let shifted = Title {
            start: 10,
            end: 40,
            ..title.clone()
        };
        assert_eq!(out.titles, [shifted]);
        assert_eq!(total(&out.clips), 40);
        assert_eq!(cropped(&ranged(0, 150)).clips, ranged(0, 150).clips);
        assert_eq!(export_range(&ranged(120, 120)), Span::new(0, 150));
        assert_eq!(export_range(&ranged(80, 999)), Span::new(80, 150));
    }

    #[test]
    fn speed_changes_a_clips_length_on_the_timeline() {
        let (slow, fast) = (fast(0.5), fast(2.0));
        assert_eq!((slow.duration(), fast.duration()), (200, 50));
        assert_eq!((slow.source_tick(100), fast.source_tick(25)), (150, 150));
        assert_eq!(
            (slow.timeline_offset(150), fast.source_tick(999)),
            (100, 200)
        );
        assert_eq!(total(&[slow.clone(), b()]), 250);
        assert_eq!(locate(&[slow, b()], 200), at(1, 0));
    }

    #[test]
    fn crossfades_lay_clips_over_each_other() {
        let faded = |crossfade| [Clip { crossfade, ..a() }, b()];
        let clips = faded(20);
        assert_eq!((start_time(&clips, 1), total(&clips)), (80, 130));
        assert_eq!(
            (locate(&clips, 79), locate(&clips, 80)),
            (at(0, 79), at(1, 0))
        );
        assert_eq!((overlap(&faded(999), 0), overlap(&clips, 1)), (25, 0));
        assert_eq!(edit_after(&clips, 0), 80);
    }

    #[test]
    fn cutting_menus_keeps_the_effects_on_the_outer_pieces() {
        let clip = Clip {
            fade_in: 10,
            fade_out: 5,
            crossfade: 20,
            ..a()
        };
        let cuts = [(150, 160), (120, 130), (0, 5), (190, 400)].map(|(a, b)| Span::new(a, b));
        let bare = Clip {
            fade_in: 0,
            fade_out: 0,
            crossfade: 0,
            ..clip.clone()
        };
        let pieces = [
            Clip {
                end: 120,
                fade_in: 10,
                ..bare.clone()
            },
            Clip {
                start: 130,
                end: 150,
                ..bare
            },
            Clip {
                start: 160,
                end: 190,
                fade_in: 0,
                ..clip.clone()
            },
        ];
        assert_eq!(without(&clip, &cuts), pieces);
        assert_eq!(
            without(&clip, &[Span::new(0, 50)]),
            std::slice::from_ref(&clip)
        );
        assert_eq!(without(&clip, &[Span::new(0, 500)]), []);
    }

    #[test]
    fn fades_darken_the_edges_of_a_clip() {
        let clips = [Clip {
            fade_in: 20,
            fade_out: 10,
            ..a()
        }];
        for (time, dark) in [(0, 1.0), (10, 0.5), (50, 0.0), (95, 0.5)] {
            assert_eq!(fade_amount(&clips, time), dark);
        }
    }

    #[test]
    fn a_projects_file_is_made_sane() {
        let text = r#"{"clips":[{"file":"a","start":100,"end":200,"speed":0.0}]}"#;
        let project: Project = serde_json::from_str(text).unwrap();
        assert_eq!(project.sane().clips, [a()]);
        let kept = Project {
            clips: vec![fast(2.0)],
            ..Project::default()
        };
        let text = serde_json::to_string(&kept).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&text).unwrap().sane(), kept);
    }

    #[test]
    fn a_move_drops_into_the_named_slot() {
        let clips = [a(), b(), c()];
        for (from, slot, order) in [
            (0, 3, [b(), c(), a()]),
            (2, 0, [c(), a(), b()]),
            (0, 2, [b(), a(), c()]),
            (1, 1, clips.clone()),
            (1, 2, clips.clone()),
        ] {
            assert_eq!(moved(&clips, from, slot), order);
        }
        for (x, slot) in [(5.0, 0), (10.0, 1), (60.0, 2), (95.0, 3)] {
            assert_eq!(drop_slot([10.0, 50.0, 90.0], x), slot);
        }
    }

    #[test]
    fn deleting_a_recording_clears_it_from_undo_and_redo() {
        let of = |clips: &[Clip]| Project {
            clips: clips.to_vec(),
            ..Project::default()
        };
        let mut history = History::default();
        history.push(of(&[a(), b()]));
        history.push(of(&[b()]));
        assert_eq!(history.undo(of(&[a(), c()])), Some(of(&[b()])));
        history.forget("a");
        assert_eq!(history.undo(of(&[b()])), Some(of(&[b()])));
        for _ in 0..2 {
            let again = history.redo(Project::default()).unwrap();
            assert!(again.clips.iter().all(|c| c.file != "a"));
        }
    }

    #[test]
    fn history_walks_both_ways_and_an_edit_ends_redo() {
        let one = Project {
            clips: vec![a()],
            ..Project::default()
        };
        let two = Project::default();
        let mut history = History::default();
        history.push(one.clone());
        assert_eq!(history.undo(two.clone()), Some(one.clone()));
        assert_eq!(history.redo(one.clone()), Some(two.clone()));
        history.undo(two);
        history.push(one);
        assert!(!history.can_redo() && history.can_undo());
    }

    #[test]
    fn edit_points_are_where_clips_meet() {
        let clips = [a(), b()];
        for (time, before) in [(50, 0), (120, 100), (100, 0)] {
            assert_eq!(edit_before(&clips, time), before);
        }
        assert_eq!(
            (edit_after(&clips, 50), edit_after(&clips, 100)),
            (100, 150)
        );
        assert_eq!((edit_before(&[], 0), edit_after(&[], 0)), (0, 0));
    }

    #[test]
    fn trimming_stays_inside_the_recording_and_keeps_a_tick() {
        assert_eq!(trim_start(&[a()], 0, 40, 90), [Clip::new("a", 90, 200)]);
        assert_eq!(trim_start(&[a()], 0, 500, 0), [Clip::new("a", 199, 200)]);
        assert_eq!(trim_end(&[a()], 0, 900, 250), [Clip::new("a", 100, 250)]);
        assert_eq!(trim_end(&[a()], 0, 0, 250), [Clip::new("a", 100, 101)]);
    }

    #[test]
    fn frames_keep_their_shape_and_stay_even() {
        assert_eq!(frame_size(16, 9, 1080), (1920, 1080));
        assert_eq!(frame_size(9, 16, 1080), (1080, 1920));
        assert_eq!(frame_size(1, 1, 720), (720, 720));
        assert_eq!(frame_size(4, 3, 720), (960, 720));
        assert_eq!(frame_size(21, 9, 1081).0 % 2, 0);
        let wide = 16.0 / 9.0;
        let vertical = preview_crop(wide, 9.0 / 16.0);
        assert_eq!(vertical.aspect, 9.0 / 16.0);
        assert!((vertical.u0 + vertical.u1 - 1.0).abs() < 1e-4 && vertical.u0 > 0.3);
        let whole = preview_crop(wide, 21.0 / 9.0);
        assert_eq!((whole.u0, whole.u1, whole.aspect), (0.0, 1.0, wide));
    }

    #[test]
    fn times_and_speeds_read_well() {
        assert_eq!(
            (format_time(19), format_time(1680)),
            ("0:00".into(), "1:24".into())
        );
        assert_eq!(format_timecode(1690), "1:24.50");
        let speeds = SPEEDS.map(format_speed);
        assert_eq!(speeds, [".25×", ".5×", "1×", "2×", "4×"]);
    }

    fn key(tick: i32, x: f64, yaw: f32) -> CameraKey {
        CameraKey::new(tick, Pose::new([x, 0.0, 0.0], yaw, 0.0))
    }

    #[test]
    fn a_cut_clips_camera_runs_on_through_the_cut() {
        let keyed = |clip: Clip, ticks: &[i32]| Clip {
            camera: ticks.iter().map(|t| key(*t, f64::from(*t), 0.0)).collect(),
            ..clip
        };
        let clips = [
            keyed(Clip::new("a", 100, 150), &[110, 140]),
            keyed(Clip::new("a", 150, 200), &[160, 190]),
            keyed(c(), &[320]),
        ];
        let ticks = |i| linked(&clips, i).iter().map(|k| k.tick).collect::<Vec<_>>();
        assert_eq!(ticks(0), [110, 140, 160, 190]);
        assert_eq!(ticks(1), [110, 140, 160, 190]);
        assert_eq!(ticks(2), [320]);
    }

    #[test]
    fn momentum_carries_into_the_next_recording() {
        let momentum = CameraEase::Momentum;
        let left = Clip {
            camera: vec![key(0, 0.0, 170.0), key(20, 40.0, -170.0)],
            camera_ease: momentum,
            ..Clip::new("a", 0, 20)
        };
        let right = Clip {
            speed: 2.0,
            camera: vec![key(100, 500.0, 0.0), key(120, 510.0, 0.0)],
            camera_ease: momentum,
            ..Clip::new("b", 100, 120)
        };
        let keys = linked(&[left.clone(), right.clone()], 1);
        let velocity = keys[0].velocity.unwrap();
        assert!((velocity.x - 1.0).abs() < 1e-6 && (velocity.yaw - 0.5).abs() < 1e-3);
        let x = pose_at(&keys, momentum, 100.001, None).unwrap().x;
        assert!(((x - 500.0) / 0.001 - 1.0).abs() < 1e-2);
        let other = |clip: &Clip, camera_ease| Clip {
            camera_ease,
            ..clip.clone()
        };
        let smooth = [left.clone(), other(&right, CameraEase::Smooth)];
        assert_eq!(linked(&smooth, 1)[0].velocity, None);
        let linear = [other(&left, CameraEase::Linear), right];
        assert_eq!(linked(&linear, 1)[0].velocity, None);
    }
}
