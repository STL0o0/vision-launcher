//! What some widgets and mods ask the internet for, each on a thread of its own and never twice at
//! once. Nothing is asked before one that needs it is on.
#![forbid(unsafe_code)]
use std::{
    io::Read,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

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

/// Sends a form, for something the player asked to send.
pub fn post_form(url: &str, fields: &[(&str, &str)]) -> Option<serde_json::Value> {
    let answer = agent().post(url).send_form(fields);
    serde_json::from_slice(&body(url, answer)?).ok()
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
    if let Err(e) = &answer {
        // The address may hold where the player lives.
        let host = url.split('/').nth(2).unwrap_or_default();
        let why = match e {
            ureq::Error::Status(code, _) => format!("it answered {code}"),
            ureq::Error::Transport(t) => t.kind().to_string(),
        };
        log::warn!("nothing from {host}: {why}");
    }
    let mut bytes = Vec::new();
    let mut body = answer.ok()?.into_reader().take(MOST);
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
        }
        let due = kept.next.is_none_or(|next| Instant::now() >= next);
        if due && !kept.busy {
            kept.busy = true;
            let (slot, of) = (self.kept.clone(), of.to_owned());
            let run = move || {
                let answer = ask();
                let mut kept = slot.lock().unwrap_or_else(|e| e.into_inner());
                kept.busy = false;
                if kept.of != of {
                    return;
                }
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
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
