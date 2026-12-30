//! Invites to a friend's world that the player copied: the address that a Java Edition mod like
//! e4mc gives a world, or a code of Play with Friends. The main menu offers to join it.
//!
//! The clipboard is read when the player comes back to the game's window or to its main menu,
//! never otherwise; what isn't an invite is forgotten at once, and nothing leaves the computer.
use crate::Vision;
use vision_hub::{PREFS, menus::Which, prefs::Main};

/// What the services that lend a world an address end theirs with.
const LENT: &[&str] = &[".e4mc.link", ".joinmc.link", ".ply.gg"];
/// The address form of a friend's code.
const FRIEND: &str = "friend:";
/// A copied text longer than this is no invite.
const LONGEST: usize = 2000;

#[derive(Default)]
pub(crate) struct Invites {
    /// Look at the clipboard on the next frame of the main menu.
    pub look: bool,
    /// The one that was looked at last, joined, turned down or still open.
    last: Option<String>,
    pub open: Option<String>,
}

/// The address of a friend's world in `text`. `is_code` knows the codes of Play with Friends.
fn find(text: &str, is_code: impl Fn(&str) -> bool) -> Option<String> {
    if text.len() > LONGEST {
        return None;
    }
    let words = text.split(|c: char| c.is_whitespace() || "<>\"'`()[]*|,".contains(c));
    words
        .map(|word| word.trim_end_matches(['.', '!', '?', ';', ':', '/']))
        .find_map(|word| {
            let code = word.strip_prefix(FRIEND).unwrap_or(word);
            if is_code(code) {
                return Some(format!("{FRIEND}{code}"));
            }
            let address = word.to_ascii_lowercase();
            let (host, port) = address.split_once(':').unwrap_or((&address, "25565"));
            let named = |c: char| c.is_ascii_alphanumeric() || c == '-';
            let good = LENT.iter().any(|end| host.ends_with(end))
                && host.split('.').all(|part| !part.is_empty() && part.chars().all(named))
                && port.parse::<u16>().is_ok_and(|port| port > 0);
            good.then_some(address)
        })
}

/// What may be shown of an invite: a code opens the world to whoever reads it.
pub(crate) fn shown(address: &str) -> &str {
    if address.starts_with(FRIEND) { "Play with Friends" } else { address }
}

impl Vision {
    /// The player may have copied an invite since they were here last.
    pub(crate) fn look_for_invite(&mut self) {
        self.invites.look = false;
        if !PREFS.get().invites {
            self.invites.open = None;
            return;
        }
        let Some(found) = find(&self.clipboard.text(), self.is_code) else {
            return;
        };
        if self.invites.last.as_ref() == Some(&found) {
            return;
        }
        self.invites.last = Some(found.clone());
        self.invites.open = Some(found.clone());
        if self.menus.shown() == Some(Which::Lobby) {
            return;
        }
        let name = shown(&found);
        let how = if PREFS.get().main != Main::Lobby {
            "To join, paste it into Direct Connection in Multiplayer."
        } else {
            "You can join it from the main menu."
        };
        self.tell("A friend's world", &format!("{name}. {how}"));
    }

    /// The friend's world that is offered: its address, and the name it goes by.
    pub fn invite(&self) -> Option<(String, &'static str)> {
        let address = self.invites.open.clone()?;
        Some((address, "A friend's world"))
    }

    /// The invite was taken or turned down.
    pub fn invite_done(&mut self) {
        self.invites.open = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invites_are_found_among_other_words() {
        let of = |text: &str| find(text, |code| code == "ABCDE-12345");
        let some = |address: &str| Some(address.to_owned());
        assert_eq!(of("brave-fox.eu.e4mc.link"), some("brave-fox.eu.e4mc.link"));
        assert_eq!(
            of("join me: `Brave-Fox.e4mc.link`!"),
            some("brave-fox.e4mc.link")
        );
        assert_eq!(of("a.b.ply.gg:41234."), some("a.b.ply.gg:41234"));
        assert_eq!(of("my code is ABCDE-12345"), some("friend:ABCDE-12345"));
        assert_eq!(of("friend:ABCDE-12345"), some("friend:ABCDE-12345"));
        for none in [
            "",
            "hunter2",
            "e4mc.link",
            ".e4mc.link",
            "https://e4mc.link/",
            "a..e4mc.link",
            "a.e4mc.link:0",
            "a.e4mc.link:99999",
            "a.e4mc.link.evil.example",
            "play.example.net",
            "friend:nonsense",
        ] {
            assert_eq!(of(none), None, "{none}");
        }
        assert_eq!(of(&format!("{} a.e4mc.link", "x".repeat(3000))), None);
        assert_eq!(shown("friend:ABCDE-12345"), "Play with Friends");
    }
}
