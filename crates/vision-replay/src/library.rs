//! What the editor knows of each recording: its takes and clips, how busy it was, its pictures.
use crate::{
    file::{Clip, Entries, Highlight, Marker, Reader, deflate, inflate, kind},
    highlights::Kind,
    record::{Folders, merge_clip},
    timeline::TICKS_PER_SECOND,
};
use chrono::{Datelike as _, NaiveDate, NaiveDateTime, TimeDelta};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

pub const ACTIVITY_TICKS: i32 = 10;
pub(crate) const FILE_STAMP: &str = "%Y-%m-%d_%H-%M-%S-%3f";

fn stem(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    name.strip_suffix(".clip").unwrap_or(&name).into()
}

pub fn recorded_time(path: &Path, clip: Option<Clip>) -> Option<NaiveDateTime> {
    let time = NaiveDateTime::parse_from_str(&stem(path), FILE_STAMP).ok()?;
    let into = clip.map_or(0, |c| c.start / TICKS_PER_SECOND);
    Some(time + TimeDelta::seconds(into.into()))
}

pub fn day_label(day: Option<NaiveDate>, today: NaiveDate) -> String {
    let Some(day) = day else {
        return "Older".into();
    };
    match (today - day).num_days() {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ if day.year() == today.year() => day.format("%A, %b %-d").to_string(),
        _ => day.format("%b %-d, %Y").to_string(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub path: PathBuf,
    /// The takes, or the clips when it's one of those.
    pub clips: Vec<Clip>,
    pub first: i32,
    pub last: i32,
    /// How much happened, from 0 to 1 for each [`ACTIVITY_TICKS`].
    pub activity: Arc<Vec<f32>>,
    /// Where a screen was open.
    pub screens: Vec<Clip>,
    pub highlights: Vec<Highlight>,
    pub playable: bool,
    /// The one clip of the file this stands for.
    pub clip: Option<Clip>,
    pub window: Option<[u32; 2]>,
    /// Ticks at which a world was entered.
    pub entries: Vec<i32>,
    /// Ticks with a snapshot to start from.
    pub worlds: Vec<i32>,
    pub world: String,
    resumes: HashSet<i32>,
}

impl Info {
    fn empty(path: &Path) -> Self {
        Self {
            path: path.into(),
            clips: Vec::new(),
            first: 0,
            last: 0,
            activity: Arc::default(),
            screens: Vec::new(),
            highlights: Vec::new(),
            playable: false,
            clip: None,
            window: None,
            entries: Vec::new(),
            worlds: Vec::new(),
            world: String::new(),
            resumes: HashSet::new(),
        }
    }
    pub fn file_name(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
    pub fn is_clip_file(&self) -> bool {
        Folders::is_clip(&self.file_name())
    }
    /// What its name and star are kept under.
    pub fn key(&self) -> String {
        let name = self.file_name();
        match self.clip {
            None => name,
            Some(c) => format!("{name}#{}-{}", c.start, c.end),
        }
    }
    pub fn recorded_at(&self) -> Option<NaiveDateTime> {
        recorded_time(&self.path, self.clip)
    }
    fn clip_highlights(&self) -> impl DoubleEndedIterator<Item = &Highlight> {
        let within =
            |h: &&Highlight| (self.clip).is_some_and(|c| (c.start..=c.end).contains(&h.tick));
        self.highlights.iter().filter(within)
    }
    pub fn highlight_kind(&self) -> Option<Kind> {
        let last = self.clip_highlights().next_back()?;
        Kind::ALL.into_iter().find(|k| k.label() == last.text)
    }
    pub fn label(&self) -> String {
        let label = recorded_time(&self.path, self.clip).map_or_else(
            || stem(&self.path),
            |t| t.format("%b %-d, %H:%M").to_string(),
        );
        if !self.is_clip_file() {
            return label;
        }
        let title = self.clip.and_then(|_| clip_title(self.clip_highlights()));
        format!("{}, {label}", title.as_deref().unwrap_or("Clip"))
    }
    pub fn length(&self) -> i32 {
        self.clips.iter().map(|c| c.end - c.start).sum()
    }
    /// One for each take or clip in the file.
    pub fn split(self) -> Vec<Self> {
        let mut takes: Vec<Vec<Clip>> = Vec::new();
        for clip in &self.clips {
            match takes.last_mut() {
                Some(take) if self.resumes.contains(&clip.start) => take.push(*clip),
                _ => takes.push(vec![*clip]),
            }
        }
        if takes.is_empty() || !self.is_clip_file() && takes.len() == 1 {
            return vec![self];
        }
        let one = |clips: Vec<Clip>| Self {
            clip: Some(Clip::new(clips[0].start, clips[clips.len() - 1].end)),
            clips,
            ..self.clone()
        };
        takes.into_iter().map(one).collect()
    }
}

fn clip_title<'a>(highlights: impl Iterator<Item = &'a Highlight>) -> Option<String> {
    let mut counts: Vec<(&str, u32)> = Vec::new();
    for highlight in highlights {
        match counts.iter_mut().find(|(t, _)| *t == highlight.text) {
            Some((_, n)) => *n += 1,
            None => counts.push((&highlight.text, 1)),
        }
    }
    let name = |(i, (text, n)): (usize, &(&str, u32))| {
        let text = if i == 0 {
            (*text).to_owned()
        } else {
            text.to_lowercase()
        };
        if *n == 1 {
            text
        } else {
            format!("{text} ×{n}")
        }
    };
    let names: Vec<_> = counts.iter().enumerate().map(name).collect();
    (!names.is_empty()).then(|| names.join(" + "))
}

pub fn scan(path: &Path, protocol: i32) -> Info {
    let mut info = Info::empty(path);
    let Ok(mut reader) = Reader::open(path, protocol) else {
        return info;
    };
    let mut packets: Vec<u32> = Vec::new();
    let mut entries = Entries::default();
    let (mut take, mut clip, mut screen) = (0, None, None);
    let mut first = None;
    let wanted = |k, _| {
        matches!(
            k,
            kind::MARKER | kind::CLIP | kind::HIGHLIGHT | kind::WINDOW | kind::SCREEN
        )
    };
    while let Some(record) = reader.next_if(wanted) {
        let tick = record.tick;
        info.last = tick;
        if entries.enters(record.kind) {
            info.entries.push(tick);
        }
        match record.kind {
            kind::SPAWN => first = first.or(Some(tick)),
            kind::PLAY => {
                let bucket = (tick / ACTIVITY_TICKS).max(0) as usize;
                if packets.len() <= bucket {
                    packets.resize(bucket + 1, 0);
                }
                packets[bucket] += 1;
            }
            kind::MARKER => match Marker::of(&record.payload) {
                Some(Marker::Start) => (take, clip) = (tick, Some(tick)),
                Some(Marker::Resume) => {
                    info.resumes.insert(tick);
                    clip = Some(tick);
                }
                Some(Marker::Cancel) => {
                    info.clips.retain(|c| c.start < take);
                    clip = None;
                }
                Some(Marker::Stop | Marker::Pause) => {
                    info.clips
                        .extend(clip.take().map(|start| Clip::new(start, tick)));
                }
                None => {}
            },
            kind::CLIP => info.clips.extend(Clip::decode(&record.payload)),
            kind::WORLD => info.worlds.push(tick),
            kind::HIGHLIGHT => info
                .highlights
                .extend(Highlight::decode(tick, &record.payload)),
            kind::WINDOW => {
                let (sizes, _) = record.payload.as_chunks::<4>();
                if let [w, h] = sizes {
                    info.window = Some([w, h].map(|n| u32::from_be_bytes(*n)));
                }
            }
            kind::SCREEN => {
                let before = screen.take().map(|start| Clip::new(start, tick));
                info.screens.extend(before);
                screen = (!record.payload.is_empty()).then_some(tick);
            }
            _ => {}
        }
    }
    let to_end = |start| Clip::new(start, info.last);
    info.clips.extend(clip.map(to_end));
    info.screens.extend(screen.map(to_end));
    info.first = first.unwrap_or(0);
    let seen = |c: &Clip| Clip::new(c.start.max(info.first), c.end);
    let clips = info.clips.iter().map(seen).filter(|c| c.end > c.start);
    info.clips = clips.fold(Vec::new(), |all, c| merge_clip(&all, c));
    info.clips.sort_by_key(|c| c.start);
    let peak = packets.iter().max().copied().unwrap_or(0).max(1);
    let share = |n: &u32| (f64::from(*n) / f64::from(peak)).sqrt() as f32;
    info.activity = Arc::new(packets.iter().map(share).collect());
    info.playable = true;
    info.world = reader.header.world;
    info
}

pub fn activity_peak(activity: &[f32], from: i32, to: i32) -> f32 {
    let bucket = |tick: i32| (tick / ACTIVITY_TICKS).max(0) as usize;
    let part = activity.get(bucket(from)..=bucket(to).min(activity.len().max(1) - 1));
    part.unwrap_or_default().iter().copied().fold(0.0, f32::max)
}

pub const THUMBNAIL_TICKS: i32 = 5 * TICKS_PER_SECOND;
const THUMBNAIL_HEIGHT: u32 = 72;
const MAX_THUMBNAIL_WIDTH: u32 = 160;
const SAMPLES: u32 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumbnail {
    pub tick: i32,
    pub size: [u32; 2],
    /// Rows of red, green and blue.
    pub rgb: Arc<[u8]>,
}

pub fn thumbnail_size([w, h]: [u32; 2]) -> [u32; 2] {
    let width = (w * THUMBNAIL_HEIGHT / h.max(1)).clamp(1, MAX_THUMBNAIL_WIDTH);
    [width, THUMBNAIL_HEIGHT]
}

/// A small picture of a frame of plain RGB.
pub fn thumbnail(tick: i32, size: [u32; 2], rgb: &[u8]) -> Option<Thumbnail> {
    let [w, h] = size;
    if w == 0 || h == 0 || rgb.len() < (w * h * 3) as usize {
        return None;
    }
    let small = thumbnail_size(size);
    let mut out = Vec::with_capacity((small[0] * small[1] * 3) as usize);
    let at = |i: u32, s: u32, from: u32, to: u32| (i * SAMPLES + s) * from / (to * SAMPLES);
    for y in 0..small[1] {
        for x in 0..small[0] {
            let mut sum = [0u32; 3];
            for sample in 0..SAMPLES * SAMPLES {
                let px = at(x, sample % SAMPLES, w, small[0]);
                let py = at(y, sample / SAMPLES, h, small[1]);
                let i = ((py * w + px) * 3) as usize;
                for (sum, value) in sum.iter_mut().zip(&rgb[i..i + 3]) {
                    *sum += u32::from(*value);
                }
            }
            out.extend(sum.map(|s| (s / (SAMPLES * SAMPLES)) as u8));
        }
    }
    Some(Thumbnail {
        tick,
        size: small,
        rgb: out.into(),
    })
}

/// They are kept beside a recording, so that one from before has them too once it was watched.
pub fn thumbnail_file(recording: &Path) -> PathBuf {
    let mut name = recording.as_os_str().to_owned();
    name.push(".thumbs");
    name.into()
}

pub fn append_thumbnail(recording: &Path, thumbnail: &Thumbnail) -> io::Result<()> {
    use std::io::Write as _;
    // What a pixel differs from the one before packs far better.
    let rgb = &thumbnail.rgb;
    let left = |i: usize| i.checked_sub(3).map_or(0, |i| rgb[i]);
    let steps: Vec<u8> = (0..rgb.len())
        .map(|i| rgb[i].wrapping_sub(left(i)))
        .collect();
    let packed = deflate(&steps);
    let [w, h] = thumbnail.size;
    let head = [thumbnail.tick as u32, w, h, packed.len() as u32];
    let mut bytes = head.map(u32::to_be_bytes).concat();
    bytes.extend(packed);
    let mut options = fs::OpenOptions::new();
    let mut file = options
        .create(true)
        .append(true)
        .open(thumbnail_file(recording))?;
    file.write_all(&bytes)
}

/// By tick.
pub fn read_thumbnails(recording: &Path) -> Vec<Thumbnail> {
    let bytes = fs::read(thumbnail_file(recording)).unwrap_or_default();
    let mut rest = &bytes[..];
    let mut out = Vec::new();
    let mut next = || {
        let (head, after) = rest.split_first_chunk::<16>()?;
        let field = |i: usize| u32::from_be_bytes([0, 1, 2, 3].map(|b| head[i * 4 + b]));
        let (size, packed) = ([field(1), field(2)], field(3) as usize);
        let packed_bytes = after.get(..packed)?;
        rest = &after[packed..];
        if size[0] > MAX_THUMBNAIL_WIDTH || size[1] > THUMBNAIL_HEIGHT {
            return None;
        }
        let mut rgb = inflate(packed_bytes).ok()?;
        for i in 3..rgb.len() {
            rgb[i] = rgb[i].wrapping_add(rgb[i - 3]);
        }
        (rgb.len() == (size[0] * size[1] * 3) as usize).then(|| Thumbnail {
            tick: field(0) as i32,
            size,
            rgb: rgb.into(),
        })
    };
    while let Some(thumbnail) = next() {
        out.push(thumbnail);
    }
    out.sort_by_key(|t| t.tick);
    out.dedup_by_key(|t| t.tick);
    out
}

pub fn thumbnail_at(thumbnails: &[Thumbnail], tick: i32) -> Option<&Thumbnail> {
    let after = thumbnails.partition_point(|t| t.tick < tick);
    let near = [after.checked_sub(1), Some(after)];
    let near = near.into_iter().flatten().filter_map(|i| thumbnails.get(i));
    near.min_by_key(|t| (t.tick - tick).abs())
        .filter(|t| (t.tick - tick).abs() < THUMBNAIL_TICKS)
}

/// The nearest, or else the last before `tick`.
pub fn thumbnail_or_latest(thumbnails: &[Thumbnail], tick: i32) -> Option<&Thumbnail> {
    let before = thumbnails.partition_point(|t| t.tick <= tick).max(1) - 1;
    thumbnail_at(thumbnails, tick).or_else(|| thumbnails.get(before))
}

/// Every recording and clip, the newest first.
pub fn list(folders: &Folders) -> Vec<PathBuf> {
    let read = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten();
    let all = read(&folders.recordings).chain(read(&folders.clips));
    let mut files: Vec<PathBuf> = all
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == crate::file::EXTENSION))
        .collect();
    files.sort_by_cached_key(|p| std::cmp::Reverse(stem(p)));
    files.dedup();
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::tests::{dir, header, write};

    const NAME: &str = "2026-11-03_23-33-20-834.vreplay";
    const CLIPS: &str = "2026-11-03_23-33-20-834.clip.vreplay";
    fn c(start: i32, end: i32) -> Clip {
        Clip::new(start, end)
    }
    fn marker(marker: Marker) -> [u8; 1] {
        [marker as u8]
    }

    #[test]
    fn a_scan_finds_clips_screens_and_activity() {
        let dir = dir();
        let [start, stop] = [Marker::Start, Marker::Stop].map(marker);
        let play = (kind::PLAY, 10, &[1u8][..]);
        let path = write(
            &dir,
            NAME,
            &[
                (kind::CONFIG, 0, &[1]),
                (kind::SPAWN, 2, &[]),
                (kind::MARKER, 5, &start),
                play,
                play,
                play,
                play,
                (kind::SCREEN, 12, b"Inventory"),
                (kind::SCREEN, 15, &[]),
                (kind::MARKER, 20, &stop),
                (kind::MARKER, 30, &start),
                (kind::PLAY, 40, &[0; 1000]),
            ],
        );
        let info = scan(&path, header().protocol);
        assert!(info.playable);
        assert_eq!(info.clips, [c(5, 20), c(30, 40)]);
        assert_eq!(info.screens, [c(12, 15)]);
        assert_eq!((info.first, info.last), (2, 40));
        assert_eq!((info.activity[1], info.activity[4]), (1.0, 0.5));
        assert_eq!(activity_peak(&info.activity, 5, 15), 1.0);
        assert_eq!(activity_peak(&info.activity, 20, 25), 0.0);
        assert_eq!(activity_peak(&info.activity, 1000, 1005), 0.0);
        assert_eq!(activity_peak(&[], 0, 5), 0.0);
        assert_eq!(info.label(), "Nov 3, 23:33");
        assert_eq!(info.entries, [0]);
        assert!(!scan(&path, header().protocol + 1).playable);
    }

    #[test]
    fn takes_split_and_paused_pieces_stay_together() {
        use Marker::{Cancel, Pause, Resume, Start, Stop};
        let dir = dir();
        let marks = [
            (5, Start),
            (10, Pause),
            (15, Resume),
            (20, Stop),
            (30, Start),
            (35, Pause),
            (40, Resume),
            (45, Cancel),
            (50, Start),
            (60, Stop),
        ]
        .map(|(tick, m)| (tick, marker(m)));
        let mut records = vec![(kind::SPAWN, 0, &[][..])];
        records.extend(marks.iter().map(|(t, m)| (kind::MARKER, *t, &m[..])));
        let path = write(&dir, NAME, &records);
        let takes = scan(&path, header().protocol).split();
        assert_eq!(takes.len(), 2);
        assert_eq!(takes[0].clips, [c(5, 10), c(15, 20)]);
        assert_eq!(takes[1].clips, [c(50, 60)]);
        assert_eq!(takes[0].clip, Some(c(5, 20)));
        assert_eq!(takes[1].clip, Some(c(50, 60)));
    }

    #[test]
    fn files_of_clips_are_one_entry_each() {
        let dir = dir();
        let said = |text| Highlight::encode(0, text);
        let [bed, last, kill] = ["Bed broken", "Final kill", "Kill"].map(said);
        let clips = [c(100, 400), c(1400, 2000), c(1700, 2300)].map(Clip::encode);
        let path = write(
            &dir,
            CLIPS,
            &[
                (kind::SPAWN, 0, &[]),
                (kind::HIGHLIGHT, 300, &bed),
                (kind::HIGHLIGHT, 320, &last),
                (kind::HIGHLIGHT, 340, &kill),
                (kind::HIGHLIGHT, 360, &kill),
                (kind::CLIP, 400, &clips[0]),
                (kind::CLIP, 2000, &clips[1]),
                (kind::CLIP, 2300, &clips[2]),
            ],
        );
        let entries = scan(&path, header().protocol).split();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].clips, [c(1400, 2300)]);
        let title = "Bed broken + final kill + kill ×2, Nov 3, 23:33";
        assert_eq!(entries[0].label(), title);
        assert_eq!(entries[1].label(), "Clip, Nov 3, 23:34");
        assert_ne!(entries[0].key(), entries[1].key());
        assert_eq!(entries[0].highlight_kind(), Some(Kind::Kill));
    }

    #[test]
    fn days_are_named() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let today = day(2026, 12, 29);
        let label = |d| day_label(Some(d), today);
        assert_eq!(label(today), "Today");
        assert_eq!(label(day(2026, 12, 28)), "Yesterday");
        assert_eq!(label(day(2026, 11, 3)), "Tuesday, Nov 3");
        assert_eq!(label(day(2025, 11, 3)), "Nov 3, 2025");
        assert_eq!(day_label(None, today), "Older");
    }

    #[test]
    fn thumbnails_are_kept_beside_the_recording() {
        assert_eq!(thumbnail_size([1920, 1080]), [128, 72]);
        assert_eq!(thumbnail_size([5000, 1000]), [160, 72]);
        let dir = dir();
        let recording = dir.path().join(NAME);
        let picture: Vec<u8> = (0..256 * 144 * 3).map(|i| (i / 3 % 256) as u8).collect();
        let at = |tick| thumbnail(tick, [256, 144], &picture).unwrap();
        for tick in [200, 0] {
            append_thumbnail(&recording, &at(tick)).unwrap();
        }
        let all = read_thumbnails(&recording);
        assert_eq!(all, [at(0), at(200)]);
        assert_eq!(all[0].rgb.len(), 128 * 72 * 3);
        let near = |tick| thumbnail_at(&all, tick).map(|t| t.tick);
        assert_eq!([near(50), near(199), near(450)], [Some(0), Some(200), None]);
        assert_eq!(thumbnail_or_latest(&all, 450).unwrap().tick, 200);
        assert!(thumbnail_or_latest(&[], 0).is_none());
    }
}
