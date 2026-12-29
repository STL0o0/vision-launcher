//! The chat's tabs: each shows the messages its rules fit. They are kept in `chattabs.json`, in
//! the form Chatting has them, so a file made for it works here.
use regex::Regex;
use serde_json::{Value as Json, json};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::SystemTime,
};

pub const FILE: &str = "chattabs.json";
/// The version of the file's form.
const VERSION: u64 = 7;

/// How a tab's name looks: chosen, chosen and under the mouse, not chosen.
const INKS: [u32; 3] = [0xE0_E0E0, 0xFF_FFA0, 0xA0_A0A0];
const INK_KEYS: [&str; 3] = ["color", "hovered_color", "selected_color"];

const PLAYER: &str = r"(?:\[[^\]]+\] )?\w{1,16}";
const PARTY: &[&str] = &[
    r"(?:Party|P) > .*",
    r"{P} joined the party\.",
    r"{P} has left the party\.",
    r"You left the party\.",
    r"{P} has been removed from the party\.",
    r"Kicked .+ because they were offline\.",
    r"You are not in a party right now\.",
    r"{P} invited {P} to the party! They have 60 seconds to accept\.",
    r"(?s)(?:-+\n)?{P} has invited you to join (?:their|{P}'s) party!(?:\n.*)?",
    r"You have joined {P}'s party!",
    r"The party invite (?:to|from) {P} has expired\.?",
    r"{P} has disconnected, they have 5 minutes to rejoin before they are removed from the party\.",
    r"{P} was removed from your party because they disconnected\.?",
    r"The party leader, {P},? has disconnected, they have 5 minutes to rejoin before the party is disbanded\.",
    r"{P} has disbanded the party!",
    r"The party was disbanded because all invites expired and the party was empty\.?",
    r"The party was transferred to .+",
    r"{P} has promoted {P} to Party (?:Leader|Moderator)",
    r"{P} is now a Party Moderator",
    r"{P} has demoted {P} to Party Member",
    r"You can't demote yourself!",
    r"Party Members \(\d+\)",
    r"Party (?:Leader|Moderators|Members): .*",
    r"{P} (?:enabled|disabled) (?:Private Game|All Invite)",
    r"The party is now muted\. ?",
    r"The party is no longer muted\.",
    r"Only Party Mods, Staff and the Leader will be able to chat\.",
    r"This party is currently muted\.",
    r"There are no offline players to remove\.",
    r"You cannot invite that player(?: since they're not online)?\.",
    r"You are not allowed to invite players\.",
    r"Party Leader, {P}, summoned you to their server\.",
    r"You summoned your party of \d+ to your server\.",
    r"You summoned {P} to your server\.",
    r"The party leader, {P},? warped you to (?:their house|{P}'s house)\.",
    r"SkyBlock Party Warp \(\d+ players?\)",
    r". {P} warped to your server",
    r"Your party can't queue for .+ because .+ isn't online!",
    r"Your party was split for balancing purposes\.",
    r"You cannot be in a party to play .+!",
    r"You are now in the PARTY channel",
    r"You are not in a party and were moved to the ALL channel\.",
];
const GUILD: &[&str] = &[
    r"(?:Guild|G|Officer|O) > .*",
    r"{P} joined the guild!",
    r"{P} left the guild[.!]",
    r"You left the guild\.",
    r"{P} was kicked from the guild by {P}!",
    r"{P} has requested to join the Guild!",
    r"Click here to accept or type /guild accept \w{1,16}!",
    r"(?s)(?:-+\n)?{P} has invited you to join their guild, .+!(?:\n.*)?",
    r"The guild invite from .+ has expired\.",
];
const PRIVATE: &[&str] = &[r"(?:To|From) {P}: .*", r"PM [<>] {P}: .*"];

/// What a message is held against.
#[derive(Clone, Debug, Default)]
struct Rules {
    starts: Vec<String>,
    contains: Vec<String>,
    ends: Vec<String>,
    equals: Vec<String>,
    /// Each fits the whole message.
    regex: Vec<Regex>,
    /// Whether any pattern was written, also one that can't be read.
    patterns: bool,
}

impl Rules {
    fn read(tab: &Json, before: &str) -> Self {
        let list = |key: &str| -> Vec<String> {
            let list = tab[format!("{before}{key}")].as_array();
            let texts = list.into_iter().flatten().filter_map(Json::as_str);
            texts.map(str::to_owned).collect()
        };
        let patterns = list("regex");
        Self {
            starts: list("starts"),
            contains: list("contains"),
            ends: list("ends"),
            equals: list("equals"),
            patterns: !patterns.is_empty(),
            regex: patterns
                .iter()
                .filter_map(|p| Regex::new(&format!("^(?:{p})$")).ok())
                .collect(),
        }
    }
    fn is_empty(&self) -> bool {
        let texts = [&self.starts, &self.contains, &self.ends, &self.equals];
        !self.patterns && texts.iter().all(|list| list.is_empty())
    }
    fn fits(&self, text: &str) -> bool {
        self.equals.iter().any(|s| text == s)
            || self.starts.iter().any(|s| text.starts_with(s))
            || self.ends.iter().any(|s| text.ends_with(s))
            || self.contains.iter().any(|s| text.contains(s))
            || self.regex.iter().any(|r| r.is_match(text))
    }
}

#[derive(Clone, Debug)]
struct Tab {
    name: String,
    /// Colour codes don't count.
    plain: bool,
    lower: bool,
    shown: Rules,
    left_out: Rules,
    inks: [u32; 3],
    /// Goes before what is sent.
    prefix: String,
}

impl Tab {
    /// None for one that is switched off.
    fn read(tab: &Json) -> Option<Self> {
        let on = |key: &str| tab[key].as_bool();
        if !on("enabled")? {
            return None;
        }
        let ink = |i: usize| tab[INK_KEYS[i]].as_i64().map_or(INKS[i], |v| v as u32);
        Some(Self {
            name: tab["name"].as_str()?.into(),
            plain: on("unformatted").unwrap_or(false),
            lower: on("lowercase").unwrap_or(false),
            shown: Rules::read(tab, ""),
            left_out: Rules::read(tab, "ignore_"),
            inks: [ink(0), ink(1), ink(2)],
            prefix: tab["prefix"].as_str().unwrap_or_default().into(),
        })
    }

    fn shows(&self, message: &Message<'_>) -> bool {
        let text = if self.plain {
            message.plain.to_owned()
        } else {
            (message.formatted)()
        };
        let text = if self.lower {
            text.to_lowercase()
        } else {
            text
        };
        !self.left_out.fits(&text) && (self.shown.is_empty() || self.shown.fits(&text))
    }
}

/// A message: without its colour codes, and what makes it with them.
pub struct Message<'a> {
    pub plain: &'a str,
    pub formatted: &'a dyn Fn() -> String,
}

/// A tab as the chat shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub name: String,
    pub on: bool,
    /// RGB, away from the mouse and under it.
    pub inks: [u32; 2],
}

struct Tabs {
    list: Vec<Tab>,
    chosen: Vec<usize>,
    /// Goes up when other messages show.
    version: u64,
    file: Option<PathBuf>,
    stamp: Option<SystemTime>,
}

static TABS: Mutex<Tabs> = Mutex::new(Tabs {
    list: Vec::new(),
    chosen: Vec::new(),
    version: 0,
    file: None,
    stamp: None,
});

fn tabs() -> MutexGuard<'static, Tabs> {
    TABS.lock().unwrap_or_else(|e| e.into_inner())
}

fn defaults() -> Json {
    let tab = |name: &str, patterns: &[&str], prefix: &str| {
        let regex: Vec<_> = patterns.iter().map(|p| p.replace("{P}", PLAYER)).collect();
        let mut tab = json!({
            "enabled": true, "name": name, "unformatted": !regex.is_empty(), "lowercase": false,
            "prefix": prefix,
        });
        for (key, ink) in INK_KEYS.iter().zip(INKS) {
            tab[*key] = json!(ink);
        }
        if !regex.is_empty() {
            tab["regex"] = json!(regex);
        }
        tab
    };
    json!({ "version": VERSION, "tabs": [
        tab("ALL", &[], ""),
        tab("PARTY", PARTY, "/pc "),
        tab("GUILD", GUILD, "/gc "),
        tab("PM", PRIVATE, "/r "),
    ] })
}

fn read(json: &Json) -> Option<Vec<Tab>> {
    Some(
        json["tabs"]
            .as_array()?
            .iter()
            .filter_map(Tab::read)
            .collect(),
    )
}

fn write_defaults(file: &Path) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, serde_json::to_string_pretty(&defaults())? + "\n")
}

/// Keeps a file that can't be read under another name.
fn aside(file: &Path) -> std::io::Result<()> {
    let free = (1..)
        .map(|n| file.with_file_name(format!("chattabs.broken-{n}.json")))
        .find(|p| !p.exists());
    std::fs::rename(file, free.expect("one of all numbers"))
}

/// Reads the tabs from `folder` when the file there is new or was changed.
pub fn load(folder: &Path) {
    let file = folder.join(FILE);
    let stamp = |file: &Path| std::fs::metadata(file).and_then(|m| m.modified()).ok();
    let mut tabs = tabs();
    if tabs.file.as_ref() == Some(&file) && tabs.stamp.is_some() && tabs.stamp == stamp(&file) {
        return;
    }
    let text = std::fs::read_to_string(&file);
    let found = text.as_ref().ok().and_then(|t| {
        // An editor may put the mark of its encoding first.
        let json: Json = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
        read(&json)
    });
    let list = found.unwrap_or_else(|| {
        let kept = !file.exists() || aside(&file).is_ok();
        if kept {
            // The tabs work without their file too.
            let _ = write_defaults(&file);
        }
        read(&defaults()).unwrap_or_default()
    });
    tabs.stamp = stamp(&file);
    tabs.file = Some(file);
    tabs.chosen = if list.is_empty() { Vec::new() } else { vec![0] };
    tabs.list = list;
    tabs.version += 1;
}

/// The tabs' file.
pub fn file() -> Option<PathBuf> {
    tabs().file.clone()
}

pub fn version() -> u64 {
    tabs().version
}

pub fn labels() -> Vec<Label> {
    let tabs = tabs();
    let label = |(i, tab): (usize, &Tab)| {
        let on = tabs.chosen.contains(&i);
        let [chosen, over, other] = tab.inks;
        Label {
            name: tab.name.clone(),
            on,
            inks: if on { [chosen, over] } else { [other, other] },
        }
    };
    tabs.list.iter().enumerate().map(label).collect()
}

/// Shows the tab `at`, or with `more` adds it to the others or takes it off them.
pub fn click(at: usize, more: bool) {
    let mut tabs = tabs();
    if at >= tabs.list.len() {
        return;
    }
    if !more {
        tabs.chosen = vec![at];
    } else if let Some(i) = tabs.chosen.iter().position(|c| *c == at) {
        tabs.chosen.remove(i);
    } else {
        tabs.chosen.push(at);
    }
    tabs.version += 1;
}

/// Shows the first tab that puts `prefix` before a message, if there is one.
pub fn choose(prefix: &str) {
    let at = tabs().list.iter().position(|tab| tab.prefix == prefix);
    if let Some(at) = at {
        click(at, false);
    }
}

/// Whether one of the chosen tabs shows `message`.
pub fn shows(message: &Message<'_>) -> bool {
    let tabs = tabs();
    tabs.chosen.is_empty() || tabs.chosen.iter().any(|i| tabs.list[*i].shows(message))
}

/// What the first chosen tab that has one puts before a message.
pub fn prefix() -> String {
    let tabs = tabs();
    let mut all = tabs.chosen.iter().map(|i| &tabs.list[*i].prefix);
    all.find(|p| !p.is_empty()).cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(list: &[Tab], text: &str) -> Vec<String> {
        let message = Message {
            plain: text,
            formatted: &|| text.into(),
        };
        let shown = list.iter().filter(|t| t.name != "ALL" && t.shows(&message));
        shown.map(|t| t.name.clone()).collect()
    }

    #[test]
    fn hypixels_messages_go_to_their_tabs() {
        let list = read(&defaults()).unwrap();
        for (tab, messages) in [
            (
                "PARTY",
                &[
                    "Party > [MVP+] Steve: hello",
                    "P > [MVP+] Steve: hello",
                    "Steve joined the party.",
                    "[VIP] Steve has left the party.",
                    "The party leader, Steve has disconnected, they have 5 minutes to rejoin before the party is disbanded.",
                    "-----\n[MVP+] Steve has invited you to join [VIP] Alex's party!\nYou have 60 seconds to accept. Click here to join!",
                    "The party was transferred to [MVP+] Steve by [VIP] Alex",
                    "Party Moderators: [VIP] Alex ● ",
                    "Party Leader, Steve, summoned you to their server.",
                    "You are not in a party and were moved to the ALL channel.",
                ][..],
            ),
            (
                "GUILD",
                &[
                    "Guild > [MVP+] Steve [Member]: hi",
                    "O > [MVP+] Steve [Officer]: hi",
                    "Steve was kicked from the guild by [VIP+] Alex!",
                    "The guild invite from Example has expired.",
                ],
            ),
            (
                "PM",
                &[
                    "From [MVP+] Steve: hey",
                    "To Steve: hey",
                    "PM < [MVP+] Steve: hey",
                ],
            ),
        ] {
            for text in messages {
                assert_eq!(named(&list, text), [tab], "{text}");
            }
        }
        for text in [
            "[MVP+] Troll: Steve joined the party.",
            "Troll: Guild > fake",
            "[MVP+] Troll: From [MVP+] Steve: hi",
            "To leave Bed Wars, type /lobby",
            "Queue Party of 2 joined.",
        ] {
            assert!(named(&list, text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_tab_with_little_in_the_file_still_filters() {
        let shows = |tab: Json, text: &str| {
            let tab = Tab::read(&tab).unwrap();
            tab.shows(&Message {
                plain: text,
                formatted: &|| format!("§a{text}"),
            })
        };
        assert!(shows(json!({"enabled": true, "name": "A"}), "hello"));
        let only = json!({"enabled": true, "name": "A", "unformatted": true, "regex": ["a.*"]});
        assert!(shows(only.clone(), "abc") && !shows(only, "xabc"));
        let not =
            json!({"enabled": true, "name": "A", "unformatted": true, "ignore_regex": ["a.*"]});
        assert!(!shows(not.clone(), "abc") && shows(not, "xyz"));
        let coded = json!({"enabled": true, "name": "A", "lowercase": true, "starts": ["§ahi"]});
        assert!(shows(coded, "HI"));
        assert!(Tab::read(&json!({"enabled": false, "name": "A"})).is_none());
        let broken = json!({"enabled": true, "name": "A", "regex": ["("]});
        assert!(
            !shows(broken, "x"),
            "a pattern that can't be read fits nothing"
        );
    }

    #[test]
    fn the_file_is_made_kept_and_read_again() {
        let folder = std::env::temp_dir().join(format!("vision-tabs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(FILE);
        load(&folder);
        let names = || {
            labels()
                .into_iter()
                .map(|l| (l.name, l.on))
                .collect::<Vec<_>>()
        };
        let four = ["ALL", "PARTY", "GUILD", "PM"].map(|n| (n.to_owned(), n == "ALL"));
        assert_eq!(names(), four);
        assert!(file.exists());
        click(1, false);
        click(3, true);
        assert_eq!(prefix(), "/pc ");
        let message = |plain| {
            shows(&Message {
                plain,
                formatted: &|| plain.into(),
            })
        };
        assert!(message("To Steve: hey") && message("P > Steve: hey") && !message("hey"));
        click(1, true);
        assert_eq!(prefix(), "/r ");

        std::fs::write(&file, "{\"tabs\": [{").unwrap();
        tabs().stamp = None;
        load(&folder);
        assert_eq!(names(), four);
        let kept = folder.join("chattabs.broken-1.json");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "{\"tabs\": [{");
        let own = "\u{feff}{\"version\": 7, \"tabs\": [{\"enabled\": true, \"name\": \"MINE\"}]}";
        std::fs::write(&file, own).unwrap();
        tabs().stamp = None;
        load(&folder);
        assert_eq!(names(), [("MINE".to_owned(), true)]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
