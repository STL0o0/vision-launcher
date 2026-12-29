//! What Hypixel's games do not need of the game's screen, world and sounds.
use super::{Hypixel, Star, chat::State, place::Place, words};
use horizon_client_render::text::{AQUA, DARK_PURPLE, GREEN, RED, Text, YELLOW};
use std::sync::LazyLock;
use vision_config::Colour;

/// The player's bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bars {
    pub hearts: bool,
    pub hunger: bool,
    pub armour: bool,
    pub air: bool,
}

/// Which bars say nothing here. `whole` is that no heart is missing, `peaceful` that the last
/// slot of the hotbar has the barrier of the Duels lobby, whose battle pit takes it away.
pub fn hidden_bars(set: &Hypixel, place: &Place, whole: bool, peaceful: bool) -> Bars {
    if !set.bars {
        return Bars::default();
    }
    if !place.in_game() {
        let pit = place.in_lobby() && place.game() == "DUELS";
        let hearts = if pit { peaceful } else { whole };
        return Bars {
            hearts,
            hunger: true,
            armour: true,
            air: true,
        };
    }
    let (game, mode) = (place.game(), place.mode());
    let hearts = match (game, mode) {
        (_, "ENDER") => true,
        ("HOUSING" | "MURDER_MYSTERY" | "BUILD_BATTLE" | "QUAKECRAFT" | "REPLAY", _)
        | (
            _,
            "DUELS_PARKOUR"
            | "DUELS_BOWSPLEEF_DUEL"
            | "DUELS_BOXING_DUEL"
            | "PIXEL_PARTY"
            | "PIXEL_PARTY_HYPER"
            | "HOLE_IN_THE_WALL"
            | "SOCCER"
            | "DRAW_THEIR_THING"
            | "DROPPER",
        ) => whole,
        ("TNTGAMES", mode) => whole && !mode.contains("CAPTURE") && !mode.contains("PVPRUN"),
        _ => false,
    };
    let hunger = match game {
        "BEDWARS" | "MURDER_MYSTERY" | "HOUSING" | "PAINTBALL" | "PIT" | "DUELS"
        | "BUILD_BATTLE" | "QUAKECRAFT" | "WOOL_GAMES" | "SKYBLOCK" | "REPLAY" => true,
        "TNTGAMES" => !mode.contains("CAPTURE"),
        _ => matches!(
            mode,
            "PIXEL_PARTY"
                | "PIXEL_PARTY_HYPER"
                | "PVP_CTW"
                | "ZOMBIES_DEAD_END"
                | "ZOMBIES_BAD_BLOOD"
                | "ZOMBIES_ALIEN_ARCADIUM"
                | "HIDE_AND_SEEK_PROP_HUNT"
                | "HIDE_AND_SEEK_PARTY_POOPER"
                | "MINI_WALLS"
                | "STARWARS"
                | "HOLE_IN_THE_WALL"
                | "SOCCER"
                | "ONEINTHEQUIVER"
                | "DRAW_THEIR_THING"
                | "ENDER"
                | "DROPPER"
                | "DISASTERS"
        ),
    };
    let armour = match game {
        "MURDER_MYSTERY" | "BUILD_BATTLE" | "QUAKECRAFT" | "TNTGAMES" | "SKYBLOCK" | "REPLAY" => {
            true
        }
        "DUELS" => !mode.contains("DUELS_SW_DUEL") && !mode.contains("DUELS_UHC_MEETUP_DUEL"),
        _ => matches!(mode, "SOCCER" | "ONEINTHEQUIVER" | "ENDER" | "DROPPER"),
    };
    let air = match game {
        "BUILD_BATTLE" | "REPLAY" => true,
        "ARCADE" => mode.contains("DROPPER"),
        _ => false,
    };
    Bars {
        hearts,
        hunger,
        armour,
        air,
    }
}

/// Whether the text above the hotbar is hidden.
pub fn hides_action_bar(set: &Hypixel, place: &Place) -> bool {
    place.in_game()
        && (set.bar_housing && place.game() == "HOUSING"
            || set.bar_dropper && place.mode().contains("DROPPER"))
}

/// Whether the boss bar with this name is hidden.
pub fn hides_boss_bar(set: &Hypixel, place: &Place, name: &str) -> bool {
    set.boss_lobby && place.in_lobby()
        || set.boss_ads
            && place.in_game()
            && name.starts_with("Playing ")
            && name.ends_with(" on MC.HYPIXEL.NET")
}

impl State {
    /// A title shows: whether it is hidden.
    pub fn title(&mut self, set: &Hypixel, title: &str, subtitle: &str) -> bool {
        self.wither_dead |= matches!(title, "Your Mini Wither died!" | "DEATHMATCH");
        self.hardcore |= matches!(title, "Your Mini Wither died!" | "Your Wither died!")
            || subtitle == "You will no longer respawn!";
        match title.to_uppercase().as_str() {
            "WAITING FOR MORE PLAYERS..."
            | "SKYWARS"
            | "INSANE MODE"
            | "FIGHT!"
            | "ZOMBIES"
            | "ASSASSINS"
            | "YOU ARE RED"
            | "YOU ARE BLUE"
            | "YOU ARE YELLOW"
            | "YOU ARE GREEN"
            | "PRE ROUND"
            | "ROUND START" => set.titles_start,
            "YOU WIN!" | "YOU LOSE!" | "VICTORY!" | "GAME OVER!" | "RESPAWNED!" | "DEFEAT!"
            | "GAME END" | "YOU DIED" | "DEFEAT" | "GAME OVER" => set.titles_end,
            "60" | "30" | "10" | "9" | "8" | "7" | "6" | "5" | "4" | "3" | "2" | "1"
            | "10 SECONDS" | "\u{2778}" | "\u{2777}" | "\u{2776}" => set.titles_count,
            _ => false,
        }
    }

    /// The colour of the beam in the middle of Mini Walls, when there is one.
    pub fn beam(&self, set: &Hypixel) -> Option<Colour> {
        let on = set.walls_beam && self.wither_dead && self.place.mode() == "MINI_WALLS";
        on.then_some(set.walls_colour)
    }
}

/// Whether chests are marked here.
pub fn marks_chests(set: &Hypixel, place: &Place) -> bool {
    set.chests
        && (matches!(place.game(), "SKYWARS" | "SURVIVAL_GAMES" | "UHC")
            || place.game() == "DUELS" && place.mode().contains("_SW_"))
}

/// Whether this is a game of UHC.
pub fn uhc(place: &Place) -> bool {
    place.in_game() && matches!(place.game(), "UHC" | "SPEED_UHC")
}

/// How big an item on the ground is drawn.
pub fn item_scale(set: &Hypixel, place: &Place, item: &str) -> f32 {
    let big = set.uhc_items
        && uhc(place)
        && matches!(
            item.strip_prefix("minecraft:").unwrap_or(item),
            "apple"
                | "golden_apple"
                | "enchanted_golden_apple"
                | "player_head"
                | "gold_ingot"
                | "gold_block"
                | "gold_nugget"
        );
    if big { set.uhc_scale } else { 1.0 }
}

/// Whether the particles and items around players are hidden.
pub fn plain_players(set: &Hypixel, place: &Place) -> bool {
    place.in_game()
        && match place.game() {
            "ARCADE" => set.arcade_plain,
            "DUELS" => set.duels_plain,
            _ => false,
        }
}

pub fn cosmetic_particle(name: &str) -> bool {
    matches!(
        name.strip_prefix("minecraft:").unwrap_or(name),
        "splash"
            | "entity_effect"
            | "witch"
            | "note"
            | "lava"
            | "heart"
            | "dust"
            | "item_slime"
            | "large_smoke"
            | "explosion"
            | "flame"
            | "happy_villager"
    )
}

pub fn cosmetic_item(name: &str) -> bool {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    name.starts_with("music_disc_")
        || name.ends_with("_dye")
        || matches!(
            name,
            "diamond_block"
                | "iron_block"
                | "gold_block"
                | "redstone_block"
                | "lapis_block"
                | "coal_block"
                | "carved_pumpkin"
                | "bone"
                | "diamond"
                | "gold_ingot"
                | "gold_nugget"
                | "slime_ball"
                | "pumpkin_pie"
        )
}

/// Which armour is hidden: leather, and the rest.
pub fn hidden_armour(set: &Hypixel, place: &Place) -> (bool, bool) {
    if !set.armour {
        return (false, false);
    }
    let mode = place.mode();
    let leather = match place.game() {
        "BEDWARS" => place.in_game() && !mode.contains("LUCKY"),
        "ARCADE" => mode.contains("PVP_CTW"),
        "DUELS" => ["BRIDGE", "CAPTURE", "ARENA"]
            .iter()
            .any(|m| mode.contains(m)),
        _ => false,
    };
    let other = place.game() == "DUELS" && (mode.contains("CLASSIC") || mode.contains("UHC"));
    (leather, other)
}

static STANDS: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str::<serde_json::Value>(include_str!("../../assets/hypixel/stands.json"))
        .ok()
        .and_then(|all| {
            let all = all.as_array()?.iter();
            Some(
                all.filter_map(|s| s.as_str().map(str::to_lowercase))
                    .collect(),
            )
        })
        .unwrap_or_default()
});

/// Whether name tags that say nothing are hidden here.
pub fn hides_tags(set: &Hypixel, place: &Place) -> bool {
    if !place.in_game() {
        return set.tags_lobby;
    }
    set.tags_game
        && (matches!(place.game(), "SKYBLOCK" | "BEDWARS" | "SKYWARS")
            || place.mode().contains("BRIDGE"))
}

/// Whether an armour stand with this name says nothing.
pub fn needless_tag(name: &str) -> bool {
    let name = name.to_lowercase();
    STANDS.iter().any(|part| name.contains(part.as_str()))
}

/// Which living things are not drawn: Hypixel's NPCs, and all others but the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    pub npcs: bool,
    pub others: bool,
}

impl Hidden {
    pub fn here(set: &Hypixel, place: &Place) -> Self {
        Self {
            npcs: set.npcs && !place.in_game(),
            others: set.skyblock_people && place.game() == "SKYBLOCK",
        }
    }

    pub fn any(self) -> bool {
        self.npcs || self.others
    }

    /// Whether something with this account id is hidden. Armour stands are no NPCs.
    pub fn hides(self, id: u128, villager: bool, stand: bool) -> bool {
        // Hypixel gives its NPCs ids of version 2.
        let npc = !stand && (villager || id >> 76 & 0xF == 2);
        if npc { self.npcs } else { self.others }
    }
}

/// Whether a sound is not played here.
pub fn mutes(set: &Hypixel, place: &Place, sound: &str) -> bool {
    let sound = sound.strip_prefix("minecraft:").unwrap_or(sound);
    if place.in_game() {
        return set.dropper_mute && place.mode() == "DROPPER" && sound == "entity.player.hurt";
    }
    if set.silent {
        return !sound.starts_with("ui.");
    }
    let starts = |start: &str| sound.starts_with(start);
    set.quiet_step && sound.ends_with(".step")
        || set.quiet_slime && starts("entity.slime")
        || set.quiet_dragon && starts("entity.ender_dragon")
        || set.quiet_wither && starts("entity.wither")
        || set.quiet_pickup && sound == "entity.item.pickup"
        || set.quiet_orbs && sound == "entity.experience_orb.pickup"
        || set.quiet_tnt && sound == "entity.tnt.primed"
        || set.quiet_explosion && sound == "entity.generic.explode"
        || set.quiet_delivery && sound == "entity.chicken.egg"
        || set.quiet_notes && starts("block.note_block")
        || set.quiet_fireworks && starts("entity.firework_rocket")
        || set.quiet_level && sound == "entity.player.levelup"
        || set.quiet_arrows && starts("entity.arrow")
        || set.quiet_bats && starts("entity.bat")
        || set.quiet_fire && starts("block.fire")
        || set.quiet_endermen && starts("entity.enderman")
        || set.quiet_doors
            && ["door", "trapdoor", "fence_gate"].iter().any(|end| {
                let block = sound
                    .strip_prefix("block.")
                    .and_then(|s| s.split('.').next());
                block.is_some_and(|block| block.ends_with(end))
            })
        || set.quiet_portals && starts("block.portal")
}

/// The most frames a second in Limbo, `since` seconds after it began.
pub fn limbo_frames(set: &Hypixel, since: f32) -> Option<u32> {
    match since {
        _ if !set.limbo => None,
        s if s > 600.0 => Some(10),
        s if s > 5.0 => Some(30),
        _ => None,
    }
}

/// Whether running out of blocks is told here.
pub fn counts_blocks(set: &Hypixel, place: &Place) -> bool {
    set.blocks
        && place.in_game()
        && !matches!(
            place.game(),
            "BUILD_BATTLE" | "HOUSING" | "SKYBLOCK" | "SMP"
        )
}

/// Whether mining fatigue is told here: some games give it on purpose.
pub fn tells_fatigue(set: &Hypixel, place: &Place) -> bool {
    set.fatigue
        && !place.game().is_empty()
        && !matches!(place.game(), "SKYBLOCK" | "SMP")
        && !place.mode().contains("RAVENGARD")
}

/// The colours of blocks at the build limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    /// The heights of the blocks.
    pub high: i32,
    pub low: Option<i32>,
    /// What is left of the light.
    pub by: f32,
    /// Red, orange, yellow, lime, green, cyan, light blue, blue, purple, magenta, pink, brown,
    /// grey, light grey, white and black.
    pub own: Option<[u32; 16]>,
}

pub fn limit(set: &Hypixel, place: &Place) -> Option<Limit> {
    let (low, high) = place.heights().filter(|_| set.limit)?;
    let own = [
        set.limit_red,
        set.limit_orange,
        set.limit_yellow,
        set.limit_lime,
        set.limit_green,
        set.limit_cyan,
        set.limit_light_blue,
        set.limit_blue,
        set.limit_purple,
        set.limit_magenta,
        set.limit_pink,
        set.limit_brown,
        set.limit_gray,
        set.limit_light_gray,
        set.limit_white,
        set.limit_black,
    ];
    Some(Limit {
        high: high - 1,
        low: set.limit_low.then_some(low + 1),
        by: 1.0 - set.limit_by / 1000.0,
        own: set
            .limit_own
            .then(|| own.map(|colour| colour.now() & 0x00FF_FFFF)),
    })
}

/// The place in `Limit::own` of a block that is changed at the build limit.
pub fn limit_colour(block: &str) -> Option<usize> {
    let block = block.strip_prefix("minecraft:").unwrap_or(block);
    if let Some(colour) = block.strip_suffix("_terracotta") {
        return match colour {
            "red" => Some(0),
            "yellow" => Some(2),
            "green" => Some(4),
            "blue" => Some(7),
            _ => None,
        };
    }
    const COLOURS: [&str; 16] = [
        "red",
        "orange",
        "yellow",
        "lime",
        "green",
        "cyan",
        "light_blue",
        "blue",
        "purple",
        "magenta",
        "pink",
        "brown",
        "gray",
        "light_gray",
        "white",
        "black",
    ];
    let colour = block.strip_suffix("_wool")?;
    COLOURS.iter().position(|c| *c == colour)
}

/// A name in the tab list the way the player wants it.
pub fn tab_name(set: &Hypixel, place: &Place, name: Text, own: bool) -> Text {
    let mut name = name;
    if !place.in_game() && (set.tab_no_rank || set.tab_no_guild) {
        name = name.resolve_legacy();
        let plain: Vec<char> = name.chars().map(|(c, _)| c).collect();
        if set.tab_no_rank
            && plain.first() == Some(&'[')
            && let Some(end) = plain.iter().position(|&c| c == ']')
        {
            let rest = plain[end + 1..]
                .iter()
                .take_while(|c| c.is_whitespace())
                .count();
            name = name.slice(end + 1 + rest, plain.len());
        }
        let plain: Vec<char> = name.chars().map(|(c, _)| c).collect();
        if set.tab_no_guild
            && plain.last() == Some(&']')
            && let Some(start) = plain.iter().rposition(|&c| c == '[').filter(|&at| at > 0)
        {
            let rest = plain[..start]
                .iter()
                .rev()
                .take_while(|c| c.is_whitespace())
                .count();
            name = name.slice(0, start - rest);
        }
    }
    match set.star {
        Star::Left if own => Text::colored("\u{272f} ", DARK_PURPLE).append(name),
        Star::Right if own => name.append(Text::colored(" \u{272f}", DARK_PURPLE)),
        _ => name,
    }
}

/// Whether a line of the tab list is no player but says something about SkyBlock.
pub fn tab_note(set: &Hypixel, place: &Place, account: &str, shown: &str) -> bool {
    set.tab_skyblock
        && place.game() == "SKYBLOCK"
        && words::is("SKYBLOCK_TAB_INFO_ENTRY_NAME", account)
        && !words::is("SKYBLOCK_TAB_PLAYER_ENTRY_NAME", shown)
}

/// The text above or below the tab list without Hypixel's advertising.
pub fn tab_edge(set: &Hypixel, text: &Text) -> Option<Text> {
    let resolved = text.resolved().into_owned();
    let plain = resolved.plain();
    if !set.tab_no_ads {
        return Some(text.clone());
    }
    let ads = [
        "You are playing on MC.HYPIXEL.NET",
        "Ranks, Boosters & MORE! STORE.HYPIXEL.NET",
    ];
    let mut out = Text::empty();
    let (mut at, mut cut) = (0, false);
    // Whole lines go, with their breaks.
    for line in plain.split_inclusive('\n') {
        let end = at + line.chars().count();
        if ads.iter().any(|ad| line.contains(ad)) {
            cut = true;
        } else {
            out.push(resolved.slice(at, end));
        }
        at = end;
    }
    if !cut {
        return Some(text.clone());
    }
    let left = out.plain();
    let start = left.chars().take_while(|c| c.is_whitespace()).count();
    let end = left.trim_end().chars().count();
    (start < end).then(|| out.slice(start, end))
}

/// The middle of UHC, and how far it is.
pub fn middle(set: &Hypixel, from: (f64, f64)) -> [Text; 2] {
    let far = from.0.hypot(from.1).round();
    [
        Text::literal(set.uhc_text.clone()),
        Text::colored(format!("{far}m"), YELLOW),
    ]
}

/// The title of mining fatigue.
pub fn fatigue_title() -> Text {
    Text::colored("Mining Fatigue!", RED)
}

/// What the player is told about where they are, for `VISION_TEST_HYPIXEL`.
pub fn pretends(place: &Place) -> Text {
    Text::colored("Hypixel mod is tried out: ", GREEN).append(Text::colored(
        format!("{} {} {}", place.game(), place.mode(), place.map()),
        AQUA,
    ))
}
