//! Your real name in place of your nick, and made-up ones for everybody else. A port of
//! NickHider (Polyfrost, GPL-3.0).
use horizon_hooks::names::{self, Swaps};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};
use vision_config::{Category, Opt, choice, settings};

choice! {
    /// The skin to show for a player.
    pub enum Skin {
        Unchanged "unchanged" "Unchanged",
        Default "default" "Steve/Alex",
        Real "real" "My real skin",
    }
}

settings! {
    pub struct NickHider in NICK_HIDER = ("nick_hider", "Nick Hider",
        "Shows your real name instead of your nick, and hides the names of other players.",
        Category::Server, "enabled", icon = "eye-off") {
        enabled: bool = false => Opt::switch("Enabled").about("Only you see the changed names and skins."),
        everywhere: bool = false => Opt::switch("On every server").about("Off, it only works on Hypixel.").needs("enabled"),
        seed: String = String::new() => Opt::text("Name seed")
            .about("Fake names are made from this. Friends with the same seed see the same fake names.").needs("enabled"),
        nick: bool = true => Opt::switch("Hide my nick")
            .about("Shows your real name wherever your nick appears.").at("General", "Names").needs("enabled"),
        others: bool = false => Opt::switch("Hide other players")
            .about("Shows fake names in place of other players' names. Asks Mojang for the names behind some Hypixel messages.")
            .at("General", "Names").needs("enabled"),
        prefix: String = "Player-".into() => Opt::text("Fake name prefix")
            .about("Goes before every fake name.").at("General", "Names").needs("enabled").needs("others"),
        suffix: String = String::new() => Opt::text("Fake name suffix")
            .about("Goes after every fake name.").at("General", "Names").needs("enabled").needs("others"),
        my_skin: Skin = Skin::Unchanged => Opt::dropdown("My skin", Skin::CHOICES)
            .about("With a nick, Hypixel gives you a random skin. Your real skin is the one of your account, with its cape.")
            .at("General", "Skins").needs("enabled"),
        other_skins: Skin = Skin::Unchanged => Opt::dropdown("Other players' skins", Skin::CHOICES)
            .at("General", "Skins").needs("enabled"),
        forget: () = () => Opt::button("Forget names", "Forget").about("Forgets every nick and fake name found so far.")
            .needs("enabled"),
    }
}

const WORDS: &str = include_str!("../assets/nickhider_words.txt");
/// What the book with a new nick says before it.
const NEW_NICK: &str = "We've generated a random username for you:";

/// What was found out: names in lower case, and what to show for them.
struct Known {
    shown: HashMap<String, String>,
    /// The settings it was found out with.
    of: u64,
    changed: bool,
    /// What gives a shown name back.
    back: Swaps,
}

static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

fn known() -> MutexGuard<'static, Option<Known>> {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner())
}

impl Known {
    fn learn(&mut self, name: &str, shown: &str) {
        let key = name.to_lowercase();
        if key.is_empty() || key.contains(' ') || self.shown.contains_key(&key) {
            return;
        }
        // One or two letters are in too many words.
        let shown = if key.chars().count() > 2 { shown } else { &key };
        self.shown.insert(key.clone(), shown.into());
        self.changed = true;
    }

    fn publish(&mut self) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        let masked = self
            .shown
            .iter()
            .filter(|(real, shown)| !real.eq_ignore_ascii_case(shown));
        let mut masked: Vec<_> = masked.map(|(a, b)| (a.clone(), b.clone())).collect();
        masked.sort_by_key(|(real, _)| (std::cmp::Reverse(real.len()), real.clone()));
        self.back = Swaps::new(
            masked
                .iter()
                .map(|(real, shown)| (shown.clone(), real.clone())),
        );
        names::show(Swaps::new(masked));
    }
}

/// A player the server says is there.
pub struct Listed<'a> {
    pub name: &'a str,
    pub own: bool,
}

/// Looks at who is there and at the open book. `account` is the player's real name; `hypixel`,
/// whether this is its server.
pub fn look<'a>(
    hypixel: bool,
    account: &str,
    players: impl Iterator<Item = Listed<'a>>,
    book: Option<&str>,
) {
    let set = NICK_HIDER.get();
    let mut known = known();
    if !set.enabled {
        if known.take().is_some() {
            names::show(Swaps::NONE);
        }
        return;
    }
    if set.seed.is_empty() {
        let seed = random_seed();
        NICK_HIDER.change(|s| s.seed = seed);
        return;
    }
    let version = NICK_HIDER.version();
    if known.as_ref().is_none_or(|k| k.of != version) {
        *known = Some(Known {
            shown: HashMap::new(),
            of: version,
            changed: true,
            back: Swaps::NONE,
        });
    }
    let Some(known) = known.as_mut() else { return };
    if hypixel || set.everywhere {
        if let Some(nick) = book.and_then(new_nick).filter(|_| set.nick) {
            known.learn(&nick, account);
        }
        for player in players {
            if player.own {
                let nicked = !account.is_empty() && !player.name.eq_ignore_ascii_case(account);
                if set.nick && nicked {
                    known.learn(player.name, account);
                }
            } else if set.others && !known.shown.contains_key(&player.name.to_lowercase()) {
                known.learn(player.name, &set.fake(player.name));
            }
        }
    }
    known.publish();
}

/// Whether messages may name players by their account's number, which
/// [`NickHider::message_player`] finds.
pub fn reads_messages(hypixel: bool) -> bool {
    let set = NICK_HIDER.get();
    set.enabled && set.others && (hypixel || set.everywhere)
}

/// The player `command` is about, as Hypixel's messages have one: a command and an account.
pub fn message_player(command: &str) -> Option<u128> {
    let mut words = command.split(' ');
    let (_, id) = (words.next()?, words.next()?);
    let dashes = id.bytes().enumerate().filter(|(_, b)| *b == b'-');
    let right = id.len() == 36 && dashes.map(|(i, _)| i).eq([8, 13, 18, 23]);
    if !right || words.next().is_some() {
        return None;
    }
    u128::from_str_radix(&id.replace('-', ""), 16).ok()
}

/// The name of an account, from Mojang.
pub fn account_name(id: u128) -> Option<String> {
    let at = format!("https://sessionserver.mojang.com/session/minecraft/profile/{id:032x}");
    Some(vision_net::json(&at)?["name"].as_str()?.to_owned())
}

/// Another player's name was found out.
pub fn found(name: &str) {
    let set = NICK_HIDER.get();
    if let Some(known) = known().as_mut().filter(|_| set.others) {
        known.learn(name, &set.fake(name));
        known.publish();
    }
}

/// What the player wrote, with the names behind the ones shown.
pub fn sent(text: &str) -> Cow<'_, str> {
    if !names::any() {
        return Cow::Borrowed(text);
    }
    let back = known().as_ref().map(|k| k.back.clone());
    Cow::Owned(back.map_or_else(|| text.into(), |b| b.swap(text).into_owned()))
}

/// Names to complete `so_far` with, as they are shown.
pub fn completed(names: Vec<String>, so_far: &str) -> Vec<String> {
    if !names::any() {
        return names;
    }
    let mut seen = HashSet::new();
    let mut names: Vec<String> = names
        .into_iter()
        .map(|n| names::shown(&n).into_owned())
        .filter(|n| seen.insert(n.clone()))
        .collect();
    let last = so_far.rsplit(' ').next().unwrap_or_default().to_lowercase();
    if let Some(known) = known().as_ref() {
        let mut more: Vec<_> = known
            .shown
            .values()
            .filter(|n| n.to_lowercase().starts_with(&last) && !seen.contains(*n))
            .cloned()
            .collect();
        more.sort();
        more.dedup();
        names.extend(more);
    }
    names
}

/// The skin to show for a player.
pub fn skin(own: bool) -> Skin {
    let set = NICK_HIDER.get();
    match own {
        _ if !set.enabled => Skin::Unchanged,
        true => set.my_skin,
        false => set.other_skins,
    }
}

pub(crate) fn press(key: &str) -> bool {
    if key != "forget" {
        return false;
    }
    if known().take().is_some() {
        names::show(Swaps::NONE);
    }
    true
}

/// The nick a book tells of.
fn new_nick(book: &str) -> Option<String> {
    let mut plain = String::with_capacity(book.len());
    let mut chars = book.chars();
    while let Some(c) = chars.next() {
        match c {
            '§' => _ = chars.next(),
            '\n' => plain.push(' '),
            c => plain.push(c),
        }
    }
    let after = plain.split_once(NEW_NICK)?.1;
    // The words wrap, so there may be more than one space.
    after.split_whitespace().next().map(str::to_owned)
}

impl NickHider {
    /// The fake name of `name`: with the same seed, the one the original mod gives.
    fn fake(&self, name: &str) -> String {
        let words: Vec<&str> = WORDS.lines().collect();
        let mut random = Split::of(&format!("{}{name}", self.seed));
        let mut word = || words[random.below(words.len() as i32) as usize];
        let (first, second) = (word(), word());
        // A prefix of one's own could be taken for a real name.
        let mark = if self.prefix.eq_ignore_ascii_case("Player-") {
            ""
        } else {
            "*"
        };
        format!("{}{first}{second}{}{mark}", self.prefix, self.suffix)
    }
}

/// Java's `SplittableRandom`, seeded with a text's `hashCode`.
struct Split(u64);

impl Split {
    fn of(text: &str) -> Self {
        let hash = text
            .encode_utf16()
            .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)));
        Self(i64::from(hash) as u64)
    }
    fn next(&mut self) -> i32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 33)).wrapping_mul(0x62A9_D9ED_7997_05F5);
        ((z ^ (z >> 28)).wrapping_mul(0xCB24_D0A5_C88C_35B3) >> 32) as i32
    }
    /// `nextInt(bound)`, for a positive bound.
    fn below(&mut self, bound: i32) -> i32 {
        let r = self.next();
        let most = bound - 1;
        if bound & most == 0 {
            return r & most;
        }
        let mut u = (r as u32 >> 1) as i32;
        loop {
            let r = u % bound;
            if u.wrapping_add(most).wrapping_sub(r) >= 0 {
                return r;
            }
            u = (self.next() as u32 >> 1) as i32;
        }
    }
}

fn random_seed() -> String {
    const LETTERS: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let mut random = Split(now.map_or(0, |n| n.as_nanos() as u64));
    (0..6)
        .map(|_| char::from(LETTERS[random.below(62) as usize]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_s_random_is_kept_to() {
        // new SplittableRandom(0): the constants' own first number.
        let mut random = Split(0);
        assert_eq!(random.next(), {
            let z = 0x9E37_79B9_7F4A_7C15u64;
            let z = (z ^ (z >> 33)).wrapping_mul(0x62A9_D9ED_7997_05F5);
            ((z ^ (z >> 28)).wrapping_mul(0xCB24_D0A5_C88C_35B3) >> 32) as i32
        });
        assert_eq!(Split::of("Ab").0, 65 * 31 + 98);
        for bound in [1, 7, 64, 7772] {
            assert!((0..200).all(|_| (0..bound).contains(&random.below(bound))));
        }
    }

    #[test]
    fn a_name_has_one_fake_name() {
        let mut set = NickHider {
            seed: "abc123".into(),
            ..Default::default()
        };
        let fake = set.fake("Notch");
        assert!(fake.starts_with("Player-") && !fake.ends_with('*'));
        assert_eq!(fake, set.fake("Notch"));
        assert_ne!(fake, set.fake("jeb_"));
        set.prefix = "Bob".into();
        assert!(set.fake("Notch").ends_with('*'));
    }

    #[test]
    fn a_book_and_a_message_name_players() {
        let book = "§0We've generated a random username for you: \n§lFluffyCat\n\nUSE NAME";
        assert_eq!(new_nick(book).as_deref(), Some("FluffyCat"));
        assert_eq!(new_nick("You are now nicked"), None);
        let id = "/viewprofile 069a79f4-44e9-4726-a5be-fca90e38aaf5";
        assert_eq!(
            message_player(id),
            Some(0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5)
        );
        assert_eq!(message_player("/visit Notch"), None);
    }

    #[test]
    fn names_are_shown_and_written_back() {
        let mut known = Known {
            shown: HashMap::new(),
            of: 0,
            changed: false,
            back: Swaps::NONE,
        };
        known.learn("FluffyCat", "Me");
        known.learn("FluffyCat", "Another");
        known.learn("ab", "Nobody");
        assert_eq!(known.shown["fluffycat"], "Me");
        assert_eq!(known.shown["ab"], "ab");
        known.publish();
        assert_eq!(names::shown("hi fluffycat ab"), "hi Me ab");
        assert_eq!(known.back.swap("/msg me hello"), "/msg fluffycat hello");
        names::show(Swaps::NONE);
    }
}
