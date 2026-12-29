//! What Vision's Chat Tweaks (`vision_mods::chat_tweaks`) change of the chat: repeated messages
//! become one with a count, each has the time it came at, and more of them are kept, for the next
//! time too.
use super::{Chat, ChatSource, Message, vision};
use crate::{
    command::{Range, Suggestion},
    font::Font,
    hud::HudAtlas,
    text::Text,
};
use chrono::{DateTime, Local};
use std::{collections::VecDeque, sync::atomic::AtomicBool};

/// Commands may be as long as a command block's.
pub static LONG_COMMANDS: AtomicBool = AtomicBool::new(false);
/// A word that begins no command finds those it may have meant.
pub static FUZZY: AtomicBool = AtomicBool::new(false);
pub(super) const LONG: usize = 32_500;

/// `Message::added` of one from an earlier session: it is not new at any tick.
pub(super) const OLD: u64 = u64::MAX;

/// How repeated messages become one.
#[derive(Clone, Debug, PartialEq)]
pub struct Stack {
    /// The most seconds between two of them.
    pub within: i64,
    /// Only when nothing came between them.
    pub next: bool,
    /// What is before and after the count.
    pub around: (&'static str, &'static str),
    pub colour: u32,
}

/// The time on a message.
#[derive(Clone, Debug, PartialEq)]
pub struct Times {
    /// As `chrono` writes it.
    pub format: &'static str,
    pub around: (String, String),
    pub colour: u32,
    /// Only on the first message with that time.
    pub once: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tweaks {
    pub stack: Option<Stack>,
    /// Before each message.
    pub times: Option<Times>,
    /// How many messages are kept.
    pub most: Option<usize>,
    /// Messages without a letter are left out.
    pub no_blank: bool,
    /// New messages are kept for `Chat::take_kept`.
    pub keep: bool,
    /// New messages are told in `Chat::take_heard`.
    pub listen: bool,
}

/// A message as it is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// When it came, in seconds since 1970.
    pub at: i64,
    pub source: ChatSource,
    pub content: Text,
}

#[derive(Default)]
pub struct State {
    pub(super) set: Tweaks,
    /// The time the last message that has one shows.
    last: String,
    kept: Vec<Kept>,
    heard: Vec<String>,
}

pub(super) fn unix_now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn written(at: i64, format: &str) -> String {
    DateTime::from_timestamp(at, 0).map_or_else(String::new, |utc| {
        utc.with_timezone(&Local).format(format).to_string()
    })
}

/// Which of `messages`, the newest first, `next` repeats.
fn repeated(messages: &VecDeque<Message>, next: &Message, stack: &Stack) -> Option<usize> {
    if next.key.is_some() {
        return None;
    }
    let near = if stack.next { 1 } else { messages.len() };
    let recent = |m: &&Message| next.at - m.at <= stack.within;
    messages
        .iter()
        .take(near)
        .take_while(recent)
        .position(|m| m.key.is_none() && m.source == next.source && m.content == next.content)
}

impl Chat {
    /// The player's tweaks, or none while they are off.
    pub fn set_tweaks(&mut self, atlas: &HudAtlas, tweaks: Option<&Tweaks>) {
        self.set_tweaks_with(&atlas.font, tweaks);
    }
    pub(super) fn set_tweaks_with(&mut self, font: &Font, tweaks: Option<&Tweaks>) {
        if self.tweaks.as_ref().map(|t| &t.set) == tweaks {
            return;
        }
        let looks = |t: Option<&Tweaks>| t.map(|t| (t.times.clone(), t.stack.clone()));
        let looked = looks(self.tweaks.as_ref().map(|t| &t.set)) != looks(tweaks);
        self.tweaks = tweaks.map(|set| {
            let mut state = self.tweaks.take().unwrap_or_default();
            state.set = set.clone();
            state
        });
        let most = self.history_capacity();
        self.messages.truncate(most);
        self.lines.truncate(most);
        if looked {
            self.scroll = 0;
            self.new_since_scroll = false;
            self.rewrap(font);
        }
    }

    /// Whether emoji are pictures; the lines are laid out again when that changes.
    pub fn set_emoji(&mut self, atlas: &HudAtlas, on: bool) {
        if std::mem::replace(&mut self.emoji, on) != on {
            self.rewrap(&atlas.font);
        }
    }

    fn tweak(&self) -> Option<&Tweaks> {
        self.tweaks.as_ref().map(|t| &t.set)
    }

    pub(super) fn most_kept(&self) -> Option<usize> {
        self.tweak()?.most
    }

    pub(super) fn leaves_out(&self, content: &Text) -> bool {
        self.tweak().is_some_and(|t| t.no_blank) && content.strip_legacy().plain().trim().is_empty()
    }

    /// Takes note of a new message.
    pub(super) fn note(&mut self, message: &Message) {
        let Some(state) = &mut self.tweaks else {
            return;
        };
        if state.set.keep {
            state.kept.push(Kept {
                at: message.at,
                source: message.source,
                content: message.content.clone(),
            });
        }
        if state.set.listen && message.source != ChatSource::Client {
            state.heard.push(message.content.strip_legacy().plain());
        }
    }

    /// The messages that came since the last time, oldest first.
    pub fn take_kept(&mut self) -> Vec<Kept> {
        self.tweaks
            .as_mut()
            .map_or_else(Vec::new, |t| std::mem::take(&mut t.kept))
    }
    /// What was said since the last time.
    pub fn take_heard(&mut self) -> Vec<String> {
        self.tweaks
            .as_mut()
            .map_or_else(Vec::new, |t| std::mem::take(&mut t.heard))
    }

    /// Takes the message at `index` out of the chat, with its lines.
    fn take_out(&mut self, index: usize) -> Message {
        let above: usize = self.messages.iter().take(index).map(|m| m.wrapped).sum();
        let old = self.messages.remove(index).expect("it was just found");
        let from = above.min(self.lines.len());
        let to = (above + old.wrapped).min(self.lines.len());
        self.lines.drain(from..to);
        self.scroll -= to.min(self.scroll) - from.min(self.scroll);
        old
    }

    /// Takes the newest message that says `content` out of the chat, for one that comes in its
    /// place.
    pub fn take_back(&mut self, content: &Text) {
        if let Some(index) = self.messages.iter().position(|m| m.content == *content) {
            self.take_out(index);
        }
    }

    /// Joins `message` to one it repeats, which becomes the newest. False when there is none.
    pub(super) fn stack(&mut self, message: &mut Message) -> bool {
        let Some(stack) = self.tweak().and_then(|t| t.stack.as_ref()) else {
            return false;
        };
        let Some(index) = repeated(&self.messages, message, stack) else {
            return false;
        };
        message.repeats += self.take_out(index).repeats;
        message.mark = vision::Mark::next();
        self.mark(message);
        if let Some(state) = &mut self.tweaks {
            // It may take the time of its minute along.
            state.last.clear();
        }
        true
    }

    /// The time before a message that came `at`, when it has one.
    pub(super) fn stamp(&mut self, at: i64) -> Option<Text> {
        let state = self.tweaks.as_mut()?;
        let times = state.set.times.as_ref()?;
        let time = written(at, times.format);
        if times.once && time == state.last {
            return None;
        }
        let (open, close) = &times.around;
        let text = Text::literal(format!("{open}{time}{close} ")).with_color(times.colour);
        state.last = time;
        Some(text)
    }

    /// The lines are laid out again from the oldest.
    pub(super) fn stamp_anew(&mut self) {
        if let Some(state) = &mut self.tweaks {
            state.last.clear();
        }
    }

    pub(super) fn counted(&self, repeats: u32) -> Option<Text> {
        let stack = self.tweak()?.stack.as_ref()?;
        let (before, after) = stack.around;
        Some(Text::literal(format!(" {before}{repeats}{after}")).with_color(stack.colour))
    }

    /// Puts messages of an earlier session, oldest first, before what is there, with `divider`
    /// after them. A click on them no longer does anything on a server.
    pub fn restore(&mut self, atlas: &HudAtlas, old: Vec<Kept>, divider: Option<Text>) {
        self.restore_with(&atlas.font, old, divider);
    }
    pub(super) fn restore_with(&mut self, font: &Font, old: Vec<Kept>, divider: Option<Text>) {
        if old.is_empty() {
            return;
        }
        let message = |kept: Kept| Message {
            added: OLD,
            time: (0, 0),
            at: kept.at,
            repeats: 1,
            wrapped: 0,
            content: kept.content,
            tag: None,
            source: kept.source,
            signature: None,
            key: None,
            mark: vision::Mark::next(),
        };
        let stack = self.tweak().and_then(|t| t.stack.clone());
        let mut before = VecDeque::new();
        let last = old.last().map_or(0, |kept| kept.at);
        for mut next in old.into_iter().map(message) {
            if let Some(stack) = &stack
                && let Some(index) = repeated(&before, &next, stack)
                && let Some(same) = before.remove(index)
            {
                next.repeats += same.repeats;
            }
            before.push_front(next);
        }
        if let Some(content) = divider {
            let mut line = message(Kept {
                at: last,
                source: ChatSource::Client,
                content,
            });
            // Two visits within a minute are two.
            line.key = Some(("vision".into(), "divider".into()));
            before.push_front(line);
        }
        // Only the old ones: what this server said since stays as it is.
        let new = std::mem::replace(&mut self.messages, before);
        self.retire_server_clicks();
        let mut before = std::mem::replace(&mut self.messages, new);
        self.messages.append(&mut before);
        self.messages.truncate(self.history_capacity());
        self.scroll = 0;
        self.rewrap(font);
    }

    /// When the message under the mouse came, written as `format` says.
    pub fn time_at(&self, height: i32, x: f64, y: f64, format: &str) -> Option<String> {
        let (line, x) = self.line_at(height, x, y)?;
        (x >= 0.0).then(|| written(line.at, format))
    }
}

/// How far `word` is from being what was `typed`: `None` when it is something else.
pub fn distance(typed: &str, word: &str) -> Option<u32> {
    let typed: Vec<char> = typed.to_lowercase().chars().collect();
    let word = word.to_lowercase();
    let tail = word.rsplit_once(':').map(|(_, tail)| tail);
    let of = |word: &str| {
        let word: Vec<char> = word.chars().collect();
        within(&typed, &word).or_else(|| mistyped(&typed, &word))
    };
    [Some(word.as_str()), tail]
        .into_iter()
        .flatten()
        .filter_map(of)
        .min()
}

/// All of `typed` is in `word` in that order; better the closer together and to the beginning.
fn within(typed: &[char], word: &[char]) -> Option<u32> {
    let mut at = 0;
    let mut cost = 0;
    for (i, c) in typed.iter().enumerate() {
        let skipped = word[at..].iter().position(|w| w == c)?;
        // The first letter is seldom the wrong one.
        cost += if i == 0 { 3 * skipped } else { skipped };
        at += skipped + 1;
    }
    Some(cost as u32)
}

/// `typed` is the beginning of `word` but for a letter or two that are wrong, missing, too many or
/// the wrong way round.
fn mistyped(typed: &[char], word: &[char]) -> Option<u32> {
    let most = match typed.len() {
        0..3 => return None,
        3..6 => 1,
        _ => 2,
    };
    let mut rows = vec![vec![0u32; word.len() + 1]; typed.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i as u32;
    }
    rows[0] = (0..=word.len() as u32).collect();
    for i in 1..=typed.len() {
        for j in 1..=word.len() {
            let wrong = u32::from(typed[i - 1] != word[j - 1]);
            let mut best = (rows[i - 1][j - 1] + wrong).min(rows[i - 1][j] + 1);
            best = best.min(rows[i][j - 1] + 1);
            if i > 1 && j > 1 && typed[i - 1] == word[j - 2] && typed[i - 2] == word[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    let least = *rows[typed.len()].iter().min()?;
    // Behind every word that has all the letters.
    (least <= most).then_some(100 * least)
}

/// The best of `all` for what is typed in `range`, the best first.
pub(super) fn nearest(typed: &str, range: Range, all: Vec<Suggestion>) -> Vec<Suggestion> {
    let near = |s: Suggestion| Some((distance(typed, &s.text)?, s));
    let mut found: Vec<(u32, Suggestion)> = all.into_iter().filter_map(near).collect();
    found.sort_by(|(a, x), (b, y)| a.cmp(b).then_with(|| x.text.len().cmp(&y.text.len())));
    found.truncate(30);
    found
        .into_iter()
        .map(|(_, s)| Suggestion { range, ..s })
        .collect()
}

#[cfg(test)]
#[path = "tweaks_tests.rs"]
mod tests;
