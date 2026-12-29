//! One part of a video on its way through ffmpeg: a thread hands it the frames as they come from
//! the graphics card, and adds the sound once the picture is done.
use crate::{ffmpeg, job::Part};
use horizon_client_render::gfx::ExportFrame;
use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// How often the window sees how the video looks.
const PREVIEW_EVERY: Duration = Duration::from_millis(250);
const PREVIEW_WIDTH: u32 = 640;
/// Frames that may wait for ffmpeg.
const QUEUE: usize = 3;

/// A small picture of a frame, RGBA.
#[derive(Clone, Debug, PartialEq)]
pub struct Small {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    small: Mutex<Option<Small>>,
    /// Takes the frames' memory back.
    spare: Mutex<Option<SyncSender<Vec<u8>>>>,
}

pub struct Reel {
    shared: Arc<Shared>,
    done: Receiver<Result<(), String>>,
    worker: JoinHandle<()>,
}

struct Work {
    ffmpeg: PathBuf,
    part: Part,
    /// Of the video, and of what is rendered for it.
    frames: u32,
    rendered: u32,
    pcm: Option<PathBuf>,
    shared: Arc<Shared>,
}

impl Reel {
    /// Starts ffmpeg for `part`, a video of `frames` frames. The rendered ones go to the sender;
    /// the part is finished when it is dropped. `pcm` has its sound by then.
    pub fn start(
        ffmpeg: &Path,
        part: &Part,
        frames: u32,
        pcm: Option<PathBuf>,
    ) -> io::Result<(Self, SyncSender<ExportFrame>)> {
        let (send, receive) = mpsc::sync_channel(QUEUE);
        let (tell, done) = mpsc::channel();
        let shared = Arc::new(Shared::default());
        let work = Work {
            ffmpeg: ffmpeg.into(),
            part: part.clone(),
            frames,
            rendered: frames * part.settings.blur_samples,
            pcm,
            shared: shared.clone(),
        };
        let worker = std::thread::Builder::new()
            .name("vision-replay-ffmpeg".into())
            .spawn(move || {
                let _ = tell.send(work.run(&receive).map_err(|e| e.to_string()));
            })?;
        let reel = Self {
            shared,
            done,
            worker,
        };
        Ok((reel, send))
    }
    /// Where the memory of the frames goes once they are written.
    pub fn give_back_to(&self, spare: Option<SyncSender<Vec<u8>>>) {
        *lock(&self.shared.spare) = spare;
    }
    /// How the video looks now, if that is new.
    pub fn small(&self) -> Option<Small> {
        lock(&self.shared.small).take()
    }
    /// Whether the part is done, once it is.
    pub fn poll(&self) -> Option<Result<(), String>> {
        match self.done.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("the encoder stopped".into())),
        }
    }
    /// Stops ffmpeg and waits until nothing holds its files. The sender has to be gone.
    pub fn cancel(self) {
        self.shared.stop.store(true, Ordering::Release);
        let _ = self.worker.join();
    }
}

fn lock<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Work {
    fn stopped(&self) -> bool {
        self.shared.stop.load(Ordering::Acquire)
    }

    fn run(&self, frames: &Receiver<ExportFrame>) -> io::Result<()> {
        let file = &self.part.file;
        let (video, log) = (file.with_extension("video"), file.with_extension("log"));
        let args = ffmpeg::video_args(&self.part.settings, &video, self.frames);
        let mut child = ffmpeg::command(&self.ffmpeg, &args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(File::create(&log)?)
            .spawn()?;
        let written = self.write(frames, child.stdin.take());
        if written.is_err() || self.stopped() {
            // It may have ended by itself, and said why.
            let own = child.try_wait()?.is_some();
            let _ = child.kill();
            let _ = child.wait();
            return Err(match written {
                Err(e) if !own && e.kind() != io::ErrorKind::BrokenPipe => e,
                _ => said(&log),
            });
        }
        if !child.wait()?.success() {
            return Err(said(&log));
        }
        let pcm = self.pcm.as_deref();
        let args = ffmpeg::mux_args(&self.part.settings, &video, pcm, file, self.frames);
        let muxed = ffmpeg::command(&self.ffmpeg, &args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(&log)?)
            .status()?;
        if !muxed.success() {
            return Err(said(&log));
        }
        for done in [Some(video.as_path()), pcm, Some(log.as_path())] {
            let _ = done.map(fs::remove_file);
        }
        Ok(())
    }

    fn write(
        &self,
        frames: &Receiver<ExportFrame>,
        to: Option<std::process::ChildStdin>,
    ) -> io::Result<()> {
        let mut to = to.ok_or_else(|| io::Error::other("ffmpeg can't be written to"))?;
        let mut count = 0;
        let mut looked: Option<Instant> = None;
        for frame in frames {
            if self.stopped() {
                return Ok(());
            }
            to.write_all(&frame.rgb)?;
            count += 1;
            if self.part.settings.preview && looked.is_none_or(|l| l.elapsed() >= PREVIEW_EVERY) {
                looked = Some(Instant::now());
                *lock(&self.shared.small) = Some(small(frame.size, &frame.rgb));
            }
            if let Some(spare) = &*lock(&self.shared.spare) {
                let _ = spare.try_send(frame.rgb);
            }
        }
        if count != self.rendered && !self.stopped() {
            let all = self.rendered;
            return Err(io::Error::other(format!("only {count} of {all} frames")));
        }
        Ok(())
    }
}

/// The last ffmpeg wrote of what went wrong.
fn said(log: &Path) -> io::Error {
    let text = fs::read(log).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let last = text.lines().map(str::trim).rfind(|l| !l.is_empty());
    let last: String = last
        .unwrap_or("it gave no reason")
        .chars()
        .take(200)
        .collect();
    io::Error::other(format!("ffmpeg stopped: {last}"))
}

fn small([w, h]: [u32; 2], rgb: &[u8]) -> Small {
    let width = w.min(PREVIEW_WIDTH);
    let height = (h * width / w.max(1)).max(1);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (x, y) = (x * w / width, y * h / height);
            let at = (y * w + x) as usize * 3;
            rgba.extend_from_slice(rgb.get(at..at + 3).unwrap_or(&[0; 3]));
            rgba.push(255);
        }
    }
    Small {
        size: [width, height],
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{export::ExportSettings, timeline::Clip};

    #[test]
    fn a_preview_is_the_frame_made_small() {
        let (w, h) = (1280u32, 720u32);
        let rgb: Vec<u8> = (0..w * h)
            .flat_map(|i| [(i % w / 640) as u8 * 200, 7, 9])
            .collect();
        let s = small([w, h], &rgb);
        assert_eq!(s.size, [640, 360]);
        assert_eq!(s.rgba.len(), 640 * 360 * 4);
        assert_eq!(s.rgba[..4], [0, 7, 9, 255]);
        assert_eq!(s.rgba[639 * 4..640 * 4], [200, 7, 9, 255]);
        let own = small([2, 2], &[1; 12]);
        assert_eq!((own.size, own.rgba[0]), ([2, 2], 1));
    }

    #[test]
    fn without_ffmpeg_a_part_ends_with_a_reason() {
        let dir = tempfile::TempDir::new().unwrap();
        let part = Part {
            index: 0,
            clip: Clip::new("a", 0, 20),
            settings: ExportSettings::default(),
            file: dir.path().join("0.mp4"),
        };
        let (reel, frames) = Reel::start(&dir.path().join("none"), &part, 1, None).unwrap();
        drop(frames);
        let said = reel.done.recv().unwrap();
        assert!(said.is_err());
        reel.cancel();
    }
}
