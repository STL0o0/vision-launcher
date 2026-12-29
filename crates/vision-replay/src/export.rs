//! What a video is made with, and when its frames, ticks and sounds are.
use crate::{
    camera::{CameraEase, CameraKey},
    ffmpeg::{self, ColorFormat, Container, VideoEncoder},
    timeline::{self, Project, TICKS_PER_SECOND, TitleBackground},
};
use std::path::{Path, PathBuf};
use vision_config::choice;

pub const AUDIO_SAMPLE_RATE: u32 = 48_000;
pub const MAX_PRE_ROLL_TICKS: i32 = 40;
/// Slower than a tick would show each of them on less than one frame.
pub const LEAST_FPS: u32 = 20;
const MIN_NANOS_PER_TICK: u64 = 50_000_000;
const NANOS_PER_SECOND: u64 = 1_000_000_000;

/// A title of one part, in seconds of it.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleSpan {
    pub text: String,
    pub from: f32,
    pub to: f32,
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub background: TitleBackground,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportSettings {
    pub size: [u32; 2],
    pub fps: u32,
    /// Seconds.
    pub keyframe_interval: f32,
    pub encoder: VideoEncoder,
    pub quality: u32,
    pub color_format: ColorFormat,
    pub container: Container,
    pub extra_args: String,
    pub audio: bool,
    pub hud: bool,
    pub hand: bool,
    pub preview: bool,
    pub ffmpeg_path: String,
    pub output: PathBuf,
    pub auto_encoder: bool,
    pub speed: f32,
    /// Seconds, as the other.
    pub fade_in: f32,
    pub fade_out: f32,
    pub titles: Vec<TitleSpan>,
    pub blur_samples: u32,
    /// Of a frame's time, up to 1.
    pub shutter: f32,
    /// 0 goes by `quality`.
    pub video_bitrate: u64,
    pub camera: Vec<CameraKey>,
    pub camera_ease: CameraEase,
    /// Which of several this is.
    pub part: Option<String>,
    /// Nothing is heard of what comes before the first frame. Off when this goes on where the
    /// part before ended.
    pub quiet_lead_in: bool,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            size: [1920, 1080],
            fps: 60,
            keyframe_interval: 2.0,
            encoder: VideoEncoder::X264,
            quality: 18,
            color_format: ColorFormat::Yuv420,
            container: Container::Mp4,
            extra_args: String::new(),
            audio: true,
            hud: true,
            hand: true,
            preview: true,
            ffmpeg_path: String::new(),
            output: PathBuf::new(),
            auto_encoder: false,
            speed: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            titles: Vec::new(),
            blur_samples: 1,
            shutter: 1.0,
            video_bitrate: 0,
            camera: Vec::new(),
            camera_ease: CameraEase::Smooth,
            part: None,
            quiet_lead_in: true,
        }
    }
}

choice! {
    pub enum SizeTarget {
        Best "best" "Best quality", Discord "discord" "20 MB (Discord)",
        NitroBasic "nitro_basic" "50 MB (Nitro Basic)",
        BoostedServer "boosted_server" "100 MB (Boosted Server)", Nitro "nitro" "1 GB (Nitro)",
    }
}

impl SizeTarget {
    pub const fn megabytes(self) -> u32 {
        match self {
            Self::Best => 0,
            Self::Discord => 20,
            Self::NitroBasic => 50,
            Self::BoostedServer => 100,
            Self::Nitro => 1000,
        }
    }
}

const SIZE_MARGIN: f64 = 0.9;
const MIN_VIDEO_BITRATE: u64 = 100_000;
const ROUGH_BITS_PER_PIXEL: f64 = 0.1;
const ROUGH_LOSSLESS_BITS_PER_PIXEL: f64 = 2.0;

impl ExportSettings {
    pub const fn render_fps(&self) -> u32 {
        self.fps * self.blur_samples
    }
    pub const fn audio_kbps(&self) -> u32 {
        if self.video_bitrate > 0 { 128 } else { 192 }
    }
    /// The whole video of `seconds` in about as many megabytes.
    pub fn sized_to(mut self, megabytes: u32, seconds: f64) -> Self {
        if megabytes == 0 || seconds <= 0.0 {
            return self;
        }
        self.video_bitrate = MIN_VIDEO_BITRATE;
        let sound = u64::from(self.audio) * u64::from(self.audio_kbps()) * 1000;
        let bits = f64::from(megabytes) * 8e6 * SIZE_MARGIN / seconds;
        self.video_bitrate = (bits as u64).saturating_sub(sound).max(MIN_VIDEO_BITRATE);
        self
    }
    /// What the disk needs for `seconds` of it and all that is made on the way.
    pub fn rough_bytes(&self, seconds: f64) -> u64 {
        let per_pixel = if self.encoder.aims() {
            ROUGH_BITS_PER_PIXEL
        } else {
            ROUGH_LOSSLESS_BITS_PER_PIXEL
        };
        let bits = if self.video_bitrate > 0 {
            self.video_bitrate as f64
        } else {
            f64::from(self.size[0]) * f64::from(self.size[1]) * f64::from(self.fps) * per_pixel
        };
        let video = (bits * seconds / 8.0) as u64;
        let pcm = f64::from(AUDIO_SAMPLE_RATE * 2 * 4) * seconds;
        video * 2 + if self.audio { pcm as u64 } else { 0 }
    }
    /// Asks ffmpeg which of the encoders do, unless the player picked one.
    pub fn with_best_encoder(mut self, ffmpeg: &Path) -> Self {
        if self.auto_encoder {
            let best = ffmpeg::best_encoder(
                &ffmpeg::supported_encoders(ffmpeg),
                self.container,
                self.color_format,
                self.video_bitrate > 0,
                |e| ffmpeg::encodes(ffmpeg, e, &self),
            );
            self.encoder = best.unwrap_or(self.encoder);
        }
        self
    }
    /// Why it can't be made on a graphics card with textures up to `largest`.
    pub fn problem(&self, total_frames: u32, largest: u32) -> Option<String> {
        let [w, h] = self.size;
        if total_frames == 0 {
            return Some("nothing to export".into());
        }
        if self.fps < LEAST_FPS {
            let fps = self.fps;
            return Some(format!(
                "the frame rate must be at least {LEAST_FPS} fps, got {fps}"
            ));
        }
        if w == 0 || h == 0 {
            return Some(format!("invalid size {w}x{h}"));
        }
        if w % 2 != 0 || h % 2 != 0 {
            return Some(format!("width and height must be even, got {w}x{h}"));
        }
        if w > largest || h > largest {
            return Some(format!(
                "this GPU supports at most {largest}x{largest}, got {w}x{h}"
            ));
        }
        ffmpeg::format_problem(self.encoder, self.container, self.color_format, false)
    }
}

/// The GUI scale that keeps the HUD as large as it is on the player's screen.
pub fn normalized_gui_scale(scale: u32, height: u32, screen_height: u32) -> u32 {
    if scale == 0 || screen_height == 0 {
        return scale;
    }
    ((scale * height) as f32 / screen_height as f32)
        .round()
        .max(1.0) as u32
}

pub fn export_frames(ticks: i32, fps: u32, speed: f32) -> u32 {
    let ticks = f64::from(ticks.max(0)) * f64::from(fps);
    (ticks / (f64::from(TICKS_PER_SECOND) * f64::from(speed))) as u32
}

pub fn fade_frames(seconds: f32, fps: u32, total: u32) -> u32 {
    ((seconds * fps as f32).round().max(0.0) as u32).min(total)
}

/// Which ticks fall on which frame.
#[derive(Clone, Debug)]
pub struct TickSchedule {
    fps: u64,
    residual: u64,
    tick: u64,
}

impl TickSchedule {
    pub const fn new(fps: u32) -> Self {
        Self {
            fps: fps as u64,
            residual: 0,
            tick: MIN_NANOS_PER_TICK * fps as u64,
        }
    }
    /// The ticks before the next frame.
    pub fn step(&mut self, nanos_per_tick: u64, speed: f32) -> u32 {
        let speed = f64::from(speed);
        let tick = (nanos_per_tick.max(MIN_NANOS_PER_TICK) as f64 / speed) as u64;
        self.tick = tick * self.fps;
        self.residual += NANOS_PER_SECOND;
        let ticks = (self.residual / self.tick).min(speed.ceil() as u64);
        if ticks > 0 {
            self.residual = (self.residual - ticks * self.tick).min(self.tick - 1);
        }
        ticks as u32
    }
    pub fn partial(&self) -> f32 {
        self.residual as f32 / self.tick as f32
    }
}

pub const fn frame_nanos(frame: u64, fps: u32) -> u64 {
    frame * NANOS_PER_SECOND / fps as u64
}

/// How many moments of sound a frame has. They add up to exactly the video's length.
pub fn audio_samples(frame: u64, fps: u32) -> u32 {
    let at = |frame: u64| frame * AUDIO_SAMPLE_RATE as u64 / fps as u64;
    (at(frame + 1) - at(frame)) as u32
}

pub fn pre_roll_frames(ticks: i32, fps: u32) -> u32 {
    ticks.clamp(0, MAX_PRE_ROLL_TICKS) as u32 * fps / TICKS_PER_SECOND as u32
}

/// The frames of a clip as they are asked for: when each is in the recording, in ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameTime {
    /// Of the recording.
    pub tick: f64,
    /// The first ones only let things settle and aren't kept.
    pub kept: bool,
}

/// When frame `frame` of the part is, counted from its first pre-roll frame.
pub fn frame_time(clip: &timeline::Clip, settings: &ExportSettings, frame: u32) -> FrameTime {
    let fps = settings.render_fps();
    let pre_roll = pre_roll_frames(clip.start, fps);
    let per_second = f64::from(TICKS_PER_SECOND);
    let seconds = |frames: u32| f64::from(frames) / f64::from(fps);
    if frame < pre_roll {
        let tick = f64::from(clip.start) - seconds(pre_roll - frame) * per_second;
        return FrameTime { tick, kept: false };
    }
    let into = seconds(frame - pre_roll) * per_second * f64::from(clip.speed);
    FrameTime {
        tick: f64::from(clip.start) + into,
        kept: true,
    }
}

/// How each clip of a project is rendered. `project` is cropped to what is exported.
pub fn part_settings(project: &Project, base: &ExportSettings, index: usize) -> ExportSettings {
    let clips = &project.clips;
    let clip = &clips[index];
    let start = timeline::start_time(clips, index);
    let seconds = |ticks: i32| ticks as f32 / TICKS_PER_SECOND as f32;
    let shown = |t: &&timeline::Title| t.end > start && t.start < start + clip.duration();
    let titles = project.titles.iter().filter(shown).map(|t| TitleSpan {
        text: t.text.clone(),
        from: seconds(t.start - start),
        to: seconds(t.end - start),
        x: t.x,
        y: t.y,
        height: t.height,
        background: t.background,
        color: t.color,
    });
    let before = index.checked_sub(1).map(|i| &clips[i]);
    ExportSettings {
        speed: clip.speed,
        fade_in: seconds(clip.fade_in),
        fade_out: seconds(clip.fade_out),
        titles: titles.collect(),
        camera: timeline::linked(clips, index),
        camera_ease: clip.camera_ease,
        blur_samples: if clip.skip_blur { 1 } else { base.blur_samples },
        part: (clips.len() > 1).then(|| format!("Rendering clip {} of {}", index + 1, clips.len())),
        quiet_lead_in: before.is_none_or(|b| b.file != clip.file || b.end != clip.start),
        ..base.clone()
    }
}

/// `text` with the player's own folder left out, for messages others may see.
pub fn hide_home(text: &str) -> String {
    let home = std::env::home_dir().unwrap_or_default();
    let home = home.to_string_lossy();
    let home = home.trim_end_matches(['/', '\\']);
    if home.len() < 2 {
        return text.into();
    }
    text.replace(home, "~")
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: [u32; 10] = [20, 24, 25, 30, 48, 50, 60, 120, 144, 240];
    const TICK: u64 = 50_000_000;

    #[test]
    fn ticks_add_up_across_tick_rates() {
        for fps in RATES {
            for nanos in [TICK, 66_666_666, 100_000_000, 1_000_000_000] {
                let mut schedule = TickSchedule::new(fps);
                let mut ticks = 0;
                for _ in 0..100_000 {
                    let step = schedule.step(nanos, 1.0);
                    assert!(step <= 1, "{fps} {nanos}");
                    ticks += u64::from(step);
                }
                let expected = 100_000 * NANOS_PER_SECOND / (u64::from(fps) * nanos);
                assert_eq!(ticks, expected, "{fps} {nanos}");
            }
        }
    }

    #[test]
    fn ticks_fall_on_their_frames() {
        let steps = |fps, nanos, speed, n: usize| {
            let mut schedule = TickSchedule::new(fps);
            (0..n)
                .map(|_| schedule.step(nanos, speed))
                .collect::<Vec<_>>()
        };
        assert_eq!(steps(20, TICK, 1.0, 100), [1; 100]);
        assert_eq!(steps(60, TICK, 1.0, 6), [0, 0, 1, 0, 0, 1]);
        assert_eq!(steps(60, 10_000_000, 1.0, 1000), steps(60, TICK, 1.0, 1000));
        assert_eq!(steps(20, TICK, 4.0, 100), [4; 100]);
        assert_eq!(steps(20, TICK, 0.25, 8), [0, 0, 0, 1, 0, 0, 0, 1]);
        assert_eq!(steps(60, TICK, 2.0, 60).iter().sum::<u32>(), 40);
    }

    #[test]
    fn the_part_of_a_tick_stays_inside_it() {
        let mut schedule = TickSchedule::new(40);
        schedule.step(TICK, 1.0);
        assert_eq!(schedule.partial(), 0.5);
        schedule.step(TICK, 1.0);
        assert_eq!(schedule.partial(), 0.0);
        let mut schedule = TickSchedule::new(60);
        for _ in 0..50 {
            schedule.step(1_000_000_000, 1.0);
        }
        for _ in 0..50 {
            assert!(schedule.step(TICK, 1.0) <= 1);
            assert!((0.0..=1.0).contains(&schedule.partial()));
        }
    }

    #[test]
    fn frames_follow_the_speed() {
        assert_eq!(export_frames(20, 60, 1.0), 60);
        assert_eq!(export_frames(20, 60, 0.5), 120);
        assert_eq!(export_frames(20, 60, 4.0), 15);
    }

    #[test]
    fn sound_and_frames_never_drift() {
        for fps in RATES {
            let samples: u64 = (0..100_000).map(|f| u64::from(audio_samples(f, fps))).sum();
            assert_eq!(samples, 100_000 * 48_000 / u64::from(fps));
            assert_eq!(frame_nanos(u64::from(fps), fps), NANOS_PER_SECOND);
            assert_eq!(
                frame_nanos(3600 * u64::from(fps), fps),
                3600 * NANOS_PER_SECOND
            );
        }
    }

    #[test]
    fn the_pre_roll_ends() {
        let frames = |ticks| pre_roll_frames(ticks, 60);
        assert_eq!([0, 10, 40, 5000].map(frames), [0, 30, 120, 120]);
    }

    #[test]
    fn size_targets_leave_room_for_sound() {
        let s = |audio| ExportSettings {
            audio,
            ..ExportSettings::default()
        };
        let sized = s(true).sized_to(10, 20.0).video_bitrate;
        assert_eq!(sized, 10_000_000 * 8 * 9 / 10 / 20 - 128_000);
        assert_eq!(s(false).sized_to(10, 3600.0).video_bitrate, 100_000);
        assert_eq!(s(false).sized_to(0, 20.0).video_bitrate, 0);
    }

    #[test]
    fn the_gui_keeps_its_size() {
        assert_eq!(normalized_gui_scale(2, 2160, 1080), 4);
        assert_eq!(normalized_gui_scale(3, 720, 1080), 2);
        assert_eq!(normalized_gui_scale(1, 200, 1080), 1);
        assert_eq!(normalized_gui_scale(0, 2160, 1080), 0);
    }

    #[test]
    fn frames_know_their_tick() {
        let mut clip = timeline::Clip::new("a", 100, 140);
        clip.speed = 2.0;
        let settings = ExportSettings {
            fps: 20,
            ..ExportSettings::default()
        };
        let at = |frame| frame_time(&clip, &settings, frame);
        assert_eq!(
            at(0),
            FrameTime {
                tick: 60.0,
                kept: false
            }
        );
        assert_eq!(
            at(39),
            FrameTime {
                tick: 99.0,
                kept: false
            }
        );
        assert_eq!(
            at(40),
            FrameTime {
                tick: 100.0,
                kept: true
            }
        );
        assert_eq!(
            at(41),
            FrameTime {
                tick: 102.0,
                kept: true
            }
        );
    }

    #[test]
    fn parts_get_their_own_titles() {
        let project = Project {
            clips: vec![
                timeline::Clip::new("a", 0, 40),
                timeline::Clip::new("a", 40, 80),
            ],
            titles: vec![timeline::Title::new("hi", 50, 60)],
            ..Project::default()
        };
        let base = ExportSettings::default();
        let [first, second] = [0, 1].map(|i| part_settings(&project, &base, i));
        assert!(first.titles.is_empty() && first.quiet_lead_in);
        assert_eq!((second.titles[0].from, second.titles[0].to), (0.5, 1.0));
        assert!(!second.quiet_lead_in);
        assert_eq!(second.part.as_deref(), Some("Rendering clip 2 of 2"));
    }

    #[test]
    fn exports_that_cannot_work_say_why() {
        let with = |size, fps| ExportSettings {
            size,
            fps,
            ..ExportSettings::default()
        };
        assert_eq!(with([1920, 1080], 60).problem(10, 8192), None);
        assert!(with([1920, 1080], 60).problem(0, 8192).is_some());
        assert!(with([1920, 1080], 10).problem(10, 8192).is_some());
        assert!(with([1921, 1080], 60).problem(10, 8192).is_some());
        assert!(with([9000, 1080], 60).problem(10, 8192).is_some());
    }
}
