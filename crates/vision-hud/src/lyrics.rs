//! Lyrics that follow a song: finding them, and reading the ways they are written down.
use serde_json::Value as Json;
use std::{sync::Arc, time::Duration};
use vision_config::choice;
use vision_media::Playing;
use vision_net as net;

/// Times are in milliseconds from the song's start.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    /// With the space after it.
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub words: Vec<Word>,
}

impl Line {
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.text.as_str()).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    /// The words' times were written down rather than worked out from their line's.
    pub words: bool,
}

impl Lyrics {
    /// The line that is sung at `at`, or the first before that.
    pub fn line_at(&self, at: f64) -> usize {
        self.lines
            .partition_point(|l| l.start <= at)
            .saturating_sub(1)
    }

    /// Lines without times, spread over the whole song.
    pub fn spread(lines: &[String], length: f64) -> Option<Self> {
        let lines: Vec<&String> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
        if lines.is_empty() || length <= 0.0 {
            return None;
        }
        let part = length / lines.len() as f64;
        let line =
            |(i, text): (usize, &&String)| timed(part * i as f64, part * (i + 1) as f64, text);
        Some(Self {
            lines: lines.iter().enumerate().map(line).collect(),
            words: false,
        })
    }
}

/// What was found for a song.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub lyrics: Option<Arc<Lyrics>>,
    /// The words alone, when nobody wrote down when they are sung.
    pub plain: Arc<Vec<String>>,
    /// Who had them.
    pub from: &'static str,
}

choice! {
    /// The sites lyrics are asked of.
    pub enum Site {
        Lrcred "lrcred" "lrc.red",
        Lrclib "lrclib" "LRCLIB",
        Netease "netease" "NetEase",
        Kugou "kugou" "KuGou",
    }
}
choice! {
    /// The writing to prefer for languages that have their own.
    pub enum Script {
        Any "any" "Any",
        Own "own" "The song's own",
        Latin "latin" "Latin letters",
    }
}

/// `[mm:ss.xx]` or `<mm:ss.xx>` at the start of `text`, and what follows it.
fn stamp(text: &str, open: char, close: char) -> Option<(f64, &str)> {
    let (inside, rest) = text.strip_prefix(open)?.split_once(close)?;
    let (minutes, seconds) = inside.split_once(':')?;
    // Some write the fraction after a second colon.
    let seconds: f64 = seconds.replace(':', ".").trim().parse().ok()?;
    let minutes: u32 = minutes.trim().parse().ok()?;
    let at = (f64::from(minutes) * 60.0 + seconds) * 1000.0;
    at.is_finite().then_some((at.max(0.0), rest))
}

/// Whether a letter is written without spaces between words, so that a line may break after it.
fn is_wide(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x2_0000..=0x3_FFFF)
}

/// The words of a line, each with the space after it.
fn split(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut last = ' ';
    for c in text.trim().chars() {
        let new = !c.is_whitespace() && (last.is_whitespace() || is_wide(c) || is_wide(last));
        match words.last_mut() {
            Some(word) if !new => word.push(c),
            _ => words.push(c.into()),
        }
        last = c;
    }
    words
}

/// A line whose words take as long as they are long.
fn timed(start: f64, end: f64, text: &str) -> Line {
    let words = split(text);
    let long = |w: &String| w.trim_end().chars().count().max(1) as f64 + 1.0;
    let all: f64 = words.iter().map(long).sum();
    let mut at = start;
    let words = words.into_iter().map(|text| {
        let from = at;
        at += (end - start) * long(&text) / all;
        Word {
            start: from,
            end: at,
            text,
        }
    });
    Line {
        start,
        end,
        words: words.collect(),
    }
}

/// How long a line can be sung at most when the next one is far away.
fn longest(text: &str) -> f64 {
    (text.chars().count() as f64 * 160.0).max(2000.0)
}

/// Reads an LRC file, with the times of words when it has them.
pub fn read_lrc(file: &str) -> Option<Lyrics> {
    let mut offset = 0.0;
    let mut lines: Vec<(f64, String)> = Vec::new();
    for line in file.lines() {
        let mut rest = line.trim();
        if let Some(ms) = rest
            .strip_prefix("[offset:")
            .and_then(|r| r.strip_suffix(']'))
        {
            offset = ms.trim().parse().unwrap_or(0.0);
        }
        // One line may be sung more than once.
        let mut starts = Vec::new();
        while let Some((at, after)) = stamp(rest, '[', ']') {
            starts.push(at);
            rest = after.trim_start();
        }
        lines.extend(starts.into_iter().map(|at| (at, rest.to_owned())));
    }
    if lines.is_empty() {
        return None;
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Lyrics::default();
    for (i, (start, text)) in lines.iter().enumerate() {
        let next = lines.get(i + 1).map_or(f64::INFINITY, |l| l.0);
        let mut words: Vec<Word> = Vec::new();
        if text.contains('<') {
            let mut at = *start;
            let mut rest = text.as_str();
            while !rest.is_empty() {
                if let Some((time, after)) = stamp(rest, '<', '>') {
                    if let Some(last) = words.last_mut().filter(|w| w.end == f64::INFINITY) {
                        last.end = time;
                    }
                    (at, rest) = (time, after);
                    continue;
                }
                let end = rest[1..].find('<').map_or(rest.len(), |end| end + 1);
                if !rest[..end].trim().is_empty() {
                    words.push(Word {
                        start: at,
                        end: f64::INFINITY,
                        text: rest[..end].trim_start().into(),
                    });
                }
                rest = &rest[end..];
            }
        }
        if !words.is_empty() {
            out.words |= words.len() > 1;
            let sung: String = words.iter().map(|w| w.text.as_str()).collect();
            let end = next.min(start + longest(&sung));
            for word in &mut words {
                word.end = if word.end.is_finite() { word.end } else { end }.max(word.start);
            }
            let end = words.last().map_or(end, |w| w.end);
            let start = *start;
            out.lines.push(Line { start, end, words });
        } else if !text.is_empty() && !text.chars().all(|c| "♪ ".contains(c)) {
            let end = next.min(start + longest(text));
            out.lines.push(timed(*start, end, text));
        }
    }
    for line in &mut out.lines {
        line.start = (line.start - offset).max(0.0);
        line.end = (line.end - offset).max(0.0);
        for word in &mut line.words {
            word.start = (word.start - offset).max(0.0);
            word.end = (word.end - offset).max(0.0);
        }
    }
    (!out.lines.is_empty()).then_some(out)
}

/// Reads LRCLIB's own files: YAML that is always laid out the same way.
fn read_lyrics_file(file: &str) -> Option<Lyrics> {
    let body = file.split_once("\nlines:\n")?.1;
    let text = |v: &str| -> String {
        let v = v.trim();
        if v.starts_with('"') {
            serde_json::from_str(v).unwrap_or_default()
        } else if let Some(v) = v.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
            v.replace("''", "'")
        } else {
            v.into()
        }
    };
    let mut out = Lyrics {
        lines: Vec::new(),
        words: true,
    };
    let mut whole: Vec<String> = Vec::new();
    let mut in_word = false;
    for row in body.lines() {
        let part = row.trim_start();
        let depth = row.len() - part.len();
        let (item, part) = part.strip_prefix("- ").map_or((false, part), |p| (true, p));
        let Some((key, value)) = part.split_once(':') else {
            continue;
        };
        if !item && depth == 0 {
            // Another section of the file.
            break;
        }
        match (key, item) {
            ("text", true) => {
                in_word = depth > 0;
                if in_word {
                    let word = Word {
                        start: 0.0,
                        end: 0.0,
                        text: text(value),
                    };
                    out.lines.last_mut()?.words.push(word);
                } else {
                    whole.push(text(value));
                    out.lines.push(Line {
                        start: 0.0,
                        end: 0.0,
                        words: Vec::new(),
                    });
                }
            }
            ("start_ms" | "end_ms", _) => {
                let line = out.lines.last_mut()?;
                let at: f64 = value.trim().parse().ok()?;
                let (start, end) = match line.words.last_mut().filter(|_| in_word) {
                    Some(word) => (&mut word.start, &mut word.end),
                    None => (&mut line.start, &mut line.end),
                };
                *(if key == "start_ms" { start } else { end }) = at;
            }
            _ => {}
        }
    }
    for (line, whole) in out.lines.iter_mut().zip(&whole) {
        if line.words.is_empty() {
            *line = timed(line.start, line.end.max(line.start), whole);
        }
    }
    out.lines.retain(|l| !l.words.is_empty());
    out.lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    (!out.lines.is_empty()).then_some(out)
}

/// What players and uploaders write round a song's name.
const EXTRAS: [&str; 20] = [
    "official",
    "video",
    "audio",
    "lyric",
    "visualizer",
    "visualiser",
    "remaster",
    "hd",
    "hq",
    "4k",
    "mv",
    "m/v",
    "explicit",
    "clean",
    "feat",
    "ft.",
    "prod",
    "with ",
    "from ",
    "full version",
];

/// A song's name without "(Official Video)" and the like.
pub fn clean(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some(open) = rest.find(['(', '[', '【']) {
        let close = match rest[open..].chars().next() {
            Some('(') => ')',
            Some('[') => ']',
            _ => '】',
        };
        let Some(end) = rest[open..].find(close) else {
            break;
        };
        let end = open + end + close.len_utf8();
        let inside = rest[open..end].to_lowercase();
        out.push_str(&rest[..open]);
        if !EXTRAS.iter().any(|extra| inside.contains(extra)) {
            out.push_str(&rest[open..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    let mut out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for tail in [
        " | official",
        " - official",
        " // official",
        " official video",
        " official audio",
        " lyrics",
    ] {
        if let Some(at) = out
            .to_lowercase()
            .find(tail)
            .filter(|at| *at > 0 && out.is_char_boundary(*at))
        {
            out.truncate(at);
        }
    }
    if out.is_empty() { title.into() } else { out }
}

/// The song and its singer to look for: a video's name is often both.
fn wanted(playing: &Playing) -> (String, String) {
    let title = clean(&playing.title);
    let artist = playing.artist.trim();
    let artist = artist.strip_suffix(" - Topic").unwrap_or(artist);
    let artist = artist.strip_suffix("VEVO").unwrap_or(artist).trim();
    // Spotify and the like give the album too, and then the name is only the song's.
    if let Some((singer, song)) = title.split_once(" - ").filter(|_| playing.album.is_empty()) {
        return (song.trim().into(), singer.trim().into());
    }
    (title, artist.into())
}

fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn fits(script: Script, text: &str) -> bool {
    let letters = || text.chars().filter(|c| c.is_alphabetic());
    let latin = letters().filter(|c| (*c as u32) < 0x250).count() * 10 >= letters().count() * 9;
    match script {
        Script::Any => true,
        Script::Own => !latin,
        Script::Latin => latin,
    }
}

/// A site has this many seconds to answer: the next one is asked then.
const PATIENCE: u64 = 6;

fn answer(url: &str) -> Option<Json> {
    serde_json::from_slice(&net::within(url, PATIENCE)?).ok()
}

fn written(url: &str) -> Option<String> {
    String::from_utf8(net::within(url, PATIENCE)?).ok()
}

/// Another version of the same song may be this many seconds longer or shorter.
const OFF: f64 = 3.0;

/// Whether two names are the same but for signs, case and what stands in brackets.
fn alike(a: &str, b: &str) -> bool {
    let bare = |s: &str| -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let (a, b) = (bare(&clean(a)), bare(&clean(b)));
    !a.is_empty() && a == b
}

/// The one of lrc.red's `songs` that is what plays: its name, somebody who sings it, and its length.
fn same_song<'a>(songs: &'a [Json], (title, artist): (&str, &str), seconds: f64) -> Option<&'a Json> {
    let text = |song: &Json, key: &str| song[key].as_str().unwrap_or_default().to_lowercase();
    let off = |song: &Json| (song["duration"].as_f64().unwrap_or(0.0) - seconds).abs();
    let artist = artist.to_lowercase();
    let sung = |song: &Json| {
        let by = text(song, "artist");
        !by.is_empty() && (by.contains(&artist) || artist.contains(&by))
    };
    let mut right: Vec<&Json> = songs.iter().filter(|s| alike(&text(s, "title"), title) && sung(s)).collect();
    if seconds > 0.0 {
        right.retain(|s| off(s) <= OFF);
        right.sort_by(|a, b| off(a).total_cmp(&off(b)));
    }
    right.first().copied()
}

fn lrcred(song: (&str, &str), playing: &Playing) -> Option<Found> {
    let ask = encode(&format!("{} {}", song.0, song.1));
    let found = answer(&format!("https://lrc.red/search.json?q={ask}"))?;
    let one = same_song(found["hits"].as_array()?, song, playing.length / 1000.0)?;
    let id = one["isrc"].as_str().filter(|id| id.bytes().all(|b| b.is_ascii_alphanumeric()))?;
    Some(Found {
        lyrics: Some(Arc::new(read_lrc(&written(&format!("https://lrc.red/s/{id}.lrc"))?)?)),
        from: Site::Lrcred.label(),
        ..Found::default()
    })
}

/// The numbers of LRCLIB's `songs` that have words, the best first: the right name, then a time for
/// each word, then one for each line, then the length.
fn best_listed(mut songs: Vec<&Json>, title: &str, seconds: f64) -> Vec<u64> {
    let has = |song: &Json, what: &str| song[what] == true;
    songs.retain(|s| ["hasWordSync", "hasSyncedLyrics", "hasPlainLyrics"].iter().any(|w| has(s, w)));
    let off = |song: &Json| match song["duration"].as_f64() {
        Some(long) if seconds > 0.0 => (long - seconds).abs(),
        _ => 0.0,
    };
    let order = |song: &Json| {
        let named = alike(song["trackName"].as_str().unwrap_or_default(), title);
        (!named, !has(song, "hasWordSync"), !has(song, "hasSyncedLyrics"))
    };
    songs.sort_by(|a, b| order(a).cmp(&order(b)).then(off(a).total_cmp(&off(b))));
    songs.iter().filter_map(|s| s["id"].as_u64()).collect()
}

fn lrclib((title, artist): (&str, &str), playing: &Playing, script: Script) -> Option<Found> {
    let seconds = playing.length / 1000.0;
    let ask = format!(
        "track_name={}&artist_name={}",
        encode(title),
        encode(artist)
    );
    let read = |song: &Json| -> Option<Found> {
        let text = |key: &str| song.get(key).and_then(Json::as_str).unwrap_or_default();
        let lyrics = (song["hasWordSync"] == true).then(|| text("lyricsfile"));
        let lyrics = lyrics
            .and_then(read_lyrics_file)
            .or_else(|| read_lrc(text("syncedLyrics")));
        let plain: Vec<String> = text("plainLyrics").lines().map(Into::into).collect();
        (lyrics.is_some() || !plain.is_empty()).then(|| Found {
            lyrics: lyrics.map(Arc::new),
            plain: Arc::new(plain),
            from: Site::Lrclib.label(),
        })
    };
    let near = |song: &Json| {
        let long = song.get("duration").and_then(Json::as_f64);
        seconds <= 0.0 || long.is_some_and(|long| (long - seconds).abs() <= OFF)
    };
    if script == Script::Any && seconds > 0.0 {
        let mut url = format!("https://lrclib.net/api/get?{ask}&duration={seconds:.0}");
        if !playing.album.is_empty() {
            url += &format!("&album_name={}", encode(&playing.album));
        }
        let found = answer(&url).as_ref().and_then(read);
        if found.as_ref().is_some_and(|f| f.lyrics.is_some()) {
            return found;
        }
    }
    // The new search only says who has what, so the words are asked for of the best ones alone.
    let listed = answer(&format!("https://lrclib.net/api/v2/search?{ask}"));
    let songs: Vec<Found> = if let Some(listed) = listed.as_ref().and_then(Json::as_array) {
        let most = if script == Script::Any { 1 } else { 3 };
        let one = |id| answer(&format!("https://lrclib.net/api/get/{id}"));
        let best = listed.iter().filter(|s| near(s));
        let best = best_listed(best.collect(), title, seconds);
        best.into_iter().take(most).filter_map(one).filter_map(|song| read(&song)).collect()
    } else {
        // It isn't finished yet, and may change or go.
        let songs = answer(&format!("https://lrclib.net/api/search?{ask}"))?;
        songs.as_array()?.iter().filter(|s| near(s)).filter_map(read).collect()
    };
    let says = |found: &Found| -> String {
        match &found.lyrics {
            Some(lyrics) => lyrics.lines.iter().map(Line::text).collect(),
            None => found.plain.concat(),
        }
    };
    songs.into_iter().max_by_key(|found| {
        let words = found.lyrics.as_ref().map(|l| l.words);
        (words.is_some(), fits(script, &says(found)), words)
    })
}

/// The one of `songs` as long as what plays, by the key its length in milliseconds is under.
fn as_long<'a>(songs: &'a Json, key: &str, unit: f64, playing: &Playing) -> Option<&'a Json> {
    let off = |song: &Json| (song[key].as_f64().unwrap_or(0.0) * unit - playing.length).abs();
    let songs = songs.as_array()?.iter();
    let best = songs.min_by(|a, b| off(a).total_cmp(&off(b)))?;
    (playing.length <= 0.0 || off(best) <= OFF * 1000.0).then_some(best)
}

fn netease((title, artist): (&str, &str), playing: &Playing, script: Script) -> Option<Found> {
    let ask = encode(&format!("{title} {artist}"));
    let url = format!("https://music.163.com/api/search/get?s={ask}&type=1&limit=10");
    let found = answer(&url)?;
    let song = as_long(&found["result"]["songs"], "duration", 1.0, playing)?;
    let id = song["id"].as_u64()?;
    let url = format!("https://music.163.com/api/song/lyric?id={id}&lv=1&rv=1&tv=-1");
    let song = answer(&url)?;
    let of = |key: &str| read_lrc(song[key]["lyric"].as_str()?);
    let latin = (script == Script::Latin).then(|| of("romalrc")).flatten();
    Some(Found {
        lyrics: Some(Arc::new(latin.or_else(|| of("lrc"))?)),
        from: Site::Netease.label(),
        ..Found::default()
    })
}

fn kugou((title, artist): (&str, &str), playing: &Playing) -> Option<Found> {
    let ask = encode(&format!("{title} {artist}"));
    let url = format!(
        "https://mobileservice.kugou.com/api/v3/search/song?format=json&keyword={ask}&pagesize=10"
    );
    let found = answer(&url)?;
    let song = as_long(&found["data"]["info"], "duration", 1000.0, playing)?;
    let hash = song["hash"]
        .as_str()
        .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let url = format!("https://krcs.kugou.com/search?ver=1&man=yes&client=mobi&hash={hash}");
    let found = answer(&url)?;
    let one = found["candidates"].get(0)?;
    let part = |key: &str| {
        let own = one[key].as_str().map(Into::into);
        own.or_else(|| one[key].as_u64().map(|n| n.to_string()))
            .map(|v| encode(&v))
    };
    let (id, key) = (part("id")?, part("accesskey")?);
    let url = format!(
        "https://lyrics.kugou.com/download?ver=1&client=pc&id={id}&accesskey={key}&fmt=lrc&charset=utf8"
    );
    let found = answer(&url)?;
    let file = unbase64(found["content"].as_str()?)?;
    Some(Found {
        lyrics: Some(Arc::new(read_lrc(&String::from_utf8(file).ok()?)?)),
        from: Site::Kugou.label(),
        ..Found::default()
    })
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut have) = (0u32, 0);
    for byte in text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
    {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(six);
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    Some(out)
}

/// Looks for the lyrics of whatever plays.
#[derive(Default)]
pub struct Search(net::Wire<Found>);

impl Search {
    /// Whether every site was asked and none knew the song.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The lyrics of what plays, once `sites` were asked for them one after the other.
    pub fn get(&self, playing: &Playing, sites: &[Site], script: Script) -> Option<Found> {
        if playing.artist.is_empty() || sites.is_empty() {
            return None;
        }
        // The length is known a moment later than the name sometimes.
        let long = (playing.length / 1000.0).round();
        let of = format!(
            "{}\n{}\n{long}\n{sites:?}\n{script:?}",
            playing.title, playing.artist
        );
        let (playing, sites) = (playing.clone(), sites.to_vec());
        let ask = move || {
            let (title, artist) = wanted(&playing);
            let song = (title.as_str(), artist.as_str());
            let mut plain = None;
            for site in sites {
                let found = match site {
                    Site::Lrcred => lrcred(song, &playing),
                    Site::Lrclib => lrclib(song, &playing, script),
                    Site::Netease => netease(song, &playing, script),
                    Site::Kugou => kugou(song, &playing),
                };
                if found.as_ref().is_some_and(|f| f.lyrics.is_some()) {
                    return found;
                }
                plain = plain.or(found);
            }
            plain
        };
        self.0.poll(
            &of,
            Duration::from_secs(24 * 3600),
            Duration::from_secs(120),
            ask,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn an_lrc_file_is_read() {
        let file = "[ar:Nobody]\n[offset:100]\n[00:01.10]One two\n[00:03.10] \n[01:00.10][00:10.10]Again and again";
        let lyrics = read_lrc(file).unwrap();
        let starts: Vec<f64> = lyrics.lines.iter().map(|l| l.start.round()).collect();
        assert_eq!(starts, [1000.0, 10_000.0, 60_000.0]);
        assert_eq!(
            lyrics.lines[0].end.round(),
            3000.0,
            "the empty line ends it"
        );
        assert_eq!(lyrics.lines[0].text(), "One two");
        assert_eq!(lyrics.lines[1].words.len(), 3);
        assert!(!lyrics.words);
        assert_eq!(
            (
                lyrics.line_at(0.0),
                lyrics.line_at(9999.0),
                lyrics.line_at(10_000.0)
            ),
            (0, 0, 1)
        );
        assert!(read_lrc("no times here").is_none());
    }

    #[test]
    fn the_best_listed_song_comes_first() {
        let song = |id: u64, name: &str, long: f64, word: bool, line: bool, plain: bool| {
            serde_json::json!({"id": id, "trackName": name, "duration": long, "hasWordSync": word,
                "hasSyncedLyrics": line, "hasPlainLyrics": plain})
        };
        let songs = [
            song(1, "Other Lights", 200.0, true, true, true),
            song(2, "Blinding Lights", 200.0, false, false, true),
            song(3, "Blinding Lights", 202.0, false, true, true),
            song(4, "Blinding Lights", 200.0, false, true, true),
            song(5, "Blinding Lights (Remastered)", 201.0, true, true, true),
            song(6, "Blinding Lights", 200.0, false, false, false),
        ];
        let best = best_listed(songs.iter().collect(), "Blinding Lights", 200.0);
        assert_eq!(best, [5, 4, 3, 2, 1]);
    }

    /// Asks the real site: `cargo test -p vision-hud -- --ignored lrclib_answers`.
    #[test]
    #[ignore = "needs the internet"]
    fn lrclib_answers() {
        let playing = Playing {
            source: String::new(),
            title: "Blinding Lights".into(),
            artist: "The Weeknd".into(),
            album: String::new(),
            playing: true,
            position: 0.0,
            length: 0.0,
            rate: 1.0,
            can: vision_media::Can::default(),
            art: None,
            read: Instant::now(),
        };
        let found = lrclib(("Blinding Lights", "The Weeknd"), &playing, Script::Any).unwrap();
        assert!(found.lyrics.unwrap().lines.len() > 10);
    }

    #[test]
    fn words_can_have_times() {
        let file = "[00:01.00]<00:01.00>One <00:01.50>two<00:02.00>\n[00:05.00]Three";
        let lyrics = read_lrc(file).unwrap();
        assert!(lyrics.words);
        let words = &lyrics.lines[0].words;
        assert_eq!(
            (words[0].start, words[0].end, words[0].text.as_str()),
            (1000.0, 1500.0, "One ")
        );
        assert_eq!((words[1].start, words[1].end), (1500.0, 2000.0));
        let file = "version: \"1.0\"\nmetadata:\n  title: A\nlines:\n- text: \"It's on \"\n  start_ms: 1000\n  end_ms: 2000\n  words:\n  - text: \"It's \"\n    start_ms: 1000\n    end_ms: 1400\n  - text: 'on '\n    start_ms: 1400\n    end_ms: 2000\n- text: Plain one\n  start_ms: 3000\n  end_ms: 4000\nplain: |\n  - text: no\n";
        let lyrics = read_lyrics_file(file).unwrap();
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].text(), "It's on ");
        assert_eq!(
            (lyrics.lines[0].start, lyrics.lines[0].end),
            (1000.0, 2000.0)
        );
        assert_eq!(
            (lyrics.lines[0].words[1].start, lyrics.lines[0].words[1].end),
            (1400.0, 2000.0)
        );
        assert_eq!(lyrics.lines[1].words.len(), 2);
        assert_eq!(split("ab 日本 c"), ["ab ", "日", "本 ", "c"]);
    }

    #[test]
    fn a_video_is_looked_for_by_its_song() {
        assert_eq!(clean("Song (Official Music Video) [4K]"), "Song");
        assert_eq!(clean("Song (Part Two)"), "Song (Part Two)");
        let mut playing = Playing {
            source: "Brave".into(),
            title: "Some Band - Song (Official Video)".into(),
            artist: "SomeBandVEVO".into(),
            album: String::new(),
            playing: true,
            position: 0.0,
            length: 0.0,
            rate: 1.0,
            can: vision_media::Can::default(),
            art: None,
            read: Instant::now(),
        };
        assert_eq!(wanted(&playing), ("Song".into(), "Some Band".into()));
        (playing.album, playing.title) = ("Album".into(), "Song - Live".into());
        assert_eq!(wanted(&playing), ("Song - Live".into(), "SomeBand".into()));
        assert_eq!(encode("a b&ü"), "a%20b%26%C3%BC");
        assert_eq!(unbase64("SGVsbG8h").unwrap(), b"Hello!");
        assert!(
            fits(Script::Latin, "Hello ü")
                && fits(Script::Own, "日本語")
                && !fits(Script::Own, "abc")
        );
    }

    #[test]
    fn a_remix_is_not_the_song() {
        let hits = serde_json::json!([
            {"isrc": "B", "title": "Lights (Remix)", "artist": "A Band, Somebody", "duration": 216.1},
            {"isrc": "A", "title": "Lights", "artist": "A Band", "duration": 200.0},
            {"isrc": "C", "title": "Lights", "artist": "Nobody", "duration": 200.0},
        ]);
        let hits = hits.as_array().unwrap();
        let of = |title, artist, long| same_song(hits, (title, artist), long).map(|s| s["isrc"].as_str().unwrap());
        assert_eq!(of("Lights", "A Band", 200.4), Some("A"));
        assert_eq!(of("Lights (Remix)", "A Band", 216.0), Some("B"));
        assert_eq!(of("Lights", "A Band", 216.0), None, "a live recording has other times");
        assert_eq!(of("Lights", "a band", 0.0), Some("A"));
    }

    #[test]
    fn lines_without_times_fill_the_song() {
        let lines = ["a b".to_owned(), String::new(), "c".to_owned()];
        let lyrics = Lyrics::spread(&lines, 10_000.0).unwrap();
        assert_eq!(
            (lyrics.lines[1].start, lyrics.lines[1].end),
            (5000.0, 10_000.0)
        );
        assert!(Lyrics::spread(&lines, 0.0).is_none());
    }
}
