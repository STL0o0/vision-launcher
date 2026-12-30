//! PulseAudio, or PipeWire in its place: `pactl` names every program's stream, and `parec` lets
//! one be measured. Both come with either of them on nearly every desktop.
use std::{
    collections::HashMap,
    io::Read,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

/// How often the streams are listed.
const LOOK: Duration = Duration::from_secs(1);
/// Of 32767; quieter is a program that keeps its line open and says nothing (-60 dB).
const HEARD: u16 = 33;

#[derive(Default)]
pub(crate) struct Ears {
    streams: HashMap<u32, Meter>,
    looked: Option<Instant>,
    /// Without `pactl` nothing is known, and it isn't tried again.
    deaf: bool,
}

/// A `parec` on one stream, and the loudest it was since last asked.
struct Meter {
    child: Child,
    peak: Arc<AtomicU32>,
}

impl Drop for Meter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Meter {
    fn new(stream: u32) -> std::io::Result<Self> {
        let mut child = Command::new("parec")
            .arg(format!("--monitor-stream={stream}"))
            .args(["--raw", "--format=s16le", "--rate=8000", "--channels=1"])
            .args(["--latency-msec=100", "--client-name=Vision"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let peak = Arc::new(AtomicU32::new(0));
        if let Some(mut sound) = child.stdout.take() {
            let peak = peak.clone();
            // It ends with its `parec`.
            std::thread::Builder::new().name("vision-meter".into()).spawn(move || {
                let mut bytes = [0; 1600];
                while let Ok(read @ 1..) = sound.read(&mut bytes) {
                    peak.fetch_max(u32::from(loudest(&bytes[..read])), Relaxed);
                }
            })?;
        }
        Ok(Self { child, peak })
    }
}

/// The highest of the samples.
fn loudest(bytes: &[u8]) -> u16 {
    let samples = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]));
    samples.map(i16::unsigned_abs).max().unwrap_or(0)
}

impl Ears {
    /// Whether another program makes a sound right now.
    pub fn hear(&mut self) -> bool {
        if !self.deaf && self.looked.is_none_or(|at| at.elapsed() >= LOOK) {
            self.looked = Some(Instant::now());
            let said = Command::new("pactl")
                .args(["list", "sink-inputs"])
                .env("LC_ALL", "C")
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output();
            match said {
                Ok(said) => self.follow(&others(
                    &String::from_utf8_lossy(&said.stdout),
                    std::process::id(),
                )),
                Err(e) => {
                    self.deaf = true;
                    log::warn!("the music won't stop for other programs, `pactl` is missing: {e}");
                }
            }
        }
        let heard = self.streams.values().map(|m| m.peak.swap(0, Relaxed));
        // Every one is asked, so that none tells of long ago next time.
        heard.fold(0, u32::max) > u32::from(HEARD)
    }

    fn follow(&mut self, streams: &[u32]) {
        self.streams.retain(|stream, _| streams.contains(stream));
        for &stream in streams {
            if !self.streams.contains_key(&stream)
                && let Ok(meter) = Meter::new(stream)
            {
                self.streams.insert(stream, meter);
            }
        }
    }
}

/// The streams in what `pactl list sink-inputs` says that play, unmuted, for another program.
fn others(said: &str, own: u32) -> Vec<u32> {
    let own = format!("application.process.id = \"{own}\"");
    let streams = said.split("Sink Input #").skip(1);
    let playing = streams.filter(|text| {
        let has = |line: &str| text.lines().any(|l| l.trim() == line);
        !has("Corked: yes") && !has("Mute: yes") && !has(&own)
    });
    playing
        .filter_map(|text| text.lines().next()?.trim().parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_that_play_for_others_are_found() {
        let one = |id: u32, corked: &str, mute: &str, pid: u32| {
            format!(
                "Sink Input #{id}\n\tDriver: PipeWire\n\tCorked: {corked}\n\tMute: {mute}\n\
                 \tProperties:\n\t\tapplication.process.id = \"{pid}\"\n\n"
            )
        };
        let said = [
            one(7, "no", "no", 100),
            one(8, "yes", "no", 100),
            one(9, "no", "yes", 100),
            one(10, "no", "no", 42),
            one(11, "no", "no", 420),
        ]
        .concat();
        assert_eq!(others(&said, 42), [7, 11]);
        assert!(others("", 42).is_empty());
    }

    #[test]
    fn the_loudest_sample_counts() {
        assert_eq!(loudest(&[]), 0);
        assert_eq!(loudest(&[1, 0, 0x00, 0x80, 5]), 32768);
    }
}
