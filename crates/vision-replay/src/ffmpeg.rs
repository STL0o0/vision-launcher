//! ffmpeg: what it is told, and where it comes from. The one the player has is used when it can
//! encode on the graphics card, and one of a pinned build is installed otherwise.
use crate::export::{AUDIO_SAMPLE_RATE, ExportSettings, fade_frames};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use vision_config::choice;

choice! {
    pub enum Container { Mp4 "mp4" "MP4", Mkv "mkv" "MKV", Mov "mov" "MOV", Webm "webm" "WebM" }
}

impl Container {
    pub fn extension(self) -> &'static str {
        self.id()
    }
    const fn muxer(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "matroska",
            Self::Mov => "mov",
            Self::Webm => "webm",
        }
    }
    const fn audio_codec(self) -> &'static str {
        match self {
            Self::Webm => "libopus",
            _ => "aac",
        }
    }
}

choice! {
    pub enum ColorFormat {
        Yuv420 "yuv420" "4:2:0 8-bit", Yuv422 "yuv422" "4:2:2 8-bit", Yuv444 "yuv444" "4:4:4 8-bit",
        Yuv420Ten "yuv420_10" "4:2:0 10-bit", Yuv422Ten "yuv422_10" "4:2:2 10-bit",
        Yuv444Ten "yuv444_10" "4:4:4 10-bit",
    }
}

impl ColorFormat {
    pub const fn pixel_format(self) -> &'static str {
        match self {
            Self::Yuv420 => "yuv420p",
            Self::Yuv422 => "yuv422p",
            Self::Yuv444 => "yuv444p",
            Self::Yuv420Ten => "yuv420p10le",
            Self::Yuv422Ten => "yuv422p10le",
            Self::Yuv444Ten => "yuv444p10le",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
    Vp9,
    ProRes,
    Ffv1,
}

impl Codec {
    pub const fn containers(self) -> &'static [Container] {
        use Container::{Mkv, Mov, Mp4, Webm};
        match self {
            Self::H264 | Self::Hevc => &[Mp4, Mkv, Mov],
            Self::Av1 | Self::Vp9 => &[Mp4, Mkv, Webm],
            Self::ProRes => &[Mkv, Mov],
            Self::Ffv1 => &[Mkv],
        }
    }
}

choice! {
    pub enum VideoEncoder {
        X264 "x264" "H.264 (x264)", X265 "x265" "HEVC (x265)", SvtAv1 "svt_av1" "AV1 (SVT-AV1)",
        Vp9 "vp9" "VP9", NvencH264 "nvenc_h264" "H.264 (NVENC)", NvencHevc "nvenc_hevc" "HEVC (NVENC)",
        NvencAv1 "nvenc_av1" "AV1 (NVENC)", AmfH264 "amf_h264" "H.264 (AMF)",
        AmfHevc "amf_hevc" "HEVC (AMF)", QsvH264 "qsv_h264" "H.264 (Quick Sync)",
        QsvHevc "qsv_hevc" "HEVC (Quick Sync)", VaapiH264 "vaapi_h264" "H.264 (VAAPI)",
        VaapiHevc "vaapi_hevc" "HEVC (VAAPI)",
        VideoToolboxH264 "videotoolbox_h264" "H.264 (VideoToolbox)",
        VideoToolboxHevc "videotoolbox_hevc" "HEVC (VideoToolbox)",
        VaapiAv1 "vaapi_av1" "AV1 (VAAPI)", ProRes "prores" "ProRes", Ffv1 "ffv1" "FFV1",
    }
}

/// How ffmpeg is asked for one of them.
pub struct Encoder {
    pub name: &'static str,
    pub codec: Codec,
    quality: &'static str,
    pub formats: &'static [ColorFormat],
    /// Empty when it can't aim for a size.
    bitrate: &'static str,
}

const PLAIN_BITRATE: &str = "-b:v {b} -maxrate {b} -bufsize {b2}";
const VBR_BITRATE: &str = "-rc vbr -b:v {b} -maxrate {b} -bufsize {b2}";
const VAAPI_BITRATE: &str = "-rc_mode VBR -b:v {b} -maxrate {b} -bufsize {b2}";
const AMF_BITRATE: &str = "-rc vbr_peak -b:v {b} -maxrate {b}";

impl VideoEncoder {
    pub const fn spec(self) -> Encoder {
        use ColorFormat::{Yuv420, Yuv420Ten, Yuv422, Yuv422Ten, Yuv444, Yuv444Ten};
        const ALL: &[ColorFormat] = &[Yuv420, Yuv422, Yuv444, Yuv420Ten, Yuv422Ten, Yuv444Ten];
        const ONE: &[ColorFormat] = &[Yuv420];
        const TWO: &[ColorFormat] = &[Yuv420, Yuv420Ten];
        const NVENC: &str = "-rc vbr -cq {q} -b:v 0";
        const CQP: &str = "-rc_mode CQP -qp {q}";
        let (name, codec, quality, formats, bitrate) = match self {
            Self::X264 => ("libx264", Codec::H264, "-crf {q}", ALL, PLAIN_BITRATE),
            Self::X265 => ("libx265", Codec::Hevc, "-crf {q}", ALL, PLAIN_BITRATE),
            Self::SvtAv1 => ("libsvtav1", Codec::Av1, "-crf {q}", TWO, PLAIN_BITRATE),
            Self::Vp9 => (
                "libvpx-vp9",
                Codec::Vp9,
                "-crf {q} -b:v 0",
                ALL,
                PLAIN_BITRATE,
            ),
            Self::NvencH264 => {
                const F: &[ColorFormat] = &[Yuv420, Yuv444];
                ("h264_nvenc", Codec::H264, NVENC, F, VBR_BITRATE)
            }
            Self::NvencHevc => {
                const F: &[ColorFormat] = &[Yuv420, Yuv420Ten, Yuv444];
                ("hevc_nvenc", Codec::Hevc, NVENC, F, VBR_BITRATE)
            }
            Self::NvencAv1 => ("av1_nvenc", Codec::Av1, NVENC, TWO, VBR_BITRATE),
            Self::AmfH264 => {
                const Q: &str = "-rc cqp -qp_i {q} -qp_p {q} -qp_b {q}";
                ("h264_amf", Codec::H264, Q, ONE, AMF_BITRATE)
            }
            Self::AmfHevc => {
                const Q: &str = "-rc cqp -qp_i {q} -qp_p {q}";
                ("hevc_amf", Codec::Hevc, Q, TWO, AMF_BITRATE)
            }
            Self::QsvH264 => (
                "h264_qsv",
                Codec::H264,
                "-global_quality {q}",
                ONE,
                PLAIN_BITRATE,
            ),
            Self::QsvHevc => (
                "hevc_qsv",
                Codec::Hevc,
                "-global_quality {q}",
                TWO,
                PLAIN_BITRATE,
            ),
            Self::VaapiH264 => ("h264_vaapi", Codec::H264, CQP, ONE, VAAPI_BITRATE),
            Self::VaapiHevc => ("hevc_vaapi", Codec::Hevc, CQP, TWO, VAAPI_BITRATE),
            Self::VideoToolboxH264 => (
                "h264_videotoolbox",
                Codec::H264,
                "-q:v {vtq}",
                ONE,
                PLAIN_BITRATE,
            ),
            Self::VideoToolboxHevc => {
                const B: &str = "-b:v {b} -maxrate {b} -bufsize {b2} -tag:v hvc1";
                (
                    "hevc_videotoolbox",
                    Codec::Hevc,
                    "-q:v {vtq} -tag:v hvc1",
                    ONE,
                    B,
                )
            }
            Self::VaapiAv1 => (
                "av1_vaapi",
                Codec::Av1,
                "-rc_mode CQP -qp {qindex}",
                TWO,
                VAAPI_BITRATE,
            ),
            Self::ProRes => (
                "prores_ks",
                Codec::ProRes,
                "",
                &[Yuv422Ten, Yuv444Ten] as _,
                "",
            ),
            Self::Ffv1 => ("ffv1", Codec::Ffv1, "", ALL, ""),
        };
        Encoder {
            name,
            codec,
            quality,
            formats,
            bitrate,
        }
    }
    pub const fn aims(self) -> bool {
        !self.spec().bitrate.is_empty()
    }
    const fn vaapi(self) -> bool {
        matches!(self, Self::VaapiH264 | Self::VaapiHevc | Self::VaapiAv1)
    }
    const fn hardware(self) -> bool {
        !matches!(
            self,
            Self::X264 | Self::X265 | Self::SvtAv1 | Self::Vp9 | Self::ProRes | Self::Ffv1
        )
    }
}

/// Why these three don't go together.
pub fn format_problem(
    encoder: VideoEncoder,
    container: Container,
    format: ColorFormat,
    targets_size: bool,
) -> Option<String> {
    let spec = encoder.spec();
    if !spec.codec.containers().contains(&container) {
        let to = container.extension();
        return Some(format!("{} cannot be saved as {to}", spec.name));
    }
    if !spec.formats.contains(&format) {
        let format = format.pixel_format();
        return Some(format!("{} does not support {format}", spec.name));
    }
    (targets_size && !encoder.aims()).then(|| {
        let name = spec.name;
        format!("{name} can't aim for a file size. Pick another encoder or Best quality")
    })
}

const FASTEST_FIRST: [VideoEncoder; 18] = [
    VideoEncoder::NvencH264,
    VideoEncoder::AmfH264,
    VideoEncoder::QsvH264,
    VideoEncoder::VaapiH264,
    VideoEncoder::VideoToolboxH264,
    VideoEncoder::NvencHevc,
    VideoEncoder::AmfHevc,
    VideoEncoder::QsvHevc,
    VideoEncoder::VaapiHevc,
    VideoEncoder::VideoToolboxHevc,
    VideoEncoder::NvencAv1,
    VideoEncoder::VaapiAv1,
    VideoEncoder::X264,
    VideoEncoder::SvtAv1,
    VideoEncoder::X265,
    VideoEncoder::Vp9,
    VideoEncoder::ProRes,
    VideoEncoder::Ffv1,
];

pub fn best_encoder(
    supported: &[VideoEncoder],
    container: Container,
    format: ColorFormat,
    targets_size: bool,
    encodes: impl Fn(VideoEncoder) -> bool,
) -> Option<VideoEncoder> {
    FASTEST_FIRST.into_iter().find(|&e| {
        supported.contains(&e)
            && format_problem(e, container, format, targets_size).is_none()
            && encodes(e)
    })
}

/// What a program is started with. Paths stay what they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args(pub Vec<OsString>);

impl Args {
    fn new(line: &str) -> Self {
        let mut args = Self::default();
        args.words(line);
        args
    }
    fn words(&mut self, line: &str) -> &mut Self {
        self.0.extend(line.split_whitespace().map(OsString::from));
        self
    }
    fn arg(&mut self, arg: impl Into<OsString>) -> &mut Self {
        self.0.push(arg.into());
        self
    }
    fn path(&mut self, path: &Path) -> &mut Self {
        self.arg(path.as_os_str())
    }
}

const QUIET: &str = "-hide_banner -loglevel warning -y";
const VAAPI_DEVICE: &str = "-init_hw_device vaapi=va -filter_hw_device va";

fn pixel_format(encoder: VideoEncoder, format: ColorFormat) -> &'static str {
    match format {
        _ if !encoder.vaapi() => format.pixel_format(),
        ColorFormat::Yuv420Ten => "p010le",
        _ => "nv12",
    }
}

fn probe(encoder: VideoEncoder, [w, h]: [u32; 2], fps: u32, format: ColorFormat) -> Args {
    let mut args = Args::new("-nostdin -hide_banner -loglevel error");
    if encoder.vaapi() {
        args.words(VAAPI_DEVICE);
    }
    args.words(&format!(
        "-f lavfi -i color=black:s={w}x{h}:r={fps} -frames:v 1"
    ));
    let format = pixel_format(encoder, format);
    if encoder.vaapi() {
        args.words(&format!("-vf format={format},hwupload"));
    } else {
        args.words(&format!("-pix_fmt {format}"));
    }
    args.words(&format!("-c:v {} -f null -", encoder.spec().name));
    args
}

fn plain_probe(encoder: VideoEncoder) -> Args {
    probe(encoder, [640, 360], 30, encoder.spec().formats[0])
}

/// Frames of plain RGB go in at the standard input.
pub fn video_args(settings: &ExportSettings, output: &Path, total_frames: u32) -> Args {
    let mut args = Args::new(QUIET);
    if settings.encoder.vaapi() {
        args.words(VAAPI_DEVICE);
    }
    let [w, h] = settings.size;
    let rate = settings.render_fps();
    args.words(&format!(
        "-f rawvideo -s {w}x{h} -r {rate} -pix_fmt rgb24 -i pipe:0 -an -vf"
    ));
    let blur = blur_filters(settings);
    let blurred = !blur.is_empty();
    let mut filters = blur;
    filters.push("scale=in_range=pc:out_range=tv:out_color_matrix=bt709".into());
    filters.extend(video_fades(settings, total_frames));
    filters.push(output_format(settings));
    args.arg(filters.join(","));
    if blurred {
        args.words(&format!("-r {}", settings.fps));
    }
    encode_args(&mut args, settings);
    args.words("-f matroska").path(output);
    args
}

fn blur_filters(settings: &ExportSettings) -> Vec<String> {
    let samples = settings.blur_samples;
    if samples <= 1 {
        return Vec::new();
    }
    let blended = ((samples as f32 * settings.shutter).round() as u32).clamp(1, samples);
    vec![
        format!("tmix=frames={blended}"),
        format!("select=not(mod(n+1\\,{samples}))"),
        format!("setpts=N/{}/TB", settings.fps),
    ]
}

fn output_format(settings: &ExportSettings) -> String {
    let format = pixel_format(settings.encoder, settings.color_format);
    let upload = if settings.encoder.vaapi() {
        ",hwupload"
    } else {
        ""
    };
    format!("format={format}{upload}")
}

pub fn keyframe_gap(seconds: f32, fps: u32) -> u32 {
    ((seconds * fps as f32).round() as u32).max(1)
}

fn encode_args(args: &mut Args, settings: &ExportSettings) {
    let spec = settings.encoder.spec();
    let gap = keyframe_gap(settings.keyframe_interval, settings.fps);
    args.words(&format!("-c:v {} -g {gap}", spec.name));
    let (bitrate, quality) = (settings.video_bitrate, settings.quality);
    let rate = if bitrate > 0 {
        spec.bitrate
            .replace("{b2}", &(bitrate * 2).to_string())
            .replace("{b}", &bitrate.to_string())
    } else {
        let toolbox = 100u32.saturating_sub(quality * 2).clamp(1, 100);
        spec.quality
            .replace("{q}", &quality.to_string())
            .replace("{qindex}", &(quality * 4).to_string())
            .replace("{vtq}", &toolbox.to_string())
    };
    args.words(&rate);
    args.words("-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv");
    args.words(&settings.extra_args);
}

fn video_fades(settings: &ExportSettings, total: u32) -> Vec<String> {
    let fade_in = fade_frames(settings.fade_in, settings.fps, total);
    let fade_out = fade_frames(settings.fade_out, settings.fps, total);
    let mut fades = Vec::new();
    if fade_in > 0 {
        fades.push(format!("fade=t=in:s=0:n={fade_in}"));
    }
    if fade_out > 0 {
        fades.push(format!("fade=t=out:s={}:n={fade_out}", total - fade_out));
    }
    fades
}

fn audio_fades(settings: &ExportSettings, total: u32) -> Vec<String> {
    let fps = f64::from(settings.fps);
    let seconds = |fade| f64::from(fade_frames(fade, settings.fps, total)) / fps;
    let (fade_in, fade_out) = (seconds(settings.fade_in), seconds(settings.fade_out));
    let mut fades = Vec::new();
    if fade_in > 0.0 {
        fades.push(format!("afade=t=in:st=0:d={fade_in:?}"));
    }
    if fade_out > 0.0 {
        let start = f64::from(total) / fps - fade_out;
        fades.push(format!("afade=t=out:st={start:?}:d={fade_out:?}"));
    }
    fades
}

pub fn mux_args(
    settings: &ExportSettings,
    video: &Path,
    pcm: Option<&Path>,
    output: &Path,
    total_frames: u32,
) -> Args {
    let mut args = Args::new(QUIET);
    args.arg("-i").path(video);
    if let Some(pcm) = pcm {
        args.words(&format!("-f f32le -ar {AUDIO_SAMPLE_RATE} -ac 2 -i"));
        args.path(pcm);
        let fades = audio_fades(settings, total_frames);
        if !fades.is_empty() {
            args.arg("-af").arg(fades.join(","));
        }
    }
    args.words("-c:v copy");
    if pcm.is_some() {
        sound_args(&mut args, settings);
    }
    container_args(&mut args, settings, output);
    args
}

fn sound_args(args: &mut Args, settings: &ExportSettings) {
    let codec = settings.container.audio_codec();
    args.words(&format!("-c:a {codec} -b:a {}k", settings.audio_kbps()));
}

pub fn concat_args(settings: &ExportSettings, list: &Path, output: &Path) -> Args {
    let mut args = Args::new(QUIET);
    args.words("-f concat -safe 0 -i").path(list);
    args.words("-map 0 -c copy");
    container_args(&mut args, settings, output);
    args
}

fn container_args(args: &mut Args, settings: &ExportSettings, output: &Path) {
    let container = settings.container;
    if matches!(container, Container::Mp4 | Container::Mov) {
        if settings.encoder.spec().codec == Codec::Hevc {
            args.words("-tag:v hvc1");
        }
        args.words("-movflags +faststart");
    }
    args.words(&format!("-f {}", container.muxer()))
        .path(output);
}

/// How the parts run into one another: `crossfades[i]` seconds between `i` and the next.
pub fn transition_graph(
    durations: &[f64],
    crossfades: &[f64],
    settings: &ExportSettings,
) -> String {
    let mut chains = Vec::new();
    let fps = settings.fps;
    for i in 0..durations.len() {
        chains.push(format!(
            "[{i}:v]settb=AVTB,setpts=PTS-STARTPTS,fps={fps},settb=AVTB[v{i}]"
        ));
        if settings.audio {
            chains.push(format!(
                "[{i}:a]aresample={AUDIO_SAMPLE_RATE},asetpts=PTS-STARTPTS[a{i}]"
            ));
        }
    }
    let (mut video, mut sound) = ("v0".to_owned(), "a0".to_owned());
    let mut length = durations[0];
    for i in 1..durations.len() {
        let fade = crossfades[i - 1];
        let (picture, noise) = if fade > 0.0 {
            let offset = length - fade;
            length -= fade;
            (
                format!("xfade=transition=fade:duration={fade:?}:offset={offset:?}"),
                format!("acrossfade=d={fade:?}"),
            )
        } else {
            ("concat=n=2:v=1:a=0".into(), "concat=n=2:v=0:a=1".into())
        };
        chains.push(format!("[{video}][v{i}]{picture}[x{i}]"));
        if settings.audio {
            chains.push(format!("[{sound}][a{i}]{noise}[y{i}]"));
        }
        length += durations[i];
        (video, sound) = (format!("x{i}"), format!("y{i}"));
    }
    chains.push(format!("[{video}]{}[video]", output_format(settings)));
    if settings.audio {
        chains.push(format!("[{sound}]anull[audio]"));
    }
    chains.join(";")
}

pub fn transition_args(
    settings: &ExportSettings,
    parts: &[PathBuf],
    graph: &str,
    output: &Path,
) -> Args {
    let mut args = Args::new(QUIET);
    if settings.encoder.vaapi() {
        args.words(VAAPI_DEVICE);
    }
    for part in parts {
        args.arg("-i").path(part);
    }
    args.arg("-filter_complex").arg(graph);
    args.words("-map [video]");
    if settings.audio {
        args.words("-map [audio]");
        sound_args(&mut args, settings);
    }
    encode_args(&mut args, settings);
    container_args(&mut args, settings, output);
    args
}

pub fn concat_list(parts: &[PathBuf]) -> String {
    let line = |p: &PathBuf| format!("file '{}'", p.to_string_lossy().replace('\'', "'\\''"));
    parts.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// ffmpeg with no window of its own.
pub fn command(ffmpeg: &Path, args: &Args) -> Command {
    let mut command = Command::new(ffmpeg);
    command.args(&args.0);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn succeeds(ffmpeg: &Path, args: &Args) -> bool {
    let quiet = command(ffmpeg, args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = quiet else {
        return false;
    };
    let end = Instant::now() + Duration::from_secs(30);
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

fn runs(ffmpeg: &Path) -> bool {
    succeeds(ffmpeg, &Args::new("-version"))
}

/// Those that work on this PC, asked once for each ffmpeg. It takes some seconds.
pub fn supported_encoders(ffmpeg: &Path) -> Vec<VideoEncoder> {
    static ASKED: Mutex<Vec<(PathBuf, Vec<VideoEncoder>)>> = Mutex::new(Vec::new());
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, found)) = asked.iter().find(|(of, _)| of == ffmpeg) {
        return found.clone();
    }
    let all = VideoEncoder::ALL.iter().copied();
    let found: Vec<_> = all.filter(|&e| succeeds(ffmpeg, &plain_probe(e))).collect();
    asked.push((ffmpeg.into(), found.clone()));
    found
}

pub fn encodes(ffmpeg: &Path, encoder: VideoEncoder, settings: &ExportSettings) -> bool {
    let args = probe(encoder, settings.size, settings.fps, settings.color_format);
    succeeds(ffmpeg, &args)
}

pub struct Pin {
    pub url: String,
    sha256: String,
    entry: String,
}

const BTBN: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-10-31-12-59";
const RIEDL: &str = "https://ffmpeg.martin-riedl.de/download";
const MOST_DOWNLOADED: u64 = 512 << 20;

/// The build for a platform. Each is known by what is in it.
pub fn pin(os: &str, arch: &str) -> Option<Pin> {
    let btbn = |platform: &str, sha256: &str| {
        let name = format!("ffmpeg-n9.0.2-39-g7adfbe40dc-{platform}-gpl-9.0");
        Pin {
            url: format!("{BTBN}/{name}.zip"),
            sha256: sha256.into(),
            entry: format!("{name}/bin/ffmpeg.exe"),
        }
    };
    let riedl = |build: &str, sha256: &str| Pin {
        url: format!("{RIEDL}/{build}_9.0.2/ffmpeg.zip"),
        sha256: sha256.into(),
        entry: "ffmpeg".into(),
    };
    Some(match (os, arch) {
        ("windows", "x86_64") => btbn(
            "win64",
            "693f3e224bc184b40524a62ca47526cfebaf2504414021b92fe75f677ad868b9",
        ),
        ("windows", "aarch64") => btbn(
            "winarm64",
            "8b3c394762f26716ccef03ac1b7ac76430759080e1255aa9bc01d74db590bcb5",
        ),
        ("linux", "x86_64") => riedl(
            "linux/amd64/1789931100",
            "fa8ecf4abbd290d98f7d188b8649cc6b391ae209a98452be955a15aab1909d7f",
        ),
        ("linux", "aarch64") => riedl(
            "linux/arm64/1789931697",
            "93a76ae90db5474eecdf951a729857c64f3de23567228d6a7d5e6e8e3cd1021b",
        ),
        ("macos", "x86_64") => riedl(
            "macos/amd64/1789931006",
            "7c6b4125b191cbf773832dc51f424cf2b6bb7da43007d1e066f95909e47cacd4",
        ),
        ("macos", "aarch64") => riedl(
            "macos/arm64/1789931890",
            "c8ed4c4e6978a03c485edbfe4e0a5dc2380f8a30bba5150531b31b094492d924",
        ),
        _ => return None,
    })
}

fn on_path(path: &std::ffi::OsStr, name: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
}

/// The player's own, when it can encode on the graphics card.
fn system_with_hardware() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || {
        let name = format!("ffmpeg{}", std::env::consts::EXE_SUFFIX);
        let ffmpeg = on_path(&std::env::var_os("PATH")?, &name)?;
        let mut hardware = VideoEncoder::ALL.iter().filter(|e| e.hardware());
        (runs(&ffmpeg) && hardware.any(|&e| succeeds(&ffmpeg, &plain_probe(e)))).then_some(ffmpeg)
    };
    FOUND.get_or_init(find).as_deref()
}

/// The ffmpeg to use, installed under `root` when there is no other. `progress` is told how much
/// of it is here, from 0 to 1.
pub fn resolve(own: &str, root: &Path, progress: &mut dyn FnMut(f32)) -> io::Result<PathBuf> {
    let own = own.trim();
    if !own.is_empty() {
        let path = PathBuf::from(own);
        return if runs(&path) {
            Ok(path)
        } else {
            Err(io::Error::other(format!(
                "the ffmpeg path \"{own}\" doesn't run. Fix it, or clear it to let Vision install ffmpeg"
            )))
        };
    }
    if let Some(found) = system_with_hardware() {
        return Ok(found.into());
    }
    let pin = pin(std::env::consts::OS, std::env::consts::ARCH).ok_or_else(|| {
        io::Error::other(
            "there is no ffmpeg build for this platform. Set the ffmpeg path to your own",
        )
    })?;
    let fetch = |file: &Path| vision_net::download_to(&pin.url, file, MOST_DOWNLOADED, progress);
    install(&pin, root, fetch, runs).map_err(|e| {
        io::Error::other(format!(
            "could not install ffmpeg ({e}). Set the ffmpeg path to your own"
        ))
    })
}

/// The ffmpeg [`resolve`] would use, when it's here already.
pub fn installed(own: &str, root: &Path) -> Option<PathBuf> {
    let own = own.trim();
    if !own.is_empty() {
        return Some(PathBuf::from(own)).filter(|p| runs(p));
    }
    if let Some(found) = system_with_hardware() {
        return Some(found.into());
    }
    let pin = pin(std::env::consts::OS, std::env::consts::ARCH)?;
    let name = pin.entry.rsplit('/').next()?;
    Some(root.join(&pin.sha256).join(name)).filter(|p| runs(p))
}

fn install(
    pin: &Pin,
    root: &Path,
    fetch: impl FnOnce(&Path) -> io::Result<()>,
    runs: impl Fn(&Path) -> bool,
) -> io::Result<PathBuf> {
    let target = root.join(&pin.sha256);
    let name = pin.entry.rsplit('/').next().unwrap_or("ffmpeg");
    let binary = target.join(name);
    if !runs(&binary) {
        fs::create_dir_all(root)?;
        let temporary = root.join(format!("install-{}", std::process::id()));
        fs::create_dir_all(&temporary)?;
        let made = || -> io::Result<()> {
            let archive = temporary.join("ffmpeg.zip");
            fetch(&archive)?;
            verify(&archive, &pin.sha256)?;
            let staged = temporary.join("staged");
            fs::create_dir_all(&staged)?;
            let staged_binary = staged.join(name);
            extract(&archive, &pin.entry, &staged_binary)?;
            if !runs(&staged_binary) {
                return Err(io::Error::other("the downloaded ffmpeg did not run"));
            }
            if fs::rename(&staged, &target).is_ok() || runs(&binary) {
                return Ok(());
            }
            fs::remove_dir_all(&target)?;
            fs::rename(&staged, &target)
        }();
        let _ = fs::remove_dir_all(&temporary);
        made?;
    }
    delete_older(root, &pin.sha256);
    Ok(binary)
}

fn verify(archive: &Path, sha256: &str) -> io::Result<()> {
    let mut digest = Sha256::new();
    io::copy(&mut fs::File::open(archive)?, &mut digest)?;
    let got: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got == sha256 {
        return Ok(());
    }
    Err(io::Error::other(
        "the downloaded archive failed its SHA-256 check",
    ))
}

fn extract(archive: &Path, entry: &str, to: &Path) -> io::Result<()> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).map_err(io::Error::other)?;
    let mut entry = zip.by_name(entry).map_err(io::Error::other)?;
    let mut file = fs::File::create(to)?;
    io::copy(&mut entry, &mut file)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        file.set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn delete_older(root: &Path, current: &str) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let hash = name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit());
        if hash && name != current {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    const PASSING: &str = "passes";
    const FAILING: &str = "fails";

    fn works(file: &Path) -> bool {
        fs::read_to_string(file).is_ok_and(|s| s == PASSING)
    }
    fn zip_of(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, content) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }
    fn pin_for(zip: &[u8]) -> Pin {
        let sha256 = Sha256::digest(zip)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Pin {
            url: "unused".into(),
            sha256,
            entry: "bin/ffmpeg".into(),
        }
    }
    fn names(root: &Path) -> Vec<String> {
        let entries = fs::read_dir(root).unwrap().flatten();
        entries
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }
    fn write_install(root: &Path, hash: &str, script: &str) -> PathBuf {
        fs::create_dir_all(root.join(hash)).unwrap();
        let binary = root.join(hash).join("ffmpeg");
        fs::write(&binary, script).unwrap();
        binary
    }

    #[test]
    fn pins_cover_every_platform_and_are_well_formed() {
        for os in ["windows", "linux", "macos"] {
            for arch in ["x86_64", "aarch64"] {
                let pin = pin(os, arch).unwrap();
                assert_eq!(pin.sha256.len(), 64);
                assert!(pin.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
                assert!(pin.url.starts_with("https://") && !pin.url.contains("latest"));
                assert_eq!(pin.entry.ends_with(".exe"), os == "windows");
            }
        }
        let arm = pin("windows", "aarch64").unwrap();
        assert!(arm.entry.ends_with("winarm64-gpl-9.0/bin/ffmpeg.exe"));
        assert!(pin("freebsd", "x86_64").is_none());
        assert!(pin("linux", "riscv64").is_none());
    }

    #[test]
    fn a_wrong_archive_is_never_opened() {
        let root = tempfile::tempdir().unwrap();
        let pin = pin_for(b"expected");
        let fetch = |file: &Path| fs::write(file, "not a zip");
        let e = install(&pin, root.path(), fetch, works).unwrap_err();
        assert!(e.to_string().contains("SHA-256"));
        assert!(names(root.path()).is_empty());
    }

    #[test]
    fn only_the_named_entry_is_extracted() {
        let root = tempfile::tempdir().unwrap();
        let zip = zip_of(&[
            ("../escaped", "bad"),
            ("bin/ffprobe", "bad"),
            ("bin/ffmpeg", PASSING),
        ]);
        let pin = pin_for(&zip);
        let binary = install(&pin, root.path(), |f| fs::write(f, &zip), works).unwrap();
        assert_eq!(binary, root.path().join(&pin.sha256).join("ffmpeg"));
        assert!(works(&binary));
        assert_eq!(names(binary.parent().unwrap()), ["ffmpeg"]);
        assert_eq!(names(root.path()), [pin.sha256]);
    }

    #[test]
    fn a_broken_archive_leaves_nothing_behind() {
        for zip in [
            zip_of(&[("other", PASSING)]),
            zip_of(&[("bin/ffmpeg", FAILING)]),
        ] {
            let root = tempfile::tempdir().unwrap();
            let fetch = |f: &Path| fs::write(f, &zip);
            assert!(install(&pin_for(&zip), root.path(), fetch, works).is_err());
            assert!(names(root.path()).is_empty());
        }
    }

    #[test]
    fn installs_are_reused_replaced_and_raced() {
        let root = tempfile::tempdir().unwrap();
        let zip = zip_of(&[("bin/ffmpeg", PASSING)]);
        let pin = pin_for(&zip);
        let binary = write_install(root.path(), &pin.sha256, PASSING);
        let never = |_: &Path| -> io::Result<()> { panic!("should not fetch") };
        assert_eq!(install(&pin, root.path(), never, works).unwrap(), binary);

        write_install(root.path(), &pin.sha256, FAILING);
        let again = install(&pin, root.path(), |f| fs::write(f, &zip), works).unwrap();
        assert!(works(&again));

        fs::remove_dir_all(root.path().join(&pin.sha256)).unwrap();
        let raced = |f: &Path| {
            write_install(root.path(), &pin.sha256, PASSING);
            fs::write(f, &zip)
        };
        assert!(works(&install(&pin, root.path(), raced, works).unwrap()));
        assert_eq!(names(root.path()), [pin.sha256]);
    }

    #[test]
    fn older_installs_go_and_other_folders_stay() {
        let root = tempfile::tempdir().unwrap();
        let (old, other) = (
            root.path().join("a".repeat(64)),
            root.path().join("install-x"),
        );
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&other).unwrap();
        let zip = zip_of(&[("bin/ffmpeg", PASSING)]);
        install(&pin_for(&zip), root.path(), |f| fs::write(f, &zip), works).unwrap();
        assert!(!old.exists() && other.exists());
    }

    #[test]
    fn an_own_path_that_fails_is_named_and_nothing_is_installed() {
        let root = tempfile::tempdir().unwrap();
        let own = root.path().join("missing");
        let e = resolve(&own.to_string_lossy(), root.path(), &mut |_| panic!()).unwrap_err();
        assert!(e.to_string().contains("ffmpeg path"));
        assert!(names(root.path()).is_empty());
    }

    #[test]
    fn the_path_is_searched_in_order() {
        let root = tempfile::tempdir().unwrap();
        let binary = write_install(root.path(), "b", PASSING);
        let dirs = [root.path().join("missing"), root.path().join("b")];
        let path = std::env::join_paths(dirs).unwrap();
        assert_eq!(on_path(&path, "ffmpeg"), Some(binary));
        assert_eq!(
            on_path(root.path().join("missing").as_os_str(), "ffmpeg"),
            None
        );
    }

    fn settings() -> ExportSettings {
        ExportSettings {
            audio: false,
            ..ExportSettings::default()
        }
    }
    fn line(args: &Args) -> String {
        let words: Vec<_> = args.0.iter().map(|a| a.to_string_lossy()).collect();
        words.join(" ")
    }
    fn video(settings: &ExportSettings) -> String {
        line(&video_args(settings, Path::new("out.mkv"), 0))
    }
    fn has(line: &str, part: &str) {
        assert!(line.contains(part), "{part}\nin {line}");
    }

    #[test]
    fn the_video_command_is_the_planned_one() {
        let s = ExportSettings {
            extra_args: " -preset  slow\t-tune film ".into(),
            ..settings()
        };
        assert_eq!(
            video(&s),
            "-hide_banner -loglevel warning -y -f rawvideo -s 1920x1080 -r 60 -pix_fmt rgb24 \
             -i pipe:0 -an -vf scale=in_range=pc:out_range=tv:out_color_matrix=bt709,format=yuv420p \
             -c:v libx264 -g 120 -crf 18 -colorspace bt709 -color_primaries bt709 \
             -color_trc bt709 -color_range tv -preset slow -tune film -f matroska out.mkv"
        );
    }

    #[test]
    fn encoders_and_formats_reach_the_command() {
        let with = |encoder, color_format| ExportSettings {
            encoder,
            color_format,
            ..settings()
        };
        let lossless = video(&with(VideoEncoder::Ffv1, ColorFormat::Yuv420));
        assert!(!lossless.contains("-crf"));
        let vp9 = video(&with(VideoEncoder::Vp9, ColorFormat::Yuv444Ten));
        has(&vp9, "format=yuv444p10le");
        has(&vp9, "-c:v libvpx-vp9 -g 120 -crf 18 -b:v 0 ");
        let vaapi = video(&with(VideoEncoder::VaapiHevc, ColorFormat::Yuv420Ten));
        has(
            &vaapi,
            "-y -init_hw_device vaapi=va -filter_hw_device va -f rawvideo",
        );
        has(
            &vaapi,
            "format=p010le,hwupload -c:v hevc_vaapi -g 120 -rc_mode CQP -qp 18 ",
        );
        has(
            &line(&plain_probe(VideoEncoder::VaapiH264)),
            "-vf format=nv12,hwupload -c:v h264_vaapi",
        );
        let av1 = video(&with(VideoEncoder::VaapiAv1, ColorFormat::Yuv420));
        has(&av1, "-c:v av1_vaapi -g 120 -rc_mode CQP -qp 72 ");
        let mac = video(&with(VideoEncoder::VideoToolboxH264, ColorFormat::Yuv420));
        has(&mac, "-c:v h264_videotoolbox -g 120 -q:v 64 ");
    }

    #[test]
    fn fades_land_on_exact_frames() {
        let s = ExportSettings {
            fade_in: 0.5,
            fade_out: 1.0,
            ..settings()
        };
        has(
            &line(&video_args(&s, Path::new("out.mkv"), 300)),
            "out_color_matrix=bt709,fade=t=in:s=0:n=30,fade=t=out:s=240:n=60,format=yuv420p ",
        );
        let (v, a, o) = (Path::new("v.mkv"), Path::new("a.pcm"), Path::new("o.mp4"));
        has(
            &line(&mux_args(&s, v, Some(a), o, 300)),
            "-af afade=t=in:st=0:d=0.5,afade=t=out:st=4.0:d=1.0 -c:v copy",
        );
    }

    #[test]
    fn the_transition_graph_crossfades_and_cuts() {
        let loud = ExportSettings {
            audio: true,
            ..settings()
        };
        let graph = transition_graph(&[4.0, 3.0, 2.0], &[1.0, 0.0, 0.0], &loud);
        has(
            &graph,
            "[v0][v1]xfade=transition=fade:duration=1.0:offset=3.0[x1]",
        );
        has(&graph, "[a0][a1]acrossfade=d=1.0[y1]");
        has(&graph, "[x1][v2]concat=n=2:v=1:a=0[x2]");
        has(&graph, "[x2]format=yuv420p[video]");
        has(&graph, "[y2]anull[audio]");
        assert!(!transition_graph(&[4.0, 3.0], &[0.5, 0.0], &settings()).contains("[a0]"));
        let three = transition_graph(&[4.0, 3.0, 2.0], &[1.0, 0.5, 0.0], &settings());
        has(&three, "duration=0.5:offset=5.5[x2]");
    }

    #[test]
    fn keyframes_are_at_least_a_frame_apart() {
        assert_eq!(keyframe_gap(2.0, 60), 120);
        assert_eq!(keyframe_gap(0.1, 30), 3);
        assert_eq!(keyframe_gap(0.01, 20), 1);
    }

    #[test]
    fn the_mux_command_is_the_planned_one() {
        let (v, a) = (Path::new("v.mkv"), Path::new("a.pcm"));
        let mux = |s: &ExportSettings, pcm, o: &str| line(&mux_args(s, v, pcm, Path::new(o), 0));
        assert_eq!(
            mux(&settings(), Some(a), "o.mp4"),
            "-hide_banner -loglevel warning -y -i v.mkv -f f32le -ar 48000 -ac 2 -i a.pcm \
             -c:v copy -c:a aac -b:a 192k -movflags +faststart -f mp4 o.mp4"
        );
        assert_eq!(
            mux(&settings(), None, "o.mp4"),
            "-hide_banner -loglevel warning -y -i v.mkv -c:v copy -movflags +faststart -f mp4 o.mp4"
        );
        let webm = ExportSettings {
            encoder: VideoEncoder::Vp9,
            container: Container::Webm,
            ..settings()
        };
        assert_eq!(
            mux(&webm, Some(a), "o.webm"),
            "-hide_banner -loglevel warning -y -i v.mkv -f f32le -ar 48000 -ac 2 -i a.pcm \
             -c:v copy -c:a libopus -b:a 192k -f webm o.webm"
        );
        let hevc = |container| ExportSettings {
            encoder: VideoEncoder::X265,
            container,
            ..settings()
        };
        has(&mux(&hevc(Container::Mp4), None, "o.mp4"), "-tag:v hvc1");
        let mkv = mux(&hevc(Container::Mkv), None, "o.mkv");
        assert!(!mkv.contains("-tag:v") && mkv.ends_with("-f matroska o.mkv"));
    }

    #[test]
    fn formats_that_do_not_fit_are_refused() {
        use {ColorFormat as F, Container as C, VideoEncoder as E};
        let problem = |e, c, f| format_problem(e, c, f, false).unwrap_or_default();
        assert_eq!(problem(E::X264, C::Mp4, F::Yuv420), "");
        assert_eq!(problem(E::ProRes, C::Mov, F::Yuv422Ten), "");
        let webm = problem(E::X264, C::Webm, F::Yuv420);
        assert_eq!(webm, "libx264 cannot be saved as webm");
        let mp4 = problem(E::ProRes, C::Mp4, F::Yuv422Ten);
        assert_eq!(mp4, "prores_ks cannot be saved as mp4");
        let format = problem(E::SvtAv1, C::Mp4, F::Yuv444);
        assert_eq!(format, "libsvtav1 does not support yuv444p");
        assert_eq!(
            format_problem(E::Ffv1, C::Mkv, F::Yuv420, true).unwrap(),
            "ffv1 can't aim for a file size. Pick another encoder or Best quality"
        );
    }

    #[test]
    fn the_best_encoder_is_hardware_that_fits() {
        use {ColorFormat as F, Container as C, VideoEncoder as E};
        let best = |of: &[E], c, f| best_encoder(of, c, f, false, |_| true);
        let amd = [E::X264, E::X265, E::VaapiH264, E::VaapiHevc, E::VaapiAv1];
        assert_eq!(best(&amd, C::Mp4, F::Yuv420), Some(E::VaapiH264));
        assert_eq!(best(&amd, C::Mp4, F::Yuv420Ten), Some(E::VaapiHevc));
        assert_eq!(best(&amd, C::Webm, F::Yuv420), Some(E::VaapiAv1));
        assert_eq!(best(&amd, C::Mp4, F::Yuv444), Some(E::X264));
        assert_eq!(best(&[E::X264], C::Webm, F::Yuv420), None);
        let mac = [E::X264, E::VideoToolboxH264, E::VideoToolboxHevc];
        assert_eq!(best(&mac, C::Mp4, F::Yuv420), Some(E::VideoToolboxH264));
        let intel = [E::QsvH264, E::QsvHevc, E::X264];
        let picky = best_encoder(&intel, C::Mp4, F::Yuv420, false, |e| e != E::QsvH264);
        assert_eq!(picky, Some(E::QsvHevc));
        let asked = line(&probe(E::QsvH264, [2560, 1440], 240, F::Yuv420));
        has(&asked, "color=black:s=2560x1440:r=240");
    }

    #[test]
    fn probes_use_a_format_the_encoder_takes() {
        let nvenc = line(&plain_probe(VideoEncoder::NvencH264));
        has(&nvenc, "-pix_fmt yuv420p -c:v h264_nvenc");
        has(
            &line(&plain_probe(VideoEncoder::ProRes)),
            "-pix_fmt yuv422p10le",
        );
    }

    #[test]
    fn motion_blur_renders_more_and_keeps_one_blended_frame() {
        let s = ExportSettings {
            blur_samples: 8,
            shutter: 0.5,
            ..settings()
        };
        has(&video(&s), "-f rawvideo -s 1920x1080 -r 480 ");
        has(
            &video(&s),
            "-vf tmix=frames=4,select=not(mod(n+1\\,8)),setpts=N/60/TB,scale=",
        );
        has(&video(&s), "format=yuv420p -r 60 -c:v libx264 ");
        assert!(blur_filters(&settings()).is_empty());
    }

    #[test]
    fn a_size_target_swaps_quality_for_a_bitrate() {
        let sized = ExportSettings {
            video_bitrate: 2_000_000,
            audio: true,
            ..settings()
        };
        has(
            &video(&sized),
            "-c:v libx264 -g 120 -b:v 2000000 -maxrate 2000000 -bufsize 4000000 ",
        );
        let nvenc = video(&ExportSettings {
            encoder: VideoEncoder::NvencH264,
            ..sized.clone()
        });
        has(&nvenc, "-rc vbr -b:v 2000000 ");
        assert!(!nvenc.contains("-cq"));
        let (v, a, o) = (Path::new("v.mkv"), Path::new("a.pcm"), Path::new("o.mp4"));
        has(&line(&mux_args(&sized, v, Some(a), o, 0)), "-b:a 128k");
    }

    #[test]
    fn names_with_quotes_stay_whole_in_the_list() {
        let parts = [PathBuf::from("it's/0.mp4"), PathBuf::from("b.mp4")];
        assert_eq!(concat_list(&parts), "file 'it'\\''s/0.mp4'\nfile 'b.mp4'");
    }
}
