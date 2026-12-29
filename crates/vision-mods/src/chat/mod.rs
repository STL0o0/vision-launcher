//! The chat's look, its heads, tabs, buttons, shortcuts and a key to look back in it while you
//! play. A port of Chatting (Polyfrost, GPL-3.0).
pub mod own;
pub mod shortcuts;
pub mod tabs;

use crate::keys;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use vision_config::{Category, Colour, Keybind, Opt, choice, keybind::Press, settings};

choice! {
    /// What the peek key does.
    pub enum Peek { Held "held" "Held", Toggle "toggle" "Toggle" }
}
choice! {
    /// The shadow of a head.
    pub enum HeadShadow { Off "off" "Off", Detailed "detailed" "Detailed", Simple "simple" "Simple" }
}
choice! {
    /// Where a picture of the chat goes.
    pub enum Keep { File "file" "Save to a file", Clipboard "clipboard" "Copy", Both "both" "Both" }
}

const BLACK: Colour = Colour::new(0xFF00_0000);

settings! {
    pub struct BetterChat in BETTER_CHAT = ("better_chat", "Better Chat",
        "Heads next to messages, tabs, search, copying, smooth messages, rounded corners and a key to look back while you play.",
        Category::Chat, "enabled", icon = "chat") {
        enabled: bool = false => Opt::switch("Enabled").about("Move and size the chat in the HUD editor."),

        shadow: bool = true => Opt::switch("Text shadow").at("Look", "Text").needs("enabled"),
        links: bool = false => Opt::switch("Underlined links").about("Links are blue and underlined.")
            .at("Look", "Text").needs("enabled"),
        back: Colour = BLACK => Opt::colour("Background")
            .about("The game's own text background opacity goes on top.").at("Look", "Background").needs("enabled"),
        apart: bool = false => Opt::switch("Another one while closed").at("Look", "Background").needs("enabled"),
        closed_back: Colour = BLACK => Opt::colour("Background while closed")
            .at("Look", "Background").needs("enabled").needs("apart"),
        hover: bool = true => Opt::switch("Highlight the message you point at")
            .about("Its buttons show too.").at("Look", "Background").needs("enabled"),
        hover_back: Colour = Colour::new(0x8050_5050) => Opt::colour("Highlight colour")
            .at("Look", "Background").needs("enabled").needs("hover"),
        rounded: bool = false => Opt::switch("Rounded corners").at("Look", "Background").needs("enabled"),
        radius: f32 = 6.0 => Opt::slider("Corner radius", 1.0, 16.0).step(1.0).unit(" px")
            .at("Look", "Background").needs("enabled").needs("rounded"),
        fade: bool = true => Opt::switch("Messages go away").at("Look", "Fading").needs("enabled"),
        fade_time: f32 = 10.0 => Opt::slider("After", 0.0, 20.0).step(0.5).unit(" s")
            .about("With 0 you only see messages in the open chat.").at("Look", "Fading").needs("enabled").needs("fade"),
        own_width: bool = false => Opt::switch("Exact width").at("Look", "Size").needs("enabled"),
        width: f32 = 320.0 => Opt::number("Width", 40.0, 2160.0).step(1.0).unit(" px")
            .at("Look", "Size").needs("enabled").needs("own_width"),
        own_height: bool = false => Opt::switch("Exact height").at("Look", "Size").needs("enabled"),
        open_height: f32 = 180.0 => Opt::number("Height while open", 20.0, 2160.0).step(1.0).unit(" px")
            .at("Look", "Size").needs("enabled").needs("own_height"),
        closed_height: f32 = 90.0 => Opt::number("Height while closed", 20.0, 2160.0).step(1.0).unit(" px")
            .at("Look", "Size").needs("enabled").needs("own_height"),
        box_back: Colour = BLACK => Opt::colour("Background")
            .about("At its most solid it is as the game has it.").at("Look", "Text box").needs("enabled"),
        box_rounded: bool = false => Opt::switch("Rounded corners").at("Look", "Text box").needs("enabled"),
        box_radius: f32 = 4.0 => Opt::slider("Corner radius", 1.0, 6.0).step(1.0).unit(" px")
            .at("Look", "Text box").needs("enabled").needs("box_rounded"),

        heads: bool = true => Opt::switch("Heads").about("The head of who wrote it, next to each message.")
            .at("Messages", "Heads").needs("enabled"),
        deep: bool = true => Opt::switch("3D heads").about("The hat stands out from the head.")
            .at("Messages", "Heads").needs("enabled").needs("heads"),
        head_shadow: HeadShadow = HeadShadow::Off => Opt::dropdown("Shadow", HeadShadow::CHOICES)
            .about("Detailed is a dark copy of the head, Simple is one colour.")
            .at("Messages", "Heads").needs("enabled").needs("heads"),
        centre: bool = false => Opt::switch("In the middle of the line").at("Messages", "Heads").needs("enabled").needs("heads"),
        line_up: bool = false => Opt::switch("Line up all messages").about("Leaves room for a head on every message.")
            .at("Messages", "Heads").needs("enabled").needs("heads"),
        once: bool = true => Opt::switch("Only on the first of several").about("When one player writes more than once in a row.")
            .at("Messages", "Heads").needs("enabled").needs("heads"),
        mine: bool = false => Opt::switch("Highlight your own messages").at("Messages", "Your messages").needs("enabled"),
        mine_fill: bool = true => Opt::switch("Background").at("Messages", "Your messages").needs("enabled").needs("mine"),
        mine_back: Colour = Colour::new(0xFF28_5A8C) => Opt::colour("Background colour")
            .at("Messages", "Your messages").needs("enabled").needs("mine").needs("mine_fill"),
        mine_ink: bool = false => Opt::switch("Text colour").about("In place of the message's own colours.")
            .at("Messages", "Your messages").needs("enabled").needs("mine"),
        mine_colour: Colour = Colour::new(0xFFFF_AA00) => Opt::solid("Colour")
            .at("Messages", "Your messages").needs("enabled").needs("mine").needs("mine_ink"),
        mine_bold: bool = false => Opt::switch("Bold").at("Messages", "Your messages").needs("enabled").needs("mine"),
        smooth: bool = true => Opt::switch("Smooth messages").about("A new message glides in.")
            .at("Messages", "Motion").needs("enabled"),
        smooth_time: f32 = 500.0 => Opt::slider("For", 0.0, 1000.0).step(50.0).unit(" ms")
            .at("Messages", "Motion").needs("enabled").needs("smooth"),
        scrolling: bool = true => Opt::switch("Smooth scrolling").at("Messages", "Motion").needs("enabled"),
        scrolling_time: f32 = 150.0 => Opt::slider("For", 0.0, 1000.0).step(50.0).unit(" ms")
            .at("Messages", "Motion").needs("enabled").needs("scrolling"),
        no_bar: bool = true => Opt::switch("Hide the scroll bar").at("Messages", "Motion").needs("enabled"),

        copy: bool = true => Opt::switch("Copy").about("Click copies the message, Ctrl one line, Shift a picture of it. Alt keeps the colour codes.")
            .at("Buttons", "On a message").needs("enabled").needs("hover"),
        delete: bool = true => Opt::switch("Delete").about("Takes the message out of your chat.")
            .at("Buttons", "On a message").needs("enabled").needs("hover"),
        extend: bool = true => Opt::switch("Background under the buttons").at("Buttons", "On a message").needs("enabled").needs("hover"),
        right_copy: bool = false => Opt::switch("Right click copies a message").at("Buttons", "On a message").needs("enabled"),
        right_ctrl: bool = true => Opt::switch("Only with Ctrl").at("Buttons", "On a message").needs("enabled").needs("right_copy"),
        picture: bool = true => Opt::switch("Picture of the chat").at("Buttons", "In the corner").needs("enabled"),
        clear: bool = true => Opt::switch("Clear the chat").at("Buttons", "In the corner").needs("enabled"),
        search: bool = true => Opt::switch("Search").at("Buttons", "In the corner").needs("enabled"),
        icon: Colour = Colour::WHITE => Opt::colour("Icon").at("Buttons", "Colours").needs("enabled"),
        icon_hover: Colour = Colour::new(0xFFFF_FFA0) => Opt::colour("Icon under the mouse").at("Buttons", "Colours").needs("enabled"),
        button: Colour = Colour::new(0x8000_0000) => Opt::colour("Button").at("Buttons", "Colours").needs("enabled"),
        button_hover: Colour = Colour::new(0x80FF_FFFF) => Opt::colour("Button under the mouse").at("Buttons", "Colours").needs("enabled"),
        button_shadow: bool = true => Opt::switch("Shadow under the tabs' names").at("Buttons", "Colours").needs("enabled"),
        keep: Keep = Keep::Both => Opt::dropdown("A picture is", Keep::CHOICES).at("Buttons", "Pictures").needs("enabled"),
        edge: bool = true => Opt::switch("Black edge").about("Round the letters of a picture without shadow or background.")
            .at("Buttons", "Pictures").needs("enabled"),
        picture_shadow: bool = false => Opt::switch("Always with text shadow").at("Buttons", "Pictures").needs("enabled"),
        picture_back: bool = false => Opt::switch("With background").at("Buttons", "Pictures").needs("enabled"),

        peek: bool = true => Opt::switch("Peek").about("A key shows the whole chat while you play.").at("Keys", "Peek").needs("enabled"),
        peek_key: Keybind = Keybind::none() => Opt::keys("Peek key").at("Keys", "Peek").needs("enabled").needs("peek"),
        peek_mode: Peek = Peek::Held => Opt::radio("It works", Peek::CHOICES).at("Keys", "Peek").needs("enabled").needs("peek"),
        peek_scroll: bool = true => Opt::switch("The wheel scrolls the chat").at("Keys", "Peek").needs("enabled").needs("peek"),
        tabs: bool = true => Opt::switch("Tabs").about("Shows only one kind of message: all, party, guild or private. Shift-click adds a tab.")
            .at("Keys", "Tabs").needs("enabled"),
        tabs_hypixel: bool = true => Opt::switch("Only on Hypixel").at("Keys", "Tabs").needs("enabled").needs("tabs"),
        tabs_file: () = () => Opt::button("Your own tabs", "Open the file")
            .about("What each tab shows is in this file. Changes count the next time you open the chat.")
            .at("Keys", "Tabs").needs("enabled").needs("tabs"),
        shortcuts: bool = false => Opt::switch("Shortcuts").about("Short commands of your own.").at("Keys", "Shortcuts").needs("enabled"),
        shortcuts_hypixel: bool = true => Opt::switch("Only on Hypixel").at("Keys", "Shortcuts").needs("enabled").needs("shortcuts"),
        shortcut_list: Vec<(String, String)> = Vec::new() => Opt::pairs("Your shortcuts", ["/m", "/msg"])
            .about("What you type, and the command it stands for.").at("Keys", "Shortcuts").needs("enabled").needs("shortcuts"),
    }
}

/// Whether the tabs' file is to be opened for the player.
static WANTS_FILE: AtomicBool = AtomicBool::new(false);
/// Peeking by a press of the key.
static PEEKING: AtomicBool = AtomicBool::new(false);
/// 0 not on a server of Hypixel's, 1 on one.
static HYPIXEL: AtomicU8 = AtomicU8::new(0);

/// Told by the game each frame.
pub fn at_hypixel(yes: bool) {
    HYPIXEL.store(yes.into(), Relaxed);
}

fn here(only: bool) -> bool {
    !only || HYPIXEL.load(Relaxed) == 1
}

/// Whether the tabs are there.
pub fn has_tabs() -> bool {
    let set = BETTER_CHAT.get();
    set.enabled && set.tabs && here(set.tabs_hypixel)
}

fn has_shortcuts(set: &BetterChat) -> bool {
    set.enabled && set.shortcuts && here(set.shortcuts_hypixel)
}

/// Whether the whole chat shows over the game.
pub fn peeking() -> bool {
    let set = BETTER_CHAT.get();
    if !set.enabled || !set.peek {
        PEEKING.store(false, Relaxed);
        return false;
    }
    match set.peek_mode {
        Peek::Held => {
            PEEKING.store(false, Relaxed);
            set.peek_key.is_bound() && keys::down(&set.peek_key)
        }
        Peek::Toggle => PEEKING.load(Relaxed),
    }
}

pub(crate) fn pressed(press: &Press<'_>) {
    let set = BETTER_CHAT.get();
    if set.enabled && set.peek && set.peek_mode == Peek::Toggle && press.completes(&set.peek_key) {
        PEEKING.fetch_xor(true, Relaxed);
    }
}

pub(crate) fn press(key: &str) -> bool {
    let known = key == "tabs_file";
    if known {
        WANTS_FILE.store(true, Relaxed);
    }
    known
}

/// Whether the player asked for the tabs' file, once.
pub fn wants_file() -> bool {
    WANTS_FILE.swap(false, Relaxed)
}

/// What is sent for `message`: a shortcut written out, and the first tab's command before it.
pub fn sent(message: &str) -> String {
    let set = BETTER_CHAT.get();
    let message = if has_shortcuts(&set) {
        shortcuts::expand(message, &set.shortcut_list)
    } else {
        message.to_owned()
    };
    if !has_tabs() || message.starts_with('/') {
        return message;
    }
    tabs::prefix() + &message
}

#[cfg(test)]
mod tests {
    use super::*;
    use vision_config::{Module, Value};

    #[test]
    fn a_shortcut_and_a_tab_change_what_is_sent() {
        BETTER_CHAT.change(|c| {
            c.enabled = true;
            c.shortcuts = true;
            c.shortcuts_hypixel = false;
            c.shortcut_list = vec![("m".into(), "msg".into())];
        });
        assert_eq!(sent("/m Steve hi"), "/msg Steve hi");
        assert_eq!(sent("hello"), "hello", "no tabs away from Hypixel");
        let list = BETTER_CHAT.value("shortcut_list").unwrap();
        let pair = Value::List(vec![Value::Text("m".into()), Value::Text("msg".into())]);
        assert_eq!(list, Value::List(vec![pair]));
        BETTER_CHAT.reset_all();
        assert_eq!(sent("/m Steve hi"), "/m Steve hi");
    }
}
