//! What goes over the way once it is there: one side sends its picture, the other shows it and
//! says how much arrived. Pictures are left out before they are encoded while the other side is
//! behind, so it never gets further behind than about half a second.
use crate::{
    link::Link,
    video::{self, Running, Shot},
};
use horizon_friends::crypto::Frame;
use serde_json::{Value as Json, json};
use std::{
    io::{self, Read},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc::{Receiver, RecvTimeoutError},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// A running way, as the rest of the game sees it.
#[derive(Default)]
pub struct Live {
    over: AtomicBool,
    sent: AtomicU64,
    got: AtomicU64,
    close: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    /// The newest picture that came, until it is taken.
    picture: Mutex<Option<([u32; 2], Vec<u8>)>>,
    pub pictures: AtomicU64,
}

impl Live {
    pub fn end(&self) {
        self.over.store(true, Relaxed);
        if let Some(close) = &*self.close.lock().unwrap_or_else(|e| e.into_inner()) {
            close();
        }
    }
    pub fn is_over(&self) -> bool {
        self.over.load(Relaxed)
    }
    pub fn flag(&self) -> &AtomicBool {
        &self.over
    }
    pub fn take(&self) -> Option<([u32; 2], Vec<u8>)> {
        self.picture.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
    fn hold(&self, close: Box<dyn Fn() + Send + Sync>) {
        *self.close.lock().unwrap_or_else(|e| e.into_inner()) = Some(close);
        // It may have been ended while the way was looked for.
        if self.is_over() {
            self.end();
        }
    }
}

/// How the picture is sent.
#[derive(Clone, Copy, Debug)]
pub struct Sending {
    pub fps: u32,
    pub quality: f32,
    /// Bits a second it never goes over.
    pub most: u32,
}

/// How often something is sent at least, so that the other side knows this one is there.
const ALIVE: Duration = Duration::from_secs(3);

fn say(json: &Json) -> Vec<u8> {
    json.to_string().into_bytes()
}

/// Sends what comes from `shots` until one of the two ends it. Why it ended, when it wasn't this side.
pub fn send<S: Shot>(link: Link, tool: &Path, sending: Sending, shots: &Receiver<S>, live: &Arc<Live>) -> Result<(), String> {
    let Link { mut read, write, close, port, .. } = link;
    live.hold(close);
    let write = Arc::new(Mutex::new(write));
    let heard = live.clone();
    let hear = std::thread::Builder::new().name("vision-pov-hear".into()).spawn(move || {
        while let Ok(Some(Frame::Control(bytes))) = read.read_frame() {
            let got = serde_json::from_slice::<Json>(&bytes).ok().and_then(|j| j["got"].as_u64());
            heard.got.fetch_max(got.unwrap_or_default(), Relaxed);
        }
        heard.end();
    });
    hear.map_err(|e| e.to_string())?;
    let mut encoder: Option<([u32; 2], Running, JoinHandle<()>, u64)> = None;
    let mut said = Instant::now();
    let mut result = Ok(());
    while !live.is_over() {
        if said.elapsed() > ALIVE {
            said = Instant::now();
            if write.lock().unwrap_or_else(|e| e.into_inner()).write_control(&say(&json!({"here": true}))).is_err() {
                break;
            }
        }
        let shot = match shots.recv_timeout(Duration::from_millis(200)) {
            Ok(shot) => shot,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let size = shot.size();
        if encoder.as_ref().is_none_or(|e| e.0 != size) {
            if let Some((_, running, thread, _)) = encoder.take() {
                drop(running);
                let _ = thread.join();
            }
            if !video::fine(size, sending.fps) {
                continue;
            }
            let bits = video::bits(size, sending.fps, sending.quality).min(sending.most);
            let (running, mut h264) = match video::encode(tool, size, sending.fps, bits) {
                Ok(made) => made,
                Err(error) => {
                    result = Err(format!("The video can't be made: {error}"));
                    break;
                }
            };
            let start = json!({"size": size, "fps": sending.fps});
            if write.lock().unwrap_or_else(|e| e.into_inner()).write_control(&say(&start)).is_err() {
                break;
            }
            let (write, out) = (write.clone(), live.clone());
            let carry = move || {
                let mut piece = vec![0; 16 * 1024];
                while let Ok(n @ 1..) = h264.read(&mut piece) {
                    if write.lock().unwrap_or_else(|e| e.into_inner()).write_data(&piece[..n]).is_err() {
                        out.end();
                        break;
                    }
                    out.sent.fetch_add(n as u64, Relaxed);
                }
            };
            let Ok(thread) = std::thread::Builder::new().name("vision-pov-send".into()).spawn(carry) else { break };
            // Half a second of it may be on the way.
            encoder = Some((size, running, thread, u64::from(bits / 16).max(48 * 1024)));
        }
        let Some((_, running, _, most)) = &mut encoder else { continue };
        if live.sent.load(Relaxed).saturating_sub(live.got.load(Relaxed)) > *most {
            continue;
        }
        // Many small writes would cost more than the copy.
        let mut all = Vec::with_capacity(size[0] as usize * size[1] as usize * 4);
        let copied = shot.rows(&mut |row| {
            all.extend_from_slice(row);
            Ok(())
        });
        drop(shot);
        if copied.and_then(|()| running.write(&all)).is_err() {
            result = Err("The video encoder stopped.".into());
            break;
        }
        live.pictures.fetch_add(1, Relaxed);
    }
    live.end();
    drop(encoder);
    drop(port);
    result
}

/// Shows what comes until one of the two ends it.
pub fn watch(link: Link, tool: &Path, live: &Arc<Live>) -> Result<(), String> {
    let Link { mut read, mut write, close, port, .. } = link;
    live.hold(close);
    let mut decoder: Option<Running> = None;
    let (mut got, mut told) = (0u64, Instant::now());
    let mut result = Ok(());
    while !live.is_over() {
        match read.read_frame() {
            Ok(Some(Frame::Control(bytes))) => {
                let json: Json = serde_json::from_slice(&bytes).unwrap_or_default();
                let side = |i: usize| json["size"][i].as_u64().and_then(|v| u32::try_from(v).ok());
                let fps = json["fps"].as_u64().and_then(|v| u32::try_from(v).ok());
                if let (Some(w), Some(h), Some(fps)) = (side(0), side(1), fps) {
                    drop(decoder.take());
                    if !video::fine([w, h], fps) {
                        result = Err("They sent something that is no picture.".into());
                        break;
                    }
                    match start(tool, [w, h], live) {
                        Ok(running) => decoder = Some(running),
                        Err(error) => {
                            result = Err(format!("The video can't be shown: {error}"));
                            break;
                        }
                    }
                }
                // An answer to every sign of life, or the other side would think this one gone.
                told = Instant::now();
                if write.write_control(&say(&json!({"got": got}))).is_err() {
                    break;
                }
            }
            Ok(Some(Frame::Data(bytes))) => {
                got += bytes.len() as u64;
                if let Some(running) = &mut decoder
                    && running.write(&bytes).is_err()
                {
                    result = Err("The video decoder stopped.".into());
                    break;
                }
                if told.elapsed() > Duration::from_millis(60) {
                    told = Instant::now();
                    if write.write_control(&say(&json!({"got": got}))).is_err() {
                        break;
                    }
                }
            }
            Ok(None) | Err(_) => break,
        }
    }
    live.end();
    drop(port);
    result
}

fn start(tool: &Path, size: [u32; 2], live: &Arc<Live>) -> io::Result<Running> {
    let (running, raw) = video::decode(tool, size)?;
    let live = live.clone();
    std::thread::Builder::new().name("vision-pov-show".into()).spawn(move || {
        video::pictures(raw, size, |pixels| {
            *live.picture.lock().unwrap_or_else(|e| e.into_inner()) = Some((size, pixels));
            live.pictures.fetch_add(1, Relaxed);
        });
    })?;
    Ok(running)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    struct Plain([u32; 2], u8);
    impl Shot for Plain {
        fn size(&self) -> [u32; 2] {
            self.0
        }
        fn rows(&self, row: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
            let line = [self.1, self.1, self.1, 255].repeat(self.0[0] as usize);
            (0..self.0[1]).try_for_each(|_| row(&line))
        }
    }

    /// A whole one: two ends, a real way between them, ffmpeg on both sides, another window size
    /// in the middle of it, and an end.
    #[test]
    fn a_picture_goes_from_one_to_the_other() {
        let Some(tool) = video::tests::tool() else { return };
        if horizon_friends::reach::interface_addresses(false).is_empty() {
            return;
        }
        let (host, guest) = crate::link::tests::pair();
        let (sender, watcher) = (Arc::new(Live::default()), Arc::new(Live::default()));
        let (out, shots) = sync_channel(2);
        let (path, live) = (tool.clone(), sender.clone());
        let sends = std::thread::spawn(move || send(host, &path, Sending { fps: 30, quality: 1.0, most: u32::MAX }, &shots, &live));
        let live = watcher.clone();
        let shows = std::thread::spawn(move || watch(guest, &tool, &live));
        for size in [[640, 360], [480, 360]] {
            let mut seen = None;
            for i in 0..200 {
                let _ = out.try_send(Plain(size, 100 + (i % 50)));
                std::thread::sleep(Duration::from_millis(33));
                seen = watcher.take().filter(|(of, _)| *of == size).or(seen);
                if seen.is_some() && i > 45 {
                    break;
                }
            }
            let (_, pixels) = seen.expect("a picture of this size");
            assert!((90..165).contains(&pixels[pixels.len() / 2]), "{}", pixels[pixels.len() / 2]);
        }
        eprintln!("{} sent, {} shown", sender.pictures.load(Relaxed), watcher.pictures.load(Relaxed));
        // How many there are depends on how busy the computer is; most of them have to arrive.
        let (all, came) = (sender.pictures.load(Relaxed), watcher.pictures.load(Relaxed));
        assert!(came >= 15 && came * 10 >= all * 6, "{came} of {all}");
        watcher.end();
        assert_eq!(shows.join().unwrap(), Ok(()));
        assert_eq!(sends.join().unwrap(), Ok(()));
        assert!(sender.is_over());
    }
}
