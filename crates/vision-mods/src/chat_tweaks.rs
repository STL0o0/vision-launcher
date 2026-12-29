//! Small improvements of the chat: repeated messages become one, it is kept, says when a message
//! came and what a click does, shows the picture behind a link. It does what the description of
//! ChatTweaks (Polyfrost, CC BY-NC-SA 4.0) says; none of its code was read.
pub mod history;
pub mod preview;

use horizon_client_render::chat::tweaks::{FUZZY, LONG_COMMANDS, Stack, Times, Tweaks};
use horizon_client_render::text::ClickEvent;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    /// How a count is written.
    pub enum Count {
        Round "round" "(2)",
        RoundTimes "round_x" "(x2)",
        Square "square" "[2]",
        SquareTimes "square_x" "[x2]",
        Before "x_before" "x2",
        After "x_after" "2x",
        Times "times" "\u{d7}2",
        Plus "plus" "+2",
        Curly "curly" "{2}",
        Hash "hash" "#2",
    }
}
choice! {
    pub enum Keep {
        Off "off" "No",
        Each "each" "Each world and server its own",
        One "one" "The same one everywhere",
    }
}
choice! {
    pub enum When { Off "off" "Off", Always "always" "Before each message", Hover "hover" "Under the mouse" }
}
choice! {
    pub enum Clock { Day "24" "24 hours", Half "12" "12 hours" }
}
choice! {
    pub enum Ping {
        Pling "pling" "Pling",
        Bell "bell" "Bell",
        Chime "chime" "Chime",
        Orb "orb" "Experience orb",
        Level "level" "Level up",
        Anvil "anvil" "Anvil",
    }
}

impl Count {
    fn around(self) -> (&'static str, &'static str) {
        match self {
            Self::Round => ("(", ")"),
            Self::RoundTimes => ("(x", ")"),
            Self::Square => ("[", "]"),
            Self::SquareTimes => ("[x", "]"),
            Self::Before => ("x", ""),
            Self::After => ("", "x"),
            Self::Times => ("\u{d7}", ""),
            Self::Plus => ("+", ""),
            Self::Curly => ("{", "}"),
            Self::Hash => ("#", ""),
        }
    }
}

impl Ping {
    /// The game's sound and its pitch.
    pub fn sound(self) -> (&'static str, f32) {
        match self {
            Self::Pling => ("minecraft:block.note_block.pling", 1.5),
            Self::Bell => ("minecraft:block.note_block.bell", 1.0),
            Self::Chime => ("minecraft:block.note_block.chime", 1.0),
            Self::Orb => ("minecraft:entity.experience_orb.pickup", 1.0),
            Self::Level => ("minecraft:entity.player.levelup", 1.0),
            Self::Anvil => ("minecraft:block.anvil.land", 1.0),
        }
    }
}

const GREY: Colour = Colour::new(0xFFAA_AAAA);

settings! {
    pub struct ChatTweaks in CHAT_TWEAKS = ("chat_tweaks", "Chat Tweaks",
        "Repeated messages become one, the chat is kept, times, pictures behind links, long commands and more.",
        Category::Chat, "enabled", icon = "text") {
        enabled: bool = false => Opt::switch("Enabled"),

        stack: bool = true => Opt::switch("Repeated messages become one").about("With how many there were.")
            .at("Messages", "Repeats").needs("enabled"),
        within: f32 = 60.0 => Opt::slider("Within", 1.0, 120.0).step(1.0).unit(" s")
            .about("Older ones stay where they are.").at("Messages", "Repeats").needs("enabled").needs("stack"),
        next: bool = false => Opt::switch("Only right after each other")
            .at("Messages", "Repeats").needs("enabled").needs("stack"),
        count: Count = Count::Round => Opt::dropdown("Count", Count::CHOICES)
            .at("Messages", "Repeats").needs("enabled").needs("stack"),
        count_colour: Colour = GREY => Opt::solid("Colour").at("Messages", "Repeats").needs("enabled").needs("stack"),
        blank: bool = true => Opt::switch("Hide empty messages")
            .about("Servers send them to push older ones away.").at("Messages", "More").needs("enabled"),
        ping: bool = false => Opt::switch("Sound for your name").about("When somebody else says it.")
            .at("Messages", "Your name").needs("enabled"),
        ping_sound: Ping = Ping::Pling => Opt::dropdown("Sound", Ping::CHOICES)
            .at("Messages", "Your name").needs("enabled").needs("ping"),
        ping_volume: f32 = 100.0 => Opt::slider("Volume", 0.0, 100.0).step(5.0).unit(" %")
            .at("Messages", "Your name").needs("enabled").needs("ping"),

        times: When = When::Off => Opt::radio("Time of a message", When::CHOICES).at("Times", "Time").needs("enabled"),
        clock: Clock = Clock::Day => Opt::radio("Clock", Clock::CHOICES).at("Times", "Time").needs("enabled"),
        seconds: bool = false => Opt::switch("Seconds").at("Times", "Time").needs("enabled"),
        open: String = "[".into() => Opt::text("Before it").at("Times", "Look").needs("enabled").only_if("times", &["always"]),
        close: String = "]".into() => Opt::text("After it").at("Times", "Look").needs("enabled").only_if("times", &["always"]),
        time_colour: Colour = GREY => Opt::solid("Colour").at("Times", "Look").needs("enabled").only_if("times", &["always"]),
        once: bool = false => Opt::switch("Only when it changes").about("The first message of each minute has it.")
            .at("Times", "Look").needs("enabled").only_if("times", &["always"]),

        size: f32 = 1000.0 => Opt::slider("Messages in the chat", 100.0, 16384.0).step(4.0)
            .about("Minecraft has 100.").at("History", "History").needs("enabled"),
        keep: Keep = Keep::Each => Opt::dropdown("Keep it when you leave", Keep::CHOICES)
            .about("It is saved on this computer, for each account, and comes back when you join again.")
            .at("History", "History").needs("enabled"),
        divider: bool = true => Opt::switch("A line between visits").about("With the day and time of the last one.")
            .at("History", "History").needs("enabled"),
        forget: () = () => Opt::button("Saved chats", "Delete them all").at("History", "History").needs("enabled"),

        pictures: bool = true => Opt::switch("Pictures under the mouse").about("Point at one of your screenshots. Shift makes it as big as fits.")
            .at("Links", "Pictures").needs("enabled"),
        web: bool = false => Opt::switch("Of links too")
            .about("Asks the site you point at for its picture. It learns your internet address, as if you had opened the link.")
            .at("Links", "Pictures").needs("enabled").needs("pictures"),
        picture_size: f32 = 40.0 => Opt::slider("Size", 10.0, 90.0).step(5.0).unit(" %").about("Of the screen.")
            .at("Links", "Pictures").needs("enabled").needs("pictures"),
        says: bool = true => Opt::switch("Say what a click does").about("The command it runs or the page it opens.")
            .at("Links", "Clicks").needs("enabled"),

        long: bool = true => Opt::switch("Long commands").about("As long as a command block's. Messages stay at 256 letters.")
            .at("Typing", "Typing").needs("enabled"),
        fuzzy: bool = true => Opt::switch("Forgive typing mistakes")
            .about("Suggests the commands you may have meant: /gmaemode, /tp for /teleport.").at("Typing", "Typing").needs("enabled"),
        stay: bool = true => Opt::switch("Shift + Enter keeps the chat open").at("Typing", "Typing").needs("enabled"),
    }
}

impl ChatTweaks {
    /// How `chrono` writes the time.
    pub fn format(&self) -> &'static str {
        match (self.clock, self.seconds) {
            (Clock::Day, false) => "%H:%M",
            (Clock::Day, true) => "%H:%M:%S",
            (Clock::Half, false) => "%-I:%M %p",
            (Clock::Half, true) => "%-I:%M:%S %p",
        }
    }

    /// What the chat itself does, or none while this is off.
    pub fn engine(&self) -> Option<Tweaks> {
        self.enabled.then(|| Tweaks {
            stack: self.stack.then(|| Stack {
                within: self.within as i64,
                next: self.next,
                around: self.count.around(),
                colour: self.count_colour.now() & 0xFF_FFFF,
            }),
            times: (self.times == When::Always).then(|| Times {
                format: self.format(),
                around: (self.open.clone(), self.close.clone()),
                colour: self.time_colour.now() & 0xFF_FFFF,
                once: self.once,
            }),
            most: Some(self.size as usize),
            no_blank: self.blank,
            keep: self.keep != Keep::Off,
            listen: self.ping,
        })
    }
}

/// Tells the chat box, which every frame does.
pub(crate) fn frame() {
    let set = CHAT_TWEAKS.get();
    LONG_COMMANDS.store(set.enabled && set.long, Relaxed);
    FUZZY.store(set.enabled && set.fuzzy, Relaxed);
}

/// Whether the saved chats are to be deleted.
static FORGET: AtomicBool = AtomicBool::new(false);

pub(crate) fn press(key: &str) -> bool {
    let known = key == "forget";
    if known {
        FORGET.store(true, Relaxed);
    }
    known
}

/// Whether the player asked to delete the saved chats, once.
pub fn wants_to_forget() -> bool {
    FORGET.swap(false, Relaxed)
}

/// What a click on this does, in words.
pub fn does(click: &ClickEvent) -> Option<String> {
    let (does, what) = match click {
        ClickEvent::OpenUrl(url) => ("Opens", url.as_str()),
        ClickEvent::RunCommand(command) => ("Runs", command.as_str()),
        ClickEvent::SuggestCommand(text) => ("Writes", text.as_str()),
        ClickEvent::CopyToClipboard(text) => ("Copies", text.as_str()),
        ClickEvent::OpenFile(_) => return Some("Opens the file".to_owned()),
        _ => return None,
    };
    // A server decides how long it is.
    let mut short: String = what.chars().take(200).collect();
    if short.len() < what.len() {
        short.push('\u{2026}');
    }
    Some(format!("{does} {}", short.replace(['\n', '\u{a7}'], " ")))
}

/// Whether somebody else says `name` in `line`.
pub fn is_named(line: &str, name: &str) -> bool {
    if name.is_empty() || crate::chat::own::is_own(line, name) {
        return false;
    }
    // After who says it: "Steve joined the game" is nobody's word.
    let ends = [": ", "> ", "\u{bb} ", "-> me] "];
    let Some(start) = ends
        .iter()
        .filter_map(|e| Some(line.find(e)? + e.len()))
        .min()
    else {
        return false;
    };
    let word = |c: char| c.is_alphanumeric() || c == '_';
    line[start..]
        .split(|c| !word(c))
        .any(|w| w.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests;
