//! The picture as H.264 and back, by ffmpeg, which runs beside the game with a lower priority. On
//! the graphics card where that can. What a friend sends is only ever read by ffmpeg, in a program
//! of its own.
use horizon_client_render::gfx::SharedFrame;
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

/// Neither side sends or takes more than this.
pub const MOST: [u32; 2] = [2560, 1080];
pub const MOST_FPS: u32 = 60;

/// Whether a picture of this size and speed is one of ours.
pub fn fine([w, h]: [u32; 2], fps: u32) -> bool {
    (64..=MOST[0]).contains(&w) && (64..=MOST[1]).contains(&h) && w % 2 == 0 && h % 2 == 0 && (1..=MOST_FPS).contains(&fps)
}

/// A picture of the game: rows of red, green, blue and alpha from the top.
pub trait Shot: Send {
    fn size(&self) -> [u32; 2];
    fn rows(&self, row: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()>;
}

impl Shot for SharedFrame {
    fn size(&self) -> [u32; 2] {
        SharedFrame::size(self)
    }
    fn rows(&self, row: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        SharedFrame::rows(self, row)
    }
}

/// An encoder of ffmpeg's: its name, what comes before the input, the filter and its options, with
/// `{b}` for the bits a second.
struct Encoder(&'static str, &'static str, &'static str, &'static str);

const ENCODERS: [Encoder; 7] = [
    Encoder("h264_nvenc", "", "format=nv12", "-preset p2 -tune ull -rc cbr -zerolatency 1 -delay 0 -bf 0 -b:v {b} -maxrate {b} -bufsize {b}"),
    Encoder("h264_amf", "", "format=nv12", "-usage ultralowlatency -quality speed -rc cbr -bf 0 -b:v {b} -maxrate {b}"),
    Encoder("h264_qsv", "", "format=nv12", "-preset veryfast -async_depth 1 -bf 0 -b:v {b} -maxrate {b}"),
    // Windows' own way to the card, which also works with an older driver.
    Encoder("h264_mf", "", "format=nv12", "-hw_encoding 1 -scenario display_remoting -rate_control cbr -b:v {b}"),
    Encoder("h264_vaapi", "-init_hw_device vaapi=va -filter_hw_device va", "format=nv12,hwupload", "-async_depth 1 -bf 0 -rc_mode VBR -b:v {b} -maxrate {b}"),
    Encoder("h264_videotoolbox", "", "format=nv12", "-realtime 1 -b:v {b}"),
    Encoder("libx264", "", "format=yuv420p", "-preset superfast -tune zerolatency -threads 4 -b:v {b} -maxrate {b} -bufsize {b}"),
];

/// Bits a second for a picture of this size and speed; `quality` 1 is the middle one.
pub fn bits([w, h]: [u32; 2], fps: u32, quality: f32) -> u32 {
    (f64::from(w * h * fps) * 0.145 * f64::from(quality)) as u32
}

fn ffmpeg(path: &Path, line: &str) -> Command {
    let mut command = Command::new(path);
    command.args(line.split_whitespace());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL: u32 = 0x4000;
        command.creation_flags(NO_WINDOW | BELOW_NORMAL);
    }
    command
}

fn works(path: &Path, Encoder(name, before, filter, options): &Encoder) -> bool {
    let options = options.replace("{b}", "1000000");
    let line = format!(
        "-nostdin -hide_banner -loglevel error {before} -f lavfi -i color=black:s=640x360:r=30 -frames:v 2 -vf {filter} -c:v {name} {options} -f null -"
    );
    let child = ffmpeg(path, &line).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = child else {
        return false;
    };
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

/// The first encoder that works here, looked for once for each ffmpeg.
fn encoder(path: &Path) -> Option<&'static Encoder> {
    static FOUND: Mutex<Vec<(PathBuf, Option<usize>)>> = Mutex::new(Vec::new());
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    let known = found.iter().find(|(of, _)| of == path).map(|(_, i)| *i);
    let index = known.unwrap_or_else(|| {
        let index = ENCODERS.iter().position(|e| works(path, e));
        log::info!("Live POV: encodes with {}", index.map_or("nothing", |i| ENCODERS[i].0));
        found.push((path.into(), index));
        index
    });
    index.map(|i| &ENCODERS[i])
}

/// A running ffmpeg. It ends with this.
pub struct Running {
    child: Child,
    pub input: Option<ChildStdin>,
}

impl Running {
    fn start(mut command: Command) -> io::Result<(Self, ChildStdout)> {
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (input, output) = (child.stdin.take(), child.stdout.take());
        let running = Self { child, input };
        Ok((running, output.ok_or_else(|| io::Error::other("ffmpeg has no output"))?))
    }
    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.input.as_mut().ok_or(io::ErrorKind::BrokenPipe)?.write_all(bytes)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.input = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Takes pictures of `size` and gives H.264.
pub fn encode(path: &Path, [w, h]: [u32; 2], fps: u32, bits: u32) -> io::Result<(Running, ChildStdout)> {
    let Encoder(name, before, filter, options) =
        encoder(path).ok_or_else(|| io::Error::other("nothing here can make a video"))?;
    let options = options.replace("{b}", &bits.to_string());
    Running::start(ffmpeg(path, &format!(
        "-hide_banner -loglevel error {before} -fflags nobuffer -f rawvideo -pix_fmt rgba -s {w}x{h} -r {fps} -i pipe:0 -an \
         -vf scale=in_range=pc:out_range=tv:out_color_matrix=bt709,{filter} -c:v {name} {options} -g {} \
         -colorspace bt709 -color_range tv -flush_packets 1 -f h264 pipe:1",
        fps * 5
    )))
}

/// Takes H.264 and gives pictures of `size`, whatever is in it.
pub fn decode(path: &Path, [w, h]: [u32; 2]) -> io::Result<(Running, ChildStdout)> {
    let most = MOST[0] * 1088;
    Running::start(ffmpeg(path, &format!(
        "-hide_banner -loglevel error -protocol_whitelist pipe -max_pixels {most} -flags low_delay -probesize 4096 \
         -analyzeduration 0 -threads 1 -f h264 -i pipe:0 -an \
         -vf scale={w}:{h}:in_range=tv:out_range=pc:in_color_matrix=bt709 -fps_mode passthrough -f rawvideo -pix_fmt rgba pipe:1"
    )))
}

/// Reads whole pictures of `size` until there are no more.
pub fn pictures(mut from: impl Read, [w, h]: [u32; 2], mut each: impl FnMut(Vec<u8>)) {
    loop {
        let mut pixels = vec![0; w as usize * h as usize * 4];
        if from.read_exact(&mut pixels).is_err() {
            return;
        }
        each(pixels);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// The ffmpeg on this computer, for tests that need one.
    pub fn tool() -> Option<PathBuf> {
        let name = format!("ffmpeg{}", std::env::consts::EXE_SUFFIX);
        let found = std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(&name)).find(|f| f.is_file());
        if found.is_none() {
            eprintln!("no ffmpeg here: skipped");
        }
        found
    }

    #[test]
    fn only_sizes_of_ours_are_taken() {
        assert!(fine([1280, 720], 30) && fine(MOST, MOST_FPS));
        assert!(!fine([1281, 720], 30) && !fine([40_000, 720], 30) && !fine([0, 0], 30) && !fine([1280, 720], 0));
        assert_eq!(bits([1280, 720], 30, 1.0) / 100_000, 40);
    }

    /// What goes in comes out the same, and soon.
    #[test]
    fn a_picture_survives_the_way() {
        let Some(path) = tool() else { return };
        let size = [640, 360];
        let (mut encoder, mut h264) = encode(&path, size, 30, 2_000_000).unwrap();
        let (mut decoder, raw) = decode(&path, size).unwrap();
        let (tell, seen) = channel();
        std::thread::spawn(move || pictures(raw, size, |pixels| drop(tell.send((Instant::now(), pixels)))));
        let input = decoder.input.take().unwrap();
        std::thread::spawn(move || io::copy(&mut h264, &mut { input }));
        // Grey pictures, each lighter than the last.
        let mut sent = Vec::new();
        for i in 0..90u8 {
            let level = 40 + i * 2;
            sent.push((Instant::now(), level));
            encoder.write(&[level, level, level, 255].repeat(640 * 360)).unwrap();
            std::thread::sleep(Duration::from_millis(33));
        }
        let (mut late, mut many) = (Vec::new(), 0);
        while let Ok((at, pixels)) = seen.recv_timeout(Duration::from_millis(500)) {
            let level = pixels[640 * 180 * 4 + 320 * 4];
            let (when, was) = *sent.iter().min_by_key(|(_, l)| l.abs_diff(level)).unwrap();
            assert!(was.abs_diff(level) <= 4, "{level} was never sent");
            late.push(at - when);
            many += 1;
        }
        late.sort();
        assert!(many >= 80, "{many}");
        eprintln!("{many} of 90 came; the middle one took {:?}, the slowest {:?}", late[late.len() / 2], late.last().unwrap());
    }
}
