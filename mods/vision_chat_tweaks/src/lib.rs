//! A calmer chat: repeats become one line, empty lines go, your name stands out, and the chat
//! remembers more. A port of Chatting's options (Polyfrost, GPL-3.0).
use mod_api::{
    ChatHistoryCapacityEvent, ClientChatReceivedEvent, ClientHost, Flow, Hooks, Registrar,
    RegistrationContext, RenderFramePreEvent, SettingChangedEvent, SoundPlay,
    text::{Text, TextContent},
};
use std::sync::Mutex;
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct ChatTweaks in CHAT = ("vision_chat_tweaks", "Chat Tweaks", "", Category::Utility) {
        stack: bool = true => Opt::switch("Repeated messages become one").about("With how many there were."),
        within: f32 = 60.0 => Opt::slider("Within", 1.0, 120.0).step(1.0).about("In seconds.").only_with("stack"),
        blank: bool = true => Opt::switch("Hide empty messages"),
        ping: bool = false => Opt::switch("Sound for your name").about("When somebody else says it."),
        joins: bool = false => Opt::switch("Hide who joins and leaves"),
        hide: String = String::new() => Opt::text("Hide messages with")
            .about("Words or parts of messages, with commas between them."),
        size: f32 = 1000.0 => Opt::slider("Messages in the chat", 100.0, 16384.0).step(4.0)
            .about("Minecraft keeps 100. Takes effect the next time you start the game."),
    }
}
static PAGE: Page = Page::new(&CHAT);

/// A line that is in the chat, and how often it came.
struct Line {
    text: String,
    times: u32,
    last: clock::Instant,
    tag: String,
}

#[derive(Default)]
struct Stack {
    lines: Vec<Line>,
    made: u64,
}

impl Stack {
    /// Takes in a line: how often it came by now, the tag it goes under, and whether one of it is
    /// in the chat.
    fn take(&mut self, text: &str, within: f32) -> (u32, String) {
        self.lines.retain(|line| line.last.elapsed().as_secs_f32() <= within);
        if let Some(line) = self.lines.iter_mut().find(|line| line.text == text) {
            line.times += 1;
            line.last = clock::Instant::now();
            return (line.times, line.tag.clone());
        }
        self.made += 1;
        let tag = format!("vision_chat_tweaks:{}", self.made);
        let last = clock::Instant::now();
        self.lines.push(Line { text: text.to_owned(), times: 1, last, tag: tag.clone() });
        (1, tag)
    }
}

/// Whether `text` has `name` as a word of its own.
fn says(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let (text, name) = (text.to_lowercase(), name.to_lowercase());
    !name.is_empty()
        && text.match_indices(&name).any(|(at, _)| {
            !text[..at].ends_with(word) && !text[at + name.len()..].starts_with(word)
        })
}

fn hides(text: &str, list: &str) -> bool {
    let text = text.to_lowercase();
    let mut parts = list.split(',').map(str::trim).filter(|part| !part.is_empty());
    parts.any(|part| text.contains(&part.to_lowercase()))
}

#[derive(Default)]
pub struct Mod {
    stack: Mutex<Stack>,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
    }

    fn chat_history_capacity(&self, host: &dyn ClientHost, _: &mut ChatHistoryCapacityEvent) -> Option<u32> {
        // Asked before the first frame.
        PAGE.changed();
        PAGE.sync(host);
        Some(CHAT.get().size as u32)
    }

    fn client_chat_received(&self, host: &mut dyn ClientHost, event: &mut ClientChatReceivedEvent<'_>) -> Flow {
        let set = CHAT.get();
        if event.overlay {
            return Flow::Continue;
        }
        let text = event.message.plain();
        let joined = matches!(&event.message.content, TextContent::Translatable { key, .. }
            if key.starts_with("multiplayer.player."));
        if set.blank && text.trim().is_empty()
            || set.joins && event.system && joined
            || hides(&text, &set.hide)
        {
            return Flow::Cancel;
        }
        let me = host.local_player().map(|me| me.uuid());
        if set.ping && !event.system && me != Some(event.sender) {
            let name = host.client_session().client_tab_list().and_then(|list| {
                list.entries.into_iter().find(|entry| Some(entry.uuid) == me).map(|entry| entry.name)
            });
            if name.is_some_and(|name| says(&text, &name)) {
                let sound = SoundPlay::ui("minecraft:block.note_block.pling");
                let _ = host.play_local_sound(&sound, 0);
            }
        }
        // A signed message may be taken back by the server, so it stays Minecraft's own line.
        if !set.stack || event.player_message.is_some() {
            return Flow::Continue;
        }
        let mut stack = self.stack.lock().unwrap_or_else(|e| e.into_inner());
        let (times, tag) = stack.take(&text, set.within);
        let mut line = event.message.clone();
        if times > 1 {
            host.chat_remove_tagged(&tag);
            let mut count = Text::literal(format!(" ({times})"));
            count.style.color = Some("gray".into());
            line = line.append(count);
        }
        match host.chat_line_tagged(&tag, line) {
            Ok(()) => Flow::Cancel,
            Err(_) => Flow::Continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_line_counts_under_one_tag() {
        let mut stack = Stack::default();
        let first = stack.take("hi", 60.0);
        assert_eq!(first.0, 1);
        assert_eq!(stack.take("other", 60.0).0, 1);
        assert_eq!(stack.take("hi", 60.0), (2, first.1));
    }

    #[test]
    fn a_name_is_a_word_and_hidden_words_are_parts() {
        assert!(says("<Bob> hey steve!", "Steve"));
        assert!(!says("steves_house", "Steve"));
        assert!(hides("Buy VIP now", "sale, vip"));
        assert!(!hides("hello", " , "));
    }
}
