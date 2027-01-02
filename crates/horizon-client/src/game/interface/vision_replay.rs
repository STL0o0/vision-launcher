//! What Vision's Replay (`crates/vision-replay`) records of the game: every packet the client is
//! told, what the player does by themself, where they look, and now and then the whole world, so
//! that a clip can begin anywhere. `vision_replay_play.rs` plays it, `vision_replay_export.rs`
//! films it.
use super::{Game, Screen, vision_hub::with};
use horizon_client::items::ItemStack;
use horizon_core::nbt::Tag;
use horizon_protocol::{
    entity_data::{Value, serializer},
    packets::play::{self, Clientbound as C, Serverbound as S},
};
use std::{
    cell::RefCell,
    collections::HashSet,
    time::{Duration, Instant},
};
use vision_client::{
    ReplayKey,
    screens::{self, Row},
    vision_replay::{
        file::{Camera, Clip, Header, Record, World, deflate, kind},
        highlights::{Detector, Kind, clip_around},
        hud,
        mirror::{self, Mirror},
        record::Recorder,
        settings::REPLAY,
    },
};

/// How long an offered highlight waits for an answer.
const OFFER: Duration = Duration::from_secs(10);
/// Between two notes of where the player looks.
const CAMERA_EVERY: Duration = Duration::from_micros(8_300);
/// `LevelEvent.PARTICLES_DESTROY_BLOCK`: the sound and the particles of a broken block.
const BLOCK_BROKEN: i32 = 2001;
/// `ClientboundEntityEventPacket`: a living entity dies.
const DIES: i8 = 3;
/// The pause screen's rows, between the game's own and those of its mods.
const START: u8 = 31;
const PAUSE: u8 = 32;
const CANCEL: u8 = 33;
/// The stage of a crack that isn't there.
const NO_CRACK: u8 = 255;

/// What was last written of the player.
#[derive(Default)]
struct Own {
    place: Option<([f64; 3], f32, f32)>,
    flags: Option<(u8, u8, i32)>,
    selected: Option<usize>,
    items: Vec<Option<ItemStack>>,
    crack: Option<([i32; 3], u8)>,
}

struct Offer {
    kind: Kind,
    clip: Clip,
    until: Instant,
}

#[derive(Default)]
struct Kept {
    recorder: Recorder,
    mirror: Mirror,
    detector: Detector,
    /// Entities the server said died.
    died: HashSet<i32>,
    offer: Option<Offer>,
    own: Own,
    looked: Option<(Instant, f32, f32)>,
    /// Where the running take began.
    take: i32,
    /// This world's file couldn't be made; not tried again until the next one.
    failed: bool,
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::default();
}

fn kept<T>(what: impl FnOnce(&mut Kept) -> T) -> T {
    KEPT.with_borrow_mut(what)
}

fn tell(text: &str) {
    with(|v| v.tell("Replay", text));
}

/// What a replay is told of `packet`, if anything.
fn recorded(packet: &C) -> Option<Vec<u8>> {
    let told = match packet {
        // Between this client and that server.
        C::KeepAlive(_)
        | C::Ping(_)
        | C::PongResponse(_)
        | C::CookieRequest(_)
        | C::StoreCookie(_)
        | C::Transfer(_)
        | C::Disconnect(_)
        | C::ResourcePackPush(_)
        | C::ResourcePackPop(_)
        | C::StartConfiguration(_)
        | C::BlockChangedAck(_)
        | C::ChunkBatchStart(_)
        | C::ChunkBatchFinished(_)
        | C::DeleteChat(_)
        // Nothing of it shows.
        | C::CustomChatCompletions(_)
        | C::Commands(_)
        | C::UpdateRecipes(_)
        | C::RecipeBookAdd(_)
        | C::RecipeBookRemove(_)
        | C::RecipeBookSettings(_)
        | C::PlaceGhostRecipe(_)
        | C::ServerLinks(_)
        | C::UpdateAdvancements(_)
        | C::AwardStats(_)
        | C::TagQuery(_)
        | C::DebugSample(_)
        | C::DebugEvent(_)
        | C::DebugBlockValue(_)
        | C::DebugChunkValue(_)
        | C::DebugEntityValue(_)
        | C::GameTestHighlightPos(_)
        // The player's own place is written every tick, however they came there.
        | C::PlayerPosition(_)
        | C::PlayerRotation(_)
        | C::PlayerLookAt(_)
        | C::MoveVehicle(_) => return None,
        C::CustomPayload(p)
            if p.channel != horizon_protocol::attachment_sync::CHANNEL
                && p.channel != horizon_protocol::head_rotation_sync::CHANNEL =>
        {
            return None;
        }
        // Nobody can sign it again.
        C::PlayerChat(p) => C::DisguisedChat(play::DisguisedChat {
            message: p
                .unsigned_content
                .clone()
                .unwrap_or_else(|| Tag::String(p.content.as_str().into())),
            chat_type: p.chat_type.clone(),
        }),
        _ => return Some(packet.encode()),
    };
    Some(told.encode())
}

impl Kept {
    fn play(&self, packet: &C) {
        self.recorder.write(kind::PLAY, packet.encode());
    }
}

impl Game<'_> {
    /// This is the window's game and what it shows is not a replay.
    fn vision_replays(&self) -> bool {
        self.options.is_client_start() && self.lan_acting.is_none() && !self.replay.playing()
    }

    /// The client is about to take in `packet`.
    pub(in crate::game) fn vision_heard(&mut self, packet: &C) {
        if let C::CustomPayload(p) = packet {
            vision_client::mods::voice_chat::heard(&p.channel, &p.data);
        }
        if !self.vision_replays() {
            return;
        }
        kept(|k| {
            let now = k.recorder.tick_now();
            k.mirror.apply(packet, now);
        });
        if !REPLAY.get().on {
            return;
        }
        if let C::Login(_) = packet {
            self.vision_recording_joins();
        }
        let own = self.own_entity_id();
        kept(|k| {
            if !k.recorder.attached() {
                return;
            }
            let now = k.recorder.tick_now();
            match packet {
                C::EntityEvent(p) if p.event == DIES => {
                    k.died.insert(p.id);
                }
                C::AddEntity(p) => {
                    k.died.remove(&p.id);
                }
                C::DamageEvent(p) => {
                    let hits = REPLAY.get().combo_hits as i32;
                    k.detector.damaged(p.id, own, now, hits);
                }
                _ => {}
            }
            if let Some(told) = recorded(packet) {
                k.recorder.write(kind::PLAY, told);
            }
        });
    }

    /// A line the server said, and not another player.
    pub(in crate::game) fn vision_said(&self, text: &str) {
        let Some(r) = self.remote.as_ref().filter(|_| self.vision_replays()) else {
            return;
        };
        kept(|k| {
            if k.recorder.attached() {
                let now = k.recorder.tick_now();
                k.detector.message(text, &r.profile_name, now);
            }
        });
    }

    fn vision_replay_header(&self) -> Option<Header> {
        let r = self.remote.as_ref()?;
        Some(Header {
            protocol: horizon_protocol::PROTOCOL_VERSION,
            game: horizon_core::VANILLA_VERSION.into(),
            uuid: r.profile,
            name: r.profile_name.clone(),
            local: self.has_singleplayer_server(),
            world: self.vision_place().name,
        })
    }

    /// Begins or goes on with a file, and writes what the connection was configured with.
    fn vision_replay_opens(&mut self) -> bool {
        let Some(header) = self.vision_replay_header() else {
            return false;
        };
        let folders = REPLAY.get().folders(&with(|v| v.root().to_owned()));
        let Some(r) = self.remote.as_ref() else {
            return false;
        };
        let configuration = horizon_client::studio::configuration::packets(&r.registries);
        kept(|k| {
            if !k.recorder.attached()
                && let Err(error) = k.recorder.open(folders, &header)
            {
                log::warn!("Vision: could not begin a recording: {error}");
                k.failed = true;
                return false;
            }
            for packet in &configuration {
                let mut w = horizon_protocol::buf::Writer::new();
                w.varint(packet.id);
                w.data.extend_from_slice(&packet.payload);
                k.recorder.write(kind::CONFIG, w.data);
            }
            (k.own, k.died, k.offer) = Default::default();
            k.detector = Detector::default();
            true
        })
    }

    /// A world was entered: the Login comes next.
    fn vision_recording_joins(&mut self) {
        kept(|k| k.failed = false);
        self.vision_replay_opens();
    }

    /// What the player did in the tick that ends, and what is due after it.
    pub(in crate::game) fn vision_replay_tick(&mut self) {
        if !self.vision_replays() {
            return;
        }
        let set = REPLAY.get();
        let (attached, failed, writing) = kept(|k| {
            let writing = k.recorder.status().writing;
            (k.recorder.attached(), k.failed, writing)
        });
        if !set.on {
            if writing {
                kept(|k| k.recorder.finish(false));
            }
            hud::show(false);
            return;
        }
        let there = self
            .remote
            .as_ref()
            .is_some_and(|r| r.has_level() && r.reconfiguring.is_none());
        if self.remote.is_none() {
            if attached {
                kept(|k| k.recorder.close(set.menu));
            }
        } else if there && !attached && !failed && self.player.is_some() {
            // Switched on in the middle of a game.
            if self.vision_replay_opens() {
                self.vision_keep_world();
            }
        }
        if there && kept(|k| k.recorder.attached()) {
            self.vision_own_state();
            let screen = (self.screen != Screen::Playing).then(|| self.screen.id());
            let window = self.renderer.as_ref();
            let window = window.map_or([0; 2], |r| [r.config.width, r.config.height]);
            let arrived = self.remote.as_ref().is_some_and(|r| r.loaded_sent);
            kept(|k| {
                k.recorder.screen(screen);
                k.recorder.window(window);
                if arrived {
                    k.recorder.spawned();
                }
            });
        }
        kept(|k| k.recorder.tick());
        if there && kept(|k| k.recorder.world_due()) {
            self.vision_keep_world();
        }
        self.vision_highlights();
        self.vision_replay_keys();
        kept(|k| {
            let status = k.recorder.status();
            hud::show(status.recording && !status.paused);
            if k.recorder.take_saved() && set.notify {
                tell("Saved a clip");
            }
        });
    }

    fn vision_highlights(&mut self) {
        let facts = self.res.facts();
        let set = REPLAY.get();
        kept(|k| {
            if k.recorder.attached() {
                let now = k.recorder.tick_now();
                let bed = |[x, y, z]: [i32; 3]| {
                    facts.get(self.world.block(x, y, z)).name.ends_with("_bed")
                };
                k.detector.tick(now, |id| k.died.contains(&id), bed);
            }
            for (found, now) in k.detector.take() {
                k.recorder.highlight(found.colour(), found.label());
                if !set.shadow || k.recorder.shadow_paused() || !set.offers(found) {
                    continue;
                }
                let clip = clip_around(now, set.after as i32, set.clip_seconds());
                let clip = Clip::new(clip.start.max(k.recorder.resumed_at()), clip.end);
                let key = |bind: &vision_client::vision_config::Keybind| {
                    bind.label(|k| horizon_client::keybinds::display_name(k).plain())
                };
                tell(&format!(
                    "Save the {}? ({} to save, {} to skip)",
                    found.label().to_lowercase(),
                    key(&set.accept_key),
                    key(&set.decline_key),
                ));
                k.offer = Some(Offer {
                    kind: found,
                    clip,
                    until: Instant::now() + OFFER,
                });
            }
            if k.offer.as_ref().is_some_and(|o| o.until < Instant::now()) {
                k.offer = None;
            }
        });
    }

    fn vision_replay_keys(&mut self) {
        let set = REPLAY.get();
        for key in with(vision_client::Vision::take_replay_keys) {
            match key {
                ReplayKey::Record => {
                    if kept(|k| k.recorder.status().writing) {
                        self.vision_toggle_recording();
                    } else {
                        tell("Join a world to record");
                    }
                }
                ReplayKey::Save(seconds) if set.shadow => {
                    if let Some(told) = kept(|k| k.recorder.save_last(seconds)) {
                        tell(&told);
                    }
                }
                ReplayKey::Save(_) => tell("Shadow Replay is off"),
                ReplayKey::PauseShadow => tell(kept(|k| k.recorder.toggle_shadow())),
                ReplayKey::Marker => {
                    if kept(|k| k.recorder.add_marker()) {
                        tell("Marker added");
                    }
                }
                ReplayKey::Accept => {
                    let offer = kept(|k| {
                        let offer = k.offer.take()?;
                        k.recorder.request_clip(offer.clip).then_some(offer.kind)
                    });
                    if let Some(found) = offer {
                        tell(&format!("Saving the {}", found.label().to_lowercase()));
                    }
                }
                ReplayKey::Decline => {
                    if kept(|k| k.offer.take()).is_some() {
                        tell("Highlight skipped");
                    }
                }
            }
        }
    }

    /// Starts or stops a take. Whoever asked for it may ask for its name after.
    pub(in crate::game) fn vision_toggle_recording(&mut self) {
        let told = kept(|k| {
            k.recorder.toggle();
            let recording = k.recorder.status().recording;
            if recording {
                k.take = k.recorder.tick_now();
            }
            recording
        });
        tell(if told {
            "Recording"
        } else {
            "Recording stopped"
        });
    }

    /// What the pause screen offers for a recording.
    pub(in crate::game) fn vision_recording_rows(&self) -> Vec<Row> {
        let row = |id, label: &str, icon| Row {
            id,
            label: label.into(),
            icon,
            on: true,
            tip: String::new(),
            at: None,
            kind: screens::Kind::Plain,
        };
        match self.vision_recording() {
            None => Vec::new(),
            Some((false, _)) => vec![row(START, "Start Recording", "camera")],
            Some((true, paused)) => vec![
                row(START, "Stop Recording", "camera"),
                if paused {
                    row(PAUSE, "Resume Recording", "play")
                } else {
                    row(PAUSE, "Pause Recording", "clock")
                },
                row(CANCEL, "Cancel Recording", "trash"),
            ],
        }
    }

    /// Does what one of those rows says. Whether `id` was one.
    pub(in crate::game) fn vision_recording_row(&mut self, id: u8) -> bool {
        if ![START, PAUSE, CANCEL].contains(&id) {
            return false;
        }
        let Some((recording, _)) = self.vision_recording() else {
            return true;
        };
        if id == START && recording {
            self.vision_name_recording();
            return true;
        }
        match id {
            START => self.vision_toggle_recording(),
            PAUSE => self.vision_pause_recording(),
            _ => self.vision_cancel_recording(),
        }
        self.pause_focus = None;
        self.set_screen(Screen::Playing);
        self.capture(true);
        true
    }

    /// Stops the take from the pause menu and asks for its name.
    pub(in crate::game) fn vision_name_recording(&mut self) {
        let named = kept(|k| {
            let file = k.recorder.file()?.file_name()?.to_string_lossy();
            Some((file.into_owned(), k.take))
        });
        self.vision_toggle_recording();
        if let Some((file, start)) = named {
            self.open_vision(|v| v.name_take(file, start));
        }
    }
    pub(in crate::game) fn vision_pause_recording(&mut self) {
        kept(|k| k.recorder.toggle_pause());
    }
    pub(in crate::game) fn vision_cancel_recording(&mut self) {
        kept(|k| k.recorder.cancel());
        tell("Recording cancelled");
    }
    /// Whether a take runs and whether it's paused; none where there is nothing to record.
    pub(in crate::game) fn vision_recording(&self) -> Option<(bool, bool)> {
        let status = kept(|k| k.recorder.status());
        (status.writing && self.vision_replays()).then_some((status.recording, status.paused))
    }

    /// The game closes: what was recorded is sorted away first.
    pub(in crate::game) fn vision_replay_ends(&mut self) {
        if self.options.is_client_start() {
            kept(|k| k.recorder.finish(true));
        }
    }

    /// Where the player looks in this frame, between two ticks.
    pub(in crate::game) fn vision_replay_looks(&mut self) {
        if !self.vision_replays() || self.player.is_none() {
            return;
        }
        let (yaw, pitch) = (self.yaw, self.pitch);
        let partial = self.clock.camera_fraction() as f32;
        kept(|k| {
            let now = Instant::now();
            let due = k.looked.is_none_or(|(at, y, p)| {
                now.duration_since(at) >= CAMERA_EVERY && (y, p) != (yaw, pitch)
            });
            if due && k.recorder.attached() {
                k.looked = Some((now, yaw, pitch));
                let camera = Camera {
                    partial,
                    yaw,
                    pitch,
                };
                k.recorder.write(kind::CAMERA, camera.encode());
            }
        });
    }

    /// Writes what only this client knows of its player, where it changed.
    fn vision_own_state(&mut self) {
        let (Some(r), Some(p)) = (self.remote.as_ref(), self.player.as_ref()) else {
            return;
        };
        let id = r.entity_id;
        let place = (
            [p.position.x, p.position.y, p.position.z],
            self.yaw,
            self.pitch,
        );
        let using = match self.using {
            Some(_) => 1 | u8::from(self.hand == super::Hand::Off) << 1,
            None => 0,
        };
        let crouching =
            p.local_crouching || matches!(p.pose, horizon_client::pose::Pose::Crouching);
        let shared = u8::from(crouching) << 1
            | u8::from(p.sprinting) << 3
            | u8::from(p.swimming) << 4
            | u8::from(r.own_invisible) << 5
            | u8::from(r.own_glowing) << 6
            | u8::from(p.fall_flying) << 7
            | u8::from(r.own_on_fire);
        let flags = (shared, using, p.pose.id());
        let crack = self
            .mining
            .as_ref()
            .and_then(|m| m.stage().map(|stage| (m.pos, stage)));
        kept(|k| {
            // Every tick: a replay's own player would fall or slide on in between.
            k.play(&C::PlayerPosition(play::PlayerPosition {
                teleport: 0,
                position: place.0,
                delta: [0.0; 3],
                yaw: place.1,
                pitch: place.2,
                relatives: 0,
            }));
            k.own.place = Some(place);
            if k.own.flags.replace(flags) != Some(flags) {
                k.play(&C::SetEntityData(play::SetEntityData {
                    id,
                    values: vec![
                        (0, serializer::BYTE, Value::Byte(shared as i8)),
                        (6, serializer::POSE, Value::Id(flags.2)),
                        (8, serializer::BYTE, Value::Byte(using as i8)),
                    ],
                }));
            }
            if k.own.selected.replace(self.selected) != Some(self.selected) {
                let slot = self.selected as i32;
                k.play(&C::SetHeldSlot(play::SetHeldSlot { slot }));
            }
            let first = k.own.items.is_empty();
            // Inventory slots 36 to 39 are feet to head; `armor` is head first.
            let stacks = (self.inventory.iter())
                .chain(self.armor.iter().rev())
                .chain([&self.offhand]);
            for (slot, stack) in stacks.enumerate() {
                if first {
                    k.own.items.push(None);
                }
                if k.own.items[slot] != *stack {
                    k.own.items[slot] = stack.clone();
                    k.play(&C::SetPlayerInventory(play::SetPlayerInventory {
                        slot: slot as i32,
                        item: self.to_network(stack),
                    }));
                }
            }
            if k.own.crack != crack {
                let gone = k.own.crack.filter(|c| Some(c.0) != crack.map(|c| c.0));
                for (pos, progress) in gone.map(|c| (c.0, NO_CRACK)).into_iter().chain(crack) {
                    k.play(&C::BlockDestruction(play::BlockDestruction {
                        id,
                        pos,
                        progress,
                    }));
                }
                k.own.crack = crack;
            }
        });
    }

    /// The player's arm moves.
    pub(in crate::game) fn vision_swung(&self, hand: super::Hand, kind: i32, duration: i32) {
        let Some(r) = self.remote.as_ref().filter(|_| self.vision_replays()) else {
            return;
        };
        let packet = C::SwingAnimation(play::SwingAnimation {
            id: r.entity_id,
            hand: i32::from(hand == super::Hand::Off),
            kind,
            duration,
        });
        kept(|k| {
            if k.recorder.attached() {
                k.play(&packet);
            }
        });
    }

    /// The player broke the block `state` at `pos`: the server tells that to the others only.
    pub(in crate::game) fn vision_broke(&self, pos: [i32; 3], state: super::BlockStateId) {
        if !self.vision_replays() {
            return;
        }
        let bed = self.res.facts().get(state).name.ends_with("_bed");
        kept(|k| {
            if !k.recorder.attached() {
                return;
            }
            k.play(&C::LevelEvent(play::LevelEvent {
                kind: BLOCK_BROKEN,
                pos,
                data: state.0 as i32,
                global: false,
            }));
            if bed {
                let now = k.recorder.tick_now();
                k.detector.bed_broken(pos, now);
            }
        });
    }

    /// What the player tells the server of others and of what they steer.
    pub(in crate::game) fn vision_sent(&self, packet: &S) {
        if !matches!(packet, S::Attack(_) | S::MoveVehicle(_)) || !self.vision_replays() {
            return;
        }
        kept(|k| {
            if !k.recorder.attached() {
                return;
            }
            match packet {
                S::Attack(p) => {
                    let player = |m: &&horizon_client::mobs::Mob| {
                        m.id as i32 == p.id
                            && m.kind.id.trim_start_matches("minecraft:") == "player"
                    };
                    if self.mobs.iter().any(|m| player(&m)) {
                        let now = k.recorder.tick_now();
                        k.detector.attacked(p.id, now);
                    }
                }
                S::MoveVehicle(p) => k.play(&C::MoveVehicle(play::MoveVehicle {
                    position: p.position,
                    yaw: p.yaw,
                    pitch: p.pitch,
                })),
                _ => {}
            }
        });
    }

    /// Runs `what`, in which the player acts: a server doesn't tell them the sounds they make
    /// themself.
    pub(in crate::game) fn vision_acting<T>(&mut self, what: impl FnOnce(&mut Self) -> T) -> T {
        if self.vision_replaying() {
            // The recording has these sounds.
            let hushed = std::mem::replace(&mut self.audio.hushed, true);
            let out = what(self);
            self.audio.hushed = hushed;
            return out;
        }
        let listens = self.audio.capture.is_none()
            && self.vision_replays()
            && kept(|k| k.recorder.attached());
        if !listens {
            return what(self);
        }
        self.audio.capture = Some(Vec::new());
        let out = what(self);
        let sounds = self.audio.capture.take().unwrap_or_default();
        kept(|k| {
            for sound in sounds {
                // The event of the broken block has it.
                if sound.event.ends_with(".break") {
                    continue;
                }
                let [x, y, z] = sound.position.map(|v| (v * 8.0) as i32);
                k.play(&C::Sound(play::Sound {
                    sound: (-1, Some((sound.event, None))),
                    source: sound.source as i32,
                    x,
                    y,
                    z,
                    volume: sound.volume,
                    pitch: sound.pitch,
                    seed: 0,
                }));
            }
        });
        out
    }

    /// Writes the world as it is, for a replay to begin at. Its blocks are encoded on another
    /// thread: they are shared, not copied.
    fn vision_keep_world(&mut self) {
        let now = kept(|k| k.recorder.tick_now());
        let Some(r) = self.remote.as_ref() else {
            return;
        };
        let mut head = vec![
            C::Login(play::Login {
                player_id: r.entity_id,
                hardcore: self.level.hardcore,
                levels: vec![r.level.clone()],
                max_players: 20,
                chunk_radius: r.view_distance,
                simulation_distance: self.settings.simulation_distance,
                reduced_debug_info: r.reduced_debug_info,
                show_death_screen: true,
                limited_crafting: r.do_limited_crafting,
                spawn: play::SpawnInfo {
                    dimension_type: r
                        .registries
                        .id("minecraft:dimension_type", &r.dimension.name)
                        .unwrap_or(0),
                    dimension: r.level.clone(),
                    game_type: self.mode_id() as _,
                    previous_game_type: None,
                    flat: r.flat,
                    last_death: None,
                    portal_cooldown: 0,
                    sea_level: 63,
                },
                online_mode: false,
                enforces_secure_chat: false,
            }),
            mirror::radius(r.view_distance),
            C::SetChunkCacheCenter(play::SetChunkCacheCenter {
                x: r.chunk_center.0,
                z: r.chunk_center.1,
            }),
        ];
        if let Some(p) = &self.player {
            head.push(C::PlayerPosition(play::PlayerPosition {
                teleport: 0,
                position: [p.position.x, p.position.y, p.position.z],
                delta: [0.0; 3],
                yaw: self.yaw,
                pitch: self.pitch,
                relatives: 0,
            }));
        }
        head.extend(horizon_client::studio::snapshot::packets(
            &self.session_snapshot_state(r),
        ));
        let mut tail = r.entity_mirror.packets();
        kept(|k| {
            head.extend(k.mirror.packets());
            tail.extend(k.mirror.entity_packets(now));
            // What the player carries and does is written again after it.
            k.own = Own::default();
        });
        let encoder = self.recording_chunk_encoder(r);
        let chunks: Vec<_> = self.recording_chunks(r).into_iter().cloned().collect();
        let entities: horizon_client::fast_hash::FxHashMap<_, _> = self
            .world
            .block_entities
            .iter()
            .map(|(pos, entity)| (*pos, entity.clone()))
            .collect();
        let level = r.level.clone();
        let Some((place, tick)) = kept(|k| k.recorder.reserve_world()) else {
            return;
        };
        let work = move || {
            let pack = |packet: &C| deflate(&packet.encode());
            let blocks = chunks.iter().map(|chunk| {
                let encoded = encoder.encode(chunk, &entities);
                pack(&C::LevelChunkWithLight(encoded))
            });
            let frames = (head.iter().map(pack))
                .chain(blocks)
                .chain(tail.iter().map(pack))
                .collect();
            let world = World { level, frames };
            place.fill(Record::new(kind::WORLD, tick, world.encode()));
        };
        let thread = std::thread::Builder::new().name("Replay world".into());
        if let Err(error) = thread.spawn(work) {
            log::warn!("Vision: could not keep the world for a replay: {error}");
        }
    }
}
