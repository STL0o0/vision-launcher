//! Chats saved for the next time: a file for each account and place, a message on each line. One
//! thread writes and reads them, so what was said last is there when a chat is asked for.
use horizon_client_render::{
    chat::{ChatSource, tweaks::Kept},
    text::Text,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, channel},
};

/// The folder in Vision's.
const FOLDER: &str = "chat";

enum Ask {
    Add(PathBuf, Vec<Kept>),
    /// The last so many of a file.
    Read(PathBuf, usize, Sender<Vec<Kept>>),
    /// All of a folder.
    Forget(PathBuf),
}

/// The thread's other end. Without one nothing is saved.
#[derive(Default)]
pub struct History {
    asks: Option<Sender<Ask>>,
}

impl History {
    fn ask(&mut self, ask: Ask) {
        let asks = self.asks.get_or_insert_with(|| {
            let (asks, todo) = channel();
            let run = move || todo.into_iter().for_each(work);
            let thread = std::thread::Builder::new().name("vision-chat".into());
            if let Err(e) = thread.spawn(run) {
                log::warn!("Vision: chats are not saved: {e}");
            }
            asks
        });
        let _ = asks.send(ask);
    }

    pub fn add(&mut self, file: &Path, messages: Vec<Kept>) {
        self.ask(Ask::Add(file.to_owned(), messages));
    }

    /// The last `most` messages of `file`, oldest first, once they are there.
    pub fn read(&mut self, file: &Path, most: usize) -> Receiver<Vec<Kept>> {
        let (to, from) = channel();
        self.ask(Ask::Read(file.to_owned(), most, to));
        from
    }

    /// Deletes every saved chat under Vision's `folder`.
    pub fn forget(&mut self, folder: &Path) {
        self.ask(Ask::Forget(folder.join(FOLDER)));
    }
}

fn work(ask: Ask) {
    let (file, done) = match ask {
        Ask::Add(file, messages) => {
            let done = add(&file, &messages);
            (file, done)
        }
        Ask::Read(file, most, to) => {
            let found = read(&file, most);
            let done = found.map(|messages| drop(to.send(messages)));
            (file, done)
        }
        Ask::Forget(folder) => {
            let done = fs::remove_dir_all(&folder);
            (folder, done)
        }
    };
    if let Err(e) = done
        && e.kind() != io::ErrorKind::NotFound
    {
        log::warn!("Vision: {}: {e}", file.display());
    }
}

fn add(file: &Path, messages: &[Kept]) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut to = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?;
    to.write_all(written(messages).as_bytes())
}

fn written(messages: &[Kept]) -> String {
    messages.iter().fold(String::new(), |all, kept| {
        let source = match kept.source {
            ChatSource::Player => "p",
            ChatSource::Server => "s",
            ChatSource::Client => "c",
        };
        all + &json!([kept.at, source, kept.content.component()]).to_string() + "\n"
    })
}

fn understood(line: &str) -> Option<Kept> {
    let Value::Array(parts) = serde_json::from_str(line).ok()? else {
        return None;
    };
    let [at, source, content] = <[Value; 3]>::try_from(parts).ok()?;
    Some(Kept {
        at: at.as_i64()?,
        source: match source.as_str()? {
            "p" => ChatSource::Player,
            "s" => ChatSource::Server,
            _ => ChatSource::Client,
        },
        content: Text::from(content),
    })
}

fn read(file: &Path, most: usize) -> io::Result<Vec<Kept>> {
    let text = fs::read_to_string(file)?;
    let lines: Vec<&str> = text.lines().collect();
    let last = &lines[lines.len().saturating_sub(most)..];
    if lines.len() > 2 * most {
        // Written beside it first: a full disk loses nothing.
        let new = file.with_extension("new");
        fs::write(&new, last.join("\n") + "\n")?;
        fs::rename(&new, file)?;
    }
    // (A line half written when the game ended is left out.)
    Ok(last.iter().filter_map(|line| understood(line)).collect())
}

/// Where the chat of `place` is saved: a world's folder or a server's address, or one for all.
pub fn file(folder: &Path, account: &str, place: Option<&crate::crash::Place>) -> PathBuf {
    use crate::crash::Place;
    let name = match place {
        None => "all".to_owned(),
        Some(Place::World(name)) => format!("w-{}", plain(name)),
        Some(Place::Server(name)) => format!("s-{}", plain(&name.to_lowercase())),
    };
    let account = plain(account);
    folder
        .join(FOLDER)
        .join(account)
        .join(format!("{name}.jsonl"))
}

/// `name` as part of a file's. Two that differ stay different.
fn plain(name: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for c in name.chars() {
        match c {
            'a'..='z' | '0'..='9' | '-' => out.push(c),
            // Some systems take two that differ in their case for the same.
            c => {
                let _ = write!(out, "_{:x}_", c as u32);
            }
        }
    }
    // File names end somewhere: the first of a long one, and a number for the rest.
    if out.len() > 100 {
        let sum = out.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, b| {
            (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        out.truncate(100);
        let _ = write!(out, "+{sum:x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crash::Place;

    fn kept(at: i64, text: &str) -> Kept {
        Kept {
            at,
            source: ChatSource::Player,
            content: Text::legacy(text),
        }
    }

    #[test]
    fn messages_come_back_as_they_were_and_the_file_stays_small() {
        let folder = std::env::temp_dir().join(format!("vision-chat-{}", std::process::id()));
        let place = Place::Server("Play.Example.net:25565".into());
        let file = file(&folder, "a-b", Some(&place));
        let mut history = History::default();
        let all: Vec<Kept> = (0..25)
            .map(|i| kept(i, &format!("\u{a7}c{i} \"x\"")))
            .collect();
        for part in all.chunks(10) {
            history.add(&file, part.to_vec());
        }
        let got = history.read(&file, 100).recv().unwrap();
        assert_eq!(got.len(), 25);
        for (got, was) in got.iter().zip(&all) {
            assert_eq!((got.at, got.source), (was.at, was.source));
            assert_eq!(got.content.plain(), was.content.plain());
        }
        assert_eq!(history.read(&file, 10).recv().unwrap()[0].at, 15);
        let mut half = fs::OpenOptions::new().append(true).open(&file).unwrap();
        half.write_all(b"[1,\"p\",{\"te").unwrap();
        drop(half);
        let got = history.read(&file, 100).recv().unwrap();
        assert_eq!(
            got.len(),
            10,
            "cut to what was asked for, the half line left out"
        );
        history.forget(&folder);
        assert!(history.read(&file, 10).recv().is_err());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn each_place_has_a_file_of_its_own() {
        let name = |place: Option<Place>| {
            let file = file(Path::new("v"), "id", place.as_ref());
            file.file_name().unwrap().to_str().unwrap().to_owned()
        };
        assert_eq!(name(None), "all.jsonl");
        assert_eq!(
            name(Some(Place::World("my world".into()))),
            "w-my_20_world.jsonl"
        );
        assert_eq!(
            name(Some(Place::Server("A.b:1".into()))),
            "s-a_2e_b_3a_1.jsonl"
        );
        let long = |end: &str| name(Some(Place::World("x".repeat(300) + end)));
        assert_ne!(long("a"), long("b"));
        assert!(long("a").len() < 150);
        let up = name(Some(Place::World("../..".into())));
        assert_eq!(up.matches('.').count(), 1);
        assert!(!up.contains('/'));
    }
}
