//! What went wrong, in words that help: after a crash, and when a server closed the connection. A
//! port of CrashPatch (Polyfrost, GPL-3.0). CrashPatch keeps a crashed game running; this one ends,
//! so it leaves a note, Vision's launcher starts it again and the screen shows then, with the way
//! back to where the player was. The causes and what helps are this file's own.
use horizon_client_render::{
    crash::{Report, file_name},
    logging::crash_reports_dir,
};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};
use vision_config::{Category, Opt, choice, settings};

choice! {
    pub enum Site {
        McLogs "mclogs" "mclo.gs",
        Hastebin "hastebin" "hst.sh",
    }
}

settings! {
    pub struct CrashScreen in CRASH_SCREEN = ("crash_screen", "Crash Screen",
        "Says what went wrong after a crash or a lost connection, and brings you back.",
        Category::Utility, "enabled", icon = "warning") {
        enabled: bool = true => Opt::switch("Enabled").at("General", "Crash screen"),
        reopen: bool = true => Opt::switch("Open the game again")
            .about("After a crash the launcher starts Minecraft again by itself.")
            .at("General", "Crashes").needs("enabled"),
        limit: f32 = 3.0 => Opt::slider("At most", 1.0, 20.0).step(1.0).unit(" times")
            .about("After this many crashes within ten minutes the game stays closed.")
            .at("General", "Crashes").needs("enabled").needs("reopen"),
        disconnects: bool = true => Opt::switch("Explain lost connections")
            .about("Shows what helps when a server closes the connection for a known reason.")
            .at("General", "Connections").needs("enabled"),
        site: Site = Site::McLogs => Opt::dropdown("Upload reports to", Site::CHOICES)
            .about("Only when you press Upload. Anyone with the link can read the report.")
            .at("General", "Reports").needs("enabled"),
    }
}

/// Where the player was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// The world in this folder of the saves.
    World(String),
    /// The server at this address.
    Server(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Crash,
    /// The server or the network ended the connection.
    Lost,
}

/// A tab of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub name: &'static str,
    pub text: String,
}

/// What the screen shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub kind: Kind,
    /// What is most likely to blame.
    pub cause: String,
    pub tabs: Vec<Tab>,
    /// The report's file.
    pub file: Option<PathBuf>,
    pub place: Option<Place>,
}

/// Crashes this close to each other count together, in seconds.
const TOGETHER: u64 = 600;
/// A note older than this says nothing about now, in seconds.
const STALE: u64 = 3600;

static PLACE: Mutex<Option<Place>> = Mutex::new(None);
static TROUBLE: Mutex<Option<Arc<Trouble>>> = Mutex::new(None);
/// The reason of the last lost connection, and whether its screen was closed.
static REASON: Mutex<Option<(String, bool)>> = Mutex::new(None);

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// The player went to `place`, or is back in the main menu.
pub fn now_at(place: Option<Place>) {
    let mut at = lock(&PLACE);
    if *at != place {
        *at = place;
    }
}

/// Where the player is.
pub fn here() -> Option<Place> {
    lock(&PLACE).clone()
}

fn note_at(home: &Path) -> PathBuf {
    home.join("vision").join("last-crash.json")
}

fn seconds() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs())
}

/// Leaves the note of a crash (`horizon_client_render::crash::on_report`). It runs while the game
/// goes down: it waits for nothing and fails quietly.
pub fn keep(home: &Path, report: &Report) {
    let file = crash_reports_dir(home).join(file_name(&report.time, report.side));
    let place = PLACE.try_lock().ok().and_then(|at| at.clone());
    let _ = write_note(home, &file, &report.error, place, seconds());
}

/// `again` is what the launcher reads.
fn write_note(
    home: &Path,
    file: &Path,
    error: &str,
    place: Option<Place>,
    now: u64,
) -> std::io::Result<()> {
    let set = CRASH_SCREEN.get();
    if !set.enabled {
        return Ok(());
    }
    let path = note_at(home);
    let before = read_note(&path);
    let close = before.as_ref().filter(|note| {
        let at = note["at"].as_u64().unwrap_or(0);
        now.saturating_sub(at) < TOGETHER
    });
    let times = close.and_then(|n| n["times"].as_u64()).unwrap_or(0) + 1;
    // A game that crashes before it shows the last crash still knows where the player was.
    let shown = close.is_none_or(|n| n["shown"] == true);
    let (mut world, mut server) = match place {
        Some(Place::World(folder)) => (json!(folder), Value::Null),
        Some(Place::Server(address)) => (Value::Null, json!(address)),
        None => (Value::Null, Value::Null),
    };
    if let Some(note) = close.filter(|_| !shown && world.is_null() && server.is_null()) {
        (world, server) = (note["world"].clone(), note["server"].clone());
    }
    let note = json!({
        "at": now,
        "times": times,
        "again": set.reopen && times <= set.limit as u64,
        "shown": false,
        "file": file.to_string_lossy(),
        "error": error,
        "world": world,
        "server": server,
    });
    std::fs::create_dir_all(home.join("vision"))?;
    std::fs::write(path, note.to_string())
}

fn read_note(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// The game started: takes in the note of a crash that was not shown yet.
pub fn arrive(home: &Path) {
    if CRASH_SCREEN.get().enabled
        && let Some(trouble) = take_note(home, seconds())
    {
        show(trouble);
    }
}

fn take_note(home: &Path, now: u64) -> Option<Trouble> {
    let path = note_at(home);
    let mut note = read_note(&path)?;
    if note["shown"] == true {
        return None;
    }
    note["shown"] = json!(true);
    note["again"] = json!(false);
    if let Err(error) = std::fs::write(&path, note.to_string()) {
        log::warn!("Vision: the last crash can't be marked as shown: {error}");
    }
    if now.saturating_sub(note["at"].as_u64()?) > STALE {
        return None;
    }
    let file = note["file"].as_str().map(PathBuf::from);
    let text = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
    let file = file.filter(|_| text.is_some());
    let text = text.or_else(|| note["error"].as_str().map(Into::into))?;
    let world = note["world"].as_str().map(|w| Place::World(w.into()));
    let server = note["server"].as_str().map(|s| Place::Server(s.into()));
    Some(Trouble {
        file,
        place: world.or(server),
        ..of_crash(&text)
    })
}

/// What the screen shows now.
pub fn trouble() -> Option<Arc<Trouble>> {
    lock(&TROUBLE).clone()
}

/// Shows `trouble`.
pub fn show(trouble: Trouble) {
    *lock(&TROUBLE) = Some(Arc::new(trouble));
}

/// The player closed the screen.
pub fn dismiss() {
    *lock(&TROUBLE) = None;
    if let Some((_, closed)) = &mut *lock(&REASON) {
        *closed = true;
    }
}

/// The game says it lost the connection because of `reason`, or no longer says so. `keys` are
/// Minecraft's names of the texts in it, and `place` is the server.
pub fn lost(reason: Option<(&str, &[String])>, place: impl FnOnce() -> Option<Place>) {
    let mut last = lock(&REASON);
    let Some((text, keys)) = reason else {
        if last.take().is_some() {
            let mut now = lock(&TROUBLE);
            if now.as_ref().is_some_and(|t| t.kind == Kind::Lost) {
                *now = None;
            }
        }
        return;
    };
    if last.as_ref().is_some_and(|(of, _)| of == text) {
        return;
    }
    *last = Some((text.into(), false));
    let set = CRASH_SCREEN.get();
    if !set.enabled || !set.disconnects {
        return;
    }
    if let Some(trouble) = of_disconnect(text, keys) {
        show(Trouble {
            place: place(),
            ..trouble
        });
    }
}

/// A known cause: what tells it, what it is called and what helps.
struct Cause {
    /// Any of these, in lower case.
    signs: &'static [&'static str],
    name: &'static str,
    help: &'static [&'static str],
}

const CRASHES: &[Cause] = &[
    Cause {
        signs: &["manually triggered debug crash"],
        name: "You asked for it",
        help: &[
            "F3 and C were held for ten seconds, which crashes the game on purpose.",
            "There is nothing to fix.",
        ],
    },
    Cause {
        signs: &["ram limit reached", "over the ram limit"],
        name: "The memory limit",
        help: &[
            "The game needed more memory than the limit you set for it.",
            "Raise the limit, or turn it off, in the settings where you set it.",
            "A lower render distance needs less memory.",
        ],
    },
    Cause {
        signs: &[
            "driver stopped answering",
            "device lost",
            "device is lost",
            "device was lost",
            "parent device is lost",
        ],
        name: "Your graphics driver",
        help: &[
            "Update the graphics driver from the site of whoever made your graphics card.",
            "Turn off overclocking of the graphics card, and look whether it gets very hot.",
            "Close recorders and overlays, then try again.",
            "If it happens again, choose another graphics API in the video settings.",
        ],
    },
    Cause {
        signs: &[
            "out of memory",
            "not enough memory",
            "memory allocation of",
            "outofmemory",
            "capacity overflow",
        ],
        name: "Not enough memory",
        help: &[
            "Close other programs, browsers above all.",
            "Lower the render distance in the video settings.",
            "Use a resource pack with smaller pictures.",
        ],
    },
    Cause {
        signs: &[
            "no space left on device",
            "not enough space on the disk",
            "os error 112",
            "os error 28",
        ],
        name: "A full disk",
        help: &[
            "Free some space on the disk that Minecraft is on, then try again.",
            "Make a backup of the world before you go on playing it.",
        ],
    },
    Cause {
        signs: &[
            "access is denied",
            "permission denied",
            "os error 5)",
            "os error 32)",
        ],
        name: "A file that is locked",
        help: &[
            "Another program keeps a file of the game to itself: close other copies of Minecraft and programs that make backups.",
            "Look whether your virus scanner blocks the game's folder.",
        ],
    },
    Cause {
        signs: &["stack overflow"],
        name: "Something that never ended",
        help: &[
            "Often a data pack, or a contraption in the world, that sets itself off again and again.",
            "Take out the data packs you added last, then open the world again.",
        ],
    },
    Cause {
        signs: &["watching server", "a single server tick took"],
        name: "A world that hung",
        help: &[
            "The world could not keep up for a whole minute.",
            "Lower the simulation distance, and look for very big farms or many mobs in one place.",
            "Data packs can do this too: take out the ones you added last.",
        ],
    },
    Cause {
        signs: &["shader", "naga", "wgsl", "pipeline"],
        name: "A shader or resource pack",
        help: &[
            "Turn off shaders and the resource packs you added last.",
            "Update the graphics driver.",
        ],
    },
];

const DISCONNECTS: &[Cause] = &[
    Cause {
        signs: &["loginfailedinfo.invalidsession", "invalid session"],
        name: "Your sign-in ran out",
        help: &[
            "Close Minecraft and start it again from the launcher, which signs you in anew.",
            "If that doesn't help, sign out of your account in the launcher and in again.",
        ],
    },
    Cause {
        signs: &[
            "authservers_down",
            "serversunavailable",
            "authentication servers",
            "unverified_username",
            "failed to verify username",
        ],
        name: "Minecraft's sign-in servers",
        help: &[
            "They don't answer at the moment, which is nothing you did. Wait a few minutes.",
            "Then start the game again from the launcher.",
        ],
    },
    Cause {
        signs: &["insufficientprivileges", "multiplayer is disabled"],
        name: "Your Microsoft account",
        help: &[
            "It isn't allowed to play on servers. For a child's account a parent changes that in the Xbox privacy settings.",
        ],
    },
    Cause {
        signs: &[
            "expired_public_key",
            "invalid_public_key",
            "out_of_order_chat",
        ],
        name: "Your computer's clock",
        help: &[
            "Let Windows set the time by itself, or press \"Sync now\" in its date and time settings.",
            "Then start the game again.",
        ],
    },
    Cause {
        signs: &["disconnect.unknownhost", "unknown host"],
        name: "An address nobody knows",
        help: &[
            "Look for a mistake in the server's address.",
            "Look whether your internet works: open any website.",
            "The server may have moved. Its website has the new address.",
        ],
    },
    Cause {
        signs: &["connection refused", "actively refused", "os error 10061"],
        name: "No server at this address",
        help: &[
            "The computer answers, but no Minecraft server runs on it: it may be off or starting.",
            "Look whether the address needs a port, like example.com:25566.",
        ],
    },
    Cause {
        signs: &[
            "disconnect.timeout",
            "timed out",
            "os error 10060",
            "slow_login",
            "too long to log in",
        ],
        name: "No answer in time",
        help: &[
            "Try again: the server may be busy or restarting.",
            "Look at your connection. A cable is steadier than Wi-Fi.",
            "Pause downloads, and turn off a VPN to see whether it is the reason.",
        ],
    },
    Cause {
        signs: &[
            "connection reset",
            "forcibly closed",
            "os error 10054",
            "os error 10053",
            "endofstream",
            "end of stream",
            "broken pipe",
        ],
        name: "The connection broke off",
        help: &[
            "The server restarted or crashed, or your internet stopped for a moment. Join again.",
            "If it goes on, restart your router and turn off a VPN.",
        ],
    },
    Cause {
        signs: &["outdated_server", "outdated server"],
        name: "A server with an older version",
        help: &["It runs an older Minecraft than yours. Only its owner can update it."],
    },
    Cause {
        signs: &[
            "disconnect.incompatible",
            "outdated_client",
            "outdated client",
            "incompatible client",
        ],
        name: "Another version of Minecraft",
        help: &["This server wants the version it names. Look on its website which ones it takes."],
    },
    Cause {
        signs: &["not_whitelisted", "white-listed", "whitelist"],
        name: "The server's whitelist",
        help: &[
            "Only players on its list may join. Ask its owner to add your exact name.",
            "Look whether you are signed in with the right account.",
        ],
    },
    Cause {
        signs: &["server_full", "server is full"],
        name: "A full server",
        help: &["All places are taken. Try again in a while."],
    },
    Cause {
        signs: &["duplicate_login", "another location"],
        name: "Your account is used somewhere else",
        help: &[
            "Close the other Minecraft that is on with your account.",
            "If that is not you, change your Microsoft password and sign out everywhere.",
        ],
    },
    Cause {
        signs: &["name_taken", "already logged on"],
        name: "You are still on the server",
        help: &["It has not seen you leave yet. Wait half a minute, then join again."],
    },
    Cause {
        signs: &[
            "connection throttled",
            "logging in too fast",
            "logged in too fast",
        ],
        name: "You joined too quickly",
        help: &["The server makes you wait between two tries. Join again in half a minute."],
    },
    Cause {
        signs: &[
            "disconnect.spam",
            "exceeded_packet_rate",
            "kicked for spamming",
            "too_many_pending",
        ],
        name: "Too much at once",
        help: &[
            "The server got more messages or actions from you than it allows.",
            "Leave time between chat messages, and look at Auto Text if you use it.",
        ],
    },
    Cause {
        signs: &["disconnect.flying", "flying is not enabled"],
        name: "The server thought you fly",
        help: &[
            "Lag, or a block that threw you up, can look like flying. Join again.",
            "It is the server's own setting, so its owner can allow it.",
        ],
    },
    Cause {
        signs: &["disconnect.idling", "idle for too long"],
        name: "You were away",
        help: &["The server sends off players who do nothing for a while. Join again."],
    },
    Cause {
        signs: &["server_shutdown", "server closed", "server is restarting"],
        name: "The server went off",
        help: &["It was closed or restarts. Try again in a minute or two."],
    },
    Cause {
        signs: &["illegal_characters", "illegal characters"],
        name: "A letter the server doesn't take",
        help: &["Your message had a character that chat can't carry. Write it without it."],
    },
    Cause {
        signs: &[
            "disconnect.packeterror",
            "invalid_packet",
            "missing_tags",
            "configuration_error",
            "failed to decode",
            "network protocol error",
        ],
        name: "Something the game didn't understand",
        help: &[
            "The server sent something that doesn't fit this version. Join again.",
            "If it goes on, tell the server's owner, with the report if there is one.",
        ],
    },
];

const HELP: &str = "What to try";
const REPORT: &str = "Crash report";
const REASON_TAB: &str = "Reason";

fn known(causes: &'static [Cause], text: &str) -> Option<&'static Cause> {
    let text = text.to_lowercase();
    let has = |cause: &&Cause| cause.signs.iter().any(|sign| text.contains(sign));
    causes.iter().find(has)
}

fn tips(help: impl IntoIterator<Item = impl AsRef<str>>) -> Tab {
    let lines: Vec<String> = help
        .into_iter()
        .map(|line| format!("•  {}", line.as_ref()))
        .collect();
    Tab {
        name: HELP,
        text: lines.join("\n"),
    }
}

/// The part of a report that says what happened: its description and the error, without the stack,
/// whose names of functions tell nothing.
fn heart(report: &str) -> &str {
    let from = report.find("Description:").unwrap_or(0);
    let rest = &report[from..];
    let ends = ["\n\tat ", "\nA detailed walkthrough"];
    let to = ends.iter().filter_map(|end| rest.find(end)).min();
    &rest[..to.unwrap_or(rest.len())]
}

/// The mod whose code was running.
fn guilty(text: &str) -> Option<&str> {
    // The innermost: a converted package runs inside another mod.
    let package = text.split_once("\nin converted package ");
    let (_, rest) = package.or_else(|| text.split_once("\nin native mod "))?;
    let name = rest.split([',', '\n']).next()?.trim();
    (!name.is_empty()).then_some(name)
}

fn of_crash(report: &str) -> Trouble {
    let heart = heart(report);
    let (cause, tab) = if let Some(name) = guilty(heart) {
        let help = [
            format!("It happened inside the mod \"{name}\". Look for a newer version of it."),
            "If there is none, take it out of the mods folder and tell whoever made it.".into(),
        ];
        (format!("The mod {name}"), tips(help))
    } else if let Some(cause) = known(CRASHES, heart) {
        (cause.name.into(), tips(cause.help))
    } else {
        let help = [
            "This one isn't known. Often it is gone when you play on.",
            "If it comes back, turn off the mods and packs you added last, one at a time.",
            "The report says where it happened. Upload it to show it to someone who can help.",
        ];
        ("Something in the game itself".into(), tips(help))
    };
    Trouble {
        kind: Kind::Crash,
        cause,
        tabs: vec![
            tab,
            Tab {
                name: REPORT,
                text: clean(report),
            },
        ],
        file: None,
        place: None,
    }
}

/// Nothing for a reason that says all there is to say.
fn of_disconnect(reason: &str, keys: &[String]) -> Option<Trouble> {
    let cause = known(DISCONNECTS, &keys.join("\n")).or_else(|| known(DISCONNECTS, reason))?;
    Some(Trouble {
        kind: Kind::Lost,
        cause: cause.name.into(),
        tabs: vec![
            tips(cause.help),
            Tab {
                name: REASON_TAB,
                text: clean(reason),
            },
        ],
        file: None,
        place: None,
    })
}

/// `text` without what is nobody else's business: sign-ins, internet addresses and the name of
/// whoever's computer it is.
pub fn clean(text: &str) -> String {
    static SECRETS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (
                r#"(?i)((?:access[_ -]?token|session id is|session[_ -]?id|refresh[_ -]?token|new api key is|bearer)["']?[ :=]*["']?)[A-Za-z0-9+/._~:=-]{8,}"#,
                "${1}[hidden]",
            ),
            (r"eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)?", "[hidden]"),
            (r"(?i)([a-z]:[\\/]+users[\\/]+)[^\\/\r\n]+", "${1}[you]"),
            (r"(/(?:home|Users)/)[^/\s]+", "${1}[you]"),
            (r"\b(?:25[0-5]|2[0-4]\d|1?\d?\d)(?:\.(?:25[0-5]|2[0-4]\d|1?\d?\d)){3}(:\d+)\b", "[address]"),
        ]
        .into_iter()
        .map(|(find, put)| (Regex::new(find).expect("a pattern of ours"), put))
        .collect()
    });
    let mut text = text.to_owned();
    for (find, put) in SECRETS.iter() {
        if find.is_match(&text) {
            text = find.replace_all(&text, *put).into_owned();
        }
    }
    text
}

/// Puts `text` on the site the player chose and hands back its link. It takes as long as the
/// internet does.
pub fn upload(text: &str) -> Option<String> {
    let text = clean(text);
    match CRASH_SCREEN.get().site {
        Site::McLogs => {
            let answer = vision_net::post_form("https://api.mclo.gs/1/log", &[("content", &text)])?;
            link(&answer["url"], "https://mclo.gs/")
        }
        Site::Hastebin => {
            let answer = vision_net::post_text("https://hst.sh/documents", &text)?;
            let key = answer["key"].as_str()?;
            link(&json!(format!("https://hst.sh/{key}")), "https://hst.sh/")
        }
    }
}

/// A site's own link: nothing else is opened.
fn link(answer: &Value, site: &str) -> Option<String> {
    let link = answer.as_str()?.replace("\\/", "/");
    let rest = link.strip_prefix(site)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    (!rest.is_empty() && rest.chars().all(plain)).then_some(link)
}

#[cfg(test)]
mod tests;
