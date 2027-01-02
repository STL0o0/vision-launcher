//! Where Vision's Hypixel mod (`vision_mods::hypixel`) reaches the game: what the server says of
//! the place the player is in, their chat, and what of the screen and the world is shown there.
//! `VISION_TEST_HYPIXEL=BEDWARS,BEDWARS_EIGHT_ONE,Aquarium` tries it in any world.
use super::{Game, names::NAME_TAG_UNIT};
use crate::game::native_title_request::PendingTitleRequest;
use crate::game::native_world_request::TitleState;
use horizon_client::chat::ChatSource;
use horizon_client::command::{ArgType, Dispatcher, MOD_COMMAND, NodeKind, Suggests};
use horizon_client::gfx::vision_shapes::{Blend, Paint, Shapes};
use horizon_client::hud_layout::GuiDraw;
use horizon_client::tab_list::{TabPlayer, TabTexts};
use horizon_client::{mesher::Vertex, mobs::Mob, text::Text, vision::Heights};
use horizon_protocol::packets::{configuration::CustomPayload, play::Serverbound as S};
use std::collections::HashSet;
use std::sync::{Arc, LazyLock};
use std::time::Instant;
use vision_client::mods::chat::tabs;
use vision_client::mods::hitboxes::Cam;
use vision_client::mods::hypixel::{
    self as mods, Channel, DING, Fatigue, Hypixel,
    chat::{Do, Me, State},
    games::{self, Bars, Hidden, Limit},
    place::{self, Place},
};

const ADDRESS: &str = "mc.hypixel.net";
/// The armour stand over the hole players jump into The Pit through, and how far below it the
/// place they come from ends.
const PIT: (&str, f64) = ("JUMP! FIGHT!", 5.0);

/// The place to try the mod in, where no server says one.
static PRETENDED: LazyLock<Option<Place>> = LazyLock::new(|| {
    let said = std::env::var("VISION_TEST_HYPIXEL").ok()?;
    Some(Place::pretend(&said))
});

/// Names for `/play`.
static PLAY: LazyLock<&'static [&'static str]> = LazyLock::new(|| Vec::leak(place::names("")));

#[derive(Default)]
pub(in crate::game) struct VisionHypixel {
    state: State,
    /// The settings, while they count: at Hypixel, with the mod switched on.
    set: Option<Arc<Hypixel>>,
    pub(super) connected: bool,
    /// The server knows the messages of `place`, and was asked for them.
    hello: bool,
    asked: bool,
    /// When the player last did something, and where they looked.
    touched: Option<Instant>,
    view: [f32; 2],
    tick: u64,
    /// What was last worked out, and what for.
    known: Option<(Arc<Hypixel>, Place)>,
    limit: Option<Limit>,
    sumo: Option<i32>,
    hidden: Hidden,
    plain: bool,
    armour: (bool, bool),
    /// The armour stands whose names say nothing.
    needless: HashSet<u32>,
    /// Under this in The Pit nothing above it is drawn.
    pit: Option<f64>,
    in_pit: bool,
    chests: HashSet<[i32; 3]>,
    titles: [String; 2],
    limbo: Option<Instant>,
    /// For how many ticks few blocks were left.
    few: Option<u32>,
    started: bool,
}

impl VisionHypixel {
    /// The settings and the place, while the mod is at work.
    fn here(&self) -> Option<(&Hypixel, &Place)> {
        Some((self.set.as_deref()?, &self.state.place))
    }

    /// What of the hearts and the other rows is drawn.
    pub(super) fn keep(&self, bars: Bars, draws: &mut Vec<GuiDraw>) {
        if bars == Bars::default() {
            return;
        }
        draws.retain(|draw| {
            let GuiDraw::Sprite { sprite, .. } = draw else {
                return true;
            };
            let name = sprite.strip_prefix("minecraft:").unwrap_or(sprite);
            let of = |start: &str| name.starts_with(start);
            !(bars.hearts && of("hud/heart/")
                || bars.hunger && of("hud/food")
                || bars.armour && of("hud/armor")
                || bars.air && of("hud/air"))
        });
    }

    /// Whether hearts are drawn as in a hardcore world.
    pub(super) fn hardcore(&self) -> bool {
        self.state.hardcore && self.set.as_ref().is_some_and(|set| set.hardcore)
    }

    pub(super) fn hides_action_bar(&self) -> bool {
        self.here()
            .is_some_and(|(set, place)| games::hides_action_bar(set, place))
    }

    pub(in crate::game) fn hides_boss_bar(&self, name: &Text) -> bool {
        self.here()
            .is_some_and(|(set, place)| games::hides_boss_bar(set, place, &name.plain()))
    }

    /// Whether the name of the armour stand `id` is left out.
    pub(in crate::game) fn hides_name(&self, id: u32) -> bool {
        !self.needless.is_empty() && self.needless.contains(&id)
    }

    /// Whether an armour stand at this height is left out.
    pub(in crate::game) fn hides_stand(&self, y: f64) -> bool {
        self.hidden.others || self.in_pit && self.pit.is_some_and(|spawn| y > spawn)
    }

    pub(super) fn hides_particle(&self, name: &str) -> bool {
        self.plain && games::cosmetic_particle(name)
    }

    /// How large a dropped item is drawn, nothing for one that is left out.
    pub(super) fn dropped(&self, item: &str) -> Option<f32> {
        let Some((set, place)) = self.here() else {
            return Some(1.0);
        };
        (!self.plain || !games::cosmetic_item(item)).then(|| games::item_scale(set, place, item))
    }

    pub(in crate::game) fn hides_armour(&self, item: &str) -> bool {
        let (leather, other) = self.armour;
        if !leather && !other {
            return false;
        }
        let item = item.strip_prefix("minecraft:").unwrap_or(item);
        if item.starts_with("leather_") {
            leather
        } else {
            other
        }
    }

    /// The most chunks that are drawn.
    pub(super) fn chunks(&self, own: i32) -> i32 {
        self.sumo.map_or(own, |most| own.min(most))
    }

    pub(super) fn frames(&self) -> Option<i32> {
        let set = self.set.as_ref()?;
        let since = self.limbo?.elapsed().as_secs_f32();
        games::limbo_frames(set, since).map(|frames| frames as i32)
    }

    /// The player list's texts the way the player wants them.
    pub(super) fn tidy(&self, texts: &mut TabTexts, players: &[&TabPlayer], own: u128) {
        let Some((set, place)) = self.here() else {
            return;
        };
        texts.no_ping = set.tab_no_ping && place.in_game();
        for (at, ((name, _), player)) in texts.rows.iter_mut().zip(players).enumerate() {
            if games::tab_note(set, place, &player.name, &name.plain()) {
                texts.bare.push(at);
            }
            let whole = std::mem::replace(name, Text::empty());
            *name = games::tab_name(set, place, whole, player.uuid == own);
        }
        for edge in [&mut texts.header, &mut texts.footer] {
            *edge = edge.as_ref().and_then(|text| games::tab_edge(set, text));
        }
    }

    pub(super) fn tidies(&self) -> bool {
        self.set.is_some()
    }
}

impl Game<'_> {
    pub(in crate::game) fn vision_hypixel_frame(&mut self) {
        let now = Instant::now();
        self.vision_hypixel_start();
        let connected = self.remote.is_some() && PRETENDED.is_some() || self.vision_hypixel();
        let all = mods::HYPIXEL.get();
        if std::mem::replace(&mut self.hypixel.connected, connected) != connected {
            let started = self.hypixel.started;
            let mut fresh = VisionHypixel {
                started,
                connected,
                ..Default::default()
            };
            // What the player asked for stays for the next time.
            fresh.state = std::mem::take(&mut self.hypixel.state);
            fresh.state.starts_over();
            if let Some(place) = PRETENDED.as_ref().filter(|_| connected) {
                fresh.state.moved(place.clone());
            }
            // These are to be taken back.
            fresh.limit = self.hypixel.limit.take();
            fresh.sumo = self.hypixel.sumo;
            fresh.known = self.hypixel.known.take();
            self.hypixel = fresh;
        }
        let on = connected && all.enabled;
        if on && self.hypixel.set.is_none() && PRETENDED.is_some() {
            let says = games::pretends(&self.hypixel.state.place);
            self.vision_hypixel_says(says);
        }
        self.hypixel.set = on.then_some(all);
        self.vision_hypixel_changes();
        let Some(set) = self.hypixel.set.clone() else {
            return;
        };
        if self.hypixel.hello && !self.hypixel.asked {
            self.hypixel.asked = true;
            self.vision_hypixel_tells(place::REGISTER, place::register());
            self.vision_hypixel_tells(place::PLAYER, place::ask_player());
        }
        let view = [self.yaw, self.pitch];
        if std::mem::replace(&mut self.hypixel.view, view) != view {
            self.hypixel.touched = Some(now);
        }
        while let Some(text) = self.hypixel.state.next(now) {
            self.send_signed_chat_input(&text);
        }
        for what in self.hypixel.state.take_done() {
            match what {
                Do::Tell(text) => super::vision_hub::with(|v| v.tell("Hypixel", &text)),
                Do::Ding => self.audio.play_ui(DING, 1.0, 1.0),
                Do::Tab(channel) => tabs::choose(match channel {
                    None => "/pc ",
                    Some(Channel::All) => "",
                    Some(Channel::Guild) => "/gc ",
                    Some(Channel::Officer) => "/oc ",
                }),
            }
        }
        self.vision_hypixel_titles(&set);
        if std::mem::replace(&mut self.hypixel.tick, self.ticks) != self.ticks {
            self.vision_hypixel_tick(&set);
        }
    }

    /// Joins as the game opens, once.
    fn vision_hypixel_start(&mut self) {
        if self.hypixel.started || self.title_state() != TitleState::Main {
            // Whoever is in a world already went somewhere else.
            self.hypixel.started |= self.title.is_none();
            return;
        }
        self.hypixel.started = true;
        let set = mods::HYPIXEL.get();
        if set.enabled && set.start && self.options.is_client_start() {
            let join = mod_api::TitleRequest::Connect(ADDRESS.into());
            self.native_title_request = Some(PendingTitleRequest::Title(join));
        }
    }

    /// Works out anew what goes by the place and the settings, when one of them changed.
    fn vision_hypixel_changes(&mut self) {
        let own = &self.hypixel;
        let same = match (&own.set, &own.known) {
            (None, None) => true,
            (Some(set), Some((known, place))) => {
                Arc::ptr_eq(set, known) && *place == own.state.place
            }
            _ => false,
        };
        if same {
            return;
        }
        let known = own.set.clone().map(|set| (set, own.state.place.clone()));
        let of = known.as_ref().map(|(set, place)| (&**set, place));
        let limit = of.and_then(|(set, place)| games::limit(set, place));
        let sumo = of
            .filter(|(set, place)| set.sumo && place.mode().contains("SUMO"))
            .map(|(set, _)| set.sumo_chunks as i32);
        let hidden = of.map(|(set, place)| Hidden::here(set, place));
        let plain = of.is_some_and(|(set, place)| games::plain_players(set, place));
        let armour = of.map(|(set, place)| games::hidden_armour(set, place));
        let limbo = of.is_some_and(|(_, place)| place.limbo());
        self.audio.set_muted(known.clone().map(|(set, place)| {
            let mutes = move |sound: &str| games::mutes(&set, &place, sound);
            Arc::new(mutes) as horizon_client::sound_engine::Muted
        }));
        let own = &mut self.hypixel;
        own.hidden = hidden.unwrap_or_default();
        own.plain = plain;
        own.armour = armour.unwrap_or_default();
        own.limbo = limbo.then(|| own.limbo.unwrap_or_else(Instant::now));
        own.needless.clear();
        own.known = known;
        let shorter = std::mem::replace(&mut own.sumo, sumo) != sumo;
        let recolour = std::mem::replace(&mut own.limit, limit) != limit;
        if shorter {
            self.apply_settings();
        }
        if recolour {
            self.vision_hypixel_heights(limit);
        }
    }

    fn vision_hypixel_heights(&mut self, limit: Option<Limit>) {
        horizon_client::vision::block_heights(limit.map(|limit| {
            let grey = (limit.by * 255.0).round() as u32;
            let states = self.res.facts().states.iter().enumerate();
            let tints = states.filter_map(|(state, facts)| {
                let at = games::limit_colour(&facts.name)?;
                let own = limit.own.map(|own| own[at]);
                Some((state as u32, own.unwrap_or(grey * 0x01_01_01)))
            });
            Heights {
                high: limit.high,
                low: limit.low,
                tints: tints.collect(),
            }
        }));
        self.all_sections_changed();
    }

    fn vision_hypixel_titles(&mut self, set: &Hypixel) {
        let plain = |text: &Option<Text>| text.as_ref().map(Text::plain).unwrap_or_default();
        let titles = match self.titles.time > 0 {
            true => [plain(&self.titles.title), plain(&self.titles.subtitle)],
            false => Default::default(),
        };
        if titles == self.hypixel.titles {
            return;
        }
        let strip = |text: &str| Text::literal(text).strip_legacy().plain();
        let [title, subtitle] = titles.each_ref().map(|text| strip(text));
        self.hypixel.titles = titles;
        if subtitle == "All chests have been refilled!" {
            self.hypixel.chests.clear();
        }
        if self.hypixel.state.title(set, &title, &subtitle) {
            self.titles.clear();
        }
    }

    fn vision_hypixel_tick(&mut self, set: &Hypixel) {
        self.hypixel.needless.clear();
        let place = &self.hypixel.state.place;
        if games::hides_tags(set, place) {
            let named = self.armor_stands.iter().filter(|a| a.name_visible);
            let needless = named.filter(|a| {
                let name = a.custom_name.as_ref();
                name.is_some_and(|name| games::needless_tag(&name.strip_legacy().plain()))
            });
            self.hypixel.needless = needless.map(|a| a.id).collect();
        }
        let y = self.player.as_ref().map(|p| p.position.y);
        if set.pit && place.game() == "PIT" {
            if self.hypixel.pit.is_none() {
                let hole = self.armor_stands.iter().find(|a| {
                    let name = a.custom_name.as_ref();
                    name.is_some_and(|name| name.strip_legacy().plain() == PIT.0)
                });
                self.hypixel.pit = hole.map(|a| a.position.y - PIT.1);
            }
            let spawn = self.hypixel.pit;
            self.hypixel.in_pit = spawn.zip(y).is_some_and(|(spawn, y)| y < spawn);
        } else {
            self.hypixel.in_pit = false;
        }
        self.vision_hypixel_blocks(set);
    }

    /// A sound when few blocks are left in the hand, and another a second later.
    fn vision_hypixel_blocks(&mut self, set: &Hypixel) {
        let few = self.held().is_some_and(|stack| {
            let blocks = self
                .res
                .items()
                .get(&stack.item)
                .is_some_and(|i| i.block.is_some());
            blocks && &*stack.item != "minecraft:tnt" && {
                let left = stack.count as f32;
                left > 4.0 && left <= set.blocks_at
            }
        });
        if !few || !games::counts_blocks(set, &self.hypixel.state.place) {
            self.hypixel.few = None;
            return;
        }
        let ticks = self.hypixel.few.map_or(0, |ticks| ticks + 1);
        self.hypixel.few = Some(ticks);
        if matches!(ticks, 0 | 20) && self.mode_id() == 0 {
            self.audio.play_ui(set.blocks_sound.sound(), 1.0, 1.0);
        }
    }

    fn vision_hypixel_tells(&mut self, channel: &str, data: Vec<u8>) {
        self.send(S::CustomPayload(CustomPayload {
            channel: channel.into(),
            data,
        }));
    }

    fn vision_hypixel_says(&mut self, text: Text) {
        self.add_chat_line(text, ChatSource::Client);
    }

    /// A message of the server on a channel of its own. Whether it was one of these.
    pub(in crate::game) fn vision_hypixel_message(&mut self, channel: &str, data: &[u8]) -> bool {
        match channel {
            place::HELLO => {
                self.hypixel.hello = true;
                self.hypixel.asked = false;
            }
            place::LOCATION => {
                if let Some(place) = Place::read(data) {
                    self.hypixel.state.moved(place);
                }
            }
            place::PLAYER => self.hypixel.state.rank = place::has_rank(data),
            _ => return false,
        }
        true
    }

    /// Another world begins.
    pub(in crate::game) fn vision_hypixel_arrives(&mut self) {
        let own = &mut self.hypixel;
        own.state.arrives(Instant::now());
        own.chests.clear();
        own.needless.clear();
        own.pit = None;
        own.in_pit = false;
    }

    /// A message of the server the way it is shown, or nothing.
    pub(in crate::game) fn vision_hypixel_hears(&mut self, text: Text) -> Option<Text> {
        let Some(set) = self.hypixel.set.clone() else {
            return Some(text);
        };
        let now = Instant::now();
        let name = self.own_profile_name();
        let me = Me {
            name: &name,
            idle: now.duration_since(*self.hypixel.touched.get_or_insert(now)),
        };
        let shown = self.hypixel.state.hear(&set, &text, &me, now)?;
        if let Some(before) = &shown.instead_of {
            self.ui.chat.take_back(before);
        }
        Some(shown.text)
    }

    /// Whether what the player wrote does not go to the server as it is.
    pub(in crate::game) fn vision_hypixel_keeps(&mut self, message: &str) -> bool {
        let Some(set) = self.hypixel.set.clone() else {
            return false;
        };
        let (own, now) = (&mut self.hypixel, Instant::now());
        own.touched = Some(now);
        if let Some(command) = message.strip_prefix('/')
            && let Some(answer) = own.state.command(&set, command, now)
        {
            for text in answer {
                self.vision_hypixel_says(text);
            }
            return true;
        }
        let kept = own.state.send(&set, message, now).err();
        kept.map(|note| self.vision_hypixel_says(note)).is_some()
    }

    /// The player pressed a key or a mouse button.
    pub(super) fn vision_hypixel_input(&mut self, pressed: bool) {
        let now = Instant::now();
        let own = &mut self.hypixel;
        own.touched = Some(now);
        if let Some(set) = own.set.clone().filter(|_| pressed) {
            own.state.input(&set, now);
        }
    }

    /// The commands of the mod, for the chat's colours and suggestions.
    pub(super) fn vision_hypixel_commands(&self, tree: &mut Dispatcher) {
        if !self.hypixel.connected || !mods::HYPIXEL.get().enabled {
            return;
        }
        let literal = |tree: &mut Dispatcher, parent: usize, name: &str| {
            let node = tree.literal(parent, name);
            tree.executes(node, MOD_COMMAND)
        };
        if mods::HYPIXEL.get().complete {
            let play = tree.find("play").unwrap_or_else(|| tree.literal(0, "play"));
            let children = tree.nodes[play].children.clone();
            let game = children
                .into_iter()
                .find(|child| matches!(tree.nodes[*child].kind, NodeKind::Argument { .. }));
            let game = game.unwrap_or_else(|| {
                let game = tree.argument(play, "game", ArgType::Greedy);
                tree.executes(game, MOD_COMMAND)
            });
            tree.suggests(game, Suggests::Fixed(*PLAY));
        }
        for name in ["requeue", "rq"] {
            literal(tree, 0, name);
        }
        for name in ["housingvisit", "hvisit", "skyblockvisit", "sbvisit"] {
            let visit = literal(tree, 0, name);
            let player = tree.argument(visit, "player", ArgType::Word);
            tree.executes(player, MOD_COMMAND);
        }
        for name in ["silentremove", "sremove"] {
            let remove = literal(tree, 0, name);
            for what in ["add", "remove"] {
                let what = literal(tree, remove, what);
                let player = tree.argument(what, "player", ArgType::Word);
                tree.executes(player, MOD_COMMAND);
            }
            for what in ["list", "clear"] {
                literal(tree, remove, what);
            }
        }
    }

    /// Whether the rows over the hotbar say something here.
    pub(super) fn vision_hypixel_bars(&self) -> Bars {
        let Some((set, place)) = self.hypixel.here() else {
            return Bars::default();
        };
        let whole = self.player.as_ref().is_some_and(|p| {
            f64::from(p.health.health()) >= p.attribute("minecraft:max_health").unwrap_or(20.0)
        });
        let barrier =
            |stack: &horizon_client::items::ItemStack| &*stack.item == "minecraft:barrier";
        let peaceful = self.inventory[8].as_ref().is_some_and(barrier);
        games::hidden_bars(set, place, whole, peaceful)
    }

    /// Whether this one is left out of the world.
    pub(in crate::game) fn vision_hypixel_hides(&self, mob: &Mob) -> bool {
        let own = &self.hypixel;
        if own.in_pit && own.pit.is_some_and(|spawn| mob.position.y > spawn) {
            return true;
        }
        if !own.hidden.any() {
            return false;
        }
        let uuid = self.remote_player_uuid(mob.id);
        let uuid = uuid.or_else(|| {
            let parts = self.persist.uuids.get(&mob.id)?;
            Some(
                parts
                    .iter()
                    .fold(0, |id, part| id << 32 | u128::from(*part as u32)),
            )
        });
        let villager = &*mob.kind.id == "minecraft:villager";
        own.hidden.hides(uuid.unwrap_or_default(), villager, false)
    }

    /// The player got an effect.
    pub(in crate::game) fn vision_hypixel_effect(&mut self, id: &str) {
        let Some((set, place)) = self.hypixel.here() else {
            return;
        };
        if id != "mining_fatigue" || !games::tells_fatigue(set, place) {
            return;
        }
        match set.fatigue_how {
            Fatigue::Toast => super::vision_hub::with(|v| {
                v.tell("Mining Fatigue!", "You break blocks slower for a while.");
            }),
            Fatigue::Title => {
                self.titles.set_title(games::fatigue_title());
                self.titles.set_subtitle(Text::empty());
            }
            Fatigue::Curse => {
                self.particles.elder_guardian();
                self.audio
                    .play_ui("minecraft:entity.elder_guardian.curse", 1.0, 1.0);
            }
        }
    }

    fn is_chest(&self, at: [i32; 3]) -> bool {
        let state = self.world.block(at[0], at[1], at[2]);
        matches!(
            &*self.res.facts().get(state).name,
            "minecraft:chest" | "minecraft:trapped_chest"
        )
    }

    /// The player `opens` the block at `at`, or hits it.
    pub(in crate::game) fn vision_hypixel_touches(&mut self, at: [i32; 3], opens: bool) {
        let marks = self.hypixel.here();
        if !marks.is_some_and(|(set, place)| games::marks_chests(set, place)) {
            return;
        }
        if !opens {
            self.hypixel.chests.remove(&at);
        } else if self.is_chest(at) {
            self.hypixel.chests.insert(at);
        }
    }

    /// The marks on opened chests, and the beam in the middle of Mini Walls.
    pub(in crate::game) fn vision_hypixel_shapes(&self, shapes: &mut Shapes, cam: &Cam) {
        let Some((set, place)) = self.hypixel.here() else {
            return;
        };
        let near = |p: [f64; 3]| std::array::from_fn(|i| (p[i] - cam.at[i]) as f32);
        if !self.hypixel.chests.is_empty() && games::marks_chests(set, place) {
            let argb = set.chests_colour.now() & 0x00FF_FFFF | 0xCC00_0000;
            let paint = Paint::of(Blend::Normal, argb, false);
            // Apart from the chest's own faces.
            const OUT: f64 = 0.001;
            for at in self.hypixel.chests.iter().filter(|at| self.is_chest(**at)) {
                let min = near(at.map(|c| f64::from(c) - OUT));
                let max = near(at.map(|c| f64::from(c) + 1.0 + OUT));
                solid(shapes, paint, min, max, argb);
            }
        }
        if let Some(colour) = self.hypixel.state.beam(set) {
            let rgb = colour.now() & 0x00FF_FFFF;
            let floor = f64::from(self.world.layout().min_y());
            // As wide as a beacon's, and as clear.
            for (half, alpha) in [(0.2, 0xFF), (0.25, 0x20)] {
                let argb = rgb | alpha << 24;
                let min = near([0.5 - half, floor, 0.5 - half]);
                let max = near([0.5 + half, floor + 1024.0, 0.5 + half]);
                let paint = Paint::of(Blend::Normal, argb, true);
                solid(shapes, paint, min, max, argb);
            }
        }
    }

    /// The name of UHC's middle, seen through everything, and how far it is.
    pub(super) fn vision_hypixel_middle(&mut self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        let Some((set, place)) = self.hypixel.here() else {
            return;
        };
        if !set.uhc_middle || !games::uhc(place) || self.ui.hide_gui {
            return;
        }
        let Some(player) = &self.player else { return };
        let [name, far] = games::middle(set, (player.position.x, player.position.z));
        // A little above the sea, and higher the farther it is; never drawn past 50 blocks.
        let to = glam::DVec3::new(0.5, 70.0, 0.5) - camera;
        let distance = to.length().max(0.01);
        let drawn = distance.min(50.0);
        let at = (to + glam::DVec3::Y * (20.0 * distance / 300.0)) * (drawn / distance);
        let unit = (drawn / 12.0).max(0.5) as f32 * 2.0 * NAME_TAG_UNIT;
        let lines = [(far, 0.0), (name, f64::from(unit) * 10.0)];
        let patches = self.name_tag_quads(at, &lines, 0xFF, true, 2, 0, unit, out);
        self.map_patches.extend(patches);
    }
}

fn solid(shapes: &mut Shapes, paint: Paint, min: [f32; 3], max: [f32; 3], argb: u32) {
    let corner = |bits: usize| -> [f32; 3] {
        std::array::from_fn(|i| if bits >> i & 1 == 1 { max[i] } else { min[i] })
    };
    // Each axis: the two sides across it.
    for axis in 0..3 {
        let (u, v) = (1 << ((axis + 1) % 3), 1 << ((axis + 2) % 3));
        for side in [0, 1 << axis] {
            let face = [side, side | u, side | u | v, side | v].map(corner);
            shapes.quad(paint, face, argb);
        }
    }
}
