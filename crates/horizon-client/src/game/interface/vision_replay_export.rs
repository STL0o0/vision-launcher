//! Makes a video of Replay's project (`crates/vision-replay`): every clip is played a frame at a
//! time (`vision_replay_play.rs`), drawn at the video's size beside the window (`gfx/film.rs`)
//! and handed to ffmpeg with the sound of just that frame.
use super::{Game, Screen, vision_hub::with, vision_replay_play::Play};
use horizon_client::{Result, gfx::pack_uniforms::FrameTiming, hud::HudBatch};
use std::{
    cell::RefCell,
    fs::File,
    io::{BufWriter, Write as _},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};
use vision_client::vision_replay::{
    camera::pose_at,
    export::{
        AUDIO_SAMPLE_RATE, audio_samples, export_frames, frame_time, hide_home,
        normalized_gui_scale, pre_roll_frames,
    },
    ffmpeg::{self, VideoEncoder},
    job::{Job, Part},
    reel::Reel,
    settings::REPLAY,
    timeline::Title,
    view::{Progress, draw_titles, status},
};

/// What a thread answers, or what to tell the player.
type Said<T> = std::result::Result<T, String>;

/// How long the window waits for its next picture while the video is made.
const TURN: Duration = Duration::from_millis(200);
/// Terrain that isn't there by then is left out, and a sound comes late.
const PATIENCE: Duration = Duration::from_secs(30);
const SOUND_PATIENCE: Duration = Duration::from_secs(2);

/// The frame of the video that is drawn now.
struct Shot {
    hand: bool,
    hud: bool,
    /// Of the part, from 0, and how long each lasts.
    index: u32,
    step_ms: f64,
    /// What the pulse of what glows and blinks goes by.
    millis: i64,
    titles: Vec<Title>,
}

thread_local! {
    static FILM: RefCell<Option<Box<Film>>> = const { RefCell::new(None) };
    static SHOT: RefCell<Option<Shot>> = const { RefCell::new(None) };
}

/// The video being made.
pub(super) struct Film {
    job: Option<Job>,
    ffmpeg: PathBuf,
    encoder: VideoEncoder,
    /// Rendered frames of all parts, and of those before this one.
    all: u32,
    before: u32,
    stage: Stage,
}

enum Stage {
    /// ffmpeg and what it can do. Its download goes by thousandths.
    Finding(Receiver<Said<(PathBuf, VideoEncoder)>>, Arc<AtomicU32>),
    Next,
    Rolling(Box<Take>),
    /// Every frame is drawn; the encoder isn't through yet.
    Finishing(Box<Take>),
    Joining(Receiver<Said<PathBuf>>),
}

/// A part on its way.
struct Take {
    part: Part,
    /// Rendered frames, and those drawn by nobody before them.
    frames: u32,
    pre: u32,
    /// The next frame, counted from the first of those.
    frame: u32,
    /// The world is at that frame, since then.
    since: Option<Instant>,
    /// The recording is at the first one.
    there: bool,
    /// The last frame's length.
    sim: Duration,
    /// When the first frame was drawn.
    started: Option<Instant>,
    reel: Option<Reel>,
    pcm: Option<BufWriter<File>>,
    sound: Vec<f32>,
}

/// What one try at a frame came to.
enum Turn {
    Drawn,
    /// Not everything is ready for it.
    Waits,
    Over,
}

impl Take {
    fn new(part: Part) -> Self {
        let settings = &part.settings;
        let length = export_frames(part.clip.length(), settings.fps, part.clip.speed);
        Self {
            frames: length * settings.blur_samples,
            pre: pre_roll_frames(part.clip.start, settings.render_fps()),
            frame: 0,
            since: None,
            there: false,
            sim: Duration::ZERO,
            started: None,
            reel: None,
            pcm: None,
            sound: Vec::new(),
            part,
        }
    }
    /// Frames the video has.
    fn done(&self) -> u32 {
        self.frame.saturating_sub(self.pre)
    }
    fn lines(&self) -> Vec<String> {
        let part = self.part.settings.part.clone();
        let mut lines = vec![part.unwrap_or_else(|| "Making the video".into())];
        let samples = self.part.settings.blur_samples.max(1);
        let (done, total) = (self.done() / samples, self.frames / samples);
        if !self.there {
            lines.push("Going to the beginning".into());
        } else if self.frame < self.pre {
            let left = self.pre - self.frame;
            lines.push(format!("Preparing: {left} pre-roll frames left"));
        } else if self.reel.is_some() && self.frame >= self.pre + self.frames {
            lines.push("Finishing the file".into());
        } else {
            let took = self.started.map_or(0.0, |s| s.elapsed().as_secs_f64());
            let each = if done > 0 {
                took / f64::from(done)
            } else {
                0.0
            };
            let fps = if each > 0.0 { 1.0 / each } else { 0.0 };
            if self.since.is_some_and(|s| s.elapsed() > TURN) {
                lines.push(format!("Waiting for chunks at frame {done}/{total}"));
            }
            lines.extend(status(done, total, fps, each));
        }
        lines
    }
}

/// Whether a video is being made.
pub(in crate::game) fn filming() -> bool {
    FILM.with_borrow(Option::is_some)
}

/// Whether the video wants the HUD, while a frame of it is drawn.
pub(super) fn shot_hud() -> Option<bool> {
    SHOT.with_borrow(|s| s.as_ref().map(|s| s.hud))
}
pub(super) fn shot_hand() -> Option<bool> {
    SHOT.with_borrow(|s| s.as_ref().map(|s| s.hand))
}
/// The video's own clock, in milliseconds.
pub(super) fn shot_millis() -> Option<i64> {
    SHOT.with_borrow(|s| s.as_ref().map(|s| s.millis))
}
pub(in crate::game) fn shot_timing() -> Option<FrameTiming> {
    SHOT.with_borrow(|s| Some(FrameTiming::nth(s.as_ref()?.index + 1, s.as_ref()?.step_ms)))
}

/// Looks for ffmpeg, or installs one, and asks it what it can encode with.
fn find(job: &Job, root: PathBuf) -> Stage {
    let (send, receive) = mpsc::channel();
    let got = Arc::new(AtomicU32::new(0));
    let (settings, progress) = (job.settings().clone(), got.clone());
    let look = move || {
        let mut tell = |part: f32| progress.store((part * 1000.0) as u32, Ordering::Relaxed);
        let found = ffmpeg::resolve(&settings.ffmpeg_path, &root, &mut tell);
        let found = found.map_err(|e| e.to_string()).map(|path| {
            let encoder = settings.with_best_encoder(&path).encoder;
            (path, encoder)
        });
        let _ = send.send(found);
    };
    let started = std::thread::Builder::new()
        .name("vision-replay-find".into())
        .spawn(look);
    if let Err(error) = started {
        log::warn!("Vision: ffmpeg can't be looked for: {error}");
    }
    Stage::Finding(receive, got)
}

/// What a thread answered; one that is gone without an answer failed.
fn answer<T>(from: &Receiver<Said<T>>) -> Option<Said<T>> {
    match from.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("a thread of Replay's stopped".into())),
    }
}

impl Game<'_> {
    /// Begins the video of the project that is open.
    pub(super) fn vision_starts_film(&mut self) {
        if filming() {
            return;
        }
        let made = with(|v| {
            let root = v.root().to_owned();
            let desk = &mut v.studio()?.desk;
            desk.stop();
            desk.stop_flying();
            let free = |folder: &std::path::Path| {
                // It may not be there yet, its disk is.
                let there = folder.ancestors().find(|f| f.exists())?;
                Some(horizon_client::save::estimate_disk_space(there))
            };
            let job = Job::new(&desk.project, &REPLAY.get(), &root, &desk.name, free);
            Some(job.map(|job| (job, root.join("replay").join("ffmpeg"))))
        });
        let (job, folder) = match made {
            None => return,
            Some(Ok(made)) => made,
            Some(Err(text)) => {
                with(|v| v.studio().map(|s| s.desk.tell(text, true)));
                return;
            }
        };
        let settings = job.settings();
        let samples = settings.blur_samples;
        let frames = |c: &vision_client::vision_replay::timeline::Clip| {
            let samples = if c.skip_blur { 1 } else { samples };
            export_frames(c.length(), settings.fps, c.speed) * samples
        };
        let film = Film {
            all: job.clips().iter().map(frames).sum(),
            before: 0,
            stage: find(&job, folder),
            ffmpeg: PathBuf::new(),
            encoder: settings.encoder,
            job: Some(job),
        };
        self.audio.stop_all();
        FILM.with_borrow_mut(|f| *f = Some(Box::new(film)));
    }

    /// Goes on with the video for a moment. `play` is the recording that is open.
    pub(super) fn vision_films(
        &mut self,
        play: &mut Option<Box<Play>>,
        event_loop: &dyn super::EventLoopCtl,
    ) {
        let Some(mut film) = FILM.with_borrow_mut(Option::take) else {
            return;
        };
        if with(|v| v.studio().is_none_or(|s| s.export_cancelled())) {
            self.vision_film_ends(film, Err("The export was cancelled".into()));
            return;
        }
        match self.vision_film_on(&mut film, play, event_loop) {
            Ok(None) => {
                let progress = film.progress();
                let small = match &film.stage {
                    Stage::Rolling(take) | Stage::Finishing(take) => {
                        take.reel.as_ref().and_then(Reel::small)
                    }
                    _ => None,
                };
                with(|v| {
                    if let Some(s) = v.studio() {
                        s.set_progress(Some(progress));
                        if let Some(small) = small {
                            s.set_progress_picture(small);
                        }
                    }
                });
                FILM.with_borrow_mut(|f| *f = Some(film));
            }
            Ok(Some(file)) => self.vision_film_ends(film, Ok(file)),
            Err(error) => self.vision_film_ends(film, Err(format!("The export failed: {error}"))),
        }
    }

    /// Ends a video that is made while the editor closes.
    pub(super) fn vision_drops_film(&mut self) {
        if let Some(film) = FILM.with_borrow_mut(Option::take) {
            self.vision_film_ends(film, Err("The export was cancelled".into()));
        }
    }

    /// Puts everything back and says how it went.
    fn vision_film_ends(&mut self, film: Box<Film>, how: Said<PathBuf>) {
        let Film { job, stage, .. } = *film;
        if let Some(r) = self.renderer.as_mut()
            && r.has_film()
            && let Err(error) = r.abort_frame_export()
        {
            log::warn!("Vision: the video's frames can't be let go: {error}");
        }
        self.vision_sound_is_back();
        let reel = match stage {
            Stage::Rolling(take) | Stage::Finishing(take) => take.reel,
            _ => None,
        };
        // ffmpeg holds its files until it has ended.
        std::thread::spawn(move || {
            if let Some(reel) = reel {
                reel.cancel();
            }
            if let Some(job) = job {
                job.abandon();
            }
        });
        with(|v| {
            let Some(s) = v.studio() else { return };
            s.set_progress(None);
            let at = s.desk.playhead;
            s.desk.seek_to(at);
            match how {
                Ok(file) => {
                    let name = file.file_name().unwrap_or_default().to_string_lossy();
                    s.desk.tell(format!("Saved {name}"), false);
                }
                Err(text) => {
                    log::warn!("Vision: {}", hide_home(&text));
                    s.desk.tell(text, true);
                }
            }
        });
    }

    fn vision_sound_is_back(&mut self) {
        self.audio.hushed = false;
        self.audio.stop_all();
        self.audio.set_offline(false);
    }

    /// The video's next steps; the file once it is done.
    fn vision_film_on(
        &mut self,
        film: &mut Film,
        play: &mut Option<Box<Play>>,
        event_loop: &dyn super::EventLoopCtl,
    ) -> Result<Option<PathBuf>> {
        match std::mem::replace(&mut film.stage, Stage::Next) {
            Stage::Finding(found, got) => match answer(&found) {
                None => film.stage = Stage::Finding(found, got),
                Some(found) => (film.ffmpeg, film.encoder) = found?,
            },
            Stage::Next => {
                let part = film.job.as_mut().map(Job::next_part).transpose()?.flatten();
                if let Some(mut part) = part {
                    part.settings.encoder = film.encoder;
                    let take = Take::new(part);
                    let r = self.renderer.as_ref().ok_or("no renderer")?;
                    let settings = &take.part.settings;
                    if let Some(problem) = settings.problem(take.frames, r.max_texture_side()) {
                        return Err(problem.into());
                    }
                    film.stage = Stage::Rolling(Box::new(take));
                } else {
                    let job = film.job.take().ok_or("nothing to join")?;
                    film.stage = Stage::Joining(job.join(film.ffmpeg.clone()));
                }
            }
            Stage::Rolling(mut take) => {
                let over = self.vision_rolls(&film.ffmpeg, &mut take, play, event_loop);
                // Kept also when it failed: its files are let go of first.
                film.stage = if matches!(over, Ok(true)) {
                    Stage::Finishing(take)
                } else {
                    Stage::Rolling(take)
                };
                over?;
            }
            Stage::Finishing(take) => {
                let r = self.renderer.as_mut().ok_or("no renderer")?;
                let out = r.poll_finish_frame_export()?;
                let done = take.reel.as_ref().and_then(Reel::poll);
                match done {
                    Some(Ok(())) if out => film.before += take.frames,
                    Some(Err(error)) => {
                        film.stage = Stage::Finishing(take);
                        return Err(error.into());
                    }
                    _ => film.stage = Stage::Finishing(take),
                }
            }
            Stage::Joining(joined) => match answer(&joined) {
                None => film.stage = Stage::Joining(joined),
                Some(file) => return Ok(Some(file?)),
            },
        }
        Ok(None)
    }

    /// Draws frames of a part for a while; whether they all are.
    fn vision_rolls(
        &mut self,
        ffmpeg: &std::path::Path,
        take: &mut Take,
        play: &mut Option<Box<Play>>,
        event_loop: &dyn super::EventLoopCtl,
    ) -> Result<bool> {
        if !take.there {
            let file = with(|v| v.studio().map(|s| s.desk.file(&take.part.clip.file)));
            let file = file.ok_or("the editor is closed")?;
            if play.as_ref().is_none_or(|p| p.file != file) {
                *play = Some(self.vision_play_opens(&file)?);
            }
            let play = play.as_mut().ok_or("no recording")?;
            if take.since.is_none() {
                take.since = Some(Instant::now());
                let first = frame_time(&take.part.clip, &take.part.settings, 0).tick;
                play.goal = Some((first as i32).max(0));
            }
            self.vision_play_on(play, Duration::ZERO, None, event_loop)?;
            if !play.settled() {
                return Ok(false);
            }
            self.vision_opens_reel(ffmpeg, take)?;
        }
        let play = play.as_mut().ok_or("no recording")?;
        let began = Instant::now();
        while began.elapsed() < TURN {
            match self.vision_takes_frame(take, play, event_loop)? {
                Turn::Drawn => {}
                Turn::Waits => std::thread::sleep(Duration::from_millis(1)),
                Turn::Over => {
                    if let Some(mut pcm) = take.pcm.take() {
                        pcm.flush()?;
                    }
                    self.vision_sound_is_back();
                    let r = self.renderer.as_mut().ok_or("no renderer")?;
                    // Its sender goes with it, which ends the reel.
                    r.begin_finish_frame_export();
                    return Ok(true);
                }
            }
            if !self.vision_replaying() {
                return Err("the recording can't be played on".into());
            }
        }
        Ok(false)
    }

    fn vision_opens_reel(&mut self, ffmpeg: &std::path::Path, take: &mut Take) -> Result<()> {
        let settings = &take.part.settings;
        let pcm = settings.audio.then(|| take.part.file.with_extension("pcm"));
        if let Some(pcm) = &pcm {
            take.pcm = Some(BufWriter::new(File::create(pcm)?));
        }
        let length = take.frames / settings.blur_samples.max(1);
        let (reel, frames) = Reel::start(ffmpeg, &take.part, length, pcm)?;
        // Known before anything can fail, so that it is stopped with the rest.
        let reel = take.reel.insert(reel);
        let r = self.renderer.as_mut().ok_or("no renderer")?;
        r.begin_film(settings.size, frames)?;
        reel.give_back_to(r.frame_export_recycler());
        self.audio.stop_all();
        self.audio.set_offline(true);
        self.audio.hushed = settings.quiet_lead_in && take.pre > 0;
        (take.there, take.since) = (true, None);
        Ok(())
    }

    fn vision_takes_frame(
        &mut self,
        take: &mut Take,
        play: &mut Play,
        event_loop: &dyn super::EventLoopCtl,
    ) -> Result<Turn> {
        if take.frame >= take.pre + take.frames {
            return Ok(Turn::Over);
        }
        if let Some(done) = take.reel.as_ref().and_then(Reel::poll) {
            done?;
            return Err("the encoder ended early".into());
        }
        self.update_world();
        let settings = &take.part.settings;
        let at = frame_time(&take.part.clip, settings, take.frame);
        if take.since.is_none() {
            take.since = Some(Instant::now());
            if at.kept {
                self.audio.hushed = false;
                take.started.get_or_insert_with(Instant::now);
            }
            take.sim = self.vision_plays_to(play, at.tick, event_loop)?;
            let own = self.vision_player_view(play.partial as f32);
            let pose = pose_at(&settings.camera, settings.camera_ease, at.tick, own);
            self.vision_set_camera(pose);
        }
        self.flush_immediate_meshes();
        self.tick_client_load();
        // What a cave hid may be in the next frame.
        self.wake_hidden_meshes(glam::DVec3::ZERO, true);
        let waited = take.since.map_or(Duration::ZERO, |s| s.elapsed());
        let ready = !self.scene_loading(super::screenshot_sequence::CaptureMode::Export);
        let r = self.renderer.as_mut().ok_or("no renderer")?;
        r.flush_frame_export_uploads();
        if !ready && waited < PATIENCE {
            return Ok(Turn::Waits);
        }
        if at.kept {
            if r.frame_export_failed() {
                return Err("the graphics card gives no frames".into());
            }
            let index = take.frame - take.pre;
            if !r.try_arm_export_frame(index)? {
                return Ok(Turn::Waits);
            }
            if !self.vision_shoots(take, index, at.tick)? {
                if waited > 2 * PATIENCE {
                    return Err("the graphics card draws no frame".into());
                }
                return Ok(Turn::Waits);
            }
        }
        self.vision_hears(take, at.kept)?;
        take.frame += 1;
        take.since = None;
        Ok(Turn::Drawn)
    }

    /// Plays on to `tick`; how much time that is.
    fn vision_plays_to(
        &mut self,
        play: &mut Play,
        tick: f64,
        event_loop: &dyn super::EventLoopCtl,
    ) -> Result<Duration> {
        let before = f64::from(play.tick) + play.partial;
        let whole = tick.max(0.0).floor();
        let mut steps = 0;
        while f64::from(play.tick) < whole {
            self.vision_play_step(play, true, event_loop)?;
            steps += 1;
        }
        play.partial = (tick - f64::from(play.tick)).clamp(0.0, 0.9999);
        let sim = Duration::from_secs_f64((tick - before).max(0.0) / 20.0);
        self.vision_play_clock(play, sim, steps);
        Ok(sim)
    }

    /// Draws a frame of the video; whether it was captured.
    fn vision_shoots(&mut self, take: &Take, index: u32, tick: f64) -> Result<bool> {
        let settings = &take.part.settings;
        let fps = f64::from(settings.render_fps());
        let seconds = (f64::from(index) / fps) as f32;
        let titles = (settings.titles.iter())
            .filter(|t| (t.from..t.to).contains(&seconds))
            .map(|t| Title {
                text: t.text.clone(),
                x: t.x,
                y: t.y,
                height: t.height,
                background: t.background,
                color: t.color,
                ..Title::default()
            });
        let shot = Shot {
            hud: settings.hud,
            hand: settings.hand,
            index,
            step_ms: 1000.0 / fps,
            millis: (tick * 50.0) as i64,
            titles: titles.collect(),
        };
        let scales = REPLAY.get().scale_gui;
        let window = self.renderer.as_ref().map_or(0, |r| r.config.height);
        let screen = std::mem::replace(&mut self.screen, Screen::Playing);
        let hidden = std::mem::replace(&mut self.ui.hide_gui, false);
        let scale = (self.settings.gui_scale, self.settings.menu_scale.take());
        if scales {
            self.settings.gui_scale =
                normalized_gui_scale(scale.1.unwrap_or(scale.0), settings.size[1], window);
        }
        if let Some(r) = self.renderer.as_mut() {
            r.film_on();
        }
        SHOT.with_borrow_mut(|s| *s = Some(shot));
        self.extras_frame(take.sim);
        let drawn = self.render_and_flip(take.sim);
        SHOT.with_borrow_mut(|s| *s = None);
        let captured = self.renderer.as_mut().is_some_and(|r| {
            let captured = !r.disarm_export_frame();
            r.film_off();
            captured
        });
        self.screen = screen;
        self.ui.hide_gui = hidden;
        (self.settings.gui_scale, self.settings.menu_scale) = scale;
        let drawn = drawn?;
        self.native_frame_end()?;
        Ok(drawn && captured)
    }

    /// Mixes the sound of the frame that was drawn.
    fn vision_hears(&mut self, take: &mut Take, kept: bool) -> Result<()> {
        let asked = Instant::now();
        while self.audio.is_decoding() && asked.elapsed() < SOUND_PATIENCE {
            std::thread::sleep(Duration::from_millis(1));
        }
        let fps = take.part.settings.render_fps();
        let frame = if kept { take.done() } else { take.frame };
        let samples = audio_samples(u64::from(frame), fps) as usize;
        take.sound.clear();
        take.sound.resize(samples * 2, 0.0);
        self.audio.mix_buffer(&mut take.sound, 2, AUDIO_SAMPLE_RATE);
        if let Some(pcm) = take.pcm.as_mut().filter(|_| kept) {
            for sample in &take.sound {
                pcm.write_all(&sample.to_le_bytes())?;
            }
        }
        Ok(())
    }

    /// The titles over a frame of the video. False when what is drawn is the window.
    pub(super) fn vision_shot_drawn(&self, batch: &mut HudBatch) -> bool {
        SHOT.with_borrow(|s| {
            let Some(shot) = s else { return false };
            let rect = [0.0, 0.0, batch.width, batch.height];
            draw_titles(batch, &self.gui.atlas, rect, &shot.titles);
            true
        })
    }
}

impl Film {
    fn progress(&self) -> Progress {
        let (lines, done) = match &self.stage {
            Stage::Finding(_, got) => {
                let got = got.load(Ordering::Relaxed);
                let line = if got > 0 {
                    format!("Installing ffmpeg: {}%", got / 10)
                } else {
                    "Looking for ffmpeg".into()
                };
                (vec!["Preparing".into(), line], 0)
            }
            Stage::Next => (vec!["Preparing".into()], self.before),
            Stage::Rolling(take) => (take.lines(), self.before + take.done()),
            Stage::Finishing(take) => (take.lines(), self.before + take.frames),
            Stage::Joining(_) => (vec!["Putting the video together".into()], self.all),
        };
        Progress {
            lines,
            done: (f64::from(done) / f64::from(self.all.max(1))) as f32,
        }
    }
}
