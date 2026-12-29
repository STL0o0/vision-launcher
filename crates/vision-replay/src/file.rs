//! The recording on disk: a header, then chunks of deflated records, each stamped with the client
//! tick it happened in. A torn end (a crash) loses only its last chunk.
use flate2::{Compression, bufread::ZlibDecoder, write::ZlibEncoder};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::JoinHandle,
    time::Duration,
};

/// What a record is.
pub mod kind {
    /// A configuration packet: the registries and tags the play packets' ids mean.
    pub const CONFIG: u8 = 0;
    /// A play packet, from the server or made by the client for its own player.
    pub const PLAY: u8 = 1;
    /// The player is in a world from here on.
    pub const SPAWN: u8 = 2;
    /// Something only this client heard or saw ([`crate::event`]).
    pub const EVENT: u8 = 3;
    /// Where the player looked, a rendered frame.
    pub const CAMERA: u8 = 4;
    /// A take began, ended, paused.
    pub const MARKER: u8 = 5;
    /// A screen opened (its name) or closed (nothing).
    pub const SCREEN: u8 = 6;
    /// The mouse, over a screen.
    pub const CURSOR: u8 = 7;
    /// A clip that was asked for.
    pub const CLIP: u8 = 8;
    pub const HIGHLIGHT: u8 = 9;
    /// The world was left, and the recording went on.
    pub const BREAK: u8 = 10;
    /// Everything a replay needs to begin here ([`super::World`]).
    pub const WORLD: u8 = 11;
    pub const WINDOW: u8 = 12;
    pub const LAST: u8 = WINDOW;
}

/// What a [`kind::MARKER`] says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Marker {
    Stop,
    Start,
    Pause,
    Resume,
    Cancel,
}

impl Marker {
    pub fn of(payload: &[u8]) -> Option<Self> {
        Some(match payload.first()? {
            0 => Self::Stop,
            1 => Self::Start,
            2 => Self::Pause,
            3 => Self::Resume,
            4 => Self::Cancel,
            _ => return None,
        })
    }
}

pub const EXTENSION: &str = "vreplay";
const MAGIC: &[u8; 4] = b"VREP";
const VERSION: u16 = 1;
const ROLL_BYTES: usize = 1 << 20;
const ROLL_TICKS: i32 = 100;
const MAX_PAYLOAD: usize = 96 << 20;
const MAX_CHUNK: usize = 128 << 20;
const CHUNK_HEADER: usize = 16;
/// A reserved place that nothing filled is passed over after this.
const RESERVED_FOR: Duration = Duration::from_secs(30);

fn bad(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

/// Ticks of a recording or of the timeline, `end` not in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Clip {
    pub start: i32,
    pub end: i32,
}

impl Clip {
    pub const fn new(start: i32, end: i32) -> Self {
        Self { start, end }
    }
    pub fn encode(self) -> Vec<u8> {
        [self.start.to_be_bytes(), self.end.to_be_bytes()].concat()
    }
    pub fn decode(payload: &[u8]) -> Option<Self> {
        let mut bytes = Bytes(payload);
        Some(Self::new(bytes.i32()?, bytes.i32()?))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Highlight {
    pub tick: i32,
    /// 0xRRGGBB.
    pub colour: u32,
    pub text: String,
}

impl Highlight {
    pub fn encode(colour: u32, text: &str) -> Vec<u8> {
        [&colour.to_be_bytes()[..], text.as_bytes()].concat()
    }
    pub fn decode(tick: i32, payload: &[u8]) -> Option<Self> {
        let mut bytes = Bytes(payload);
        Some(Self {
            tick,
            colour: bytes.i32()? as u32,
            text: String::from_utf8_lossy(bytes.0).into_owned(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub protocol: i32,
    pub game: String,
    pub uuid: u128,
    pub name: String,
    pub local: bool,
    /// The world's name, or the server's address.
    pub world: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub kind: u8,
    pub tick: i32,
    pub payload: Vec<u8>,
}

impl Record {
    pub fn new(kind: u8, tick: i32, payload: impl Into<Vec<u8>>) -> Self {
        Self {
            kind,
            tick,
            payload: payload.into(),
        }
    }
}

/// A packet as a record keeps it: its id, then its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub id: i32,
    pub body: Vec<u8>,
}

impl Frame {
    /// The id at the front of an encoded packet, and the rest.
    pub fn split(payload: &[u8]) -> Option<(i32, &[u8])> {
        let mut bytes = Bytes(payload);
        Some((bytes.varint()?, bytes.0))
    }
    pub fn decode(payload: &[u8]) -> Option<Self> {
        let (id, body) = Self::split(payload)?;
        Some(Self {
            id,
            body: body.to_vec(),
        })
    }
}

/// [`kind::CAMERA`]: where the player looked in a frame, `partial` of the way through the tick that
/// runs after the record's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub partial: f32,
    pub yaw: f32,
    pub pitch: f32,
}

impl Camera {
    pub fn encode(self) -> Vec<u8> {
        [self.partial, self.yaw, self.pitch]
            .map(f32::to_be_bytes)
            .concat()
    }
    pub fn decode(payload: &[u8]) -> Option<Self> {
        let mut bytes = Bytes(payload);
        let camera = Self {
            partial: bytes.f32()?,
            yaw: bytes.f32()?,
            pitch: bytes.f32()?,
        };
        let sound = [camera.partial, camera.yaw, camera.pitch];
        sound.iter().all(|v| v.is_finite()).then_some(camera)
    }
}

/// [`kind::WORLD`]: where the player was, and the packets that put a client there, each deflated
/// by itself so that whoever writes them can do so on many threads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    /// The dimension.
    pub level: String,
    /// Encoded packets, deflated ([`deflate`]).
    pub frames: Vec<Vec<u8>>,
}

impl World {
    pub fn encode(&self) -> Vec<u8> {
        let size: usize = self.frames.iter().map(|f| f.len() + 5).sum();
        let mut out = Vec::with_capacity(size + self.level.len() + 10);
        put_varint(&mut out, self.level.len() as i32);
        out.extend_from_slice(self.level.as_bytes());
        put_varint(&mut out, self.frames.len() as i32);
        for frame in &self.frames {
            put_varint(&mut out, frame.len() as i32);
            out.extend_from_slice(frame);
        }
        out
    }
    pub fn decode(payload: &[u8]) -> Option<Self> {
        let mut bytes = Bytes(payload);
        let level = bytes.blob()?;
        let count = bytes.varint()?;
        Some(Self {
            level: String::from_utf8_lossy(level).into_owned(),
            frames: (0..count)
                .map(|_| bytes.blob().map(<[u8]>::to_vec))
                .collect::<Option<_>>()?,
        })
    }
    /// The packets, encoded.
    pub fn packets(&self) -> io::Result<Vec<Vec<u8>>> {
        self.frames.iter().map(|frame| inflate(frame)).collect()
    }
}

pub fn deflate(bytes: &[u8]) -> Vec<u8> {
    let mut out = ZlibEncoder::new(
        Vec::with_capacity(bytes.len() / 4 + 16),
        Compression::fast(),
    );
    // Into memory: it can't fail.
    let _ = out.write_all(bytes);
    out.finish().unwrap_or_default()
}

pub fn inflate(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    ZlibDecoder::new(bytes)
        .take(MAX_CHUNK as u64)
        .read_to_end(&mut out)?;
    Ok(out)
}

pub(crate) struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(taken)
    }
    pub fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    pub fn u8(&mut self) -> Option<u8> {
        self.array().map(|[b]: [u8; 1]| b)
    }
    pub fn i32(&mut self) -> Option<i32> {
        self.array().map(i32::from_be_bytes)
    }
    pub fn f32(&mut self) -> Option<f32> {
        self.array().map(f32::from_be_bytes)
    }
    pub fn varint(&mut self) -> Option<i32> {
        let mut value = 0u32;
        for shift in (0..35).step_by(7) {
            let byte = self.u8()?;
            value |= u32::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Some(value as i32);
            }
        }
        None
    }
    pub fn blob(&mut self) -> Option<&'a [u8]> {
        let n = usize::try_from(self.varint()?).ok()?;
        self.take(n)
    }
}

pub(crate) fn put_varint(out: &mut Vec<u8>, value: i32) {
    let mut rest = value as u32;
    while rest > 0x7F {
        out.push(rest as u8 | 0x80);
        rest >>= 7;
    }
    out.push(rest as u8);
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    put_varint(out, text.len() as i32);
    out.extend_from_slice(text.as_bytes());
}

type Slot = Receiver<Option<Record>>;

enum Item {
    Record(Record),
    Slot(Slot),
    Flushed(Box<dyn FnOnce() + Send>),
}

/// Writes a recording on a thread of its own.
pub struct Writer {
    queue: Option<Sender<Item>>,
    thread: Option<JoinHandle<io::Result<()>>>,
    failed: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<String>>>,
}

/// A place kept in the recording for something that takes a while to put together. Dropped
/// unfilled, the recording goes on without it.
pub struct Reserved(Sender<Option<Record>>);

impl Reserved {
    pub fn fill(self, record: Record) {
        let _ = self.0.send(Some(record));
    }
}

impl Writer {
    pub fn create(path: &Path, header: &Header) -> io::Result<Self> {
        let mut file = File::create_new(path)?;
        file.write_all(&encode_header(header))?;
        let (queue, items) = mpsc::channel();
        let failed = Arc::new(AtomicBool::new(false));
        let failure = Arc::new(Mutex::new(None));
        let (thread_failed, thread_failure) = (failed.clone(), failure.clone());
        let thread = std::thread::Builder::new()
            .name("Replay recorder".into())
            .spawn(move || {
                let written = drain(file, &items);
                if let Err(error) = &written {
                    log::error!("The recording stopped early: {error}");
                    if let Ok(mut failure) = thread_failure.lock() {
                        *failure = Some(error.to_string());
                    }
                    thread_failed.store(true, Ordering::Release);
                }
                written
            })?;
        Ok(Self {
            queue: Some(queue),
            thread: Some(thread),
            failed,
            failure,
        })
    }

    fn send(&self, item: Item) {
        if !self.failed.load(Ordering::Acquire)
            && let Some(queue) = &self.queue
        {
            let _ = queue.send(item);
        }
    }
    pub fn write(&self, record: Record) {
        if record.payload.len() <= MAX_PAYLOAD {
            self.send(Item::Record(record));
        }
    }
    /// What fills this comes before everything written after it.
    pub fn reserve(&self) -> Reserved {
        let (fill, slot) = mpsc::channel();
        self.send(Item::Slot(slot));
        Reserved(fill)
    }
    /// `then` runs once everything written until now can be read from the file.
    pub fn flushed(&self, then: impl FnOnce() + Send + 'static) {
        self.send(Item::Flushed(Box::new(then)));
    }
    /// Why the recording stopped early, if it did.
    pub fn failure(&self) -> Option<String> {
        self.failure.lock().ok()?.clone()
    }
    /// Writes what is left and closes the file.
    pub fn close(mut self) -> io::Result<()> {
        self.finish()
    }
    fn finish(&mut self) -> io::Result<()> {
        self.queue = None;
        match self.thread.take().map(JoinHandle::join) {
            Some(Err(_)) => Err(io::Error::other("the recorder's thread panicked")),
            Some(Ok(written)) => written,
            None => Ok(()),
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

fn drain(file: File, items: &Receiver<Item>) -> io::Result<()> {
    let mut out = Chunks {
        file,
        raw: Vec::new(),
        first: 0,
        last: 0,
    };
    for item in items {
        match item {
            Item::Record(record) => out.append(record)?,
            Item::Slot(slot) => {
                if let Ok(Some(record)) = slot.recv_timeout(RESERVED_FOR)
                    && record.payload.len() <= MAX_PAYLOAD
                {
                    out.append(record)?;
                }
            }
            Item::Flushed(then) => {
                out.flush()?;
                then();
            }
        }
    }
    out.flush()
}

struct Chunks {
    file: File,
    raw: Vec<u8>,
    first: i32,
    last: i32,
}

impl Chunks {
    fn append(&mut self, record: Record) -> io::Result<()> {
        if record.payload.len() + self.raw.len() > MAX_CHUNK - 32 {
            self.flush()?;
        }
        let tick = record.tick.max(self.last);
        if self.raw.is_empty() {
            (self.first, self.last) = (tick, tick);
        }
        self.raw.push(record.kind);
        put_varint(&mut self.raw, tick - self.last);
        put_varint(&mut self.raw, record.payload.len() as i32);
        self.raw.extend_from_slice(&record.payload);
        self.last = tick;
        // A clip is worth its own chunk: it survives whatever comes next.
        let rolls = self.raw.len() >= ROLL_BYTES || tick - self.first >= ROLL_TICKS;
        if rolls || record.kind == kind::CLIP {
            self.flush()?;
        }
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.raw.is_empty() {
            return Ok(());
        }
        let packed = deflate(&self.raw);
        let mut chunk = Vec::with_capacity(CHUNK_HEADER + packed.len());
        for field in [
            packed.len() as u32,
            crc32fast::hash(&packed),
            self.first as u32,
            self.raw.len() as u32,
        ] {
            chunk.extend_from_slice(&field.to_be_bytes());
        }
        chunk.extend_from_slice(&packed);
        self.raw.clear();
        self.file.write_all(&chunk)
    }
}

/// Finds where a recording enters a world: the first packet of a connection, and each return to
/// the configuration phase after it.
#[derive(Clone, Debug, Default)]
pub struct Entries(Option<u8>);

impl Entries {
    pub fn enters(&mut self, record: u8) -> bool {
        if record == kind::BREAK {
            self.0 = None;
        }
        if !matches!(record, kind::CONFIG | kind::PLAY) {
            return false;
        }
        let entry = match self.0 {
            None => true,
            Some(last) => record == kind::CONFIG && last == kind::PLAY,
        };
        self.0 = Some(record);
        entry
    }
}

struct ChunkHeader {
    packed: usize,
    crc: u32,
    tick: i32,
    raw: usize,
}

pub struct Reader {
    file: BufReader<File>,
    pub header: Header,
    chunk: Vec<u8>,
    at: usize,
    peeked: Option<ChunkHeader>,
    tick: i32,
    ended: bool,
}

impl Reader {
    pub fn open(path: &Path, protocol: i32) -> io::Result<Self> {
        let mut file = BufReader::with_capacity(256 << 10, File::open(path)?);
        let header = read_header(&mut file)?;
        if header.protocol != protocol {
            return Err(bad(format!(
                "Recorded with protocol {} ({}), this game uses {protocol}",
                header.protocol, header.game
            )));
        }
        Ok(Self {
            file,
            header,
            chunk: Vec::new(),
            at: 0,
            peeked: None,
            tick: 0,
            ended: false,
        })
    }

    /// The next record. One that `keep` (its kind and tick) turns down comes without its payload,
    /// which is quicker to read past.
    pub fn next_if(&mut self, keep: impl Fn(u8, i32) -> bool) -> Option<Record> {
        if self.ended {
            return None;
        }
        let record = self.read(keep);
        // A torn or damaged chunk is where the recording ends.
        self.ended = record.is_none();
        record
    }

    fn read(&mut self, keep: impl Fn(u8, i32) -> bool) -> Option<Record> {
        loop {
            while self.at >= self.chunk.len() {
                self.next_chunk().ok()??;
            }
            let mut bytes = Bytes(&self.chunk[self.at..]);
            let kind = bytes.u8()?;
            let delta = bytes.varint().filter(|d| *d >= 0)?;
            let payload = bytes.blob()?;
            self.tick += delta;
            self.at = self.chunk.len() - bytes.0.len();
            if kind > kind::LAST {
                continue;
            }
            let payload = if keep(kind, self.tick) { payload } else { &[] };
            return Some(Record::new(kind, self.tick, payload));
        }
    }

    /// Passes over whole chunks that end before `tick`. Only at the very start.
    pub fn skip_before(&mut self, tick: i32) {
        if self.ended || self.at < self.chunk.len() || self.peeked.is_some() {
            return;
        }
        let mut skip = || -> io::Result<()> {
            let Some(mut current) = self.chunk_header()? else {
                return Ok(());
            };
            loop {
                let mut packed = vec![0; current.packed];
                self.file.read_exact(&mut packed)?;
                match self.chunk_header()? {
                    Some(next) if next.tick < tick => current = next,
                    next => {
                        self.peeked = next;
                        return self.unpack(&current, &packed);
                    }
                }
            }
        };
        if skip().is_err() {
            self.ended = true;
        }
    }

    fn next_chunk(&mut self) -> io::Result<Option<()>> {
        let header = match self.peeked.take() {
            Some(header) => Some(header),
            None => self.chunk_header()?,
        };
        let Some(header) = header else {
            return Ok(None);
        };
        let mut packed = vec![0; header.packed];
        self.file.read_exact(&mut packed)?;
        self.unpack(&header, &packed).map(Some)
    }

    fn chunk_header(&mut self) -> io::Result<Option<ChunkHeader>> {
        let mut bytes = [0; CHUNK_HEADER];
        match self.file.read_exact(&mut bytes) {
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            read => read?,
        }
        let field = |i: usize| u32::from_be_bytes([0, 1, 2, 3].map(|b| bytes[i * 4 + b]));
        let header = ChunkHeader {
            packed: field(0) as usize,
            crc: field(1),
            tick: field(2) as i32,
            raw: field(3) as usize,
        };
        if header.packed > MAX_CHUNK + (MAX_CHUNK >> 8) || header.raw > MAX_CHUNK {
            return Err(bad("a chunk is too large"));
        }
        Ok(Some(header))
    }

    fn unpack(&mut self, header: &ChunkHeader, packed: &[u8]) -> io::Result<()> {
        if crc32fast::hash(packed) != header.crc {
            return Err(bad("a chunk is damaged"));
        }
        self.chunk.clear();
        let mut raw = ZlibDecoder::new(packed).take(header.raw as u64 + 1);
        raw.read_to_end(&mut self.chunk)?;
        if self.chunk.len() != header.raw {
            return Err(bad("a chunk is not as long as it says"));
        }
        (self.at, self.tick) = (0, header.tick);
        Ok(())
    }

    /// The newest clip or take, to the end when it was never stopped.
    pub fn last_clip(&mut self) -> Option<Clip> {
        let (mut open, mut clip, mut last) = (None, None, 0);
        while let Some(record) = self.next_if(|k, _| matches!(k, kind::CLIP | kind::MARKER)) {
            last = record.tick;
            if record.kind == kind::CLIP {
                clip = Clip::decode(&record.payload).or(clip);
            }
            match (record.kind == kind::MARKER).then(|| Marker::of(&record.payload)) {
                Some(Some(Marker::Start | Marker::Resume)) => open = Some(record.tick),
                Some(Some(Marker::Cancel)) => open = None,
                Some(Some(Marker::Stop | Marker::Pause)) => {
                    if let Some(start) = open.take() {
                        clip = Some(Clip::new(start, record.tick));
                    }
                }
                _ => {}
            }
        }
        open.map(|start| Clip::new(start, last)).or(clip)
    }
}

impl Iterator for Reader {
    type Item = Record;
    fn next(&mut self) -> Option<Record> {
        self.next_if(|_, _| true)
    }
}

fn encode_header(header: &Header) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&VERSION.to_be_bytes());
    out.extend_from_slice(&header.protocol.to_be_bytes());
    out.extend_from_slice(&header.uuid.to_be_bytes());
    out.push(u8::from(header.local));
    for text in [&header.game, &header.name, &header.world] {
        put_text(&mut out, text);
    }
    out
}

fn read_header(file: &mut impl Read) -> io::Result<Header> {
    let mut fixed = [0; 27];
    file.read_exact(&mut fixed)?;
    let mut bytes = Bytes(&fixed);
    if bytes.take(4) != Some(MAGIC) {
        return Err(bad("Not a recording"));
    }
    let short = || bad("The recording has no header");
    let version = bytes.array().map(u16::from_be_bytes).ok_or_else(short)?;
    if version != VERSION {
        return Err(bad(format!("Unsupported recording format {version}")));
    }
    let protocol = bytes.i32().ok_or_else(short)?;
    let uuid = bytes.array().map(u128::from_be_bytes).ok_or_else(short)?;
    let local = bytes.u8() == Some(1);
    let mut text = || -> io::Result<String> {
        let mut size = 0u32;
        for shift in (0..21).step_by(7) {
            let mut byte = [0];
            file.read_exact(&mut byte)?;
            size |= u32::from(byte[0] & 0x7F) << shift;
            if byte[0] & 0x80 == 0 {
                break;
            }
        }
        let mut text = vec![0; size as usize];
        file.read_exact(&mut text)?;
        Ok(String::from_utf8_lossy(&text).into_owned())
    };
    Ok(Header {
        protocol,
        uuid,
        local,
        game: text()?,
        name: text()?,
        world: text()?,
    })
}

/// `path` with `.tmp` after it: written whole, then moved into place.
pub(crate) fn temporary(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    name.into()
}

/// The records of `from` that `keep` wants, as `to`.
pub fn copy(
    from: &Path,
    to: &Path,
    protocol: i32,
    keep: impl Fn(&Record) -> bool,
) -> io::Result<()> {
    let temp = temporary(to);
    let _ = fs::remove_file(&temp);
    let reader = Reader::open(from, protocol)?;
    let writer = Writer::create(&temp, &reader.header)?;
    for record in reader.filter(keep) {
        writer.write(record);
    }
    writer.close()?;
    fs::rename(temp, to)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use tempfile::TempDir;

    pub fn header() -> Header {
        Header {
            protocol: 775,
            game: "26.3".into(),
            uuid: 1 << 64 | 2,
            name: "Alex".into(),
            local: true,
            world: "Hypixel".into(),
        }
    }
    pub fn write(dir: &TempDir, name: &str, records: &[(u8, i32, &[u8])]) -> PathBuf {
        let path = dir.path().join(name);
        let writer = Writer::create(&path, &header()).unwrap();
        for (kind, tick, payload) in records {
            writer.write(Record::new(*kind, *tick, *payload));
        }
        writer.close().unwrap();
        path
    }
    pub fn dir() -> TempDir {
        tempfile::tempdir().unwrap()
    }
    pub fn read(path: &Path) -> Reader {
        Reader::open(path, 775).unwrap()
    }
    fn ticks(path: &Path) -> Vec<i32> {
        read(path).map(|r| r.tick).collect()
    }
    fn play(ticks: std::ops::Range<i32>) -> Vec<(u8, i32, &'static [u8])> {
        ticks
            .map(|tick| (kind::PLAY, tick, &[7u8] as &[u8]))
            .collect()
    }
    const START: &[u8] = &[Marker::Start as u8];
    const STOP: &[u8] = &[Marker::Stop as u8];

    #[test]
    fn what_is_written_is_read() {
        let dir = dir();
        let written: Vec<Record> = (0..350)
            .map(|t| Record::new((t % 9) as u8, t, [t as u8, 7]))
            .collect();
        let path = dir.path().join("a");
        let writer = Writer::create(&path, &header()).unwrap();
        written.iter().for_each(|r| writer.write(r.clone()));
        writer.close().unwrap();
        let reader = read(&path);
        assert_eq!(reader.header, header());
        assert_eq!(reader.collect::<Vec<_>>(), written);
        assert!(Reader::open(&path, 776).is_err());
    }

    #[test]
    fn a_flushed_recording_can_be_read_while_it_goes_on() {
        let dir = dir();
        let path = dir.path().join("live");
        let writer = Writer::create(&path, &header()).unwrap();
        writer.write(Record::new(kind::EVENT, 3, [1]));
        let (tell, told) = mpsc::channel();
        writer.flushed(move || tell.send(()).unwrap());
        told.recv().unwrap();
        assert_eq!(ticks(&path), [3]);
    }

    #[test]
    fn a_reserved_place_keeps_its_order() {
        let dir = dir();
        let path = dir.path().join("slots");
        let writer = Writer::create(&path, &header()).unwrap();
        let (world, dropped) = (writer.reserve(), writer.reserve());
        writer.write(Record::new(kind::PLAY, 9, [1]));
        drop(dropped);
        world.fill(Record::new(kind::WORLD, 8, [2]));
        writer.close().unwrap();
        let kinds: Vec<u8> = read(&path).map(|r| r.kind).collect();
        assert_eq!(kinds, [kind::WORLD, kind::PLAY]);
    }

    #[test]
    fn a_late_stamp_keeps_its_order() {
        let dir = dir();
        let late = write(&dir, "a", &[(kind::PLAY, 5, &[1]), (kind::MARKER, 4, STOP)]);
        assert_eq!(ticks(&late), [5, 5]);
        let rolled = [
            (kind::PLAY, 0, &[1][..]),
            (kind::WORLD, 101, &[2]),
            (kind::PLAY, 100, &[3]),
        ];
        let mut reader = read(&write(&dir, "b", &rolled));
        reader.skip_before(101);
        assert_eq!(reader.map(|r| r.tick).collect::<Vec<_>>(), [0, 101, 101]);
    }

    #[test]
    fn a_torn_or_damaged_chunk_ends_the_recording() {
        let dir = dir();
        let path = write(&dir, "a", &play(0..303));
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, &bytes[..bytes.len() - 3]).unwrap();
        assert_eq!(ticks(&path), (0..202).collect::<Vec<_>>());
        let first = encode_header(&header()).len();
        let packed = u32::from_be_bytes(bytes[first..first + 4].try_into().unwrap()) as usize;
        let mut damaged = bytes;
        damaged[first + CHUNK_HEADER + packed + CHUNK_HEADER] ^= 0x55;
        fs::write(&path, damaged).unwrap();
        assert_eq!(ticks(&path), (0..101).collect::<Vec<_>>());
    }

    #[test]
    fn a_record_from_a_newer_vision_is_passed_over() {
        let dir = dir();
        let records = [
            (kind::PLAY, 1, &[1][..]),
            (kind::LAST + 1, 3, &[2, 3, 4]),
            (kind::LAST, 4, &[5]),
        ];
        assert_eq!(ticks(&write(&dir, "a", &records)), [1, 4]);
    }

    #[test]
    fn the_last_clip_is_the_newest() {
        let dir = dir();
        let takes = [
            (kind::MARKER, 10, START),
            (kind::MARKER, 20, STOP),
            (kind::MARKER, 30, START),
            (kind::MARKER, 45, STOP),
            (kind::PLAY, 50, &[1]),
        ];
        let clip = &Clip::new(5, 500).encode()[..];
        for (i, (records, last)) in [
            (&takes[..], Some(Clip::new(30, 45))),
            // Never stopped: to the end.
            (&[takes[0], (kind::PLAY, 19, &[1])], Some(Clip::new(10, 19))),
            (&[(kind::PLAY, 9, &[1])], None),
            (
                &[takes[0], takes[1], (kind::CLIP, 500, clip)],
                Some(Clip::new(5, 500)),
            ),
            (
                &[takes[0], (kind::CLIP, 20, clip), (kind::PLAY, 30, &[1])],
                Some(Clip::new(10, 30)),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let path = write(&dir, &format!("{i}"), records);
            assert_eq!(read(&path).last_clip(), last, "{i}");
        }
    }

    #[test]
    fn a_clip_survives_a_crash_right_after_it() {
        let dir = dir();
        let clip = Clip::new(1, 2);
        let path = write(
            &dir,
            "a",
            &[(kind::CLIP, 2, &clip.encode()), (kind::PLAY, 3, &[1])],
        );
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, &bytes[..bytes.len() - 3]).unwrap();
        assert_eq!(read(&path).last_clip(), Some(clip));
    }

    #[test]
    fn skipping_drops_only_earlier_chunks() {
        let dir = dir();
        let path = write(&dir, "a", &play(0..1000));
        let mut reader = read(&path);
        reader.skip_before(650);
        let left: Vec<i32> = reader.map(|r| r.tick).collect();
        assert!((500..=650).contains(&left[0]), "{}", left[0]);
        assert_eq!(left, (left[0]..1000).collect::<Vec<_>>());
        let mut reader = read(&path);
        reader.skip_before(5000);
        assert_eq!(reader.filter(|r| r.tick == 999).count(), 1);
    }

    #[test]
    fn a_payload_nobody_wants_keeps_its_tick() {
        let dir = dir();
        let path = write(
            &dir,
            "a",
            &[(kind::PLAY, 3, &[1, 2, 3]), (kind::SPAWN, 4, &[4])],
        );
        let mut reader = read(&path);
        let mut next = || reader.next_if(|k, _| k != kind::PLAY).unwrap();
        assert_eq!(next(), Record::new(kind::PLAY, 3, []));
        assert_eq!(next(), Record::new(kind::SPAWN, 4, [4]));
    }

    #[test]
    fn small_records_survive() {
        let highlight = Highlight {
            tick: 7,
            colour: 0xFFAA00,
            text: "Combo".into(),
        };
        let payload = Highlight::encode(0xFFAA00, "Combo");
        assert_eq!(Highlight::decode(7, &payload), Some(highlight));
        let world = World {
            level: "minecraft:the_nether".into(),
            frames: vec![deflate(&[1, 2, 3]), deflate(&[9; 4096])],
        };
        let read = World::decode(&world.encode()).unwrap();
        assert_eq!(read, world);
        assert_eq!(read.packets().unwrap(), [vec![1, 2, 3], vec![9; 4096]]);
        assert_eq!(World::decode(&world.encode()[..40]), None);
        assert_eq!(Frame::split(&[0x27, 5, 6]), Some((0x27, &[5, 6][..])));
        assert_eq!(Frame::split(&[0xAC, 0x02, 9]), Some((300, &[9][..])));
        assert_eq!((Frame::split(&[]), Frame::split(&[0x80])), (None, None));
    }
}
