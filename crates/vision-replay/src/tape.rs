//! Reads a recording as a replay goes through it: from the nearest place it can begin at, then
//! tick by tick.
use crate::file::{Entries, Header, Reader, Record, World, kind};
use std::{
    io,
    path::{Path, PathBuf},
};

/// What a replay begins with.
#[derive(Debug, Default)]
pub struct Boot {
    /// The tick it begins at.
    pub tick: i32,
    /// The configuration of the world's connection, encoded packets.
    pub config: Vec<Vec<u8>>,
    /// The world as it was; without one the world is entered as it was live.
    pub world: Option<World>,
    /// The screen that was open.
    pub screen: Option<String>,
    pub window: Option<[u32; 2]>,
    /// The player had arrived.
    pub spawned: bool,
}

pub struct Tape {
    path: PathBuf,
    protocol: i32,
    reader: Reader,
    /// The one after the last tick that was read.
    next: Option<Record>,
    /// The ticks a replay can begin at, and whether by a snapshot, sorted.
    starts: Vec<(i32, bool)>,
}

impl Tape {
    /// `entries` and `worlds` are where a world is entered and where one is described
    /// ([`crate::library::scan`]).
    pub fn open(path: &Path, protocol: i32, entries: &[i32], worlds: &[i32]) -> io::Result<Self> {
        let mut starts: Vec<_> = (entries.iter().map(|t| (*t, false)))
            .chain(worlds.iter().map(|t| (*t, true)))
            .collect();
        // A snapshot in the tick of an entry comes after it.
        starts.sort_unstable();
        Ok(Self {
            path: path.into(),
            protocol,
            reader: Reader::open(path, protocol)?,
            next: None,
            starts,
        })
    }

    pub fn header(&self) -> &Header {
        &self.reader.header
    }

    /// Where a replay of `tick` begins.
    pub fn start_of(&self, tick: i32) -> i32 {
        let at = self.starts.partition_point(|s| s.0 <= tick);
        self.starts[..at].last().map_or(0, |s| s.0)
    }

    /// Goes to the last place at or before `tick` that a replay can begin at.
    pub fn boot(&mut self, tick: i32) -> io::Result<Boot> {
        let at = self.starts.partition_point(|s| s.0 <= tick);
        let start = self.starts[..at].last().copied();
        let (from, by_world) = start.unwrap_or((0, false));
        // The connection the snapshot belongs to: its configuration is needed with it.
        let entry = self.starts[..at].iter().rev().find(|s| !s.1);
        let mut reader = Reader::open(&self.path, self.protocol)?;
        reader.skip_before(entry.map_or(0, |e| e.0));
        let mut boot = Boot {
            tick: from,
            ..Boot::default()
        };
        let mut entries = Entries::default();
        // The number of entries still to come in the tick of the one that counts: several can be
        // in one tick, and only the last is where the replay begins.
        let wanted = |k: u8, t: i32| {
            matches!(k, kind::CONFIG | kind::SCREEN | kind::WINDOW | kind::SPAWN)
                || k == kind::WORLD && t >= from
        };
        self.next = None;
        let mut config = Vec::new();
        while let Some(record) = reader.next_if(wanted) {
            if record.tick > from || !by_world && record.tick == from && record.kind == kind::PLAY {
                // Its payload was left out: it is read again below.
                break;
            }
            if entries.enters(record.kind) || record.kind == kind::BREAK {
                config.clear();
                boot.spawned = false;
            }
            match record.kind {
                kind::CONFIG => config.push(record.payload),
                kind::SPAWN => boot.spawned = true,
                kind::SCREEN => {
                    let name = String::from_utf8_lossy(&record.payload);
                    boot.screen = (!name.is_empty()).then(|| name.into_owned());
                }
                kind::WINDOW => boot.window = window(&record.payload),
                kind::WORLD if by_world && record.tick == from => {
                    boot.world = World::decode(&record.payload);
                    break;
                }
                _ => {}
            }
        }
        boot.config = config;
        self.rewind_to(from, by_world)?;
        Ok(boot)
    }

    /// Makes the next record the first one after the start: a snapshot, or the configuration.
    fn rewind_to(&mut self, from: i32, by_world: bool) -> io::Result<()> {
        self.reader = Reader::open(&self.path, self.protocol)?;
        self.reader.skip_before(from);
        while let Some(record) = self.reader.next_if(|_, t| t >= from) {
            if record.tick < from {
                continue;
            }
            let start = if by_world {
                record.kind == kind::WORLD
            } else {
                record.kind == kind::PLAY
            };
            if start && by_world {
                self.next = self.reader.next();
                return Ok(());
            }
            if start || record.tick > from {
                self.next = Some(record);
                return Ok(());
            }
        }
        self.next = None;
        Ok(())
    }

    /// Everything up to and with `tick` that hasn't been read yet.
    pub fn until(&mut self, tick: i32) -> Vec<Record> {
        let mut records = Vec::new();
        while let Some(record) = self.next.take() {
            if record.tick > tick {
                self.next = Some(record);
                break;
            }
            // Only a start needs the snapshots.
            self.next = self.reader.next_if(|k, _| k != kind::WORLD);
            if record.kind != kind::WORLD {
                records.push(record);
            }
        }
        records
    }

    pub fn ended(&self) -> bool {
        self.next.is_none()
    }
}

/// The size in a [`kind::WINDOW`].
pub fn window(payload: &[u8]) -> Option<[u32; 2]> {
    let (sizes, _) = payload.as_chunks::<4>();
    match sizes {
        [w, h] => Some([*w, *h].map(u32::from_be_bytes)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        file::tests::{dir, write},
        library::scan,
    };

    fn tape(records: &[(u8, i32, &[u8])]) -> (tempfile::TempDir, Tape) {
        let dir = dir();
        let path = write(&dir, "a.vreplay", records);
        let info = scan(&path, 775);
        let tape = Tape::open(&path, 775, &info.entries, &info.worlds).unwrap();
        (dir, tape)
    }
    fn at(records: &[Record]) -> Vec<(i32, u8)> {
        records
            .iter()
            .map(|r| (r.tick, r.payload.first().copied().unwrap_or(0)))
            .collect()
    }

    #[test]
    fn a_replay_begins_at_the_entry_with_its_configuration() {
        let (_dir, mut tape) = tape(&[
            (kind::CONFIG, 0, &[1]),
            (kind::CONFIG, 0, &[2]),
            (kind::PLAY, 1, &[3]),
            (kind::PLAY, 5, &[4]),
            (kind::PLAY, 9, &[5]),
        ]);
        let boot = tape.boot(7).unwrap();
        assert_eq!((boot.tick, boot.world.is_none()), (0, true));
        assert_eq!(boot.config, [vec![1], vec![2]]);
        assert_eq!(at(&tape.until(5)), [(1, 3), (5, 4)]);
        assert!(!tape.ended());
        assert_eq!(at(&tape.until(100)), [(9, 5)]);
        assert!(tape.ended());
        // Going back begins anew.
        tape.boot(2).unwrap();
        assert_eq!(at(&tape.until(1)), [(1, 3)]);
    }

    #[test]
    fn a_replay_begins_at_the_nearest_snapshot() {
        let world = World {
            level: "minecraft:the_end".into(),
            frames: vec![vec![9]],
        }
        .encode();
        let (_dir, mut tape) = tape(&[
            (kind::CONFIG, 0, &[1]),
            (kind::PLAY, 0, &[2]),
            (kind::SPAWN, 2, &[]),
            (kind::SCREEN, 3, b"Chat"),
            (kind::PLAY, 10, &[3]),
            (kind::WORLD, 10, &world),
            (kind::PLAY, 10, &[4]),
            (kind::PLAY, 12, &[5]),
            (kind::WORLD, 20, &world),
        ]);
        let boot = tape.boot(15).unwrap();
        assert_eq!((boot.tick, boot.spawned), (10, true));
        assert_eq!(boot.world.unwrap().level, "minecraft:the_end");
        assert_eq!(boot.config, [vec![1]]);
        assert_eq!(boot.screen.as_deref(), Some("Chat"));
        assert_eq!(at(&tape.until(15)), [(10, 4), (12, 5)]);
        assert_eq!(tape.start_of(9), 0);
        assert_eq!(tape.start_of(20), 20);
    }

    #[test]
    fn a_second_world_has_its_own_configuration() {
        let (_dir, mut tape) = tape(&[
            (kind::CONFIG, 0, &[1]),
            (kind::PLAY, 0, &[2]),
            (kind::CONFIG, 50, &[7]),
            (kind::PLAY, 51, &[8]),
        ]);
        let boot = tape.boot(60).unwrap();
        assert_eq!((boot.tick, boot.config), (50, vec![vec![7]]));
        assert_eq!(at(&tape.until(60)), [(51, 8)]);
    }

    #[test]
    fn an_empty_tape_has_nothing() {
        let (_dir, mut tape) = tape(&[]);
        assert_eq!(tape.boot(9).unwrap().tick, 0);
        assert!(tape.until(9).is_empty() && tape.ended());
    }
}
