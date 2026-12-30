//! What Linux' players say over D-Bus: MPRIS, which Spotify, browsers and nearly every other
//! player speak.
use crate::{Art, Can, Command, Filter, Playing};
use std::{
    collections::{HashMap, VecDeque},
    io::Read as _,
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use zbus::{
    Result,
    blocking::{Connection, Proxy, connection, fdo::DBusProxy, proxy},
    proxy::CacheProperties,
    zvariant::{ObjectPath, OwnedValue, Value},
};

const PLAYERS: &str = "org.mpris.MediaPlayer2.";
/// Stands for whichever player was used last, which is in the list itself.
const STAND_IN: &str = "playerctld";
/// Times are in microseconds here.
const MS: f64 = 1000.0;
/// A bigger cover is no cover.
const BIGGEST: u64 = 16 << 20;

type Song = HashMap<String, OwnedValue>;

#[derive(Default)]
pub(crate) struct Players {
    bus: Option<Connection>,
    /// The cover last asked for: its address, and what came.
    cover: Option<(String, Arc<OnceLock<Option<Arc<Art>>>>)>,
    failed: bool,
}

impl Players {
    /// Carries out `commands` and says what the most wanted player plays.
    pub fn look(&mut self, filter: &Filter, commands: VecDeque<Command>) -> Option<Playing> {
        let playing = self.read(filter, commands);
        if let Err(e) = &playing {
            // A player that is closing makes one of these too; the next look asks anew.
            self.bus = None;
            if !std::mem::replace(&mut self.failed, true) {
                log::warn!("the media players don't answer: {e}");
            }
        }
        playing.ok().flatten()
    }

    fn read(&mut self, filter: &Filter, commands: VecDeque<Command>) -> Result<Option<Playing>> {
        let bus = match &self.bus {
            Some(bus) => bus.clone(),
            None => {
                // One that hangs must not take the others with it.
                let bus = connection::Builder::session()?.method_timeout(Duration::from_secs(1));
                self.bus.insert(bus.build()?).clone()
            }
        };
        let Some((source, player)) = pick(&bus, filter)? else {
            return Ok(None);
        };
        let song: Song = player.get_property("Metadata")?;
        for command in commands {
            // Whether it did shows when it is read next.
            let _ = match command {
                Command::Previous => player.call_method("Previous", &()),
                Command::Toggle => player.call_method("PlayPause", &()),
                Command::Next => player.call_method("Next", &()),
                Command::Seek(to) => match track(&song) {
                    Some(track) => player.call_method("SetPosition", &(track, (to * MS) as i64)),
                    None => continue,
                },
            };
        }
        let title = text(&song, "xesam:title");
        if title.is_empty() {
            return Ok(None);
        }
        let mut artist = list(&song, "xesam:artist");
        if artist.is_empty() {
            artist = list(&song, "xesam:albumArtist");
        }
        // What a player leaves out it can't do, or doesn't know.
        let able = |name| player.get_property::<bool>(name).unwrap_or(false);
        let length = number(&song, "mpris:length") / MS;
        let position = player.get_property::<i64>("Position").unwrap_or(0) as f64 / MS;
        let read = Instant::now();
        let rate = player.get_property::<f64>("Rate").ok().filter(|r| *r > 0.0);
        Ok(Some(Playing {
            can: Can {
                previous: able("CanGoPrevious"),
                next: able("CanGoNext"),
                toggle: able("CanPause") || able("CanPlay"),
                seek: able("CanSeek") && length > 0.0 && track(&song).is_some(),
            },
            playing: plays(&player),
            position: if length > 0.0 { position.clamp(0.0, length) } else { position.max(0.0) },
            length,
            rate: rate.unwrap_or(1.0),
            art: self.cover(text(&song, "mpris:artUrl")),
            album: text(&song, "xesam:album"),
            source,
            title,
            artist,
            read,
        }))
    }

    /// The cover at `address`, once it is here.
    fn cover(&mut self, address: String) -> Option<Arc<Art>> {
        if address.is_empty() {
            return None;
        }
        if self.cover.as_ref().is_none_or(|(of, _)| *of != address) {
            let came = Arc::new(OnceLock::new());
            self.cover = Some((address.clone(), came.clone()));
            let get = move || {
                let _ = came.set(picture(&address).map(|bytes| Arc::new(Art { bytes })));
            };
            let _ = std::thread::Builder::new().name("vision-cover".into()).spawn(get);
        }
        self.cover.as_ref()?.1.get()?.clone()
    }
}

fn plays(player: &Proxy<'_>) -> bool {
    player.get_property::<String>("PlaybackStatus").is_ok_and(|s| s == "Playing")
}

fn pick(bus: &Connection, filter: &Filter) -> Result<Option<(String, Proxy<'static>)>> {
    let mut best = None;
    for name in DBusProxy::new(bus)?.list_names()? {
        let Some(source) = name.strip_prefix(PLAYERS).filter(|s| *s != STAND_IN) else {
            continue;
        };
        let source = source.to_owned();
        let player: Proxy<'static> = proxy::Builder::new(bus)
            .destination(name.to_string())?
            .path("/org/mpris/MediaPlayer2")?
            .interface("org.mpris.MediaPlayer2.Player")?
            // Players don't tell when the position moves.
            .cache_properties(CacheProperties::No)
            .build()?;
        let rank = filter.rank(&source, plays(&player), false);
        if let Some(rank) = rank
            && best.as_ref().is_none_or(|(most, _)| rank > *most)
        {
            best = Some((rank, (source, player)));
        }
    }
    Ok(best.map(|(_, player)| player))
}

fn text(song: &Song, key: &str) -> String {
    let value = song.get(key).and_then(|v| <&str>::try_from(v).ok());
    value.unwrap_or_default().to_owned()
}

fn list(song: &Song, key: &str) -> String {
    let value = song.get(key).and_then(|v| v.try_clone().ok());
    value.and_then(|v| Vec::<String>::try_from(v).ok()).unwrap_or_default().join(", ")
}

/// Players don't agree on the kind of number.
fn number(song: &Song, key: &str) -> f64 {
    let Some(value) = song.get(key) else { return 0.0 };
    let whole = i64::try_from(value).map(|n| n as f64);
    let positive = || u64::try_from(value).map(|n| n as f64);
    whole.or_else(|_| positive()).or_else(|_| f64::try_from(value)).unwrap_or(0.0).max(0.0)
}

/// The song's own name, without which a player won't jump. Spotify gives it as plain text.
fn track(song: &Song) -> Option<ObjectPath<'static>> {
    let value = song.get("mpris:trackid")?;
    let path = match &**value {
        Value::ObjectPath(path) => path.to_string(),
        other => <&str>::try_from(other).ok()?.to_owned(),
    };
    ObjectPath::try_from(path).ok()
}

fn picture(address: &str) -> Option<Vec<u8>> {
    let bytes = match address.strip_prefix("file://") {
        Some(path) => {
            let mut bytes = Vec::new();
            let file = std::fs::File::open(unescaped(path)?).ok()?;
            file.take(BIGGEST).read_to_end(&mut bytes).ok()?;
            bytes
        }
        None => vision_net::public(address)?,
    };
    (!bytes.is_empty()).then_some(bytes)
}

/// The path in a file's address, where `%20` is a space.
fn unescaped(path: &str) -> Option<PathBuf> {
    let mut bytes = Vec::new();
    let mut rest = path.as_bytes();
    while let [first, after @ ..] = rest {
        if *first == b'%' {
            let code = std::str::from_utf8(after.get(..2)?).ok()?;
            bytes.push(u8::from_str_radix(code, 16).ok()?);
            rest = &after[2..];
        } else {
            bytes.push(*first);
            rest = after;
        }
    }
    let path = PathBuf::from(String::from_utf8(bytes).ok()?);
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(v: Value<'_>) -> OwnedValue {
        v.try_to_owned().unwrap()
    }

    #[test]
    fn a_song_is_read_as_spotify_and_others_write_it() {
        let song = Song::from([
            ("xesam:title".into(), value("Sweden".into())),
            ("xesam:artist".into(), value(vec!["C418", "Somebody"].into())),
            ("mpris:length".into(), value(215_000_000_u64.into())),
            ("mpris:trackid".into(), value("/com/spotify/track/1".into())),
        ]);
        assert_eq!(text(&song, "xesam:title"), "Sweden");
        assert_eq!(list(&song, "xesam:artist"), "C418, Somebody");
        assert_eq!(number(&song, "mpris:length") / MS, 215_000.0);
        assert_eq!(track(&song).unwrap().as_str(), "/com/spotify/track/1");
        assert_eq!((text(&song, "xesam:album"), number(&song, "none")), (String::new(), 0.0));
        let song = Song::from([
            ("mpris:length".into(), value(5_000_i64.into())),
            ("mpris:trackid".into(), value(ObjectPath::try_from("/a/b").unwrap().into())),
        ]);
        assert_eq!((number(&song, "mpris:length"), track(&song).unwrap().as_str()), (5000.0, "/a/b"));
    }

    #[test]
    fn a_covers_file_is_found() {
        assert_eq!(unescaped("/tmp/a%20b.png"), Some("/tmp/a b.png".into()));
        assert_eq!(unescaped("host/a.png"), None);
        assert_eq!(unescaped("/tmp/%2"), None);
    }
}
