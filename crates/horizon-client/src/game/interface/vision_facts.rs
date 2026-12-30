//! What Vision's HUD (`crates/vision-hud`) is told of the game, and how it draws items.
use super::{Game, Screen, perspective::PreviewPose};
use horizon_client::{
    actions::Action,
    hud::{HudAtlas, HudBatch},
    items::ItemStack,
    particles::TrackingTarget,
};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
use vision_client::{
    Scene, has_huds,
    vision_hud::{
        Facts, Happened, Host, Stack, Stage, When,
        canvas::Rect,
        facts::{Battery, Effect, KeyNames, Nature, Pack, Pressed},
        paper::Turn,
        photo::{Photo, Ready},
    },
};
use winit::event::MouseButton;

/// How far up the "Block Above" widget can look.
const ABOVE: i32 = 30;

/// What the system says of the machine, asked now and then only.
#[derive(Clone, Copy, Default)]
struct Machine {
    at: Option<Instant>,
    memory: (u64, u64),
    battery: Option<Battery>,
}

type Slots = Vec<Option<ItemStack>>;

thread_local! {
    static MACHINE: Cell<Machine> = Cell::default();
    /// The ender chest as a server last showed it, and which server.
    static ENDER: RefCell<(String, Slots)> = RefCell::default();
    /// The packs in use and the ids they were read for.
    static PACKS: RefCell<(Option<Vec<String>>, Vec<Pack>)> = RefCell::default();
    static JUMPS: Cell<u32> = Cell::default();
}

fn machine() -> Machine {
    let known = MACHINE.get();
    if known.at.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
        return known;
    }
    let memory = horizon_threads::process_memory::usage();
    let new = Machine {
        at: Some(Instant::now()),
        memory: memory.map_or((0, 0), |[private, _, all]| (private, all)),
        battery: horizon_system::power::charge().map(|c| Battery {
            percent: c.percent,
            charging: c.charging,
            saver: c.saver,
            left: c.left,
        }),
    };
    MACHINE.set(new);
    new
}

/// Draws a HUD's items. `Stack::key` is a place in `stacks`.
struct Items<'a, 'g> {
    game: &'a Game<'g>,
    stacks: Vec<ItemStack>,
    sounds: Vec<(String, f32, f32)>,
}

impl Host for Items<'_, '_> {
    fn item(
        &mut self,
        batch: &mut HudBatch,
        _: &HudAtlas,
        stack: &Stack,
        (x, y): (f32, f32),
        size: f32,
        marks: bool,
    ) {
        let made_up;
        let drawn = match self.stacks.get(stack.key) {
            Some(own) => own,
            None => {
                made_up = ItemStack {
                    damage: stack.damage,
                    ..ItemStack::new(stack.id.as_str(), stack.count)
                };
                &made_up
            }
        };
        let start = batch.vertices.len();
        self.game.draw_item_model(batch, drawn, x, y);
        if marks {
            let count = stack.shown.map(|n| n.to_string());
            self.game.draw_item_decorations(batch, drawn, x, y, count);
        }
        if size != 16.0 {
            batch.scale_since(start, x, y, size / 16.0, size / 16.0);
        }
    }

    fn player(&mut self, batch: &mut HudBatch, _: &HudAtlas, rect: Rect, turn: Turn) -> bool {
        if self.game.player_model.is_none() {
            return false;
        }
        let [x, y, w, h] = rect;
        let pose = PreviewPose {
            body: turn.body,
            head: turn.head,
            pitch: turn.pitch,
            tilt: turn.tilt,
        };
        let corners = [x, y, x + w, y + h];
        self.game
            .draw_posed_player(batch, corners, pose, turn.size, turn.down);
        true
    }

    fn sound(&mut self, event: &str, volume: f32, pitch: f32) {
        self.sounds.push((event.into(), volume, pitch));
    }
}

/// The stacks a frame's facts speak of.
struct Shelf<'a, 'g> {
    game: &'a Game<'g>,
    stacks: Vec<ItemStack>,
}

impl Shelf<'_, '_> {
    /// What is in a shulker box, slot by slot, or a bundle.
    fn inside(&mut self, own: &ItemStack) -> Vec<Stack> {
        if horizon_client::containers::is_vanilla_shulker_box_item(&own.item) {
            let held = own.data().map_or(&[][..], |d| &d.container[..]);
            let mut slots = vec![Stack::default(); 27];
            for (slot, item) in held {
                if let Some(place) = slots.get_mut(usize::from(*slot))
                    && let Some(stack) = self.stack(Some(item), false)
                {
                    *place = stack;
                }
            }
            return slots;
        }
        let bundle = horizon_client::bundle::Contents::of(self.game.items(), own);
        let held = bundle.map_or(Vec::new(), |b| b.items().to_vec());
        held.iter()
            .filter_map(|item| self.stack(Some(item), false))
            .collect()
    }

    fn stack(&mut self, stack: Option<&ItemStack>, lore: bool) -> Option<Stack> {
        let (game, own) = (self.game, stack?);
        self.stacks.push(own.clone());
        Some(Stack {
            key: self.stacks.len() - 1,
            id: own.item.to_string(),
            name: game.stack_hover_name_text(own),
            named: own.data().is_some_and(|d| d.custom_name.is_some()),
            count: own.count,
            most: game.stack_max_size(own),
            damage: own.damage,
            durability: game.items().stack_max_damage(own),
            lore: if lore {
                horizon_client::item_tooltip::lore_texts(own)
            } else {
                Vec::new()
            },
            potion: own.potion().map(Into::into),
            inside: self.inside(own),
            shown: None,
        })
    }
}

impl Game<'_> {
    /// The world the player lives in: its server's address, empty for one of their own.
    pub(super) fn vision_world(&self) -> Option<&str> {
        let player = self.player.as_ref()?;
        (self.title.is_none() && !player.health.dead_or_dying())
            .then(|| self.server_joined().unwrap_or_default())
    }

    pub(super) fn server_joined(&self) -> Option<&str> {
        let multiplayer = self.remote.is_some() && !self.has_singleplayer_server();
        self.last_server.address().filter(|_| multiplayer)
    }

    /// What is on the screen besides the HUD.
    fn vision_when(&self) -> When {
        let playing = self.screen == Screen::Playing;
        When {
            debug: self.debug_overlay_visible(),
            tab: playing && self.keys.held(Action::Playerlist),
            screen: !playing,
            chat: self.screen == Screen::Chat,
        }
    }

    /// The game as the HUD's widgets see it, and the stacks they show. What takes time to find
    /// out is only looked up for a widget that shows it.
    fn vision_facts(&self) -> (Facts, Vec<ItemStack>) {
        let mut facts = Facts {
            in_world: self.vision_world().is_some(),
            singleplayer: self.server_joined().is_none(),
            paused: self.is_paused(),
            server: self.server_joined().map(horizon_client::net::shown_address),
            fps: self.fps.round() as u32,
            tick_rate: self.clock.rate(),
            frozen: self.clock.frozen(),
            clock: self.world.day_time,
            dimension: self.dim.id().into(),
            yaw: self.yaw,
            pitch: self.pitch,
            hotbar: self.selected,
            player: self.options.player_name(),
            screen: self.screen != Screen::Playing,
            container: self.container.is_some() || self.remote_chest_menu().is_some(),
            tab: self.vision_when().tab,
            pointer: (self.screen != Screen::Playing).then(|| self.cursor.pixel()),
            moves: self.vision_moves(),
            ..Facts::default()
        };
        if Stage::wants("keystrokes") {
            facts.keys_down = self.vision_keys();
            if !facts.screen {
                facts.keys = facts.keys_down;
            }
            facts.key_names = self.vision_key_names();
        }
        if Stage::wants("resource_pack") {
            facts.packs = self.vision_packs();
        }
        let machine = machine();
        (facts.memory, facts.battery) = (machine.memory, machine.battery);
        let Some(player) = &self.player else {
            return (facts, Vec::new());
        };
        let (at, before) = (player.position, self.previous_position);
        facts.position = [at.x, at.y, at.z];
        facts.step = [at.x - before.x, at.y - before.y, at.z - before.z].map(|v| v as f32);
        facts.saturation = player.health.food.saturation;
        facts.ping = self.own_latency().map(i64::from).filter(|&ms| ms > 0);
        let feet = [at.x, at.y, at.z].map(|v| v.floor() as i32);
        if Stage::wants("biome") {
            facts.biome = self.vision_biome(feet);
        }
        if Stage::wants("above") {
            let head = (at.y + f64::from(player.dimensions.eye_height)).floor() as i32 + 1;
            let free = |y: &i32| self.world.is_air(self.world.block(feet[0], *y, feet[2]));
            let up = (head..head + ABOVE).take_while(free).count() as i32;
            facts.above = (up < ABOVE).then_some(up as u32);
        }
        facts.map = self.minimap_painted();
        if Stage::wants("entities") {
            facts.entities_drawn = self.rendered_mobs.get() as u32;
            facts.entities = self.debug_entity_count() as u32;
        }
        if Stage::wants("sections")
            && let Some(renderer) = &self.renderer
        {
            facts.sections = renderer.drawn_sections as u32;
        }
        if Stage::wants("shaders") {
            let pack = super::shader_packs::picked_pack(&self.settings);
            facts.shaders = (!pack.is_empty()).then(|| pack.into());
        }
        if Stage::wants("player_head") {
            facts.skin = Some(self.player_face_skin(self.own_uuid()));
        }
        facts.effects = self.vision_effects();
        let mut shelf = Shelf {
            game: self,
            stacks: Vec::new(),
        };
        facts.held = shelf.stack(self.held(), true);
        facts.offhand = shelf.stack(self.offhand.as_ref(), false);
        for (i, piece) in facts.armour.iter_mut().enumerate() {
            // The game holds the helmet first.
            *piece = shelf.stack(self.armor[3 - i].as_ref(), false);
        }
        if ["armour", "item_counter", "item_tracker", "inventory"].map(Stage::wants).contains(&true) {
            let own = self.inventory.iter();
            facts.inventory = own.map(|s| shelf.stack(s.as_ref(), false)).collect();
        }
        if Stage::wants("inventory") || Stage::wants("item_counter") {
            let ender = self.vision_ender_chest();
            facts.ender_chest = ender.iter().map(|s| shelf.stack(s.as_ref(), false)).collect();
        }
        if Stage::wants("player_preview")
            && let Some(m) = &self.player_model
        {
            facts.body_lag = (m.body_yaw - self.yaw + 180.0).rem_euclid(360.0) - 180.0;
        }
        (facts, shelf.stacks)
    }

    /// The player's ender chest: a server only says what is in it while it is open.
    fn vision_ender_chest(&self) -> Vec<Option<ItemStack>> {
        let Some(server) = self.server_joined() else {
            return self.live_ender_items().to_vec();
        };
        ENDER.with_borrow_mut(|(of, items)| {
            if of != server {
                *of = server.into();
                items.clear();
            }
            let called = |title: &horizon_client::text::Text| {
                let name = self.pack.names.display_get("container.enderchest");
                title.plain() == name.as_deref().unwrap_or("Ender Chest")
            };
            if self.remote_chest_menu().is_some_and(|(rows, title)| rows == 3 && called(&title)) {
                *items = (0..27).map(|i| self.container_slot(i).clone()).collect();
            }
            items.clone()
        })
    }

    /// The packs in use, read again when others are picked.
    fn vision_packs(&self) -> Vec<Pack> {
        let server = self.server_packs.active.iter().map(|p| p.id.clone());
        let picked: Vec<String> = self.settings.resource_packs.iter().cloned().chain(server).collect();
        PACKS.with_borrow_mut(|(of, packs)| {
            if of.as_ref() != Some(&picked) {
                let ready = Ready { most: 128, round: 0.125, smooth: false };
                let one = |pack: horizon_client::packs::Pack| Pack {
                    icon: pack.icon_png().and_then(|png| Photo::load(&png, ready)),
                    name: pack.title.plain(),
                    about: pack.description,
                };
                *packs = self.packs_with_textures().into_iter().map(one).collect();
                *of = Some(picked);
            }
            packs.clone()
        })
    }

    fn vision_biome(&self, [x, y, z]: [i32; 3]) -> Option<(String, String, u32)> {
        if y < self.world.bottom_y() || y >= self.world.top_y() {
            return None;
        }
        let chunk = self.world.chunks.get(&(x >> 4, z >> 4))?;
        let biome = self.res.biomes().list.get(chunk.biome(x, y, z) as usize)?;
        let (space, path) = biome
            .name
            .split_once(':')
            .unwrap_or(("minecraft", &biome.name));
        let key = format!("biome.{space}.{}", path.replace('/', "."));
        let name = self.pack.names.display_get(&key);
        Some((
            format!("{space}:{path}"),
            name.unwrap_or_else(|| path.replace('_', " ")),
            biome.grass & 0xFF_FFFF,
        ))
    }

    fn vision_effects(&self) -> Vec<Effect> {
        use horizon_client_core::potions::{Category, description_id, effect, namespaced};
        let effects = self.potions.effects.list.iter().filter(|e| e.show_icon);
        let one = |e: &horizon_client::effects::EffectInstance| {
            let known = effect(e.id);
            let name = self.pack.names.display_get(&description_id(e.id));
            Effect {
                id: namespaced(e.id).into(),
                name: name.unwrap_or_else(|| e.id.into()),
                level: e.amplifier.max(0) as u32,
                left: u32::try_from(e.duration).ok(),
                ambient: e.ambient,
                colour: known.map_or(0xFF_FFFF, |e| e.shown_color()),
                nature: match known.map(|e| e.category) {
                    Some(Category::Harmful) => Nature::Bad,
                    Some(Category::Neutral) => Nature::Neutral,
                    _ => Nature::Good,
                },
            }
        };
        effects.map(one).collect()
    }

    fn vision_keys(&self) -> Pressed {
        let held = |key: &str| self.binding_held(key);
        Pressed {
            forward: held("key.forward"),
            left: held("key.left"),
            back: held("key.back"),
            right: held("key.right"),
            jump: held("key.jump"),
            sneak: held("key.sneak"),
            sprint: held("key.sprint"),
            attack: held("key.attack"),
            use_item: held("key.use"),
        }
    }

    /// What is written on the keys of the keystrokes widget.
    fn vision_key_names(&self) -> KeyNames {
        let name = |key: &str| {
            let short = match self.settings.keys.get(key) {
                "key.mouse.left" => "LMB",
                "key.mouse.right" => "RMB",
                "key.mouse.middle" => "MMB",
                "key.keyboard.up" => "▲",
                "key.keyboard.down" => "▼",
                "key.keyboard.left" => "◀",
                "key.keyboard.right" => "▶",
                bound => return horizon_client::keybinds::display_name(bound).plain(),
            };
            short.into()
        };
        KeyNames {
            forward: name("key.forward"),
            left: name("key.left"),
            back: name("key.back"),
            right: name("key.right"),
            jump: name("key.jump"),
            sneak: name("key.sneak"),
            sprint: name("key.sprint"),
            attack: name("key.attack"),
            use_item: name("key.use"),
        }
    }

    /// What the HUD editor shows, in a world.
    pub(super) fn vision_scene(&self) -> Option<Scene<'_>> {
        self.player.as_ref()?;
        let (facts, stacks) = self.vision_facts();
        let host = Box::new(Items {
            game: self,
            stacks,
            sounds: Vec::new(),
        });
        Some(Scene { facts, host })
    }

    /// Vision's HUD over the game's own.
    pub(super) fn draw_vision_hud(&mut self, batch: &mut HudBatch) {
        let jumps = horizon_client::motion::JUMPS.load(std::sync::atomic::Ordering::Relaxed);
        if JUMPS.replace(jumps) != jumps {
            vision_client::happen(Happened::Jumped);
        }
        if !has_huds() || self.vision_world().is_none() {
            return;
        }
        let (facts, stacks) = self.vision_facts();
        let when = self.vision_when();
        let mut host = Items {
            game: self,
            stacks,
            sounds: Vec::new(),
        };
        let atlas = &self.gui.atlas;
        super::vision_hub::with(|v| v.hud(batch, atlas, facts, &mut host, when));
        let sounds = host.sounds;
        for (event, volume, pitch) in sounds {
            self.audio.play_ui(&event, pitch, volume);
        }
    }

    /// A totem saved someone.
    pub(in crate::game) fn vision_popped(&self, who: TrackingTarget) {
        let (who, me) = match who {
            TrackingTarget::LocalPlayer => (-1, true),
            TrackingTarget::Entity(id) => (id.into(), false),
        };
        vision_client::happen(Happened::Popped { who, me });
    }

    /// A button went down while playing.
    pub(in crate::game) fn vision_click(&self, button: MouseButton) {
        let bound = |key: &str| {
            let bound = self.settings.keys.get(key);
            horizon_client::keybinds::mouse_button(bound) == Some(button)
        };
        for (key, using) in [("key.attack", false), ("key.use", true)] {
            if bound(key) {
                vision_client::happen(Happened::Click(using));
            }
        }
    }
}
