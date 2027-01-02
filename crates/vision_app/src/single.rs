//! Only one launcher is open: a second start shows the first one's window and ends. The system
//! lets go of the lock when a launcher crashes, so the next start is an ordinary one.
use std::fs::File;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use iced::futures::{SinkExt, Stream};

/// A start after an update waits for the launcher that started it
pub const AGAIN: &str = "VISION_RESTARTED";

pub struct Only {
    /// Held until the launcher ends
    _lock: File,
    door: TcpListener,
}

static ONLY: Mutex<Option<Only>> = Mutex::new(None);

/// Whether this is the only launcher. If not, the other one was told to show itself
pub fn claim(folder: &Path) -> bool {
    let wait = std::env::var_os(AGAIN).map_or(Duration::ZERO, |_| Duration::from_secs(15));
    match open(folder, wait) {
        Ok(Some(only)) => {
            *ONLY.lock().unwrap_or_else(|err| err.into_inner()) = Some(only);
            true
        }
        Ok(None) => {
            if !knock(folder) {
                tracing::warn!("the launcher that is open did not answer");
            }
            false
        }
        // A folder that can't be written to is no reason not to open
        Err(err) => {
            tracing::warn!(%err, "could not look for another launcher");
            true
        }
    }
}

fn open(folder: &Path, wait: Duration) -> std::io::Result<Option<Only>> {
    std::fs::create_dir_all(folder)?;
    let lock = File::options().create(true).truncate(false).write(true).open(folder.join("launcher.lock"))?;
    let began = Instant::now();
    while lock.try_lock().is_err() {
        if began.elapsed() >= wait {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let word = uuid::Uuid::new_v4().simple().to_string();
    // Written beside it first, so that nobody reads half of it
    let fresh = folder.join("launcher.door.new");
    std::fs::write(&fresh, format!("{} {word}", door.local_addr()?.port()))?;
    std::fs::rename(fresh, folder.join("launcher.door"))?;
    Ok(Some(Only { _lock: lock, door }))
}

/// Asks the launcher that is open to show its window
fn knock(folder: &Path) -> bool {
    let began = Instant::now();
    // One that is just opening has no door yet
    while began.elapsed() < Duration::from_secs(4) {
        if let Ok(note) = std::fs::read_to_string(folder.join("launcher.door"))
            && let Some((port, word)) = note.split_once(' ')
            && let Ok(port) = port.parse::<u16>()
            && let Ok(mut to) = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        {
            let _ = to.set_read_timeout(Some(Duration::from_secs(1)));
            let mut answer = [0; 2];
            if to.write_all(word.as_bytes()).is_ok() && to.read_exact(&mut answer).is_ok() && &answer == b"ok" {
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// Whether `from` knows the word behind the door
fn is_ours(from: &mut TcpStream, word: &str) -> bool {
    let _ = from.set_read_timeout(Some(Duration::from_millis(500)));
    let mut said = vec![0; word.len()];
    from.read_exact(&mut said).is_ok() && said == word.as_bytes() && from.write_all(b"ok").is_ok()
}

/// One item for every time somebody starts Vision again
pub fn knocks(folder: &Path) -> impl Stream<Item = ()> + use<> {
    let note = std::fs::read_to_string(folder.join("launcher.door")).unwrap_or_default();
    let word = note.split_once(' ').map(|(_, word)| word.to_owned()).unwrap_or_default();
    let door = ONLY.lock().ok().and_then(|only| only.as_ref()?.door.try_clone().ok());
    iced::stream::channel(4, async move |mut out| {
        let Some(door) = door.filter(|_| !word.is_empty()) else {
            return std::future::pending().await;
        };
        let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
        std::thread::spawn(move || {
            for mut from in door.incoming().flatten() {
                if is_ours(&mut from, &word) && tell.send(()).is_err() {
                    return;
                }
            }
        });
        while told.recv().await.is_some() {
            if out.send(()).await.is_err() {
                return;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_launcher_finds_the_first() {
        let dir = std::env::temp_dir().join(format!("vision-single-{}", std::process::id()));
        // Many at once: one gets in
        let tries: Vec<_> = (0..8)
            .map(|_| {
                let dir = dir.clone();
                std::thread::spawn(move || open(&dir, Duration::ZERO).unwrap())
            })
            .collect();
        let mut in_it: Vec<Only> = tries.into_iter().filter_map(|t| t.join().unwrap()).collect();
        assert_eq!(in_it.len(), 1);
        let only = in_it.pop().unwrap();
        let word = std::fs::read_to_string(dir.join("launcher.door")).unwrap();
        let word = word.split_once(' ').unwrap().1.to_owned();
        let door = only.door.try_clone().unwrap();
        let first = std::thread::spawn(move || {
            let (mut stranger, _) = door.accept().unwrap();
            assert!(!is_ours(&mut stranger, &word));
            let (mut from, _) = door.accept().unwrap();
            is_ours(&mut from, &word)
        });
        let port = only.door.local_addr().unwrap().port();
        let mut stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stranger.write_all(&[b'x'; 32]).unwrap();
        assert!(knock(&dir) && first.join().unwrap());
        // It ended, also by a crash: the next one opens as usual
        drop(only);
        assert!(open(&dir, Duration::ZERO).unwrap().is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
