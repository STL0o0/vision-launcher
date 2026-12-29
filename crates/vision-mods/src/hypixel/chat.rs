//! What is done with Hypixel's chat: messages it sends by itself, hides or writes another way.
use super::{Channel, Emotes, Hypixel, place, place::Place, words};
use horizon_client_render::text::{
    AQUA, DARK_PURPLE, GOLD, GRAY, GREEN, LIGHT_PURPLE, RED, Style, Text, WHITE, YELLOW,
    named_color,
};
use std::{
    collections::BTreeSet,
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

const SECOND: Duration = Duration::from_secs(1);
const BLUE: u32 = 0x55_55FF;
const DARK_AQUA: u32 = 0x00_AAAA;
const DARK_GREEN: u32 = 0x00_AA00;

/// A message on its way, as if the player had written it.
struct Due {
    at: Instant,
    text: String,
    /// Not sent any more once the player is somewhere else.
    here: bool,
}

/// What the game does besides showing the message.
#[derive(Debug, PartialEq)]
pub enum Do {
    Tell(String),
    Ding,
    /// The chat tab for this channel, `None` for the party's.
    Tab(Option<Channel>),
}

/// The player.
pub struct Me<'a> {
    pub name: &'a str,
    /// Since they last touched anything.
    pub idle: Duration,
}

/// A message as it is shown.
#[derive(Debug)]
pub struct Shown {
    pub text: Text,
    /// The one from before whose place it takes.
    pub instead_of: Option<Text>,
}

/// What of the chat is remembered.
#[derive(Default)]
pub struct State {
    pub place: Place,
    /// The place before this one.
    pub before: Place,
    /// Whether the player bought a rank; not known at first.
    pub rank: Option<bool>,
    /// The bed or Wither of the player is gone.
    pub hardcore: bool,
    pub(super) wither_dead: bool,
    pub(super) done: Vec<Do>,
    due: Vec<Due>,
    last_sent: Option<Instant>,
    /// A game's end was heard, which is said in several messages.
    gg_until: Option<Instant>,
    ended: bool,
    /// Joins the next game at a key press.
    next_game: Option<String>,
    /// The channel was just changed by this mod.
    swapped: Option<Instant>,
    motd: Motd,
    countdown: Option<Text>,
    players: (i32, i32),
    /// Until when nothing more can be written or shouted.
    quiet_until: Option<Instant>,
    shout_until: Option<Instant>,
    /// Friends to take off the list once they leave, in small letters.
    leaving: BTreeSet<String>,
    /// Visits this player at the next world.
    visit: Option<String>,
}

#[derive(Default, PartialEq)]
enum Motd {
    #[default]
    Waits,
    Shows,
    Over,
}

/// A message to look at.
struct Line<'a> {
    plain: &'a str,
    /// Another player wrote it, as far as one can see.
    said: bool,
    place: &'a Place,
}

impl Line<'_> {
    fn is(&self, name: &str) -> bool {
        words::is(name, self.plain)
    }

    fn begging(&self) -> bool {
        self.said
            && (words::has("CHAT_ADVERTISEMENTS", self.plain)
                || !self.place.in_game() && words::has("CHAT_RANK_BEGGING", self.plain))
    }
}

/// A filter: its switch, its name, and what it hides.
type Filter = (fn(&Hypixel) -> bool, &'static str, fn(&Line<'_>) -> bool);

const FILTERS: &[Filter] = &[
    (
        |s| s.no_gg,
        "Hide the GG of others",
        |l| l.is("GG_MESSAGES"),
    ),
    (
        |s| s.no_gl,
        "Hide the good luck of others",
        |l| l.said && l.place.in_game() && words::has("GL_MESSAGES", l.plain),
    ),
    (|s| s.no_ads, "Advertising and begging", |l| l.begging()),
    (
        |s| s.no_bed_ads,
        "Looking for Bed Wars players",
        |l| {
            l.said
                && l.place.game() == "BEDWARS"
                && !l.place.in_game()
                && words::has("CHAT_BEDWARS_ADVERTISEMENT", l.plain)
        },
    ),
    (
        |s| s.no_own_goal,
        "Your own goal in The Bridge",
        |l| l.plain == "You just jumped through your own goal, enjoy the void death! :)",
    ),
    (
        |s| s.no_statuses,
        "Friends and guild members coming and going",
        |l| l.is("PLAYER_CONNECTION_STATUS"),
    ),
    (
        |s| s.no_curse,
        "Curse of Spam",
        |l| l.plain == "KALI HAS STRIKEN YOU WITH THE CURSE OF SPAM",
    ),
    (
        |s| s.no_trail,
        "Block trails being off",
        |l| l.plain == "Your block trail aura is disabled in this mode!",
    ),
    (
        |s| s.no_no_stats,
        "Duels that do not count",
        |l| l.is("DUELS_NO_STATS_CHANGE"),
    ),
    (
        |s| s.no_coins,
        "Coins and experience",
        |l| words::is("EARNED_COINS_AND_EXP", &l.plain.replace('\n', "")),
    ),
    (
        |s| s.no_announce,
        "Games that are about to start",
        |l| l.is("GAME_ANNOUNCEMENT"),
    ),
    (
        |s| s.no_game_tips,
        "Game rules and tips",
        |l| l.is("GAME_TIPS"),
    ),
    (
        |s| s.no_gifts,
        "Ranks somebody has given",
        |l| l.is("RANK_GIFTING"),
    ),
    (|s| s.no_potato, "Hot potatoes", |l| l.is("HOT_POTATO")),
    (
        |s| s.no_hype,
        "Hype limit reminders",
        |l| {
            l.plain
                .starts_with("  \u{27a4} You have reached your Hype limit!")
        },
    ),
    (|s| s.no_karma, "Karma messages", |l| l.is("KARMA_MESSAGES")),
    (
        |s| s.no_fishing,
        "Fish that others catch",
        |l| {
            // "You caught …" is the player's own.
            words::whole("LOBBY_FISHING_ANNOUNCEMENT", l.plain)
                .is_some_and(|c| &c["player"] != "You ")
        },
    ),
    (
        |s| s.no_joins,
        "Players joining the lobby",
        |l| !l.plain.contains(": ") && words::has("LOBBY_JOIN", l.plain),
    ),
    (
        |s| s.no_online,
        "Reminders of your online status",
        |l| l.is("ONLINE_STATUS"),
    ),
    (
        |s| s.no_quests,
        "Quests that start by themselves",
        |l| l.plain.starts_with("Automatically activated:"),
    ),
    (
        |s| s.no_replay,
        "Links to the replay",
        |l| l.is("REPLAY_RECORDED"),
    ),
    (
        |s| s.no_seasonal,
        "Seasonal finds",
        |l| l.is("SIMULATOR_MESSAGES"),
    ),
    (
        |s| s.no_connected,
        "The server you are sent to",
        |l| l.is("SERVER_CONNECTED"),
    ),
    (
        |s| s.no_welcome,
        "Welcome to SkyBlock",
        |l| l.plain == "Welcome to Hypixel SkyBlock!",
    ),
    (
        |s| s.no_soul_well,
        "Soul Well finds",
        |l| l.is("SOUL_WELL_FIND"),
    ),
    (
        |s| s.no_stats,
        "Links to your stats",
        |l| l.is("GAME_STATS"),
    ),
    (|s| s.no_tips, "Tips for boosters", |l| l.is("TIP_MESSAGES")),
];

const DISCORD: &str = "Please be mindful of Discord links in chat as they may pose a security risk";

fn framed(plain: &str) -> bool {
    ['-', '\u{25ac}', '\u{2261}']
        .iter()
        .any(|&c| plain.starts_with(c) && plain.ends_with(c))
}

fn small(name: &str) -> String {
    name.to_ascii_lowercase()
}

fn bold(text: &str, colour: u32) -> Text {
    Text::colored(text, colour).bold()
}

/// How many characters come before the byte `at`.
fn chars(plain: &str, at: usize) -> usize {
    plain[..at].chars().count()
}

/// The part of `text` whose bytes in `plain` these are.
fn part(text: &Text, plain: &str, bytes: std::ops::Range<usize>) -> Text {
    text.slice(chars(plain, bytes.start), chars(plain, bytes.end))
}

/// `text` with the grey after the byte `at` white.
fn whiter(text: &Text, plain: &str, at: usize) -> Text {
    let at = chars(plain, at);
    let rest = text.slice(at, usize::MAX).map_styles(|style| {
        if style.color == Some(GRAY) {
            style.color = Some(WHITE);
        }
    });
    text.slice(0, at).append(rest)
}

/// `N seconds`, rounded up so that it is never none.
fn seconds(left: Duration) -> String {
    let left = left.as_secs_f32().ceil() as u64;
    format!("{left} more second{}", if left == 1 { "" } else { "s" })
}

struct Emote {
    /// What a player types for it.
    short: String,
    /// Its letters with their colours, and whether they are bold.
    look: Vec<(char, Option<u32>, bool)>,
}

static EMOTES: LazyLock<Vec<Emote>> = LazyLock::new(|| {
    let all: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/hypixel/emotes.json")).unwrap_or_default();
    let all = all.as_object().into_iter().flatten();
    let mut all: Vec<Emote> = all
        .map(|(short, parts)| Emote {
            short: short.clone(),
            look: parts
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|part| {
                    let colour = named_color(part[1].as_str().unwrap_or_default());
                    let bold = part[2].as_bool().unwrap_or_default();
                    let text = part[0].as_str().unwrap_or_default().chars();
                    text.map(move |c| (c, colour, bold)).collect::<Vec<_>>()
                })
                .collect(),
        })
        .collect();
    // The longest first: one may be a part of another.
    all.sort_by_key(|emote| std::cmp::Reverse(emote.look.len()));
    all
});

/// `text` with the emotes of ranked players changed.
fn emotes(text: &Text, how: Emotes) -> Option<Text> {
    let letters: Vec<(char, Style)> = text.chars().map(|(c, s)| (c, s.clone())).collect();
    let same = |at: usize, look: &[(char, Option<u32>, bool)]| {
        letters.get(at..at + look.len()).is_some_and(|here| {
            // Spaces have no look, so their colour does not count.
            here.iter()
                .zip(look)
                .all(|((c, style), (want, colour, bold))| {
                    c == want && (*c == ' ' || style.color == *colour && style.is_bold() == *bold)
                })
        })
    };
    let mut out = Text::empty();
    let (mut at, mut from) = (0, 0);
    let mut plain = Style::default();
    while at < letters.len() {
        let found = EMOTES
            .iter()
            .find(|emote| !emote.look.is_empty() && same(at, &emote.look));
        let Some(emote) = found else {
            plain = letters[at].1.clone();
            at += 1;
            continue;
        };
        out.push(text.slice(from, at));
        let instead = match how {
            Emotes::Remove => String::new(),
            Emotes::Plain => emote.look.iter().map(|(c, ..)| *c).collect(),
            Emotes::Short => emote.short.clone(),
        };
        out.push(Text::styled(instead, plain.clone()));
        at += emote.look.len();
        from = at;
    }
    if from == 0 {
        return None;
    }
    out.push(text.slice(from, usize::MAX));
    Some(out)
}

impl State {
    /// Hypixel said where the player is now.
    pub fn moved(&mut self, to: Place) {
        self.before = std::mem::replace(&mut self.place, to);
    }

    /// The player is in another world, of which the place is said a little later.
    pub fn arrives(&mut self, now: Instant) {
        self.hardcore = false;
        self.wither_dead = false;
        self.ended = false;
        self.gg_until = None;
        self.due.retain(|due| !due.here);
        if let Some(name) = self.visit.take() {
            self.later(format!("/visit {name}"), now + Duration::from_millis(300));
        }
    }

    /// Connected to Hypixel, or not any more.
    pub fn starts_over(&mut self) {
        let leaving = std::mem::take(&mut self.leaving);
        *self = Self {
            leaving,
            ..Self::default()
        };
    }

    fn later(&mut self, text: String, at: Instant) {
        self.due.push(Due {
            at,
            text,
            here: false,
        });
    }

    fn after(&mut self, text: String, now: Instant, seconds: f32) {
        let at = now + Duration::from_secs_f32(seconds.max(0.0));
        self.due.push(Due {
            at,
            text,
            here: true,
        });
    }

    /// What is to be written to the server now.
    pub fn next(&mut self, now: Instant) -> Option<String> {
        // Not two in the same moment.
        if self
            .last_sent
            .is_some_and(|last| now < last + Duration::from_millis(50))
        {
            return None;
        }
        let due = self.due.iter().enumerate().filter(|(_, due)| due.at <= now);
        let (first, _) = due.min_by_key(|(_, due)| due.at)?;
        self.last_sent = Some(now);
        Some(self.due.remove(first).text)
    }

    pub fn take_done(&mut self) -> Vec<Do> {
        std::mem::take(&mut self.done)
    }

    /// The player pressed a key or clicked.
    pub fn input(&mut self, set: &Hypixel, now: Instant) {
        if let Some(play) = self.next_game.take()
            && set.queue
        {
            self.after(play, now, set.queue_delay);
        }
    }

    /// What the player wrote: nothing if it stays with them, with what is said about it.
    pub fn send(&mut self, set: &Hypixel, message: &str, now: Instant) -> Result<(), Text> {
        let left = |until: Option<Instant>| until.and_then(|t| t.checked_duration_since(now));
        let note = |text: String| Err(Text::colored(text, YELLOW));
        if message.starts_with("/shout ") && set.shout {
            if let Some(left) = left(self.shout_until).filter(|left| !left.is_zero()) {
                let left = seconds(left);
                return note(format!(
                    "/shout is on cooldown. Please wait {left} before shouting again."
                ));
            }
            self.shout_until = Some(now + shout_cooldown(&self.place));
        } else if !message.starts_with('/') && set.wait && self.rank == Some(false) {
            if let Some(left) = left(self.quiet_until).filter(|left| !left.is_zero()) {
                let left = seconds(left);
                return note(format!(
                    "The chat is on cooldown. Please wait {left} before writing again."
                ));
            }
            self.quiet_until = Some(now + 3 * SECOND);
        }
        Ok(())
    }

    /// A message of the server: as it is shown, or nothing.
    pub fn hear(&mut self, set: &Hypixel, text: &Text, me: &Me<'_>, now: Instant) -> Option<Shown> {
        let raw = text.plain();
        let resolved = text.resolved().into_owned();
        let plain = resolved.plain();
        if self.reacts(set, &plain, me, now) {
            return None;
        }
        let place = self.place.clone();
        let line = Line {
            plain: &plain,
            said: plain.contains(": ")
                && !framed(&plain)
                && !small(&plain).contains(&small(me.name)),
            place: &place,
        };
        let by = FILTERS
            .iter()
            .find(|(on, _, hides)| on(set) && hides(&line))
            .map(|f| f.1);
        let by = by.or_else(|| {
            self.guild_message(set, &plain)
                .then_some("Guild message of the day")
        });
        if let Some(by) = by {
            return set.strike.then(|| Shown {
                text: struck(&resolved, by),
                instead_of: None,
            });
        }
        self.written(set, text, resolved, &plain, &raw)
    }

    /// The guild's message of the day is several messages.
    fn guild_message(&mut self, set: &Hypixel, plain: &str) -> bool {
        let edge = plain.starts_with("------");
        match self.motd {
            Motd::Waits if edge && plain.contains("Guild: Message Of The Day") => {
                self.motd = Motd::Shows;
            }
            Motd::Shows if edge => self.motd = Motd::Over,
            Motd::Shows => {}
            _ => return false,
        }
        set.no_motd
    }

    /// Does what the player wants done at this message. Whether it is hidden for that.
    fn reacts(&mut self, set: &Hypixel, plain: &str, me: &Me<'_>, now: Instant) -> bool {
        self.heard_end(set, plain, now);
        self.heard_loss(plain);
        if matches!(
            plain,
            "You can't use /shout before the game has started."
                | "You can't use /shout after the game has finished."
                | "You are not allowed to use commands as a spectator!"
                | "You can't shout until the game has started!"
        ) {
            self.shout_until = None;
        }
        let said = plain.contains(": ");
        if set.gl && !said && plain.trim().ends_with("The game starts in 5 seconds!") {
            self.after(format!("/ac {}", set.gl_text), now, 0.0);
        }
        if set.friend
            && !said
            && let Some(player) = plain
                .split_once("Friend request from ")
                .and_then(|(_, rest)| {
                    let line = rest.split('\n').next()?;
                    rest.contains("[ACCEPT] - [DENY] - [BLOCK]")
                        .then(|| last_word(line))
                })
            && words::is_name(player)
        {
            self.after(format!("/friend {player}"), now, 0.0);
            self.done
                .push(Do::Tell(format!("{player} is now your friend.")));
        }
        if set.kicked && plain.starts_with("A kick") {
            let text = match set.kicked_caps {
                true => "REQUEUE, I'VE BEEN KICKED!",
                false => "I've been kicked, please requeue!",
            };
            self.later(format!("/pc ---------{text}---------"), now);
        }
        if set.achievements
            && let Some(got) = words::whole("ACHIEVEMENT_UNLOCKED", plain.trim())
        {
            let got = &got["achievement"];
            self.later(
                format!("/gc Achievement unlocked! I unlocked the {got} achievement!"),
                now,
            );
        }
        if set.level_up
            && let Some(up) = words::whole("LEVEL_UP", plain.trim())
        {
            self.later(
                format!("/gc Level up! I am now Hypixel Level {}!", &up["level"]),
                now,
            );
        }
        if set.guild_welcome
            && let Some(new) = words::whole("GUILD_JOIN", plain.trim())
            && words::is_name(&new["player"])
        {
            self.later(format!("/gc Welcome to the guild {}!", &new["player"]), now);
        }
        if set.watchdog
            && (plain == "[WATCHDOG ANNOUNCEMENT]"
                || plain.starts_with("A player has been removed from your"))
        {
            self.after("/ac Thanks Watchdog!".into(), now, 0.0);
        }
        self.heard_friend(set, plain, now);
        self.heard_private(set, plain, me, now);
        if set.warp
            && plain == "Some players are still in-game, run the command again to confirm warp!"
        {
            self.later("/p warp".into(), now + Duration::from_millis(1500));
            return true;
        }
        self.heard_party(set, plain, now)
    }

    /// A game may be over: says GG, and gets ready for the next one.
    fn heard_end(&mut self, set: &Hypixel, plain: &str, now: Instant) {
        let going = self.gg_until.is_some_and(|until| now < until);
        let look = set.gg && !going || set.queue && !self.ended;
        let end = look && words::is("GAME_END", plain);
        if set.gg && (end && !going || set.gg_casual && words::is("CASUAL_GAME_END", plain)) {
            let second = set.gg_delay + set.gg_more_delay;
            self.after(format!("/ac {}", set.gg_text), now, set.gg_delay);
            if set.gg_more {
                self.after(format!("/ac {}", set.gg_more_text), now, second);
            }
            self.gg_until = Some(now + Duration::from_secs_f32(second.max(0.0) + 5.0));
        }
        if set.queue && end && !self.ended {
            self.ended = true;
            self.next_game = self.place.play().map(|game| format!("/play {game}"));
        }
    }

    fn heard_loss(&mut self, plain: &str) {
        self.hardcore |= plain == "YOUR WITHER IS DEAD"
            || plain == "All beds have been destroyed!"
            || plain.starts_with("BED DESTRUCTION > Your Bed was");
    }

    /// Somebody the player knows came or went.
    fn heard_friend(&mut self, set: &Hypixel, plain: &str, now: Instant) {
        let Some(status) = words::whole("PLAYER_CONNECTION_STATUS", plain) else {
            return;
        };
        let player = &status["player"];
        if &status["status"] == "left" {
            if self.leaving.remove(&small(player)) {
                self.later(format!("/f remove {player}"), now);
                self.done
                    .push(Do::Tell(format!("{player} is no longer your friend.")));
            }
            return;
        }
        let guild = &status["type"] == "Guild";
        if !set.wb || !(if guild { set.wb_guild } else { set.wb_friends }) {
            return;
        }
        let texts = [
            &set.wb_text,
            &set.wb_2,
            &set.wb_3,
            &set.wb_4,
            &set.wb_5,
            &set.wb_6,
            &set.wb_7,
            &set.wb_8,
            &set.wb_9,
            &set.wb_10,
        ];
        let mut texts: Vec<&String> = texts.into_iter().filter(|t| !t.trim().is_empty()).collect();
        if !set.wb_random {
            texts = vec![&set.wb_text];
        }
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let pick = nanos.map_or(0, |t| t.subsec_nanos() as usize / 100) % texts.len().max(1);
        let text = texts.get(pick).map_or("Welcome Back!", |t| t.as_str());
        let text = text.replace("%player%", player);
        let to = if guild {
            "/gc".to_owned()
        } else {
            format!("/msg {player}")
        };
        self.later(
            format!("{to} {text}"),
            now + Duration::from_secs_f32(set.wb_delay.max(0.0)),
        );
    }

    fn heard_private(&mut self, set: &Hypixel, plain: &str, me: &Me<'_>, now: Instant) {
        let Some(from) = words::whole("PRIVATE_MESSAGE", plain) else {
            return;
        };
        let player = &from["player"];
        if &from["type"] != "From" || !words::is_name(player) {
            return;
        }
        if set.limbo_ding && self.place.limbo() {
            self.done.push(Do::Ding);
        }
        if set.afk && me.idle.as_secs_f32() >= set.afk_after * 60.0 {
            let text = set.afk_text.replace("%player%", player);
            self.later(format!("/msg {player} {text}"), now);
        }
    }

    /// The player joined or left a party. Whether this message only says the channel changed.
    fn heard_party(&mut self, set: &Hypixel, plain: &str, now: Instant) -> bool {
        if !set.swap {
            return false;
        }
        let to = if words::is("PARTY_JOIN", plain) {
            None
        } else if words::is("PARTY_LEAVE", plain) {
            Some(set.swap_back)
        } else {
            return self.swapped.is_some_and(|at| now < at + 5 * SECOND)
                && (plain == "You're already in this channel!"
                    || set.swap_quiet && words::is("CHANNEL_SWAP", plain));
        };
        self.later(format!("/chat {}", to.map_or("party", |c| c.id())), now);
        if set.swap_tab {
            self.done.push(Do::Tab(to));
        }
        self.swapped = Some(now);
        false
    }

    /// The message the way the player wants it written.
    fn written(
        &mut self,
        set: &Hypixel,
        text: &Text,
        mut shown: Text,
        plain: &str,
        raw: &str,
    ) -> Option<Shown> {
        let mut plain = plain.to_owned();
        let mut changed = false;
        let mut change = |to: Text, shown: &mut Text, plain: &mut String| {
            *plain = to.plain();
            *shown = to;
            changed = true;
        };
        if set.no_discord
            && let Some(at) = plain.find(DISCORD)
        {
            let start = part(&shown, &plain, 0..plain[..at].trim_end().len());
            let end = part(&shown, &plain, at + DISCORD.len()..plain.len());
            let end = if end.plain().trim().is_empty() {
                Text::empty()
            } else {
                end
            };
            change(start.append(end), &mut shown, &mut plain);
        }
        if set.emotes
            && let Some(to) = emotes(&shown, set.emotes_how)
        {
            change(to, &mut shown, &mut plain);
        }
        let private = words::whole("PRIVATE_MESSAGE", &plain)
            .and_then(|c| Some((c.name("type")?.as_str().to_owned(), c.name("player")?.end())));
        if let Some((_, name)) = &private {
            if set.white_pm {
                change(whiter(&shown, &plain, *name), &mut shown, &mut plain);
            }
        } else if set.white
            && raw.contains("\u{a7}7: ")
            && let Some(at) = plain.find(": ")
        {
            change(whiter(&shown, &plain, at), &mut shown, &mut plain);
        }
        if set.coloured
            && let Some(status) = words::whole("PLAYER_CONNECTION_STATUS", &plain)
            && let Some(word) = status.name("status")
        {
            let colour = if word.as_str() == "joined" {
                GREEN
            } else {
                RED
            };
            let to = part(&shown, &plain, 0..word.start())
                .append(Text::colored(word.as_str(), colour))
                .append(Text::colored(".", YELLOW));
            change(to, &mut shown, &mut plain);
        }
        let countdown = words::is("GAME_STARTING", &plain);
        if let Some(to) = self.waiting(set, &shown, &plain) {
            change(to, &mut shown, &mut plain);
        }
        if set.short
            && let Some((colour, letter, rest)) = channel(&plain)
        {
            let to = Text::colored(letter, colour).append(part(&shown, &plain, rest..plain.len()));
            change(to, &mut shown, &mut plain);
        }
        if set.short_pm
            && let Some((kind, _)) = &private
        {
            let (start, colour) = match kind.as_str() {
                "To" => ("PM > ", LIGHT_PURPLE),
                _ => ("PM < ", DARK_PURPLE),
            };
            let rest = part(&shown, &plain, kind.len() + 1..plain.len());
            change(
                Text::colored(start, colour).append(rest),
                &mut shown,
                &mut plain,
            );
        }
        let text = if changed { shown } else { text.clone() };
        let instead_of = (countdown && set.compact)
            .then(|| self.countdown.replace(text.clone()))
            .flatten();
        Some(Shown { text, instead_of })
    }

    /// Messages of the time before a game: who comes and goes, and when it starts.
    fn waiting(&mut self, set: &Hypixel, shown: &Text, plain: &str) -> Option<Text> {
        let place = |c: &regex::Captures<'_>| c.name("player").map(|m| m.range());
        if let Some(join) = words::whole("GAME_JOIN", plain) {
            let amount = join["amount"].trim_start_matches('(').trim_end_matches(')');
            if let Some((now, most)) = amount.split_once('/') {
                self.players.0 = now.parse().unwrap_or(self.players.0);
                self.players.1 = most.parse().unwrap_or(self.players.1);
            }
            let name = part(shown, plain, place(&join)?);
            let count = self.count(set);
            let space = || Text::literal(" ");
            return match (set.status, set.count_first) {
                (true, true) => Some(bold("+ ", GREEN).append(count).append(space()).append(name)),
                (true, false) => Some(bold("+ ", GREEN).append(name).append(space()).append(count)),
                (false, true) => Some(
                    count
                        .append(space())
                        .append(name)
                        .append(Text::colored(" has joined!", YELLOW)),
                ),
                (false, false) if set.count_pad => Some(
                    name.append(Text::colored(" has joined ", YELLOW))
                        .append(count)
                        .append(Text::colored("!", YELLOW)),
                ),
                _ => None,
            };
        }
        if let Some(leave) = words::whole("GAME_LEAVE", plain) {
            self.players.0 = (self.players.0 - 1).max(0);
            let name = part(shown, plain, place(&leave)?);
            // Nothing was heard of how many can play.
            let count = (set.count_leave && self.players.1 > 0).then(|| self.count(set));
            let space = Text::literal(" ");
            return match (set.status, count, set.count_first) {
                (true, None, _) => Some(bold("- ", RED).append(name)),
                (true, Some(count), true) => {
                    Some(bold("- ", RED).append(count).append(space).append(name))
                }
                (true, Some(count), false) => {
                    Some(bold("- ", RED).append(name).append(space).append(count))
                }
                (false, Some(count), true) => Some(count.append(space).append(shown.clone())),
                (false, Some(count), false) => Some(
                    name.append(Text::colored(" has quit ", YELLOW))
                        .append(count)
                        .append(Text::colored("!", YELLOW)),
                ),
                (false, None, _) => None,
            };
        }
        if !set.status {
            return None;
        }
        let star = || bold("\u{204e} ", YELLOW);
        match plain {
            "We don't have enough players! Start cancelled." => {
                return Some(star().append(Text::colored("Start cancelled.", RED)));
            }
            "We don't have enough players! Start delayed." => {
                return Some(star().append(Text::colored("Start delayed.", RED)));
            }
            _ => {}
        }
        let start = words::whole("GAME_STARTING", plain)?;
        Some(
            star()
                .append(Text::colored(format!("{} ", &start["title"]), GREEN))
                .append(bold(&start["time"], AQUA))
                .append(Text::colored(format!(" {}", &start["unit"]), GREEN)),
        )
    }

    /// `(3/12)`.
    fn count(&self, set: &Hypixel) -> Text {
        let (now, most) = self.players;
        let most = most.to_string();
        let width = if set.count_pad { most.len() } else { 0 };
        Text::colored("(", YELLOW)
            .append(Text::colored(format!("{now:0width$}"), AQUA))
            .append(Text::colored("/", YELLOW))
            .append(Text::colored(most, AQUA))
            .append(Text::colored(")", YELLOW))
    }

    /// Vision's own commands on Hypixel. What it answers, if `command` is one, without its `/`.
    pub fn command(&mut self, set: &Hypixel, command: &str, now: Instant) -> Option<Vec<Text>> {
        let mut parts = command.split_whitespace();
        let name = parts.next()?;
        let first = parts.next();
        let wrong = |text: &str| Some(vec![Text::colored(text, RED)]);
        match name {
            "play" if set.complete => {
                self.later(format!("/play {}", place::alias(first?)), now);
                Some(Vec::new())
            }
            "requeue" | "rq" => {
                let was = if self.place.in_game() {
                    &self.place
                } else {
                    &self.before
                };
                let play = match was.game() {
                    _ if !was.in_game() => None,
                    "HOUSING" | "REPLAY" => None,
                    "SKYBLOCK" if !self.place.in_game() => Some("skyblock".into()),
                    "SKYBLOCK" => None,
                    _ => was.play(),
                };
                let Some(play) = play else {
                    return wrong("There is no game to play again.");
                };
                self.later(format!("/play {play}"), now);
                Some(Vec::new())
            }
            "housingvisit" | "hvisit" | "skyblockvisit" | "sbvisit" => {
                let Some(player) = first.filter(|name| words::is_name(name)) else {
                    return wrong("Say whom to visit: their name.");
                };
                let (game, go) = match name {
                    "housingvisit" | "hvisit" => ("HOUSING", "/l housing"),
                    _ => ("SKYBLOCK", "/play skyblock"),
                };
                if self.place.game() == game {
                    self.later(format!("/visit {player}"), now);
                } else {
                    self.later(go.into(), now);
                    self.visit = Some(player.to_owned());
                }
                Some(Vec::new())
            }
            "silentremove" | "sremove" => Some(self.silent(first, parts.next())),
            _ => None,
        }
    }

    /// Friends that are taken off the list only once they leave, so that they do not see it.
    fn silent(&mut self, what: Option<&str>, name: Option<&str>) -> Vec<Text> {
        let good = |text: String| vec![Text::colored(text, GREEN)];
        let bad = |text: &str| vec![Text::colored(text, RED)];
        match (what, name) {
            (Some("add" | "remove"), name) => {
                let Some(name) = name.filter(|name| words::is_name(name)) else {
                    return bad("Say who: their name.");
                };
                match (what, small(name)) {
                    (Some("add"), key) if self.leaving.insert(key.clone()) => good(format!(
                        "{name} is removed from your friends once they leave."
                    )),
                    (Some("add"), _) => bad("They are on the list already."),
                    (_, key) if self.leaving.remove(&key) => {
                        good(format!("{name} stays your friend."))
                    }
                    _ => bad("They are not on the list."),
                }
            }
            (Some("list"), _) if self.leaving.is_empty() => {
                vec![Text::colored("Nobody is on the list.", YELLOW)]
            }
            (Some("list"), _) => {
                let names: Vec<&str> = self.leaving.iter().map(String::as_str).collect();
                good(format!("Removed once they leave: {}", names.join(", ")))
            }
            (Some("clear"), _) => {
                self.leaving.clear();
                good("The list is empty now.".into())
            }
            _ => bad("/sremove add NAME, remove NAME, list or clear"),
        }
    }
}

fn last_word(line: &str) -> &str {
    line.split_whitespace().next_back().unwrap_or_default()
}

/// A message of a channel: its colour, its letter, and where the rest starts.
fn channel(plain: &str) -> Option<(u32, &'static str, usize)> {
    [
        ("Party", BLUE, "P"),
        ("Guild", DARK_GREEN, "G"),
        ("Friend", GREEN, "F"),
        ("Officer", DARK_AQUA, "O"),
    ]
    .into_iter()
    .find(|(name, ..)| {
        plain
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with(" > "))
    })
    .map(|(name, colour, letter)| (colour, letter, name.len()))
}

/// What a filter would have hidden.
fn struck(text: &Text, by: &str) -> Text {
    let why = Text::literal("Hypixel\n")
        .with_color(GOLD)
        .append(Text::colored("Would be hidden by: ", GRAY))
        .append(Text::colored(by, YELLOW));
    let why = Arc::new(why);
    text.map_styles(|style| {
        style.strikethrough = Some(true);
        style.hover = Some(why.clone());
    })
}

/// How long Hypixel makes the player wait after `/shout`.
fn shout_cooldown(place: &Place) -> Duration {
    match place.game() {
        _ if !place.in_game() => Duration::ZERO,
        "BEDWARS" if place.mode() != "BEDWARS_EIGHT_ONE" => 60 * SECOND,
        "SKYWARS" => 3 * SECOND,
        "ARCADE" if place.mode() == "PVP_CTW" => 10 * SECOND,
        "UHC" if place.mode() == "TEAMS" => 90 * SECOND,
        _ => Duration::ZERO,
    }
}
