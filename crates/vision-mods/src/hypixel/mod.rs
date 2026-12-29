//! Better Hypixel: chat, games and lobbies of that server the way its players want them. Works
//! only while connected to it.
pub mod chat;
pub mod games;
pub mod place;
#[cfg(test)]
mod tests;
pub mod words;

use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    pub enum Emotes {
        Remove "remove" "Remove them",
        Plain "plain" "Without colours",
        Short "short" "As they are typed",
    }
}
choice! {
    /// A channel of Hypixel's chat.
    pub enum Channel { All "all" "All", Guild "guild" "Guild", Officer "officer" "Officer" }
}
choice! {
    pub enum Star { Off "off" "Off", Left "left" "Left of it", Right "right" "Right of it" }
}
choice! {
    pub enum BlockSound {
        Ding "ding" "Hypixel ding",
        Golem "golem" "Iron golem",
        Blaze "blaze" "Blaze",
        Anvil "anvil" "Anvil",
        Horse "horse" "Horse",
        Ghast "ghast" "Ghast",
        Guardian "guardian" "Guardian",
        Cat "cat" "Cat",
        Dog "dog" "Dog",
    }
}
choice! {
    pub enum Fatigue {
        Toast "toast" "A note in the corner",
        Title "title" "A title",
        Curse "curse" "The elder guardian",
    }
}

impl BlockSound {
    pub fn sound(self) -> &'static str {
        match self {
            Self::Ding => DING,
            Self::Golem => "minecraft:entity.iron_golem.hurt",
            Self::Blaze => "minecraft:entity.blaze.hurt",
            Self::Anvil => "minecraft:block.anvil.land",
            Self::Horse => "minecraft:entity.horse.death",
            Self::Ghast => "minecraft:entity.ghast.scream",
            Self::Guardian => "minecraft:entity.guardian.hurt_land",
            Self::Cat => "minecraft:entity.cat.ambient",
            Self::Dog => "minecraft:entity.wolf.ambient",
        }
    }
}

/// The sound Hypixel plays for messages.
pub const DING: &str = "minecraft:entity.experience_orb.pickup";

const RED: Colour = Colour::new(0xFFFF_0000);

settings! {
    pub struct Hypixel in HYPIXEL = ("hypixel", "Hypixel",
        "Auto GG and other messages, a tidier chat, and helpers for its games. Works on Hypixel only.",
        Category::Server, "enabled", icon = "sparkles") {
        enabled: bool = false => Opt::switch("Enabled"),

        gg: bool = true => Opt::switch("Say GG").about("When a game ends.").at("Automatic", "GG").needs("enabled"),
        gg_text: String = "gg".into() => Opt::text("Message").at("Automatic", "GG").needs("enabled").needs("gg"),
        gg_delay: f32 = 1.0 => Opt::slider("After", 0.0, 5.0).step(1.0).unit(" s").at("Automatic", "GG").needs("enabled").needs("gg"),
        gg_more: bool = false => Opt::switch("A second message").at("Automatic", "GG").needs("enabled").needs("gg"),
        gg_more_text: String = "Have a good day!".into() => Opt::text("Second message").at("Automatic", "GG").needs("enabled").needs("gg").only_with("gg_more"),
        gg_more_delay: f32 = 1.0 => Opt::slider("After the first", 0.0, 5.0).step(1.0).unit(" s").at("Automatic", "GG").needs("enabled").needs("gg").only_with("gg_more"),
        gg_casual: bool = false => Opt::switch("After events too").about("Of SkyBlock and The Pit, which give no Karma.").at("Automatic", "GG").needs("enabled").needs("gg"),
        no_gg: bool = false => Opt::switch("Hide the GG of others").at("Automatic", "GG").needs("enabled"),
        gl: bool = false => Opt::switch("Say good luck").about("5 seconds before a game starts.").at("Automatic", "Good luck").needs("enabled"),
        gl_text: String = "glhf".into() => Opt::text("Message").at("Automatic", "Good luck").needs("enabled").needs("gl"),
        no_gl: bool = false => Opt::switch("Hide the good luck of others").at("Automatic", "Good luck").needs("enabled"),

        wb: bool = false => Opt::switch("Say welcome back").at("Automatic", "Welcome back").needs("enabled"),
        wb_guild: bool = true => Opt::switch("To the guild").at("Automatic", "Welcome back").needs("enabled").needs("wb"),
        wb_friends: bool = true => Opt::switch("To friends").at("Automatic", "Welcome back").needs("enabled").needs("wb"),
        wb_delay: f32 = 2.0 => Opt::slider("After", 2.0, 10.0).step(1.0).unit(" s").at("Automatic", "Welcome back").needs("enabled").needs("wb"),
        wb_text: String = "Welcome Back!".into() => Opt::text("Message").about("%player% becomes their name.").at("Automatic", "Welcome back").needs("enabled").needs("wb"),
        wb_random: bool = false => Opt::switch("A random one each time").at("Automatic", "Welcome back").needs("enabled").needs("wb"),
        wb_2: String = "Welcome back... General %player%".into() => Opt::text("Message 2").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),
        wb_3: String = "WB!".into() => Opt::text("Message 3").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),
        wb_4: String = "Greetings! %player%".into() => Opt::text("Message 4").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),
        wb_5: String = "Thanks for coming back to hell >:)".into() => Opt::text("Message 5").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),
        wb_6: String = "Its nice having you here today %player%".into() => Opt::text("Message 6").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),
        wb_7: String = "Yooooooooo Mr. %player%".into() => Opt::text("Message 7").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),
        wb_8: String = "Welcome back Padawan %player%".into() => Opt::text("Message 8").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),
        wb_9: String = "Welcome Back! <3".into() => Opt::text("Message 9").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),
        wb_10: String = "Thanks for coming to my TED talk.".into() => Opt::text("Message 10").at("Automatic", "Welcome back").fold("Messages to pick from").needs("enabled").needs("wb").only_with("wb_random"),

        start: bool = false => Opt::switch("Join when the game opens").about("Straight to Hypixel, once the main menu is there.").at("Automatic", "Playing").needs("enabled"),
        complete: bool = true => Opt::switch("Names for /play").about("Suggests them, and knows short ones: /play bw_solo.").at("Automatic", "Playing").needs("enabled"),
        queue: bool = false => Opt::switch("Play again").about("After a game, as soon as you press a key or click.").at("Automatic", "Playing").needs("enabled"),
        queue_delay: f32 = 0.0 => Opt::slider("After", 0.0, 10.0).step(1.0).unit(" s").at("Automatic", "Playing").needs("enabled").needs("queue"),
        friend: bool = false => Opt::switch("Accept friend requests").at("Automatic", "Friends and party").needs("enabled"),
        warp: bool = false => Opt::switch("Confirm party warps").at("Automatic", "Friends and party").needs("enabled"),
        swap: bool = false => Opt::switch("Party chat while in a party").about("Changes the channel when you join or leave one.").at("Automatic", "Friends and party").needs("enabled"),
        swap_back: Channel = Channel::All => Opt::dropdown("Afterwards", Channel::CHOICES).at("Automatic", "Friends and party").needs("enabled").needs("swap"),
        swap_tab: bool = false => Opt::switch("Better Chat's tab too").at("Automatic", "Friends and party").needs("enabled").needs("swap"),
        swap_quiet: bool = false => Opt::switch("Hide \"You are now in the channel\"").at("Automatic", "Friends and party").needs("enabled").needs("swap"),
        kicked: bool = false => Opt::switch("Tell the party you were kicked").about("From a game, by a bad connection.").at("Automatic", "Friends and party").needs("enabled"),
        kicked_caps: bool = false => Opt::switch("In capitals").at("Automatic", "Friends and party").needs("enabled").needs("kicked"),
        afk: bool = false => Opt::switch("Answer while away").about("Whoever writes to you.").at("Automatic", "Away").needs("enabled"),
        afk_after: f32 = 5.0 => Opt::slider("Away after", 1.0, 60.0).step(1.0).unit(" min").at("Automatic", "Away").needs("enabled").needs("afk"),
        afk_text: String = "Hey %player%, I am currently AFK!".into() => Opt::text("Answer").about("%player% becomes their name.").at("Automatic", "Away").needs("enabled").needs("afk"),
        achievements: bool = false => Opt::switch("Tell the guild your achievements").at("Automatic", "Guild").needs("enabled"),
        level_up: bool = false => Opt::switch("Tell the guild your new level").at("Automatic", "Guild").needs("enabled"),
        guild_welcome: bool = false => Opt::switch("Welcome new guild members").at("Automatic", "Guild").needs("enabled"),
        watchdog: bool = false => Opt::switch("Thank Watchdog").about("When it bans somebody.").at("Automatic", "Guild").needs("enabled"),

        status: bool = true => Opt::switch("Short join and leave messages").about("+ Steve (1/12), - Steve").at("Chat", "Before a game").needs("enabled"),
        count_first: bool = true => Opt::switch("Player count first").about("+ (1/12) Steve").at("Chat", "Before a game").needs("enabled"),
        count_leave: bool = true => Opt::switch("Player count when somebody leaves").at("Chat", "Before a game").needs("enabled"),
        count_pad: bool = false => Opt::switch("Same width for every count").about("(001/100)").at("Chat", "Before a game").needs("enabled"),
        compact: bool = true => Opt::switch("One countdown message").about("The new one takes the place of the last.").at("Chat", "Before a game").needs("enabled"),
        white: bool = false => Opt::switch("White messages for everyone").about("Of players without a rank too.").at("Chat", "Look").needs("enabled"),
        white_pm: bool = true => Opt::switch("White private messages").at("Chat", "Look").needs("enabled"),
        coloured: bool = true => Opt::switch("Green and red for friends").about("Friend > Steve joined.").at("Chat", "Look").needs("enabled"),
        short: bool = false => Opt::switch("Short channel names").about("G > for Guild >, P > for Party >.").at("Chat", "Look").needs("enabled"),
        short_pm: bool = false => Opt::switch("Short private messages").about("PM > for To, PM < for From.").at("Chat", "Look").needs("enabled"),
        emotes: bool = false => Opt::switch("Change emotes").at("Chat", "Look").needs("enabled"),
        emotes_how: Emotes = Emotes::Remove => Opt::radio("How", Emotes::CHOICES).at("Chat", "Look").needs("enabled").needs("emotes"),
        wait: bool = false => Opt::switch("Hold back while on cooldown").about("Players without a rank can write every 3 seconds.").at("Chat", "Cooldowns").needs("enabled"),
        shout: bool = true => Opt::switch("/shout cooldown").about("Says how long it takes, and keeps your message.").at("Chat", "Cooldowns").needs("enabled"),

        strike: bool = false => Opt::switch("Strike through instead").about("Shows what the filters would hide, and which one.").at("Filters", "Filters").needs("enabled"),
        no_karma: bool = false => Opt::switch("Karma messages")
            .about("+25 Karma!").at("Filters", "Rewards").needs("enabled"),
        no_coins: bool = false => Opt::switch("Coins and experience")
            .about("+25 Bed Wars Experience, +10 coins!").at("Filters", "Rewards").needs("enabled"),
        no_hype: bool = false => Opt::switch("Hype limit reminders")
            .about("You have reached your Hype limit!").at("Filters", "Rewards").needs("enabled"),
        no_quests: bool = false => Opt::switch("Quests that start by themselves")
            .about("Automatically activated: Daily Quest: Duels Winner").at("Filters", "Rewards").needs("enabled"),
        no_tips: bool = false => Opt::switch("Tips for boosters")
            .about("You tipped 5 players in 10 different games!").at("Filters", "Rewards").needs("enabled"),
        no_stats: bool = false => Opt::switch("Links to your stats")
            .about("Click to view the stats of your SkyWars game!").at("Filters", "Rewards").needs("enabled"),
        no_replay: bool = false => Opt::switch("Links to the replay")
            .about("This game has been recorded.").at("Filters", "Rewards").needs("enabled"),
        no_seasonal: bool = false => Opt::switch("Seasonal finds")
            .about("You found a gift! (5 total)").at("Filters", "Rewards").needs("enabled"),
        no_joins: bool = false => Opt::switch("Players joining the lobby")
            .about("[MVP+] Steve joined the lobby!").at("Filters", "Lobbies").needs("enabled"),
        no_fishing: bool = false => Opt::switch("Fish that others catch")
            .about("[MVP+] Steve caught Nemo!").at("Filters", "Lobbies").needs("enabled"),
        no_soul_well: bool = false => Opt::switch("Soul Well finds")
            .about("Steve has found a Bulldozer Perk in the Soul Well!").at("Filters", "Lobbies").needs("enabled"),
        no_announce: bool = false => Opt::switch("Games that are about to start")
            .about("A Mega SkyWars game is available to join!").at("Filters", "Lobbies").needs("enabled"),
        no_gifts: bool = false => Opt::switch("Ranks somebody has given")
            .about("They have gifted 5 ranks so far!").at("Filters", "Lobbies").needs("enabled"),
        no_connected: bool = false => Opt::switch("The server you are sent to")
            .about("You are currently connected to server mini104H.").at("Filters", "Lobbies").needs("enabled"),
        no_welcome: bool = false => Opt::switch("Welcome to SkyBlock").at("Filters", "Lobbies").needs("enabled"),
        no_ads: bool = false => Opt::switch("Advertising and begging")
            .about("Players asking for ranks, visits and followers.").at("Filters", "Players").needs("enabled"),
        no_bed_ads: bool = false => Opt::switch("Looking for Bed Wars players")
            .about("Steve: 2/4 party join").at("Filters", "Players").needs("enabled"),
        no_statuses: bool = false => Opt::switch("Friends and guild members coming and going")
            .about("Friend > Steve joined.").at("Filters", "Players").needs("enabled"),
        no_motd: bool = false => Opt::switch("Guild message of the day").at("Filters", "Players").needs("enabled"),
        no_online: bool = false => Opt::switch("Reminders of your online status")
            .about("Your Online Status is currently set to Appear Offline").at("Filters", "Players").needs("enabled"),
        no_discord: bool = false => Opt::switch("The warning about Discord links")
            .about("The rest of the message stays.").at("Filters", "Players").needs("enabled"),
        no_game_tips: bool = false => Opt::switch("Game rules and tips")
            .about("Teaming is not allowed on Solo mode!").at("Filters", "Games").needs("enabled"),
        no_curse: bool = false => Opt::switch("Curse of Spam")
            .about("KALI HAS STRIKEN YOU WITH THE CURSE OF SPAM").at("Filters", "Games").needs("enabled"),
        no_own_goal: bool = false => Opt::switch("Your own goal in The Bridge")
            .about("You just jumped through your own goal, enjoy the void death! :)").at("Filters", "Games").needs("enabled"),
        no_no_stats: bool = false => Opt::switch("Duels that do not count")
            .about("Your stats did not change because you dueled someone in your party!").at("Filters", "Games").needs("enabled"),
        no_trail: bool = false => Opt::switch("Block trails being off")
            .about("Your block trail aura is disabled in this mode!").at("Filters", "Games").needs("enabled"),
        no_potato: bool = false => Opt::switch("Hot potatoes")
            .about("Steve burnt to a crisp due to a hot potato!").at("Filters", "Games").needs("enabled"),

        star: Star = Star::Off => Opt::dropdown("Star at your name", Star::CHOICES).at("Tab list", "Names").needs("enabled"),
        tab_no_guild: bool = false => Opt::switch("Hide guild tags").about("In lobbies.").at("Tab list", "Names").needs("enabled"),
        tab_no_rank: bool = false => Opt::switch("Hide ranks").about("In lobbies.").at("Tab list", "Names").needs("enabled"),
        tab_no_ping: bool = true => Opt::switch("Hide the ping in games").about("Hypixel does not say the right one there.").at("Tab list", "List").needs("enabled"),
        tab_skyblock: bool = true => Opt::switch("Tidier in SkyBlock").about("No heads and ping where there is no player.").at("Tab list", "List").needs("enabled"),
        tab_no_ads: bool = true => Opt::switch("Hide Hypixel's advertising").about("Above and below the list.").at("Tab list", "List").needs("enabled"),

        bars: bool = false => Opt::switch("Hide bars that do not matter").about("Hearts, hunger, armour and air, where a game does not use them.").at("Screen", "Bars").needs("enabled"),
        hardcore: bool = true => Opt::switch("Hardcore hearts").about("Once your bed or Wither is gone.").at("Screen", "Bars").needs("enabled"),
        boss_ads: bool = true => Opt::switch("Hide advertising boss bars").about("Playing SKYWARS on MC.HYPIXEL.NET").at("Screen", "Boss bars").needs("enabled"),
        boss_lobby: bool = true => Opt::switch("Hide the lobby's boss bar").at("Screen", "Boss bars").needs("enabled"),
        titles_start: bool = false => Opt::switch("Hide titles at the start").about("INSANE MODE").at("Screen", "Titles").needs("enabled"),
        titles_end: bool = false => Opt::switch("Hide titles at the end").about("VICTORY!, GAME OVER!").at("Screen", "Titles").needs("enabled"),
        titles_count: bool = false => Opt::switch("Hide countdowns").at("Screen", "Titles").needs("enabled"),
        bar_dropper: bool = false => Opt::switch("Hide the text above the hotbar in Dropper").at("Screen", "Titles").needs("enabled"),
        bar_housing: bool = false => Opt::switch("Hide the text above the hotbar in Housing").at("Screen", "Titles").needs("enabled"),
        fatigue: bool = true => Opt::switch("Say when you get mining fatigue").at("Screen", "Mining fatigue").needs("enabled"),
        fatigue_how: Fatigue = Fatigue::Toast => Opt::radio("With", Fatigue::CHOICES).at("Screen", "Mining fatigue").needs("enabled").needs("fatigue"),

        armour: bool = false => Opt::switch("Hide armour that says nothing").about("Where everyone wears the same.").at("Games", "Players and names").needs("enabled"),
        tags_game: bool = false => Opt::switch("Hide needless name tags").about("RIGHT CLICK and the like, in SkyBlock, Bed Wars, SkyWars and The Bridge.").at("Games", "Players and names").needs("enabled"),
        blocks: bool = false => Opt::switch("Sound when blocks run out").at("Games", "Blocks").needs("enabled"),
        blocks_at: f32 = 10.0 => Opt::slider("At", 4.0, 20.0).step(1.0).at("Games", "Blocks").needs("enabled").needs("blocks"),
        blocks_sound: BlockSound = BlockSound::Ding => Opt::dropdown("Sound", BlockSound::CHOICES).at("Games", "Blocks").needs("enabled").needs("blocks"),
        limit: bool = false => Opt::switch("Show the build limit").about("Wool and terracotta at the highest place are darker, in Bed Wars and The Bridge.").at("Games", "Build limit").needs("enabled"),
        limit_low: bool = false => Opt::switch("At the lowest place too").at("Games", "Build limit").needs("enabled").needs("limit"),
        limit_by: f32 = 500.0 => Opt::slider("How much darker", 10.0, 1000.0).step(10.0).format(|v| format!("{:.0} %", v / 10.0)).at("Games", "Build limit").needs("enabled").needs("limit"),
        limit_own: bool = false => Opt::switch("Own colours").at("Games", "Build limit").needs("enabled").needs("limit"),
        limit_red: Colour = Colour::new(0xFF99_3333) => Opt::solid("Red").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_orange: Colour = Colour::new(0xFFD8_7F33) => Opt::solid("Orange").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_yellow: Colour = Colour::new(0xFFE5_E533) => Opt::solid("Yellow").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_lime: Colour = Colour::new(0xFF7F_CC19) => Opt::solid("Lime").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_green: Colour = Colour::new(0xFF66_7F33) => Opt::solid("Green").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_cyan: Colour = Colour::new(0xFF4C_7F99) => Opt::solid("Cyan").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_light_blue: Colour = Colour::new(0xFF66_99D8) => Opt::solid("Light blue").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_blue: Colour = Colour::new(0xFF33_4CB2) => Opt::solid("Blue").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_purple: Colour = Colour::new(0xFF7F_3FB2) => Opt::solid("Purple").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_magenta: Colour = Colour::new(0xFFB2_4CD8) => Opt::solid("Magenta").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_pink: Colour = Colour::new(0xFFF2_7FA5) => Opt::solid("Pink").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_brown: Colour = Colour::new(0xFF66_4C33) => Opt::solid("Brown").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_gray: Colour = Colour::new(0xFF4C_4C4C) => Opt::solid("Gray").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_light_gray: Colour = Colour::new(0xFF99_9999) => Opt::solid("Light gray").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_white: Colour = Colour::new(0xFFFF_FFFF) => Opt::solid("White").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),
        limit_black: Colour = Colour::new(0xFF19_1919) => Opt::solid("Black").at("Games", "Build limit").fold("Colours").needs("enabled").needs("limit").needs("limit_own"),

        chests: bool = false => Opt::switch("Mark chests you opened").about("In SkyWars, Blitz and UHC. Hit one to take the mark away.").at("Games", "SkyWars").needs("enabled"),
        chests_colour: Colour = RED => Opt::solid("Colour").at("Games", "SkyWars").needs("enabled").needs("chests"),
        uhc_items: bool = false => Opt::switch("Bigger apples, gold and heads").about("Lying on the ground.").at("Games", "UHC").needs("enabled"),
        uhc_scale: f32 = 2.0 => Opt::slider("Size", 1.0, 5.0).step(0.1).unit("x").at("Games", "UHC").needs("enabled").needs("uhc_items"),
        uhc_middle: bool = false => Opt::switch("Show the middle").about("With how far it is.").at("Games", "UHC").needs("enabled"),
        uhc_text: String = "0,0".into() => Opt::text("Its name").at("Games", "UHC").needs("enabled").needs("uhc_middle"),
        walls_beam: bool = false => Opt::switch("Beam in the middle of Mini Walls").about("Once your Mini Wither is dead.").at("Games", "Arcade").needs("enabled"),
        walls_colour: Colour = RED => Opt::solid("Colour").at("Games", "Arcade").needs("enabled").needs("walls_beam"),
        arcade_plain: bool = false => Opt::switch("Hide cosmetics in Arcade").about("The particles and items around players.").at("Games", "Arcade").needs("enabled"),
        dropper_mute: bool = false => Opt::switch("Mute falling players in Dropper").at("Games", "Arcade").needs("enabled"),
        duels_plain: bool = false => Opt::switch("Hide cosmetics in Duels").at("Games", "Duels").needs("enabled"),
        sumo: bool = false => Opt::switch("Shorter view in Sumo").at("Games", "Duels").needs("enabled"),
        sumo_chunks: f32 = 2.0 => Opt::slider("Render distance", 2.0, 5.0).step(1.0).unit(" chunks").at("Games", "Duels").needs("enabled").needs("sumo"),
        pit: bool = true => Opt::switch("Hide the spawn while you fight").about("In The Pit.").at("Games", "Others").needs("enabled"),
        skyblock_people: bool = false => Opt::switch("Only NPCs in SkyBlock").about("Hides everyone and everything else that lives.").at("Games", "Others").needs("enabled"),

        npcs: bool = false => Opt::switch("Hide the lobby's NPCs").at("Lobby", "People").needs("enabled"),
        tags_lobby: bool = false => Opt::switch("Hide needless name tags").about("CLICK TO PLAY and the like.").at("Lobby", "People").needs("enabled"),
        silent: bool = false => Opt::switch("Silent lobbies").at("Lobby", "Sounds").needs("enabled"),
        quiet_step: bool = false => Opt::switch("Steps").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_slime: bool = false => Opt::switch("Slimes").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_dragon: bool = false => Opt::switch("Dragons").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_wither: bool = false => Opt::switch("Withers").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_pickup: bool = false => Opt::switch("Picking items up").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_orbs: bool = false => Opt::switch("Experience orbs").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_tnt: bool = false => Opt::switch("Lit TNT").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_explosion: bool = false => Opt::switch("Explosions").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_delivery: bool = false => Opt::switch("Delivery Man").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_notes: bool = false => Opt::switch("Note blocks").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_fireworks: bool = false => Opt::switch("Fireworks").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_level: bool = false => Opt::switch("Level ups").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_arrows: bool = false => Opt::switch("Arrows").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_bats: bool = false => Opt::switch("Bats").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_fire: bool = false => Opt::switch("Fire").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_endermen: bool = false => Opt::switch("Endermen").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_doors: bool = false => Opt::switch("Doors, trapdoors and fence gates").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),
        quiet_portals: bool = false => Opt::switch("Portals").at("Lobby", "Sounds").fold("Single sounds").needs("enabled").only_without("silent"),

        limbo: bool = false => Opt::switch("Rest in Limbo").about("30 frames a second there, and 10 after 10 minutes.").at("Lobby", "Limbo").needs("enabled"),
        limbo_ding: bool = true => Opt::switch("Sound for private messages in Limbo").about("Hypixel's own does not work there.").at("Lobby", "Limbo").needs("enabled"),
    }
}
