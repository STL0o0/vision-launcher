//! What some widgets and mods ask the internet for, each on a thread of its own and never twice at
//! once. Nothing is asked before one that needs it is on.
#![forbid(unsafe_code)]
pub mod shelf;

use std::{
    io::Read,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Sites that said they were asked too often, and when they may be asked again.
static RESTING: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());

fn host(url: &str) -> &str {
    url.split('/').nth(2).unwrap_or_default()
}

fn rests(url: &str) -> bool {
    let mut resting = RESTING.lock().unwrap_or_else(|e| e.into_inner());
    resting.retain(|(_, until)| *until > Instant::now());
    resting.iter().any(|(site, _)| site == host(url))
}

/// Leaves the site of `url` alone for the `seconds` it asked for, and up to a third longer, so
/// that not everybody it sent away comes back at once.
fn rest(url: &str, seconds: Option<u64>) {
    let wait = Duration::from_secs(seconds.unwrap_or(30).clamp(1, 3600));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let some = f64::from(now.map_or(0, |n| n.subsec_micros() % 1000)) / 3000.0;
    let until = Instant::now() + wait.mul_f64(1.0 + some);
    let mut resting = RESTING.lock().unwrap_or_else(|e| e.into_inner());
    resting.push((host(url).into(), until));
}

/// Longer answers are cut off, which then don't parse.
const MOST: u64 = 8 << 20;

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent("Vision")
        .build()
}

pub fn get(url: &str) -> Option<Vec<u8>> {
    body(url, agent().get(url).call())
}

/// What is at `url`, for something that is of no use later than `seconds` from now.
pub fn within(url: &str, seconds: u64) -> Option<Vec<u8>> {
    if rests(url) {
        return None;
    }
    let asked = agent().get(url).timeout(Duration::from_secs(seconds)).call();
    body(url, asked)
}

/// A file of up to `most` bytes, for something the player turned on. It may take its time.
pub fn download(url: &str, most: u64) -> Option<Vec<u8>> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .user_agent("Vision")
        .build();
    body_of(url, agent.get(url).call(), most)
}

/// Like `download`, into a file. `progress` is told how much is here, from 0 to 1.
pub fn download_to(
    url: &str,
    file: &std::path::Path,
    most: u64,
    progress: &mut dyn FnMut(f32),
) -> std::io::Result<()> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(60))
        .user_agent("Vision")
        .build();
    let answer = agent.get(url).call().map_err(|e| {
        std::io::Error::other(match e {
            ureq::Error::Status(code, _) => format!("the download returned HTTP {code}"),
            ureq::Error::Transport(t) => t.kind().to_string(),
        })
    })?;
    let total = (answer.header("content-length")).and_then(|l| l.parse().ok());
    let file = std::fs::File::create(file)?;
    copy_bounded(answer.into_reader(), file, total, most, progress)
}

fn copy_bounded(
    mut from: impl Read,
    mut to: impl std::io::Write,
    total: Option<u64>,
    most: u64,
    progress: &mut dyn FnMut(f32),
) -> std::io::Result<()> {
    let mut buffer = vec![0; 1 << 16];
    let mut written = 0;
    loop {
        let n = from.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        written += n as u64;
        if written > most {
            let error = format!("the download is larger than {most} bytes");
            return Err(std::io::Error::other(error));
        }
        to.write_all(&buffer[..n])?;
        if let Some(total) = total.filter(|t| *t > 0) {
            progress((written as f32 / total as f32).min(1.0));
        }
    }
}

/// What is at an address that somebody else wrote. Nothing in the player's own network is asked,
/// also when the address leads there by a detour.
pub fn public(url: &str) -> Option<Vec<u8>> {
    let web = url.starts_with("https://") || url.starts_with("http://");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .user_agent("Vision")
        .resolver(|host: &str| {
            let found = host.to_socket_addrs()?;
            let all: Vec<SocketAddr> = found.filter(|a| is_public(a.ip())).collect();
            if all.is_empty() {
                return Err(std::io::Error::other("not a public address"));
            }
            Ok(all)
        })
        .build();
    if !web {
        return None;
    }
    body(url, agent.get(url).call())
}

/// Whether `ip` is one of the internet's.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            // Those of networks at home, of providers' own (100.64/10), for tests (198.18/15) and
            // the ones kept back (240/4).
            let inner = a == 0 || a == 100 && b & 0xC0 == 64 || a == 198 && b & 0xFE == 18;
            !(inner
                || a >= 224
                || ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_documentation())
        }
        IpAddr::V6(ip) => {
            // An old one written as a new one is what it stands for.
            let old = ip.to_ipv4_mapped().map(IpAddr::V4);
            // The internet's are 2000::/3; 2002::/16 and 64:ff9b::/96 hold old ones.
            let first = ip.segments()[0];
            old.map_or(first & 0xE000 == 0x2000 && first != 0x2002, is_public)
        }
    }
}

/// Sends a form, for something the player asked to send.
pub fn post_form(url: &str, fields: &[(&str, &str)]) -> Option<serde_json::Value> {
    let answer = agent().post(url).send_form(fields);
    serde_json::from_slice(&body(url, answer)?).ok()
}

/// Sends JSON, for something the player turned on.
pub fn post_json(url: &str, json: &serde_json::Value) -> Option<serde_json::Value> {
    let post = agent().post(url).set("Content-Type", "application/json");
    serde_json::from_slice(&body(url, post.send_string(&json.to_string()))?).ok()
}

/// Sends plain text, for something the player asked to send.
pub fn post_text(url: &str, text: &str) -> Option<serde_json::Value> {
    let post = agent().post(url);
    let answer = post
        .set("Content-Type", "text/plain; charset=utf-8")
        .send_string(text);
    serde_json::from_slice(&body(url, answer)?).ok()
}

fn body(url: &str, answer: Result<ureq::Response, ureq::Error>) -> Option<Vec<u8>> {
    body_of(url, answer, MOST)
}

fn body_of(url: &str, answer: Result<ureq::Response, ureq::Error>, most: u64) -> Option<Vec<u8>> {
    if let Err(e) = &answer {
        // The address may hold where the player lives.
        let host = host(url);
        if let ureq::Error::Status(429, answer) = e {
            rest(url, answer.header("retry-after").and_then(|s| s.trim().parse().ok()));
        }
        let why = match e {
            ureq::Error::Status(code, _) => format!("it answered {code}"),
            ureq::Error::Transport(t) => t.kind().to_string(),
        };
        log::warn!("nothing from {host}: {why}");
    }
    let mut bytes = Vec::new();
    let mut body = answer.ok()?.into_reader().take(most);
    body.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

pub fn text(url: &str) -> Option<String> {
    String::from_utf8(get(url)?).ok()
}

pub fn json(url: &str) -> Option<serde_json::Value> {
    serde_json::from_slice(&get(url)?).ok()
}

/// Where the player's internet address is: latitude and longitude.
pub fn place() -> Option<(f64, f64)> {
    let json = json("https://ipwho.is/?fields=latitude,longitude")?;
    Some((json["latitude"].as_f64()?, json["longitude"].as_f64()?))
}

struct Kept<T> {
    of: String,
    last: Option<T>,
    busy: bool,
    /// Which question this is: the answer to an older one is thrown away, and nobody waits for it.
    turn: u64,
    next: Option<Instant>,
    wait: Duration,
}

/// Something fetched again now and then. The last answer stays while a new one is on its way
/// or the server is down.
pub struct Wire<T> {
    kept: Arc<Mutex<Kept<T>>>,
}

impl<T> Default for Wire<T> {
    fn default() -> Self {
        Self {
            kept: Arc::new(Mutex::new(Kept {
                of: String::new(),
                last: None,
                busy: false,
                turn: 0,
                next: None,
                wait: Duration::ZERO,
            })),
        }
    }
}

impl<T: Clone + Send + 'static> Wire<T> {
    /// The answer to `of`, asked with `ask` when it is older than `every`. After a failure it
    /// waits `first`, then twice that and so on up to a quarter of an hour.
    pub fn poll(
        &self,
        of: &str,
        every: Duration,
        first: Duration,
        ask: impl FnOnce() -> Option<T> + Send + 'static,
    ) -> Option<T> {
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        if kept.of != of {
            kept.of = of.into();
            kept.last = None;
            kept.next = None;
            kept.wait = Duration::ZERO;
            kept.busy = false;
            kept.turn += 1;
        }
        let due = kept.next.is_none_or(|next| Instant::now() >= next);
        if due && !kept.busy {
            kept.busy = true;
            let (slot, turn) = (self.kept.clone(), kept.turn);
            let run = move || {
                let answer = ask();
                let mut kept = slot.lock().unwrap_or_else(|e| e.into_inner());
                if kept.turn != turn {
                    return;
                }
                kept.busy = false;
                kept.wait = match answer {
                    Some(answer) => {
                        kept.last = Some(answer);
                        kept.next = Some(Instant::now() + every);
                        Duration::ZERO
                    }
                    None => {
                        let wait = (kept.wait * 2).clamp(first, Duration::from_secs(900));
                        kept.next = Some(Instant::now() + wait);
                        wait
                    }
                };
            };
            let started = std::thread::Builder::new()
                .name("vision-net".into())
                .spawn(run);
            if started.is_err() {
                kept.busy = false;
                kept.next = Some(Instant::now() + first);
            }
        }
        kept.last.clone()
    }

    /// Whether what was asked last was answered, and with nothing.
    pub fn is_empty(&self) -> bool {
        let kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        kept.last.is_none() && !kept.busy && kept.next.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_at_home_is_asked() {
        for inner in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.1.1",
            "172.20.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:192.168.1.1",
            "2002:c0a8:101::1",
        ] {
            assert!(!is_public(inner.parse().unwrap()), "{inner}");
        }
        for outer in ["1.1.1.1", "2606:4700:4700::1111", "::ffff:8.8.8.8"] {
            assert!(is_public(outer.parse().unwrap()), "{outer}");
        }
        assert_eq!(public("http://127.0.0.1:9/a.png"), None);
        assert_eq!(public("http://localhost:9/a.png"), None);
        assert_eq!(public("file:///etc/passwd"), None);
    }

    #[test]
    fn a_site_that_had_enough_is_left_alone() {
        let url = "https://enough.invalid/a?b=c";
        assert!(!rests(url));
        rest(url, Some(60));
        assert!(rests(url) && rests("https://enough.invalid/other"));
        assert!(!rests("https://fine.invalid/"));
        assert_eq!(within(url, 1), None);
    }

    #[test]
    fn a_download_has_an_end() {
        let mut seen = Vec::new();
        let mut progress = |p| seen.push(p);
        let mut to = Vec::new();
        copy_bounded(&[0; 8][..], &mut to, Some(8), 8, &mut progress).unwrap();
        assert_eq!((to.len(), seen.last()), (8, Some(&1.0)));
        assert!(copy_bounded(&[0; 9][..], &mut to, None, 8, &mut |_| ()).is_err());
    }

    #[test]
    fn it_asks_once_and_keeps_the_answer() {
        let wire = Wire::<u32>::default();
        let long = Duration::from_secs(60);
        let wait = |of: &'static str, answer: Option<u32>| {
            for _ in 0..500 {
                let got = wire.poll(of, long, long, move || answer);
                if got.is_some() {
                    return got;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            None
        };
        assert_eq!(wait("a", Some(1)), Some(1));
        assert_eq!(wait("a", Some(2)), Some(1));
        assert_eq!(wait("b", Some(3)), Some(3));
    }

    #[test]
    fn a_slow_answer_to_an_old_question_is_thrown_away() {
        let wire = Wire::<u32>::default();
        let long = Duration::from_secs(60);
        let slow = || {
            std::thread::sleep(Duration::from_millis(120));
            Some(1)
        };
        assert_eq!(wire.poll("old", long, long, slow), None);
        assert_eq!(wire.poll("new", long, long, || None), None);
        // The new one does not wait for the old one.
        std::thread::sleep(Duration::from_millis(40));
        assert!(wire.is_empty());
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(wire.poll("new", long, long, || Some(9)), None);
        assert!(wire.is_empty());
    }
}
