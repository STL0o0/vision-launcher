//! What the game tells the HUD.
use crate::{frames::FrameData, photo::Photo};
use horizon_client_render::text::Text;
use vision_config::Keybind;

/// An item as the HUD sees it. `key` is the game's own handle for drawing it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    pub key: usize,
    /// `minecraft:diamond_sword`.
    pub id: String,
    pub name: Text,
    /// The name was given by a player or the server.
    pub named: bool,
    pub count: u32,
    pub most: u32,
    pub damage: u32,
    /// 0 for what doesn't wear out.
    pub durability: u32,
    pub lore: Vec<Text>,
    /// The potion inside (`minecraft:strong_healing`), for potions and tipped arrows.
    pub potion: Option<String>,
    /// What a shulker box or bundle holds. In a shulker box a slot without anything has 0.
    pub inside: Vec<Stack>,
    /// Written on it instead of its count.
    pub shown: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Nature {
    #[default]
    Good,
    Neutral,
    Bad,
}

/// One status effect on the player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    /// `minecraft:speed`.
    pub id: String,
    pub name: String,
    /// 0 for level one.
    pub level: u32,
    /// Ticks left; none for one that never ends.
    pub left: Option<u32>,
    pub ambient: bool,
    /// Its colour, RGB.
    pub colour: u32,
    pub nature: Nature,
}

/// The computer's battery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub saver: bool,
    /// Seconds left, while nothing charges it.
    pub left: Option<u32>,
}

/// A resource pack in use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    pub name: String,
    pub about: Text,
    pub icon: Option<Photo>,
}

/// The keys the strokes widgets show, held or not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pressed {
    pub forward: bool,
    pub left: bool,
    pub back: bool,
    pub right: bool,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
    pub attack: bool,
    pub use_item: bool,
}

impl Pressed {
    /// What is pressed in either.
    pub fn any(self, other: Self) -> Self {
        Self {
            forward: self.forward || other.forward,
            left: self.left || other.left,
            back: self.back || other.back,
            right: self.right || other.right,
            jump: self.jump || other.jump,
            sneak: self.sneak || other.sneak,
            sprint: self.sprint || other.sprint,
            attack: self.attack || other.attack,
            use_item: self.use_item || other.use_item,
        }
    }
}

/// What each of [`Pressed`] is bound to, as the player reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyNames {
    pub forward: String,
    pub left: String,
    pub back: String,
    pub right: String,
    pub jump: String,
    pub sneak: String,
    pub sprint: String,
    pub attack: String,
    pub use_item: String,
}

impl Default for KeyNames {
    fn default() -> Self {
        let of = String::from;
        Self {
            forward: of("W"),
            left: of("A"),
            back: of("S"),
            right: of("D"),
            jump: of("Space"),
            sneak: of("Shift"),
            sprint: of("Ctrl"),
            attack: of("LMB"),
            use_item: of("RMB"),
        }
    }
}

/// How the player moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moves {
    pub sneaking: bool,
    pub sprinting: bool,
    pub flying: bool,
    pub riding: bool,
    /// The jump key is down.
    pub jump: bool,
}

/// Something that happened since the HUD was last drawn, with the second it did.
#[derive(Clone, Debug, PartialEq)]
pub enum Happened {
    /// The attack (`false`) or use (`true`) button went down.
    Click(bool),
    /// The mouse turned the view by this many degrees, or would have.
    Moved(f32, f32),
    /// The player jumped.
    Jumped,
    /// The player put a block down.
    Placed,
    /// The player swung at an entity this far away.
    Swung { target: i64, reach: f32 },
    /// The server says the player hurt `target`.
    Hit { target: i64, player: bool },
    /// The server says the player was hurt.
    Hurt,
    /// A totem saved `who`; `me` when it was the player.
    Popped { who: i64, me: bool },
    /// The server's clock, in ticks.
    Time(i64),
    /// A ping packet, which some servers send every tick.
    TickPing,
    /// Joined another server or world.
    Joined,
    /// The player died or left the world.
    Left,
    /// Picked up or lost items: what and how many.
    Item { stack: Box<Stack>, change: i32 },
}

/// The game as it is while the HUD is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    /// Seconds since the game started.
    pub now: f64,
    /// Made up, for the widget list and for a widget that has nothing to show in the editor.
    pub example: bool,
    /// The HUD editor is open: what could give the player away on a stream is made up.
    pub editing: bool,
    pub in_world: bool,
    pub singleplayer: bool,
    pub paused: bool,
    pub server: Option<String>,

    pub position: [f64; 3],
    /// How far the player went in the last tick.
    pub step: [f32; 3],
    /// Where the camera looks, in Minecraft's degrees.
    pub yaw: f32,
    pub pitch: f32,
    /// How far the body is turned from where the player looks.
    pub body_lag: f32,
    /// `minecraft:the_nether`.
    pub dimension: String,
    /// The overworld's clock in ticks.
    pub clock: i64,
    /// Its id, its name and the colour of its grass.
    pub biome: Option<(String, String, u32)>,
    pub saturation: f32,
    pub moves: Moves,
    /// Free blocks over the player's head, up to thirty; none when nothing is above.
    pub above: Option<u32>,
    /// The game has painted the map of [`crate::widgets::minimap`].
    pub map: bool,

    pub fps: u32,
    pub frames: FrameData,
    pub entities_drawn: u32,
    pub entities: u32,
    pub sections: u32,
    pub shaders: Option<String>,
    /// Bytes in use and the most there are.
    pub memory: (u64, u64),

    pub battery: Option<Battery>,

    pub ping: Option<i64>,
    /// Ticks a second the server aims at.
    pub tick_rate: f32,
    /// The server holds the world still.
    pub frozen: bool,

    /// The controls as the game takes them, and as the keys are whatever is open.
    pub keys: Pressed,
    pub keys_down: Pressed,
    pub key_names: KeyNames,
    /// Every key and button held, by Minecraft's names, and the modifiers.
    pub down: Vec<String>,
    pub modifiers: u8,
    /// What the keys a widget has of its own are called.
    pub names: Vec<(String, String)>,
    /// A menu or the chat is open.
    pub screen: bool,
    /// A chest or another block's slots are open.
    pub container: bool,
    /// The list of players is open.
    pub tab: bool,
    /// Where the pointer is, in GUI pixels, while a menu lets it move.
    pub pointer: Option<(f32, f32)>,
    /// The song that plays on the computer.
    pub media: Option<vision_media::Now>,

    /// Boots to helmet.
    pub armour: [Option<Stack>; 4],
    pub held: Option<Stack>,
    pub offhand: Option<Stack>,
    /// The hotbar, then the three rows over it.
    pub inventory: Vec<Option<Stack>>,
    /// What was in the ender chest when it was last open.
    pub ender_chest: Vec<Option<Stack>>,
    pub hotbar: usize,
    pub effects: Vec<Effect>,
    /// Those that change textures, the lowest first.
    pub packs: Vec<Pack>,

    pub player: String,
    /// The player's skin in the atlas.
    pub skin: Option<String>,

    pub happened: Vec<(f64, Happened)>,
}

impl Default for Facts {
    fn default() -> Self {
        Self {
            now: 0.0,
            example: false,
            editing: false,
            in_world: false,
            singleplayer: false,
            paused: false,
            server: None,
            position: [0.0; 3],
            step: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            body_lag: 0.0,
            dimension: "minecraft:overworld".into(),
            clock: 0,
            biome: None,
            saturation: 5.0,
            moves: Moves::default(),
            above: None,
            map: false,
            fps: 0,
            frames: FrameData::default(),
            entities_drawn: 0,
            entities: 0,
            sections: 0,
            shaders: None,
            memory: (0, 0),
            battery: None,
            ping: None,
            tick_rate: 20.0,
            frozen: false,
            keys: Pressed::default(),
            keys_down: Pressed::default(),
            key_names: KeyNames::default(),
            down: Vec::new(),
            modifiers: 0,
            names: Vec::new(),
            screen: false,
            container: false,
            tab: false,
            pointer: None,
            media: None,
            armour: [const { None }; 4],
            held: None,
            offhand: None,
            inventory: Vec::new(),
            ender_chest: Vec::new(),
            hotbar: 0,
            effects: Vec::new(),
            packs: Vec::new(),
            player: String::new(),
            skin: None,
            happened: Vec::new(),
        }
    }
}

impl Facts {
    /// Made-up facts a widget can show itself with, on top of what the player is told anyway.
    pub fn example(&self) -> Self {
        let stack = |id: &str, name: &str, count: u32, durability: u32, damage: u32| Stack {
            key: usize::MAX,
            id: format!("minecraft:{id}"),
            name: Text::literal(name),
            count,
            most: 64,
            damage,
            durability,
            ..Stack::default()
        };
        let armour = ["boots", "leggings", "chestplate", "helmet"].map(|part| {
            let (most, used) = match part {
                "boots" => (429, 118),
                "leggings" => (495, 60),
                "chestplate" => (528, 210),
                _ => (363, 24),
            };
            let name = format!("Diamond {}{}", part[..1].to_uppercase(), &part[1..]);
            Some(stack(&format!("diamond_{part}"), &name, 1, most, used))
        });
        let effect = |id: &str, name: &str, level, left, colour, nature| Effect {
            id: format!("minecraft:{id}"),
            name: name.into(),
            level,
            left: Some(left),
            ambient: id == "regeneration",
            colour,
            nature,
        };
        let mut inventory = vec![None; 36];
        inventory[0] = Some(stack("diamond_sword", "Diamond Sword", 1, 1561, 203));
        inventory[1] = Some(stack("bow", "Bow", 1, 384, 41));
        inventory[2] = Some(stack("golden_apple", "Golden Apple", 12, 0, 0));
        inventory[3] = Some(stack("ender_pearl", "Ender Pearl", 16, 0, 0));
        inventory[4] = Some(stack("cooked_beef", "Steak", 48, 0, 0));
        inventory[9] = Some(stack("arrow", "Arrow", 64, 0, 0));
        inventory[10] = Some(stack("oak_planks", "Oak Planks", 64, 0, 0));
        inventory[12] = Some(stack("totem_of_undying", "Totem of Undying", 1, 0, 0));
        inventory[20] = Some(stack("cobblestone", "Cobblestone", 37, 0, 0));
        Self {
            now: self.now,
            example: true,
            editing: self.editing,
            in_world: true,
            server: Some("play.example.org".into()),
            position: [128.5, 64.0, -256.5],
            step: [0.2, 0.0, 0.196],
            yaw: -135.0,
            pitch: 12.5,
            clock: 42 * 24_000 + 8500,
            biome: Some(("minecraft:plains".into(), "Plains".into(), 0x91BD59)),
            above: Some(4),
            fps: 141,
            frames: FrameData::example(),
            entities_drawn: 24,
            entities: 87,
            sections: 187,
            shaders: Some("Evergreen Shaders v2.1.zip".into()),
            memory: (3_650_722_202, 8_589_934_592),
            battery: Some(Battery {
                percent: 72,
                left: Some(2 * 3600 + 14 * 60),
                ..Battery::default()
            }),
            ping: Some(42),
            keys: Pressed {
                forward: true,
                attack: true,
                ..Pressed::default()
            },
            key_names: self.key_names.clone(),
            names: self.names.clone(),
            armour,
            held: inventory[0].clone(),
            offhand: Some(stack("shield", "Shield", 1, 336, 90)),
            inventory,
            effects: vec![
                effect("speed", "Speed", 1, 1200, 0x33EBFF, Nature::Good),
                effect("strength", "Strength", 0, 140, 0xFFC700, Nature::Good),
                effect("slowness", "Slowness", 0, 840, 0x8BAFE0, Nature::Bad),
                effect("glowing", "Glowing", 0, 500, 0x94A061, Nature::Neutral),
                effect(
                    "regeneration",
                    "Regeneration",
                    1,
                    60,
                    0xCD5CAB,
                    Nature::Good,
                ),
            ],
            packs: vec![Pack {
                name: "Example Pack".into(),
                about: Text::literal("A pack to show the widget with"),
                icon: None,
            }],
            player: self.player.clone(),
            skin: self.skin.clone(),
            media: Some(Self::a_song()),
            ..Self::default()
        }
    }

    fn a_song() -> vision_media::Now {
        let can = vision_media::Can {
            previous: true,
            next: true,
            toggle: true,
            seek: false,
        };
        let playing = vision_media::Playing {
            source: "example".into(),
            title: "Midnight City".into(),
            artist: "M83".into(),
            album: String::new(),
            playing: true,
            position: 83_000.0,
            length: 243_000.0,
            rate: 1.0,
            can,
            art: None,
            read: std::time::Instant::now(),
        };
        vision_media::Now {
            position: playing.position,
            playing: std::sync::Arc::new(playing),
        }
    }

    /// What to call `bind`: the game's name for a single key.
    pub fn own_key(&self, bind: &Keybind) -> String {
        if !bind.is_bound() {
            return "?".into();
        }
        let named = |key: &str| {
            let known = self.names.iter().find(|n| n.0 == key);
            let short = || key.rsplit('.').next().unwrap_or(key).to_uppercase();
            known.map_or_else(short, |n| n.1.clone())
        };
        bind.label(named)
    }

    /// Hours, minutes, seconds and milliseconds of the player's own clock.
    pub fn wall(&self) -> (u32, u32, u32, u32) {
        use chrono::Timelike;
        if self.example {
            return (10, 9, 30, 0);
        }
        let now = chrono::Local::now();
        let millis = (now.nanosecond() / 1_000_000).min(999);
        (now.hour(), now.minute(), now.second(), millis)
    }
}

/// The hour, the minute, and both the time and the day in words, for the menus.
pub fn wall_clock() -> (u8, u8, (String, String)) {
    use chrono::Timelike;
    let now = chrono::Local::now();
    let words = (
        now.format("%H:%M").to_string(),
        now.format("%A, %-d %B").to_string(),
    );
    (now.hour() as u8, now.minute() as u8, words)
}
