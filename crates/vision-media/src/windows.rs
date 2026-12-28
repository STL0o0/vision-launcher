//! Windows' media controls, the ones over the volume slider.
use crate::{Art, Can, Command, Filter, Playing};
use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionMediaProperties as Song,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::{Buffer, DataReader, InputStreamOptions},
    core::Result,
};

/// Times are in 100 ns here, and dates since 1601.
const MS: f64 = 10_000.0;
const TO_1970: i64 = 116_444_736_000_000_000;
/// A bigger cover is no cover.
const BIGGEST: u64 = 16 << 20;
/// Players give the last song's cover, or none, for a moment after a new one has begun.
const SETTLED: Duration = Duration::from_secs(6);

#[derive(Default)]
pub(crate) struct Players {
    manager: Option<Manager>,
    /// The song the cover belongs to, since when, and when that was last looked at.
    cover: Option<Cover>,
    /// For a player that doesn't say when it was where it says: that and since when.
    still: Option<(String, f64, bool, Instant)>,
    failed: bool,
}

struct Cover {
    of: [String; 4],
    since: Instant,
    looked: Option<Instant>,
    art: Option<Arc<Art>>,
}

impl Players {
    /// Carries out `commands` and says what the most wanted player plays.
    pub fn look(&mut self, filter: &Filter, commands: VecDeque<Command>) -> Option<Playing> {
        let playing = self.read(filter, commands);
        if let Err(e) = &playing {
            // A player that is closing makes one of these too; the next look asks anew.
            self.manager = None;
            if !std::mem::replace(&mut self.failed, true) {
                log::warn!("the media controls don't answer: {e}");
            }
        }
        playing.ok().flatten()
    }

    fn read(&mut self, filter: &Filter, commands: VecDeque<Command>) -> Result<Option<Playing>> {
        let manager = match &self.manager {
            Some(manager) => manager.clone(),
            None => {
                let manager = Manager::RequestAsync()?.join()?;
                self.manager.insert(manager).clone()
            }
        };
        let Some(session) = pick(&manager, filter)? else {
            return Ok(None);
        };
        for command in commands {
            // Whether it did shows when it is read next.
            let _ = match command {
                Command::Previous => session.TrySkipPreviousAsync()?.join(),
                Command::Toggle => session.TryTogglePlayPauseAsync()?.join(),
                Command::Next => session.TrySkipNextAsync()?.join(),
                Command::Seek(to) => {
                    session.TryChangePlaybackPositionAsync((to * MS) as i64)?.join()
                }
            };
        }
        let song = session.TryGetMediaPropertiesAsync()?.join()?;
        let text = |of: Result<windows::core::HSTRING>| of.map(|t| t.to_string_lossy()).unwrap_or_default();
        let (title, mut artist) = (text(song.Title()), text(song.Artist()));
        if title.is_empty() {
            return Ok(None);
        }
        if artist.is_empty() {
            artist = text(song.AlbumArtist());
        }
        let (source, album) = (text(session.SourceAppUserModelId()), text(song.AlbumTitle()));
        let info = session.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == Status::Playing;
        let rate = info.PlaybackRate().and_then(|r| r.Value());
        let rate = rate.ok().filter(|r| *r > 0.0).unwrap_or(1.0);
        let controls = info.Controls()?;
        let time = session.GetTimelineProperties()?;
        let start = time.StartTime()?.Duration;
        let ms = |ticks: i64| ((ticks - start) as f64 / MS).max(0.0);
        let length = ms(time.EndTime()?.Duration);
        let can = Can {
            previous: controls.IsPreviousEnabled()?,
            next: controls.IsNextEnabled()?,
            toggle: controls.IsPlayPauseToggleEnabled()?
                || controls.IsPlayEnabled()?
                || controls.IsPauseEnabled()?,
            seek: controls.IsPlaybackPositionEnabled()? && length > 0.0,
        };
        let read = Instant::now();
        let said = ms(time.Position()?.Duration);
        let gone = self.gone(&title, said, playing, time.LastUpdatedTime()?.UniversalTime, read);
        let position = said + if playing { gone * rate } else { 0.0 };
        let art = self.cover([&source, &title, &artist, &album].map(Clone::clone), &song, read);
        Ok(Some(Playing {
            source,
            title,
            artist,
            album,
            playing,
            position: if length > 0.0 { position.min(length) } else { position },
            length,
            rate,
            can,
            art,
            read,
        }))
    }

    /// Milliseconds since the player was where it says.
    fn gone(&mut self, title: &str, said: f64, playing: bool, when: i64, now: Instant) -> f64 {
        let still = self.still.as_ref();
        let same = still.filter(|(t, at, was, _)| t == title && *at == said && *was == playing);
        let since = same.map_or(now, |(.., since)| *since);
        self.still = Some((title.into(), said, playing, since));
        if when <= TO_1970 {
            return (now - since).as_secs_f64() * 1000.0;
        }
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        (clock.as_secs_f64() * 1000.0 - (when - TO_1970) as f64 / MS).max(0.0)
    }

    fn cover(&mut self, of: [String; 4], song: &Song, now: Instant) -> Option<Arc<Art>> {
        let last = self.cover.take();
        let mut cover = last.filter(|c| c.of == of).unwrap_or(Cover {
            of,
            since: now,
            looked: None,
            art: None,
        });
        let settling = now - cover.since < SETTLED;
        let due = |at: Instant| settling && now - at > Duration::from_millis(900);
        if cover.looked.is_none_or(due) {
            cover.looked = Some(now);
            match picture(song) {
                Ok(bytes) if cover.art.as_ref().is_some_and(|art| art.bytes == bytes) => {}
                Ok(bytes) => cover.art = Some(Arc::new(Art { bytes })),
                // Most often: it has none, or not yet.
                Err(_) => {}
            }
        }
        self.cover.insert(cover).art.clone()
    }
}

fn pick(manager: &Manager, filter: &Filter) -> Result<Option<Session>> {
    let name = |s: &Session| s.SourceAppUserModelId().map(|id| id.to_string_lossy());
    let current = manager.GetCurrentSession().and_then(|s| name(&s)).ok();
    let mut best = None;
    let sessions = manager.GetSessions()?;
    for i in 0..sessions.Size()? {
        let session = sessions.GetAt(i)?;
        let Ok(source) = name(&session) else { continue };
        let playing = session.GetPlaybackInfo().and_then(|info| info.PlaybackStatus());
        let playing = playing == Ok(Status::Playing);
        let rank = filter.rank(&source, playing, current.as_ref() == Some(&source));
        if let Some(rank) = rank
            && best.as_ref().is_none_or(|(most, _)| rank > *most)
        {
            best = Some((rank, session));
        }
    }
    Ok(best.map(|(_, session)| session))
}

fn picture(song: &Song) -> Result<Vec<u8>> {
    let stream = song.Thumbnail()?.OpenReadAsync()?.join()?;
    let size = stream.Size()?.min(BIGGEST) as u32;
    let read = stream.ReadAsync(&Buffer::Create(size)?, size, InputStreamOptions::None)?;
    let reader = DataReader::FromBuffer(&read.join()?)?;
    let mut bytes = vec![0; reader.UnconsumedBufferLength()? as usize];
    reader.ReadBytes(&mut bytes)?;
    if bytes.is_empty() {
        return Err(windows::core::Error::empty());
    }
    Ok(bytes)
}
