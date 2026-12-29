//! What the player wants of recordings, the shadow replay and exports.
use crate::{
    export::{ExportSettings, SizeTarget},
    ffmpeg::{ColorFormat, Container, VideoEncoder, best_encoder},
    highlights,
    timeline::clamp_frame_rate,
};
use std::{
    path::{Path, PathBuf},
    sync::{PoisonError, RwLock},
};
use vision_config::{Category, Keybind, Opt, settings};

settings! {
    /// Recordings, the last seconds at hand, and the videos made of them.
    pub struct Replay in REPLAY = ("replay", "Replay",
        "Records what you play, keeps the last seconds at hand and turns both into videos.",
        Category::Utility, "on", icon = "camera") {
        on: bool = false => Opt::switch("Enabled"),
        editor: () = () => Opt::button("Recordings and clips", "Open the editor")
            .about("Cut, film and export what you recorded. Opens from the main menu."),

        menu: bool = true => Opt::switch("Keep recording through the main menu")
            .about("Leaving a server doesn't finish the recording, so the main menu and the next server you join end up in the same replay.")
            .at("Recording", ""),
        record_key: Keybind = Keybind::key("key.keyboard.f9") => Opt::keys("Toggle recording")
            .about("Starts or stops recording. Works on the title screen, where it finishes the recording.")
            .at("Recording", ""),

        shadow: bool = true => Opt::switch("Shadow Replay")
            .about("Lets you save the last few seconds at any time, even when you are not recording.")
            .at("Shadow Replay", ""),
        save_key: Keybind = Keybind::key("key.keyboard.f8") => Opt::keys("Save Shadow Replay")
            .about("Saves the last few seconds as a clip, using your clip length. Tap twice to save twice as much.")
            .at("Shadow Replay", ""),
        save_15_key: Keybind = Keybind::none() => Opt::keys("Save last 15 seconds")
            .about("Saves the last 15 seconds as a clip, ignoring your clip length.")
            .at("Shadow Replay", ""),
        save_30_key: Keybind = Keybind::none() => Opt::keys("Save last 30 seconds")
            .about("Saves the last 30 seconds as a clip, ignoring your clip length.")
            .at("Shadow Replay", ""),
        pause_key: Keybind = Keybind::none() => Opt::keys("Pause Shadow Replay")
            .about("Stops Shadow Replay from keeping the last few seconds. Press again to resume.")
            .at("Shadow Replay", ""),
        marker_key: Keybind = Keybind::none() => Opt::keys("Add marker")
            .about("Adds a marker to the timeline so you can find this moment later.")
            .at("Shadow Replay", ""),
        length: f32 = 30.0 => Opt::slider("Clip length", 5.0, 120.0).step(5.0).unit("s")
            .about("Seconds of gameplay in each clip.")
            .at("Shadow Replay", ""),
        notify: bool = true => Opt::switch("Notify when a clip is saved")
            .at("Shadow Replay", ""),
        clips_folder: String = String::new() => Opt::text("Clips folder")
            .about("Empty saves to vision/replay/clips.")
            .at("Shadow Replay", ""),

        accept_key: Keybind = Keybind::key("key.keyboard.y") => Opt::keys("Save highlight")
            .about("Keeps the highlight clip Vision just offered.")
            .at("Shadow Replay", "Highlights"),
        decline_key: Keybind = Keybind::key("key.keyboard.n") => Opt::keys("Skip highlight")
            .about("Throws away the highlight clip Vision just offered.")
            .at("Shadow Replay", "Highlights"),
        after: f32 = 3.0 => Opt::slider("Seconds after highlight", 0.0, 15.0).step(1.0).unit("s")
            .about("How much of each highlight clip comes after the event.")
            .at("Shadow Replay", "Highlights"),
        combos: bool = true => Opt::switch("Clip combos").at("Shadow Replay", "Highlights"),
        combo_hits: f32 = 5.0 => Opt::slider("Combo hits", 3.0, 20.0).step(1.0)
            .about("Hits in a row that count as a combo.")
            .at("Shadow Replay", "Highlights"),
        kills: bool = true => Opt::switch("Clip kills").at("Shadow Replay", "Highlights"),
        beds: bool = false => Opt::switch("Clip bed breaks").at("Shadow Replay", "Highlights"),

        // The editor shows the rest.
        width: f32 = 1920.0 => Opt::number("Width", 2.0, 16384.0).step(1.0).unit("px").internal(),
        height: f32 = 1080.0 => Opt::number("Height", 2.0, 16384.0).step(1.0).unit("px").internal(),
        fps: f32 = 60.0 => Opt::number("Frame rate", 24.0, 9999.0).step(1.0).unit("fps").internal(),
        keyframe_interval: f32 = 2.0 => Opt::number("Keyframe interval", 0.1, 60.0).step(0.1).unit("s")
            .about("Longest gap between keyframes. Lower seeks faster, higher makes smaller files.").internal(),
        auto_encoder: bool = true => Opt::switch("Pick encoder automatically")
            .about("Uses the fastest encoder that works on this PC with the chosen file type and color format.").internal(),
        encoder: VideoEncoder = VideoEncoder::X264 => Opt::dropdown("Encoder", VideoEncoder::CHOICES)
            .about("Encoders that do not work on this PC are hidden.").internal(),
        quality: f32 = 18.0 => Opt::number("Quality", 0.0, 63.0).step(1.0)
            .about("Lower is better. The scale depends on the encoder, and ProRes and FFV1 ignore it.").internal(),
        color_format: ColorFormat = ColorFormat::Yuv420 => Opt::dropdown("Color format", ColorFormat::CHOICES)
            .about("4:2:0 8-bit plays almost everywhere.").internal(),
        container: Container = Container::Mp4 => Opt::dropdown("File type", Container::CHOICES).internal(),
        size: SizeTarget = SizeTarget::Best => Opt::dropdown("File size", SizeTarget::CHOICES)
            .about("Aims the whole video at a size you can upload. Lower sizes look worse on long videos.").internal(),
        blur: bool = false => Opt::switch("Motion blur")
            .about("Blends several rendered frames into each video frame, like a real camera. Exports take longer.").internal(),
        blur_samples: f32 = 8.0 => Opt::number("Blur samples", 2.0, 32.0).step(1.0)
            .about("Frames rendered for each video frame. More is smoother but slower to export.").internal(),
        shutter: f32 = 180.0 => Opt::number("Shutter angle", 15.0, 360.0).step(1.0).unit("°")
            .about("How much of each frame's motion is blended. 180° looks like film, 360° blurs the most.").internal(),
        output: String = String::new() => Opt::text("Output folder")
            .about("Empty saves to vision/replay/exports.").internal(),
        audio: bool = true => Opt::switch("Export game sound")
            .about("Uses your volume sliders. Music is picked during the export, so it can differ from the recording.").internal(),
        hud: bool = true => Opt::switch("Show HUD").internal(),
        hand: bool = true => Opt::switch("Show hand").internal(),
        scale_gui: bool = true => Opt::switch("Scale GUI with resolution")
            .about("Keeps the HUD the same size it is on your screen when exporting at a higher or lower resolution. Auto GUI scale already does this.").internal(),
        preview: bool = true => Opt::switch("Show preview while exporting")
            .about("Off shows only the status text.").internal(),
        extra_args: String = String::new() => Opt::text("Extra ffmpeg arguments")
            .about("Added after the options above, so they can override them.").internal(),
        ffmpeg: String = String::new() => Opt::text("ffmpeg path")
            .about("Empty uses your system ffmpeg if it can encode on the GPU, and otherwise installs one.").internal(),
        collide: bool = false => Opt::switch("Free camera collision")
            .about("Stops the free camera from flying through blocks.").internal(),
    }
}

/// The options the editor shows for an export besides its frame.
pub const EXPORT_OPTIONS: &[&str] = &["size", "blur", "audio", "hud", "hand"];
/// And those under "More settings".
pub const MORE_OPTIONS: &[&str] = &[
    "blur_samples",
    "shutter",
    "container",
    "auto_encoder",
    "encoder",
    "quality",
    "color_format",
    "keyframe_interval",
    "preview",
    "scale_gui",
    "output",
    "extra_args",
    "ffmpeg",
    "collide",
];

/// The encoders this computer has; empty until that was found out.
static SUPPORTED: RwLock<Vec<VideoEncoder>> = RwLock::new(Vec::new());

pub fn supported() -> Vec<VideoEncoder> {
    let supported = SUPPORTED.read().unwrap_or_else(PoisonError::into_inner);
    supported.clone()
}

/// Only these work here.
pub fn limit_encoders(supported: Vec<VideoEncoder>) {
    let Some(first) = supported.first().copied() else {
        return;
    };
    REPLAY.change(|r| {
        if !supported.contains(&r.encoder) {
            r.encoder = first;
        }
        r.pick(&supported);
    });
    *SUPPORTED.write().unwrap_or_else(PoisonError::into_inner) = supported;
}

/// Keeps the encoder, the file and the colours possible together after `changed` was set.
pub fn settle(changed: &str) {
    let supported = supported();
    REPLAY.change(|r| r.settle(changed, &supported));
}

impl Replay {
    fn pick(&mut self, supported: &[VideoEncoder]) {
        if self.auto_encoder {
            self.encoder = self.chosen(supported);
        }
    }
    fn chosen(&self, supported: &[VideoEncoder]) -> VideoEncoder {
        let aims = self.size != SizeTarget::Best;
        best_encoder(supported, self.container, self.color_format, aims, |_| true)
            .filter(|_| self.auto_encoder)
            .unwrap_or(self.encoder)
    }
    fn settle(&mut self, changed: &str, supported: &[VideoEncoder]) {
        match changed {
            "encoder" => {
                let spec = self.encoder.spec();
                if !spec.formats.contains(&self.color_format) {
                    self.color_format = spec.formats[0];
                }
                let files = spec.codec.containers();
                if !files.contains(&self.container) {
                    self.container = files[0];
                }
            }
            "auto_encoder" | "container" | "color_format" | "size" => self.pick(supported),
            _ => {}
        }
    }

    pub fn frame_rate(&self) -> u32 {
        clamp_frame_rate(self.fps as i32) as u32
    }
    pub fn clip_seconds(&self) -> i32 {
        self.length as i32
    }
    pub fn offers(&self, kind: highlights::Kind) -> bool {
        match kind {
            highlights::Kind::Combo => self.combos,
            highlights::Kind::Bed => self.beds,
            highlights::Kind::Kill | highlights::Kind::FinalKill => self.kills,
        }
    }
    pub fn stop_offering(&mut self, kind: highlights::Kind) {
        match kind {
            highlights::Kind::Combo => self.combos = false,
            highlights::Kind::Bed => self.beds = false,
            highlights::Kind::Kill | highlights::Kind::FinalKill => self.kills = false,
        }
    }

    /// Where recordings, clips and videos go; `root` is Vision's folder.
    pub fn folders(&self, root: &Path) -> crate::record::Folders {
        crate::record::Folders {
            recordings: root.join("replay").join("recordings"),
            clips: folder(root, &self.clips_folder, "clips"),
        }
    }
    pub fn exports(&self, root: &Path) -> PathBuf {
        folder(root, &self.output, "exports")
    }

    pub fn export_settings(&self, root: &Path) -> ExportSettings {
        let whole = |value: f32| value.round().max(0.0) as u32;
        ExportSettings {
            size: [whole(self.width), whole(self.height)],
            fps: self.frame_rate(),
            keyframe_interval: self.keyframe_interval,
            encoder: self.chosen(&supported()),
            quality: whole(self.quality),
            color_format: self.color_format,
            container: self.container,
            extra_args: self.extra_args.clone(),
            audio: self.audio,
            hud: self.hud,
            hand: self.hand,
            preview: self.preview,
            ffmpeg_path: self.ffmpeg.clone(),
            output: self.exports(root),
            auto_encoder: self.auto_encoder,
            blur_samples: if self.blur {
                whole(self.blur_samples).clamp(2, 32)
            } else {
                1
            },
            shutter: self.shutter.clamp(15.0, 360.0) / 360.0,
            ..ExportSettings::default()
        }
    }
}

fn folder(root: &Path, own: &str, name: &str) -> PathBuf {
    match own.trim() {
        "" => root.join("replay").join(name),
        own => root.join(own),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_encoder_brings_its_file_and_colours() {
        let mut r = Replay {
            auto_encoder: false,
            encoder: VideoEncoder::ProRes,
            ..Replay::default()
        };
        r.settle("encoder", &[]);
        assert!(r.encoder.spec().codec.containers().contains(&r.container));
        assert_ne!(r.container, Container::Mp4);
        assert!(r.encoder.spec().formats.contains(&r.color_format));
    }

    #[test]
    fn the_best_encoder_is_picked_unless_the_player_picks() {
        let have = [VideoEncoder::X264, VideoEncoder::NvencH264];
        let mut r = Replay::default();
        r.settle("container", &have);
        assert_eq!(r.encoder, VideoEncoder::NvencH264);
        r.auto_encoder = false;
        r.encoder = VideoEncoder::X264;
        r.settle("size", &have);
        assert_eq!(r.encoder, VideoEncoder::X264);
    }

    #[test]
    fn empty_folders_are_visions_own() {
        let r = Replay::default();
        let root = Path::new("vision");
        assert_eq!(r.exports(root), root.join("replay").join("exports"));
        let own = Replay {
            output: " videos ".into(),
            ..r
        };
        assert_eq!(own.exports(root), root.join("videos"));
    }

    #[test]
    fn the_editor_shows_every_option_the_menu_hides() {
        let mut shown = [EXPORT_OPTIONS, MORE_OPTIONS].concat();
        shown.extend(["width", "height", "fps"]);
        let options = vision_config::Module::options(&REPLAY);
        for option in options.iter().filter(|o| o.internal) {
            assert!(shown.contains(&option.key), "{}", option.key);
        }
    }
}
