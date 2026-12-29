//! Plays what `vision_replay.rs` recorded behind Replay's editor (`crates/vision-replay`): the
//! packets go through the game's own handlers again, a tick at a time, and the camera goes where
//! the player looked or where the editor puts it.
use super::{Game, Screen, control::ControlCamera, vision_hub::with, vision_replay_export::{filming, shot_hand}};
use horizon_client::{
    Result,
    camera::{CameraType, lerp, lerp_d},
    packet_source::{PacketSource, TimestampedPacket},
    pose,
};
use horizon_core::geometry::Vec3;
use horizon_protocol::{
    entity_data::Value,
    packets::play::{Clientbound as C, PlayerPosition},
};
use std::{
    any::Any,
    cell::RefCell,
    collections::VecDeque,
    io,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use vision_client::{
    Vision,
    vision_replay::{
        camera::Pose,
        desk::Shown,
        file::{Camera, Record, kind},
        fly,
        settings::REPLAY,
        tape::{Boot, Tape},
        view::Ask,
    },
};

/// How long a frame may work towards a far moment, so the editor stays usable.
const SLICE: Duration = Duration::from_millis(12);
/// How long a frame may play: a slow computer shows the replay slower, not in jumps.
const FRAME: Duration = Duration::from_millis(40);
/// The last ticks before a moment run in full, so everything is on its way and not at rest.
const RUN_UP: i32 = 5;
/// A place is shown even if its terrain isn't all there by then.
const PATIENCE: Duration = Duration::from_secs(20);
/// Farther in a tick is a teleport: the camera doesn't fly there.
const TELEPORT: f64 = 8.0;
/// Names the window's pictures that are for the library: no file has it.
const PICTURE: &str = "vision replay picture";
/// `GameEvent.WIN_GAME`: the credits.
const CREDITS: u8 = 4;
/// The bits of `Entity.DATA_SHARED_FLAGS_ID`.
const CROUCHES: u8 = 1 << 1;
const SPRINTS: u8 = 1 << 3;
const SWIMS: u8 = 1 << 4;
const GLIDES: u8 = 1 << 7;

/// Stands in for a recording in the engine's own replay, which only needs to know that one plays:
/// its packets come from here.
struct Playing;

impl PacketSource for Playing {
    fn position_ms(&self) -> u32 {
        0
    }
    fn duration_ms(&self) -> u32 {
        0
    }
    fn packet_count(&self) -> usize {
        0
    }
    fn progress(&self) -> f32 {
        0.0
    }
    fn speed(&self) -> f64 {
        1.0
    }
    fn set_speed(&mut self, _: f64) {}
    fn is_paused(&self) -> bool {
        false
    }
    fn set_paused(&mut self, _: bool) {}
    fn toggle_pause(&mut self) {}
    fn set_looping(&mut self, _: bool) {}
    fn is_finished(&self) -> bool {
        false
    }
    fn advance(&mut self, _: Duration) -> io::Result<Vec<TimestampedPacket>> {
        Ok(Vec::new())
    }
    fn seek(&mut self, _: u32) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn seek_and_collect(&mut self, _: u32) -> io::Result<Vec<TimestampedPacket>> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn seek_forward(&mut self, _: u32) -> io::Result<Vec<TimestampedPacket>> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn restart(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A look between two ticks.
type Look = (f32, f32);

/// What the recording says of its own player for the tick that ends.
#[derive(Clone, Copy, Default)]
struct Own {
    at: Option<([f64; 3], f32, f32)>,
    shared: u8,
    pose: Option<pose::Pose>,
}

/// The recording behind the editor.
pub(super) struct Play {
    pub file: PathBuf,
    tape: Tape,
    /// The ticks that have run, and how far the picture is into the next.
    pub tick: i32,
    pub partial: f64,
    /// The packets of `tick`, which its step hands over first.
    pending: Vec<Record>,
    /// Where the player looked until the next tick, and where at its start.
    looks: Vec<(f32, Look)>,
    look: Look,
    own: Own,
    /// The moment to go to, and what is left of the world it begins with.
    pub goal: Option<i32>,
    world: VecDeque<Vec<u8>>,
    /// A connection's configuration on its way in.
    config: Vec<Vec<u8>>,
    /// Arrived, but what is there isn't all drawn yet.
    since: Option<Instant>,
    was_playing: bool,
    ticked: Instant,
}

/// What stays while no recording plays.
#[derive(Default)]
struct Room {
    play: Option<Box<Play>>,
    /// Couldn't be opened: not tried again until the player goes there again.
    bad: Option<PathBuf>,
    /// The pointer is locked for the free camera.
    grabbed: bool,
}

thread_local! {
    static ROOM: RefCell<Room> = RefCell::default();
}

/// The recording that plays, while nothing else is asked of the room.
fn take_play() -> Option<Box<Play>> {
    ROOM.with_borrow_mut(|r| r.play.take())
}
fn put_play(play: Option<Box<Play>>) {
    ROOM.with_borrow_mut(|r| r.play = play);
}

fn turned(from: f32, to: f32, t: f32) -> f32 {
    from + ((to - from + 180.0).rem_euclid(360.0) - 180.0) * t
}

/// Where the player looked `partial` into the tick.
fn look_at(start: Look, looks: &[(f32, Look)], partial: f32) -> Look {
    let next = looks.partition_point(|l| l.0 <= partial);
    let before = next.checked_sub(1).map_or((0.0, start), |i| looks[i]);
    let Some(after) = looks.get(next) else {
        return before.1;
    };
    let t = (partial - before.0) / (after.0 - before.0).max(1e-4);
    (
        turned(before.1.0, after.1.0, t),
        before.1.1 + (after.1.1 - before.1.1) * t,
    )
}

/// The packet in `encoded`, which begins with its id.
fn split(encoded: &[u8]) -> Option<(i32, &[u8])> {
    vision_client::vision_replay::file::Frame::split(encoded)
}

/// What a replay doesn't do again: screens the player had open, and what asks something of them.
fn shows(packet: &C) -> bool {
    match packet {
        C::OpenScreen(_)
        | C::ContainerClose(_)
        | C::MerchantOffers(_)
        | C::MountScreenOpen(_)
        | C::OpenBook(_)
        | C::OpenSignEditor(_)
        | C::ShowDialog(_)
        | C::ClearDialog(_)
        | C::PlayerCombatKill(_)
        | C::LowDiskSpaceWarning(_)
        | C::Disconnect(_) => false,
        C::ContainerSetContent(p) => p.container == 0,
        C::ContainerSetSlot(p) => p.container == 0,
        C::ContainerSetData(_) => false,
        C::GameEvent(p) => p.event != CREDITS,
        _ => true,
    }
}

/// Over before the moment gone to: only heard or seen on the way there.
fn passes(packet: &C) -> bool {
    matches!(
        packet,
        C::Sound(_) | C::SoundEntity(_) | C::LevelEvent(_) | C::LevelParticles(_) | C::Explode(_)
    )
}

impl Play {
    /// Takes in what comes before the next tick.
    fn read(&mut self) {
        self.pending.clear();
        self.looks.clear();
        for record in self.tape.until(self.tick) {
            if record.kind == kind::CAMERA {
                if let Some(c) = Camera::decode(&record.payload) {
                    self.looks.push((c.partial, (c.yaw, c.pitch)));
                }
            } else if matches!(record.kind, kind::PLAY | kind::CONFIG) {
                self.pending.push(record);
            }
        }
        // Two frames can be told in one: the clock went back between them.
        self.looks.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    pub fn settled(&self) -> bool {
        self.goal.is_none() && self.since.is_none()
    }
}

impl Game<'_> {
    /// Whether `replay`'s driver is this one's, whose ticks and packets the engine's own replay
    /// has nothing to do with.
    pub(in crate::game) fn vision_replaying(&self) -> bool {
        let driver = self.replay.driver.as_ref();
        driver.is_some_and(|d| d.as_any().is::<Playing>())
    }

    /// Opens Replay's editor from the title.
    pub(in crate::game) fn vision_open_editor(&mut self) {
        if self.title.is_none() {
            with(|v| {
                v.tell(
                    "Replay",
                    "Leave this world first. The editor opens from the main menu.",
                )
            });
            return;
        }
        with(|v| v.open_studio(horizon_protocol::PROTOCOL_VERSION));
    }

    /// The editor's part of a frame, before the game's ticks. True when a recording plays and the
    /// clock was moved here.
    pub(in crate::game) fn vision_play_frame(
        &mut self,
        elapsed: Duration,
        event_loop: &dyn super::EventLoopCtl,
    ) -> Result<bool> {
        if !with(|v| v.has_studio()) {
            return Ok(false);
        }
        self.vision_studio_asks(event_loop)?;
        if !with(|v| v.has_studio()) {
            return Ok(self.vision_replaying());
        }
        if filming() {
            let mut play = take_play();
            self.vision_films(&mut play, event_loop);
            put_play(play.filter(|_| self.vision_replaying()));
            if matches!(self.screen, Screen::Playing | Screen::Paused | Screen::Dead) {
                self.set_screen(Screen::Vision);
            }
            return Ok(true);
        }
        let shown = ROOM.with_borrow(|r| {
            let play = r.play.as_deref()?;
            Some((play.file.clone(), play.tick, play.partial, play.settled()))
        });
        let shown = shown.map(|(file, tick, partial, settled)| Shown {
            file,
            tick,
            settled,
            view: self.vision_seen_from(tick, partial),
        });
        let goal = with(|v| v.studio().and_then(|s| s.desk.advance(shown)));
        let mut play = take_play();
        let mut playing = false;
        let mut speed = 1.0;
        if let Some(goal) = goal {
            let bad = ROOM.with_borrow(|r| r.bad.as_ref() == Some(&goal.file));
            let other = play.as_ref().is_none_or(|p| p.file != goal.file);
            if other && (goal.seek.is_some() || !bad) {
                match self.vision_play_opens(&goal.file) {
                    Ok(opened) => {
                        ROOM.with_borrow_mut(|r| r.bad = None);
                        play = Some(opened);
                    }
                    Err(error) => {
                        log::warn!("Vision: {}: {error}", goal.file.display());
                        let text = format!("This recording can't be opened: {error}");
                        with(|v| v.studio().map(|s| s.desk.tell(text, true)));
                        ROOM.with_borrow_mut(|r| r.bad = Some(goal.file.clone()));
                        // What played before has gone with the attempt or stays as it was.
                        play = play.filter(|_| self.vision_replaying());
                    }
                }
            }
            if let Some(play) = play.as_mut().filter(|p| p.file == goal.file) {
                if let Some(tick) = goal.seek {
                    play.goal = Some(tick.max(0));
                }
                playing = goal.playing;
                speed = goal.speed;
            }
        }
        let Some(mut play) = play else {
            return Ok(self.vision_replaying());
        };
        let moved = self.vision_play_on(&mut play, elapsed, playing.then_some(speed), event_loop);
        let gone = !self.vision_replaying();
        if let Err(error) = &moved {
            log::warn!("Vision: the replay stopped: {error}");
        }
        if gone || moved.is_err() {
            self.control_camera = None;
            let text = "This recording can't be played on from here.";
            with(|v| v.studio().map(|s| s.desk.tell(text, true)));
            ROOM.with_borrow_mut(|r| r.bad = Some(play.file.clone()));
            if !gone {
                self.close_studio_replay();
            }
            return Ok(true);
        }
        let (tick, partial) = (play.tick, play.partial);
        put_play(Some(play));
        self.vision_free_camera(elapsed);
        self.vision_place_camera(tick, partial);
        self.vision_wants_picture();
        // The options and the like are left to the editor, not to the world.
        if matches!(self.screen, Screen::Playing | Screen::Paused | Screen::Dead) {
            self.set_screen(Screen::Vision);
        }
        Ok(true)
    }

    /// Has the window's picture taken where the library has none of this moment yet.
    fn vision_wants_picture(&mut self) {
        let Some(r) = self.renderer.as_mut().filter(|r| !r.screenshot_in_flight()) else {
            return;
        };
        if self.screen == Screen::Vision
            && with(|v| v.in_studio() && v.studio().is_some_and(|s| s.wants_picture()))
        {
            r.screenshot = Some(horizon_client::gfx::ScreenshotRequest {
                path: PICTURE.into(),
                size: None,
                scaled: false,
                background: true,
            });
        }
    }

    /// The window's picture is there. Whether it was taken for the library.
    pub(in crate::game) fn vision_takes_picture(
        &mut self,
        taken: &mut horizon_client::gfx::PendingScreenshot,
    ) -> bool {
        if taken.path != std::path::Path::new(PICTURE) {
            return false;
        }
        let image = taken.image_mut();
        let size = [image.width, image.height];
        with(|v| {
            if let Some(s) = v.studio() {
                s.add_picture(size, &image.rgba);
            }
        });
        true
    }

    fn vision_studio_asks(&mut self, event_loop: &dyn super::EventLoopCtl) -> Result<()> {
        for ask in with(Vision::take_studio_asks) {
            match ask {
                Ask::Close => {
                    self.vision_drops_film();
                    put_play(None);
                    ROOM.with_borrow_mut(|r| r.bad = None);
                    self.control_camera = None;
                    self.vision_grab(false);
                    with(Vision::close_studio);
                    if self.vision_replaying() {
                        self.close_studio_replay();
                    }
                }
                Ask::Mods => with(Vision::open),
                Ask::Options if self.title.is_some() => {
                    self.title_action(event_loop, horizon_client::title::Action::Options)?;
                }
                Ask::Options => self.open_options(false),
                Ask::Export => self.vision_starts_film(),
            }
        }
        Ok(())
    }

    /// Reads `file` and makes the session it plays in.
    pub(super) fn vision_play_opens(&mut self, file: &std::path::Path) -> Result<Box<Play>> {
        if self.remote.is_none() && self.res.rest.get().is_none() {
            self.join_world_rest()?;
        }
        let protocol = horizon_protocol::PROTOCOL_VERSION;
        let info = vision_client::vision_replay::library::scan(file, protocol);
        let tape = Tape::open(file, protocol, &info.entries, &info.worlds)?;
        if !self.vision_replaying() {
            self.drop_stale_replay();
            if self.remote.is_some() || self.replay.playing() {
                return Err("a world is still open".into());
            }
            self.replay.previous_camera_type = Some(self.camera_type);
            self.replay.recording = info.world.clone();
        }
        let play = Play {
            file: file.to_owned(),
            tape,
            tick: 0,
            partial: 0.0,
            pending: Vec::new(),
            looks: Vec::new(),
            look: (0.0, 0.0),
            own: Own::default(),
            goal: Some(0),
            world: VecDeque::new(),
            config: Vec::new(),
            since: None,
            was_playing: false,
            ticked: Instant::now(),
        };
        self.replay.registries = None;
        self.vision_play_session(&play)?;
        let mut play = Box::new(play);
        self.vision_play_boots(&mut play, 0)?;
        Ok(play)
    }

    /// A new session for the recording, with nothing of another in it.
    fn vision_play_session(&mut self, play: &Play) -> Result<()> {
        self.init_remote_for_replay()?;
        let header = play.tape.header();
        if let Some(r) = self.remote.as_mut() {
            (r.profile, r.profile_name) = (header.uuid, header.name.clone());
        }
        self.replay.connection = self.replay.connections;
        self.replay.generation += 1;
        self.replay.reported_ms = None;
        self.replay.seek_report = false;
        self.replay.standalone = true;
        self.replay.driver = Some(Box::new(Playing));
        self.apply_replay_registries()?;
        self.reset_replay_world_extras();
        self.mouse.scroll = Default::default();
        self.title = None;
        self.dragging = false;
        self.set_screen(Screen::Vision);
        self.capture(false);
        self.audio.stop_all();
        self.audio.resume();
        Ok(())
    }

    /// Begins anew at the last place at or before `tick` that has a whole world.
    fn vision_play_boots(&mut self, play: &mut Play, tick: i32) -> Result<()> {
        let Boot {
            tick: from,
            config,
            world,
            ..
        } = play.tape.boot(tick)?;
        play.world = match world {
            Some(world) => world.packets()?.into(),
            None => VecDeque::new(),
        };
        play.config = config;
        self.vision_play_configures(play)?;
        play.tick = from;
        play.partial = 0.0;
        play.own = Own::default();
        play.read();
        Ok(())
    }

    /// The registries the connection was configured with, if any came since.
    fn vision_play_configures(&mut self, play: &mut Play) -> Result<()> {
        if play.config.is_empty() {
            return Ok(());
        }
        let packets: Vec<_> = (play.config.drain(..))
            .filter_map(|encoded| {
                let (id, payload) = split(&encoded)?;
                Some(TimestampedPacket {
                    timestamp_ms: 0,
                    id,
                    payload: payload.to_vec(),
                })
            })
            .collect();
        self.replay.registries =
            horizon_client::studio::configuration::registries(&packets).map(Arc::new);
        self.apply_replay_registries()?;
        Ok(())
    }

    /// Hands one packet of the recording to the game. `passing`: what only lasts a moment is
    /// left out.
    fn vision_play_packet(&mut self, play: &mut Play, encoded: &[u8], passing: bool) -> Result<()> {
        let Some((id, payload)) = split(encoded) else {
            return Ok(());
        };
        let packet = match C::decode(id, payload) {
            Ok(packet) => packet,
            Err(error) => {
                log::debug!("Vision: a replay left out packet {id:#x}: {error}");
                return Ok(());
            }
        };
        if !shows(&packet) || passing && passes(&packet) {
            return Ok(());
        }
        match &packet {
            C::Login(_) => {
                self.vision_play_configures(play)?;
                play.own = Own::default();
            }
            C::SetEntityData(p) if self.own_entity_id() == p.id => {
                for (index, _, value) in &p.values {
                    match (index, value) {
                        (0, Value::Byte(flags)) => play.own.shared = *flags as u8,
                        (6, Value::Id(of)) => play.own.pose = Some(pose::Pose::from_id(*of)),
                        _ => {}
                    }
                }
            }
            // It ends the tick: where the player is then.
            C::PlayerPosition(p) if self.player.is_some() => {
                play.own.at = Some((p.position, p.yaw, p.pitch));
                return Ok(());
            }
            _ => {}
        }
        if let C::PlayerPosition(PlayerPosition { yaw, pitch, .. }) = packet {
            play.look = (yaw, pitch);
        }
        self.handle_packet(packet)?;
        if !self.vision_replaying() {
            return Err("the recording ended its session".into());
        }
        Ok(())
    }

    /// Runs the next tick, or only its packets.
    pub(super) fn vision_play_step(
        &mut self,
        play: &mut Play,
        runs: bool,
        event_loop: &dyn super::EventLoopCtl,
    ) -> Result<()> {
        for record in std::mem::take(&mut play.pending) {
            if record.kind == kind::CONFIG {
                play.config.push(record.payload);
            } else {
                self.vision_play_packet(play, &record.payload, !runs)?;
            }
        }
        let before = self.player.as_ref().map(|p| p.position);
        if runs {
            self.client_tick_steps(1, Some(event_loop))?;
            if !self.vision_replaying() {
                return Err("the game left the recording".into());
            }
        } else {
            // Nothing ages while the ticks are skipped.
            self.particles.clear();
        }
        self.vision_play_own(play, before)?;
        play.tick += 1;
        play.read();
        Ok(())
    }

    /// Puts the recording's own player where they were after the tick, as they were.
    fn vision_play_own(&mut self, play: &mut Play, before: Option<Vec3>) -> Result<()> {
        let riding = self.riding.is_some();
        let Some(p) = self.player.as_mut() else {
            return Ok(());
        };
        if let Some(([x, y, z], yaw, pitch)) = play.own.at.take() {
            if !riding {
                p.position = Vec3::new(x, y, z);
            }
            p.velocity = Vec3::ZERO;
            play.look = (yaw, pitch);
            (self.yaw, self.pitch) = (yaw, pitch);
        }
        let has = |bit: u8| play.own.shared & bit != 0;
        p.sprinting = has(SPRINTS);
        p.swimming = has(SWIMS);
        p.fall_flying = has(GLIDES);
        p.shift_key_down = has(CROUCHES);
        p.local_crouching = has(CROUCHES);
        if let Some(pose) = play.own.pose {
            p.held_pose = true;
            p.set_pose(pose)?;
        }
        let now = p.position;
        if !riding {
            let far = |b: &Vec3| {
                let d = [now.x - b.x, now.y - b.y, now.z - b.z];
                d.iter().map(|v| v * v).sum::<f64>() < TELEPORT * TELEPORT
            };
            let from = before.filter(far).unwrap_or(now);
            self.previous_position = from;
            self.tick_replay_player_model();
            self.previous_position = from;
        }
        Ok(())
    }

    /// Moves the recording on: towards the moment asked for, or by the time that passed.
    pub(super) fn vision_play_on(
        &mut self,
        play: &mut Play,
        elapsed: Duration,
        speed: Option<f64>,
        event_loop: &dyn super::EventLoopCtl,
    ) -> Result<()> {
        let started = Instant::now();
        let mut steps = 0;
        if let Some(goal) = play.goal {
            let inside = play.world.is_empty();
            if goal < play.tick || play.tape.start_of(goal) > play.tick {
                self.vision_play_session(play)?;
                self.vision_play_boots(play, goal)?;
            } else if goal == play.tick && inside && play.since.is_none() && play.partial == 0.0 {
                // Already here.
                play.goal = None;
            }
            while play.goal.is_some() && started.elapsed() < SLICE {
                if let Some(packet) = play.world.pop_front() {
                    self.vision_play_packet(play, &packet, true)?;
                } else if play.tick < goal || self.player.is_none() && !play.tape.ended() {
                    // A world entered live has nothing to show until its player is there.
                    let runs = goal - play.tick <= RUN_UP;
                    self.vision_play_step(play, runs, event_loop)?;
                    steps += u32::from(runs);
                } else {
                    play.goal = None;
                    play.partial = 0.0;
                    play.since = Some(started);
                    let own = play.own.at.take();
                    if let Some((at, yaw, pitch)) = own {
                        // The world's own beginning: nothing led there.
                        if let Some(p) = self.player.as_mut() {
                            p.position = Vec3::new(at[0], at[1], at[2]);
                        }
                        play.look = (yaw, pitch);
                    }
                    self.reset_studio_playback_ticks();
                    self.audio.stop_all();
                }
            }
        }
        if play.since.is_some() || play.goal.is_some() {
            self.tick_client_load();
            self.wake_hidden_meshes(glam::DVec3::ZERO, true);
        }
        if let Some(since) = play.since {
            let loading = self
                .remote
                .as_ref()
                .is_some_and(|r| r.level_load.is_active())
                || self.terrain_loading();
            if !loading && since.elapsed() > Duration::from_millis(50) || since.elapsed() > PATIENCE
            {
                play.since = None;
            }
        }
        let runs = speed.filter(|_| play.settled() && !play.tape.ended());
        if play.was_playing && runs.is_none() {
            self.audio.stop_all();
        }
        play.was_playing = runs.is_some();
        let before = play.partial;
        if let Some(speed) = runs {
            let passed = elapsed.min(Duration::from_millis(250)).as_secs_f64();
            play.partial += passed * 20.0 * speed.max(0.0);
            while play.partial >= 1.0 {
                if started.elapsed() > FRAME {
                    play.partial = 0.0;
                    break;
                }
                self.vision_play_step(play, true, event_loop)?;
                steps += 1;
                play.partial -= 1.0;
            }
        }
        if steps == 0 && play.ticked.elapsed() >= Duration::from_millis(50) {
            // The editor's own sounds go on over a still picture.
            self.tick_sound_engine();
        }
        if steps > 0 || play.ticked.elapsed() >= Duration::from_millis(50) {
            play.ticked = started;
        }
        let ticks = f64::from(steps) + play.partial - before;
        let sim = Duration::from_secs_f64(ticks.max(0.0) / 20.0);
        self.vision_play_clock(play, sim, steps);
        Ok(())
    }

    /// Sets every clock of the picture to the recording's.
    pub(super) fn vision_play_clock(&mut self, play: &Play, sim: Duration, steps: u32) {
        let partial = play.partial as f32;
        self.clock.advance_set(sim, steps, partial);
        self.frame_ticks = sim.as_secs_f32() * 20.0;
        self.replay.virtual_tick_ms = partial * 50.0;
        (self.yaw, self.pitch) = look_at(play.look, &play.looks, partial);
    }

    /// Whether the replay goes without the player's hands.
    pub(super) fn vision_hides_hand(&self) -> bool {
        self.vision_replaying() && !shot_hand().unwrap_or_else(|| REPLAY.get().hand)
    }

    /// Where the recording's player sees from.
    pub(super) fn vision_player_view(&self, partial: f32) -> Option<Pose> {
        let p = self.player.as_ref()?;
        let (from, t) = (self.previous_position, f64::from(partial));
        let eye = lerp(partial, self.view.eye_height_old, self.view.eye_height);
        let at = [
            lerp_d(t, from.x, p.position.x),
            lerp_d(t, from.y, p.position.y) + f64::from(eye),
            lerp_d(t, from.z, p.position.z),
        ];
        let mut pose = Pose::new(at, self.yaw, self.pitch);
        pose.fov = self.settings.fov;
        Some(pose)
    }

    /// Where the picture is seen from now.
    fn vision_seen_from(&self, tick: i32, partial: f64) -> Option<Pose> {
        let own = self.vision_player_view(partial as f32);
        let at = f64::from(tick) + partial;
        with(|v| v.studio().and_then(|s| s.desk.camera(at, own))).or(own)
    }

    pub(super) fn vision_place_camera(&mut self, tick: i32, partial: f64) {
        let own = self.vision_player_view(partial as f32);
        let at = f64::from(tick) + partial;
        let camera = with(|v| v.studio().and_then(|s| s.desk.camera(at, own)));
        self.vision_set_camera(camera);
    }

    /// Looks from `camera`, or as the player did.
    pub(super) fn vision_set_camera(&mut self, camera: Option<Pose>) {
        self.control_camera = camera.map(|p| ControlCamera {
            position: Vec3::new(p.x, p.y, p.z),
            yaw: p.yaw,
            pitch: p.pitch,
            roll: Some(p.roll),
            fov: Some(p.fov),
        });
        // The player is in the picture once it isn't theirs.
        self.camera_type = if camera.is_some() {
            CameraType::ThirdPersonBack
        } else {
            CameraType::FirstPerson
        };
    }

    /// The free camera flies.
    fn vision_free_camera(&mut self, elapsed: Duration) {
        let steering = with(|v| v.studio().is_some_and(|s| s.desk.steering)) && self.focused;
        self.vision_grab(steering);
        let collides = REPLAY.get().collide;
        let flight = with(|v| {
            let desk = &mut v.studio()?.desk;
            Some((desk.fly.take()?, desk.held, desk.fly_speed))
        });
        let Some((mut fly, held, speed)) = flight else {
            return;
        };
        fly.advance(held, speed, elapsed.as_secs_f64(), |from, delta| {
            if collides {
                self.vision_free_way(from, delta, fly::RADIUS)
            } else {
                delta
            }
        });
        with(|v| {
            if let Some(s) = v.studio() {
                s.desk.fly = Some(fly);
            }
        });
    }

    /// The mouse moved by `x`, `y` pixels; whether the free camera took it.
    pub(in crate::game) fn vision_mouse_steers(&mut self, x: f64, y: f64) -> bool {
        if !self.vision_replaying() {
            return false;
        }
        let turn = fly::degrees_per_pixel(self.settings.sensitivity);
        with(|v| {
            let Some(desk) = v.studio().map(|s| &mut s.desk).filter(|d| d.steering) else {
                return false;
            };
            if let Some(fly) = &mut desk.fly {
                fly.look(x as f32, y as f32, turn);
            }
            true
        })
    }

    /// Holds the pointer in place while the free camera is steered.
    fn vision_grab(&mut self, on: bool) {
        let changes = ROOM.with_borrow_mut(|r| std::mem::replace(&mut r.grabbed, on) != on);
        if !changes || self.options.offscreen {
            return;
        }
        let Some(window) = &self.window else { return };
        use winit::window::CursorGrabMode;
        if on {
            let locked = window.set_cursor_grab(CursorGrabMode::Locked);
            if locked.is_err() {
                let _ = window.set_cursor_grab(CursorGrabMode::Confined);
            }
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
        }
        window.set_cursor_visible(!on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_between_two_ticks_goes_the_short_way_round() {
        let looks = [(0.25, (170.0, 0.0)), (0.75, (-170.0, 10.0))];
        assert_eq!(look_at((160.0, 0.0), &looks, 0.0), (160.0, 0.0));
        assert_eq!(look_at((160.0, 0.0), &looks, 0.25), (170.0, 0.0));
        assert_eq!(look_at((160.0, 0.0), &looks, 0.5), (180.0, 5.0));
        assert_eq!(look_at((160.0, 0.0), &looks, 0.9), (-170.0, 10.0));
        assert_eq!(look_at((5.0, 6.0), &[], 0.5), (5.0, 6.0));
    }
}
