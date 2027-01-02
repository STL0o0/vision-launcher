//! Vision's server (`server/worker.js`), as far as the launcher uses it: how many launchers are
//! open, and crash reports. Nothing here is asked or sent before its setting is on, or somebody
//! pressed the button for it.
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use vision_common::paths;

use crate::console::{self, Level};
use crate::sessions::Session;

fn server() -> String {
    std::env::var("VISION_SERVER").unwrap_or_else(|_| "https://vision.stl0o0.workers.dev".to_owned())
}

fn client() -> reqwest::Result<reqwest::Client> {
    // A WebSocket begins as HTTP/1
    reqwest::Client::builder().user_agent("Vision").http1_only().connect_timeout(Duration::from_secs(8)).build()
}

/// How many launchers are open, of those who are counted. Nothing when the server didn't say
pub async fn count() -> Option<u64> {
    let ask = client().ok()?.get(format!("{}/count", server())).timeout(Duration::from_secs(8));
    let answer = ask.send().await.ok()?.error_for_status().ok()?;
    answer.json::<serde_json::Value>().await.ok()?["count"].as_u64()
}

/// Lets this launcher be counted for as long as it is awaited: one connection that says nothing
/// but "ping". No name, no account and no number of this computer goes with it.
pub async fn be_counted() {
    let mut wait = 5;
    loop {
        let since = std::time::Instant::now();
        if let Err(error) = stay().await {
            tracing::debug!(%error, "not counted");
        }
        if since.elapsed() > Duration::from_secs(300) {
            wait = 5;
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
        wait = (wait * 2).min(600);
    }
}

async fn stay() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ask = client()?
        .get(format!("{}/here", server()))
        .header("connection", "Upgrade")
        .header("upgrade", "websocket")
        .header("sec-websocket-version", "13")
        // It proves nothing and protects nothing here; any sixteen bytes do
        .header("sec-websocket-key", "VmlzaW9uIGlzIG9wZW4uLg==");
    let answer = ask.send().await?;
    if answer.status() != reqwest::StatusCode::SWITCHING_PROTOCOLS {
        return Err(format!("the server answered {}", answer.status()).into());
    }
    let mut socket = answer.upgrade().await?;
    let mut heard = [0; 64];
    let mut beat = tokio::time::interval(Duration::from_secs(60));
    loop {
        tokio::select! {
            _ = beat.tick() => socket.write_all(&PING).await?,
            got = socket.read(&mut heard) => {
                let got = got?;
                // The end, or the server says that it is
                if got == 0 || heard[0] & 0x0F == 8 {
                    return Ok(());
                }
            }
        }
    }
}

/// "ping" as a WebSocket's frame, hidden with zeros, which leave it as it is
const PING: [u8; 10] = [0x81, 0x84, 0, 0, 0, 0, b'p', b'i', b'n', b'g'];

/// All that a crash report holds
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub part: &'static str,
    pub version: String,
    pub system: String,
    pub report: String,
}

impl Report {
    /// Every word that is sent, for the player to read
    pub fn words(&self) -> String {
        format!("Part: {}\nVersion: {}\nSystem: {}\n\n{}", self.part, self.version, self.system, self.report)
    }

    pub async fn send(&self) -> Result<(), String> {
        let failed = "Vision's server can't be reached. Nothing was sent.";
        let post = client().map_err(|_| failed)?.post(format!("{}/crash", server()));
        let answer = post.timeout(Duration::from_secs(15)).json(self).send().await.map_err(|_| failed)?;
        match answer.status().as_u16() {
            200 => Ok(()),
            429 => Err("The server takes no more reports for now. Nothing was kept.".to_owned()),
            _ => Err(failed.to_owned()),
        }
    }
}

/// More than this is no help
const LINES: usize = 60;

/// The report of a game that crashed: the errors at the end of its log. `names` are the players
/// that are signed in, who are not in it
pub fn of_game(session: &Session, version: &str, system: &str, names: &[String]) -> Report {
    let lines = crate::sessions::log_of(session.id).map(|path| console::tail(&path)).unwrap_or_default();
    // From a panic on everything is about it; before that only what is an error
    let panic = lines.iter().rposition(|line| line.text.contains("panicked at"));
    let (before, after) = lines.split_at(panic.unwrap_or(lines.len()));
    let errors = before.iter().filter(|line| line.level == Level::Error && !line.text.contains("[CHAT]"));
    let mut said: Vec<&str> = errors.map(|line| line.text.as_str()).collect();
    said.drain(..said.len().saturating_sub(LINES / 2));
    said.extend(after.iter().take(LINES).map(|line| line.text.as_str()));
    let ended = session.error.as_deref().unwrap_or("It ended with an error.");
    let report = format!("{}\n{ended}\n\n{}", session.profile, said.join("\n"));
    written("client", version, system, &report, names)
}

/// Where the launcher writes how it crashed
fn own_file() -> Option<PathBuf> {
    Some(paths::logs_dir().ok()?.join("launcher-crash.txt"))
}

/// Keeps how the launcher crashes, on this computer, for its next start
pub fn listen_for_crashes() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(file) = own_file() {
            let _ = std::fs::write(file, format!("{info}\n\n{}", std::backtrace::Backtrace::force_capture()));
        }
        before(info);
    }));
}

/// The report of the launcher's last crash, when there is one that nobody has seen
pub fn of_launcher(version: &str, system: &str, names: &[String]) -> Option<Report> {
    let said = std::fs::read_to_string(own_file()?).ok()?;
    let said: Vec<&str> = said.lines().take(LINES).collect();
    Some(written("launcher", version, system, &said.join("\n"), names))
}

pub fn forget_launcher_crash() {
    if let Some(file) = own_file() {
        let _ = std::fs::remove_file(file);
    }
}

fn written(part: &'static str, version: &str, system: &str, report: &str, names: &[String]) -> Report {
    let mut report = scrub(report, names);
    // The server takes no more than this, and nobody reads it
    while report.len() > 24_000 {
        report.pop();
    }
    Report { part, version: version.to_owned(), system: system.to_owned(), report }
}

/// Ends of addresses servers are found by
const ENDS: [&str; 44] = [
    "net", "com", "org", "gg", "me", "io", "eu", "de", "xyz", "fun", "club", "us", "uk", "nl", "fr", "pro", "online",
    "world", "host", "tech", "network", "games", "land", "co", "tv", "cc", "info", "site", "space", "store", "live",
    "top", "ru", "br", "pl", "cz", "se", "it", "es", "ca", "au", "jp", "dev", "app",
];

/// Without secrets, folders of this user, players' names and addresses
fn scrub(text: &str, names: &[String]) -> String {
    let mut text = console::redact(text);
    for name in names.iter().filter(|name| name.len() > 2) {
        text = replace_word(&text, name, "[player]");
    }
    let inner = |c: char| c.is_ascii_alphanumeric() || ".-_:@[]".contains(c);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find(inner) {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c| !inner(c)).unwrap_or(rest.len());
        let word = &rest[..end];
        out.push_str(if is_address(word) { "[address]" } else { word });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn is_address(word: &str) -> bool {
    let word = word.trim_matches(|c: char| ".:-_".contains(c));
    if word.parse::<std::net::SocketAddr>().is_ok() {
        return true;
    }
    let bare = word.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<std::net::IpAddr>() {
        // "::" stands in code too
        return bare.len() > 3 || ip.is_ipv4();
    }
    let host = match word.rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => host,
        _ => word,
    };
    let host = host.rsplit('@').next().unwrap_or(host);
    host.rsplit_once('.').is_some_and(|(name, end)| !name.is_empty() && ENDS.contains(&end.to_ascii_lowercase().as_str()))
}

/// Puts `new` wherever `old` stands on its own, in any case
fn replace_word(text: &str, old: &str, new: &str) -> String {
    let (small, old) = (text.to_ascii_lowercase(), old.to_ascii_lowercase());
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(at) = small[from..].find(&old).map(|at| at + from) {
        let end = at + old.len();
        let alone = !letter(text[..at].chars().next_back()) && !letter(text[end..].chars().next());
        out.push_str(&text[from..at]);
        out.push_str(if alone { new } else { &text[at..end] });
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_names_nobody() {
        let names = ["Notch".to_owned(), "al".to_owned()];
        let said = "ERROR notch lost 192.168.1.20:25565, mc.example.net and mail a@b.com; Notched at src/gfx.rs:120:5 \
                    [2001:db8::1]:25565 wgpu::Device access_token=abcdef1234567890 v0.3.1 127.0.0.1";
        let clean = scrub(said, &names);
        for gone in ["192.168", "example", "b.com", "2001", "abcdef", "127.0", " notch "] {
            assert!(!clean.contains(gone), "{gone}: {clean}");
        }
        for stays in ["[player] lost", "Notched at src/gfx.rs:120:5", "wgpu::Device", "v0.3.1"] {
            assert!(clean.contains(stays), "{stays}: {clean}");
        }
    }

    #[test]
    fn a_long_report_is_cut() {
        let report = written("launcher", "1", "x", &"é".repeat(40_000), &[]);
        assert!(report.report.len() <= 24_000 && report.words().starts_with("Part: launcher\nVersion: 1\n"));
    }

    /// Against a server: `VISION_SERVER=http://127.0.0.1:8798 cargo test -p vision_engine -- --ignored server`
    #[tokio::test]
    #[ignore = "needs the server"]
    async fn the_server_counts_and_takes_reports() {
        let before = count().await.expect("a count");
        let here = tokio::spawn(be_counted());
        // The server keeps a count for half a minute
        tokio::time::sleep(Duration::from_secs(32)).await;
        assert_eq!(count().await, Some(before + 1));
        here.abort();
        written("launcher", "test", "test", "a test", &[]).send().await.unwrap();
    }
}
