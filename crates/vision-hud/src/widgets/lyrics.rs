//! The words of the song that plays, sung along, after EvergreenHUD's Lyrics.
use crate::{
    Facts, Paper,
    canvas::{Align, Place, Type, blend, fade},
    cover::{Backdrop, Covers, adjusted},
    kind::{Content, Group, Kind, Pen, Set, Widget},
    look::Look,
    lyrics::{Line, Lyrics as Song, Script, Search, Site, read_lrc},
    rows,
    widgets::media::{FROM_COVER, INSET, Popped, TEXTS, behind, shared_rows},
};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};
use vision_config::{Opt, option, option::Choices};

const SUNG: Choices = &[
    ("text", "Same as the text"),
    ("own", "A colour of its own"),
    FROM_COVER[0],
    FROM_COVER[1],
];

pub static LYRICS: Kind = Kind::new(
    ("lyrics", "Lyrics", Group::Media, "chat"),
    "The words of the song that plays, lit up as they are sung. The song's name is sent to the sites below to find them.",
    || {
        let sites = option::Kind::Order {
            choices: Site::CHOICES,
            checks: true,
        };
        let mut rows = rows![
            "before": Opt::slider("Lines before", 0.0, 5.0).step(1.0) => 1.0,
            "after": Opt::slider("Lines after", 0.0, 5.0).step(1.0) => 1.0,
            "as_wide": Opt::switch("As wide as the media player").about("While that is on the screen too.") => true,
            "wrap": Opt::switch("Break long lines").about("Off cuts them off at the edge.") => true,
            "by_word": Opt::switch("Word by word").about("Off lights up a whole line at once.") => true,
            "guess": Opt::switch("Work out the words' times").about("For songs that only say when a line starts.").needs("by_word") => true,
            "motion": Opt::switch("Words move").needs("by_word") => true,
            "glow": Opt::switch("Words glow").needs("by_word") => true,
            "offset": Opt::slider("Earlier or later", -2000.0, 2000.0).step(50.0).unit(" ms").about("Turn it up when the words come too late.") => 0.0,
            "plain": Opt::switch("Show lyrics without times").about("When there are no others. They go by at a steady pace.") => true,
            "none": Opt::switch("Say when there are none").about("Once every site was asked.") => true,
            "sites": Opt::new("Sites", sites).about("Where the words are looked for, the upper one first. NetEase and KuGou know more songs from Asia.").at("General", "Search") => &["lrcred", "lrclib"][..],
            "script": Opt::dropdown("Writing", Script::CHOICES).about("For languages like Japanese.").at("General", "Search") => "any",
            "credit": Opt::switch("Say which site they are from").at("General", "Search") => false,
            "text_from": Opt::dropdown("Text", TEXTS).at("General", "Colours") => "text",
            "coming_ink": Opt::colour("Words to come").at("General", "Colours").only_if("text_from", &["own"]) => 0x80FF_FFFF,
            "other_ink": Opt::colour("Other lines").at("General", "Colours").only_if("text_from", &["own"]) => 0x59FF_FFFF,
            "sung_from": Opt::dropdown("Sung words", SUNG).at("General", "Colours") => "text",
            "sung_ink": Opt::colour("Sung words' colour").at("General", "Colours").only_if("sung_from", &["own"]) => crate::card::ACCENT,
            "strong": Opt::slider("Strength of the cover's colour", 0.0, 200.0).step(5.0).unit("%").at("General", "Colours") => 100.0,
            "light": Opt::slider("Lightness of the cover's colour", -100.0, 100.0).step(5.0).unit("%").at("General", "Colours") => 0.0,
        ];
        rows.extend(shared_rows());
        rows
    },
    || Box::new(Lyrics::default()),
)
.tags(&["karaoke", "spotify", "music", "song text"]);

const FONT: f32 = 9.0;
/// In the game's font: its letters are drawn dot for dot, as anywhere else in the game.
const DOTS: f32 = 8.0;
const CREDIT: f32 = 4.5;
const ROW: f32 = 11.0;
const GAP: f32 = 5.0;
const LEAST: f32 = 60.0;
const MOST: f32 = 220.0;
/// Milliseconds a line takes to light up.
const FADE: f64 = 320.0;
/// A line that is not sung.
const IDLE: f32 = 0.95;
/// A pause this long puts out the line before it, a moment after its end.
const PAUSE: f64 = 4000.0;
const PAUSE_WAIT: f64 = 800.0;
/// A word held this long moves letter by letter.
const HELD: f64 = 1000.0;
/// Shorter words move as if they took this long.
const QUICK: f64 = 450.0;

/// A word where it is drawn.
struct Placed {
    start: f64,
    end: f64,
    text: String,
    x: f32,
    wide: f32,
}

/// A line's rows, and whether they are written from right to left.
struct Rows {
    rows: Vec<Vec<Placed>>,
    turned: bool,
}

impl Rows {
    fn high(&self) -> f32 {
        self.rows.len().max(1) as f32 * ROW
    }
}

fn wide(row: &[Placed]) -> f32 {
    row.last().map_or(0.0, |w| w.x + w.wide)
}

/// Letters of Hebrew, Arabic and the like.
fn is_turned(c: char) -> bool {
    matches!(c as u32, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

fn lay(line: &Line, room: Option<f32>, width: &dyn Fn(&str) -> f32) -> Rows {
    let mut rows = vec![Vec::<Placed>::new()];
    let mut x = 0.0;
    for word in &line.words {
        let text = word.text.trim_end();
        let wide = width(text);
        if room.is_some_and(|room| x + wide > room) && rows.last().is_some_and(|r| !r.is_empty()) {
            rows.push(Vec::new());
            x = 0.0;
        }
        if let Some(row) = rows.last_mut() {
            row.push(Placed {
                start: word.start,
                end: word.end,
                text: text.into(),
                x,
                wide,
            });
        }
        x += if text.len() == word.text.len() {
            wide
        } else {
            width(&word.text)
        };
    }
    let turned = line.words.iter().any(|w| w.text.chars().any(is_turned));
    if turned {
        // The game's font puts a whole row the right way round, not one word by itself.
        for row in &mut rows {
            let text = row
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let wide = width(&text);
            *row = vec![Placed {
                start: line.start,
                end: line.end,
                text,
                x: 0.0,
                wide,
            }];
        }
    }
    Rows { rows, turned }
}

/// The song an example shows, over and over.
fn example() -> &'static Arc<Song> {
    static SONG: OnceLock<Arc<Song>> = OnceLock::new();
    const FILE: &str = "[00:00.40]Lyrics follow along\n[00:03.00]word by word as you listen\n[00:09.30]synced to your music";
    SONG.get_or_init(|| Arc::new(read_lrc(FILE).unwrap_or_default()))
}

/// What stands there for a song no site knows.
fn unavailable() -> &'static Arc<Song> {
    static SONG: OnceLock<Arc<Song>> = OnceLock::new();
    SONG.get_or_init(|| Arc::new(Song::spread(&["Lyrics unavailable".into()], 1e9).unwrap_or_default()))
}
const EXAMPLE_LONG: f64 = 14_000.0;

#[derive(Default)]
struct Lyrics {
    search: Search,
    covers: Covers,
    drop: Backdrop,
    pop: Popped,
    /// Lines spread over a song that has no times, and what they were made of.
    spread: Option<(Arc<Vec<String>>, f64, Option<Arc<Song>>)>,
    rows: HashMap<usize, Rows>,
    /// What `rows` were laid out for.
    laid: Option<(Arc<Song>, f32, Type, f32, bool, crate::look::Case)>,
    /// How high it is shown, on its way to what it should be, and when that was.
    high: Option<(f32, f64)>,
    now: Option<Scene>,
}

/// What is sung at the moment.
struct Scene {
    song: Arc<Song>,
    at: f64,
    /// No words light up: nobody knows when they are sung.
    plain: bool,
    from: &'static str,
    width: f32,
    cover: Option<(u32, u32)>,
}

/// From 0 to 1 the way a spring gets there, and a little past it on the way.
fn spring(ms: f32) -> f32 {
    const DAMPING: f32 = 0.9;
    const SPEED: f32 = 11.0;
    if ms <= 0.0 {
        return 0.0;
    }
    if ms >= 1500.0 {
        return 1.0;
    }
    let t = ms / 1000.0;
    let damped = SPEED * (1.0 - DAMPING * DAMPING).sqrt();
    let (sin, cos) = (damped * t).sin_cos();
    1.0 - (-DAMPING * SPEED * t).exp() * (cos + DAMPING * SPEED / damped * sin)
}

/// The value at `t` on a smooth line through `(when, value)` points.
fn curve(t: f32, points: &[(f32, f32)]) -> f32 {
    for pair in points.windows(2) {
        let ((from, a), (to, b)) = (pair[0], pair[1]);
        if t <= to {
            let f = ((t - from) / (to - from)).clamp(0.0, 1.0);
            return a + (b - a) * f * f * (3.0 - 2.0 * f);
        }
    }
    points.last().map_or(0.0, |p| p.1)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn cut(look: &Look, size: f32) -> Type {
    look.cut_by(size / 8.0 / look.text_scale)
}

fn font(look: &Look) -> f32 {
    if look.pixel() { DOTS } else { FONT }
}

struct Inks {
    sung: u32,
    coming: u32,
    other: u32,
}

impl Inks {
    fn read(set: Set, look: &Look, cover: Option<(u32, u32)>) -> Self {
        let of = |key: &str| {
            let ink = match set.text(key) {
                "cover" => cover?.0,
                "mean" => cover?.1,
                _ => return None,
            };
            Some(adjusted(
                ink,
                set.num("strong") / 100.0,
                set.num("light") / 100.0,
            ))
        };
        let text = of("text_from").unwrap_or(look.ink);
        let sung = if set.is("sung_from", "own") {
            set.ink("sung_ink")
        } else {
            of("sung_from").unwrap_or(text)
        };
        let own = set.is("text_from", "own");
        Self {
            sung,
            coming: if own {
                set.ink("coming_ink")
            } else {
                fade(text, 0.5)
            },
            other: if own {
                set.ink("other_ink")
            } else {
                fade(text, 0.35)
            },
        }
    }
}

impl Lyrics {
    fn song(&mut self, set: Set, facts: &Facts) -> Option<(Arc<Song>, f64, bool, &'static str)> {
        let shown = facts.example || facts.editing;
        let made_up = || {
            shown.then(|| {
                (
                    example().clone(),
                    facts.now * 1000.0 % EXAMPLE_LONG,
                    false,
                    "Vision",
                )
            })
        };
        let Some(now) = facts.media.as_ref().filter(|_| !facts.example) else {
            return made_up();
        };
        let sites: Vec<Site> = set
            .list("sites")
            .iter()
            .filter_map(|id| Site::ALL.iter().find(|s| s.id() == *id))
            .copied()
            .collect();
        let script = Script::ALL[set.pick("script", Script::CHOICES)];
        let found = self.search.get(&now.playing, &sites, script);
        let at = now.position + f64::from(set.num("offset"));
        let Some(found) = found else {
            if !shown && set.on("none") && self.search.is_empty() {
                return Some((unavailable().clone(), 0.0, true, ""));
            }
            return made_up();
        };
        if let Some(song) = found.lyrics {
            return Some((song, at, false, found.from));
        }
        if set.on("plain") {
            let long = now.playing.length;
            let old = self
                .spread
                .as_ref()
                .filter(|s| Arc::ptr_eq(&s.0, &found.plain) && s.1 == long);
            let song = match old {
                Some((.., song)) => song.clone(),
                None => Song::spread(&found.plain, long).map(Arc::new),
            };
            self.spread = Some((found.plain, long, song.clone()));
            if let Some(song) = song {
                return Some((song, at, true, found.from));
            }
        }
        made_up()
    }

    /// The rows of every line that may be seen.
    fn lay(&mut self, set: Set, scene: &Scene, look: &Look, width: &dyn Fn(&str) -> f32, em: f32) {
        let key = (
            scene.song.clone(),
            scene.width,
            cut(look, font(look)),
            em,
            set.on("wrap"),
            look.case,
        );
        let same = self.laid.as_ref().is_some_and(|l| {
            Arc::ptr_eq(&l.0, &key.0)
                && (l.1, l.2, l.3, l.4, l.5) == (key.1, key.2, key.3, key.4, key.5)
        });
        if !same {
            self.laid = Some(key);
            self.rows.clear();
        }
        let current = scene.song.line_at(scene.at);
        let (before, after) = (set.count("before") + 1, set.count("after") + 1);
        let last = (current + after).min(scene.song.lines.len().saturating_sub(1));
        for i in current.saturating_sub(before)..=last {
            let room = set.on("wrap").then_some(scene.width);
            self.rows
                .entry(i)
                .or_insert_with(|| lay(&scene.song.lines[i], room, width));
        }
    }

    fn high(&self, line: usize) -> f32 {
        self.rows.get(&line).map_or(ROW, Rows::high)
    }

    /// How high the lines from `first` to `last` are together.
    fn sum(&self, first: usize, last: usize) -> f32 {
        (first..=last).map(|i| self.high(i)).sum::<f32>() + GAP * (last - first) as f32
    }
}

/// How bright the line sung now is: it goes out in a long pause.
fn pause(line: &Line, next: Option<&Line>, at: f64) -> f32 {
    if next.map_or(f64::INFINITY, |n| n.start) - line.end < PAUSE {
        return 1.0;
    }
    1.0 - ((at - line.end - PAUSE_WAIT) / FADE).clamp(0.0, 1.0) as f32
}

impl Widget for Lyrics {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        self.now = None;
        if !self.pop.look(set, facts) {
            self.high = None;
            return Content::Nothing;
        }
        let look = pen.look;
        let Some((song, at, plain, from)) = self.song(set, facts).filter(|s| !s.0.lines.is_empty())
        else {
            self.high = None;
            return Content::Nothing;
        };
        let art = facts
            .media
            .as_ref()
            .and_then(|now| now.playing.art.as_ref());
        let cover = self.covers.get(art, 0.0).map(|c| (c.vivid, c.mean));
        let k = look.text_scale;
        let ruler = crate::widgets::media::at_size(&pen.ruler, k);
        let width = |text: &str| ruler.width(&look.cased(text), cut(look, font(look)));
        let [left, top, right, bottom] = look.pad;
        let inner = |room: f32| room / k - 2.0 * INSET;
        let wide = if let Some((w, _)) = look.fixed {
            inner(w - left - right).max(1.0)
        } else if let Some(player) = look.player.filter(|_| set.on("as_wide") && !facts.example) {
            inner(player - left - right).max(LEAST)
        } else {
            let widths = song.lines.iter().map(|l| width(l.text().trim_end()));
            // As wide as the longest line from start to end, so that it doesn't jump about.
            let same = self
                .laid
                .as_ref()
                .filter(|l| Arc::ptr_eq(&l.0, &song) && l.2 == cut(look, font(look)));
            let most = if set.on("wrap") { MOST } else { 4.0 * MOST };
            same.map_or_else(|| widths.fold(LEAST, f32::max).min(most), |l| l.1)
        };
        let scene = Scene {
            song,
            at,
            plain,
            from,
            width: wide,
            cover,
        };
        self.lay(
            set,
            &scene,
            look,
            &width,
            ruler.place.scale * ruler.place.gui,
        );
        let current = scene.song.line_at(at);
        let last = (current + set.count("after")).min(scene.song.lines.len() - 1);
        let wanted = match look.fixed {
            Some((_, h)) => inner(h - top - bottom).max(ROW),
            None => self.sum(current.saturating_sub(set.count("before")), last),
        };
        let high = match self.high.filter(|_| look.fixed.is_none()) {
            Some((high, then)) => {
                let gone = ((facts.now - then) * 1000.0).clamp(0.0, 1000.0) as f32;
                let near = lerp(high, wanted, 1.0 - (-gone / 120.0).exp());
                if (near - wanted).abs() < 0.01 {
                    wanted
                } else {
                    near
                }
            }
            None => wanted,
        };
        self.high = Some((high, facts.now));
        self.now = Some(scene);
        Content::Own((wide + 2.0 * INSET) * k, (high + 2.0 * INSET) * k)
    }

    fn under(
        &mut self,
        set: Set,
        facts: &Facts,
        paper: &mut Paper,
        size: (f32, f32),
        radii: [f32; 4],
    ) {
        let art = facts
            .media
            .as_ref()
            .and_then(|now| now.playing.art.as_ref());
        behind(&mut self.drop, set, art, paper, size, radii);
    }

    fn draw(&mut self, set: Set, _: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let Some(scene) = &self.now else { return };
        let (k, side) = (paper.look.text_scale, paper.look.side);
        let place: &mut Place = &mut paper.canvas.place;
        place.origin = place.to_gui((INSET * k, INSET * k));
        place.scale *= k;
        let inks = Inks::read(set, paper.look, scene.cover);
        let edge = [-INSET, -INSET, w / k, h / k];
        paper.clip(edge, |paper| self.lines(set, scene, &inks, side, paper));
        if set.on("credit") && !scene.from.is_empty() {
            let by = CREDIT / 8.0 / k;
            let (right, low) = (w / k - 2.0 * INSET, h / k - 2.0 * INSET);
            let top = low + INSET - CREDIT / 3.0 - CREDIT;
            paper.text_by(scene.from, (right, top), Align::Right, by, inks.other);
        }
    }

    fn entered(&self) -> f32 {
        self.pop.share()
    }
}

impl Lyrics {
    fn lines(&self, set: Set, scene: &Scene, inks: &Inks, side: f32, paper: &mut Paper) {
        let (lines, at) = (&scene.song.lines, scene.at);
        let current = scene.song.line_at(at);
        let (before, after) = (set.count("before"), set.count("after"));
        let words = set.on("by_word") && !scene.plain && (scene.song.words || set.on("guess"));
        let (motion, glow) = (words && set.on("motion"), words && set.on("glow"));
        // Letters made of dots stay as big as they are: at any other size some dots are wider
        // than others, and they flicker on the way there.
        let dots = paper.look.pixel();
        let first = current.saturating_sub(before + 1);
        let last = (current + after + 1).min(lines.len() - 1);
        // How far down a line is from the first drawn, and where the one sung is to be.
        let offset = |i: usize| (first..i).map(|i| self.high(i) + GAP).sum::<f32>();
        let anchor = |i: usize| {
            (i.saturating_sub(before)..i)
                .map(|i| self.high(i) + GAP)
                .sum::<f32>()
        };
        let gone = (at - lines[current].start) as f32;
        for i in first..=last {
            let (line, Some(rows)) = (&lines[i], self.rows.get(&i)) else {
                continue;
            };
            let settled = anchor(current) + offset(i) - offset(current);
            // One line after the other, the upper ones first.
            let late = 45.0 * (i + 1).saturating_sub(current) as f32;
            let (scroll, top) = if current == 0 {
                (1.0, settled)
            } else {
                let scroll = spring(gone - late);
                let was = anchor(current - 1) + offset(i) - offset(current - 1);
                (scroll, lerp(was, settled, scroll))
            };
            let seen = if i + before < current {
                1.0 - scroll
            } else if i > current + after {
                0.0
            } else if i == current + after && after > 0 {
                scroll
            } else {
                1.0
            }
            .clamp(0.0, 1.0);
            if seen <= 0.0 {
                continue;
            }
            let since = |start: f64| ((at - start) / FADE).clamp(0.0, 1.0) as f32;
            let lit = if scene.plain {
                0.0
            } else if i == current {
                since(line.start) * pause(line, lines.get(i + 1), at)
            } else if i + 1 == current {
                1.0 - since(lines[current].start)
            } else {
                0.0
            };
            let far = i.abs_diff(current);
            let dim = if far <= 1 {
                1.0
            } else {
                (1.0 - 0.3 * (far - 1) as f32).max(0.25)
            };
            let other = fade(
                if scene.plain { inks.coming } else { inks.other },
                dim * seen,
            );
            let base = blend(other, fade(inks.coming, seen), lit);
            let sung = blend(other, fade(inks.sung, seen), lit);
            let scale = if motion && !dots { lerp(IDLE, 1.0, lit) } else { 1.0 };
            let words = words && !rows.turned;
            for (r, row) in rows.rows.iter().enumerate() {
                let start = (scene.width - wide(row)) * side;
                let middle = top + (r as f32 + 0.5) * ROW * scale;
                for word in row {
                    let long = word.end - word.start;
                    let part =
                        |long: f64| ((at - word.start) / long.max(1.0)).clamp(0.0, 1.0) as f32;
                    let done = match (lit > 0.0, words) {
                        (false, _) => 0.0,
                        (_, false) => f32::from(at >= line.start),
                        _ => part(long),
                    };
                    let settle = if lit > 0.0 && words {
                        part(long.max(QUICK))
                    } else {
                        done
                    };
                    let moves = motion && words;
                    let grown = if moves && !dots {
                        lerp(
                            1.0,
                            curve(settle, &[(0.0, 0.985), (0.7, 1.02), (1.0, 1.0)]),
                            lit,
                        )
                    } else {
                        1.0
                    };
                    let lift = if moves {
                        0.5 * lit * curve(settle, &[(0.0, 0.0), (0.9, 1.0), (1.0, 0.6)])
                    } else {
                        0.0
                    };
                    let light = if glow && words {
                        lit * curve(settle, &[(0.0, 0.0), (0.15, 1.0), (0.6, 1.0), (1.0, 0.0)])
                    } else {
                        0.0
                    };
                    let pivot = scene.width * side;
                    let centre = pivot + (start + word.x + word.wide / 2.0 - pivot) * scale;
                    let mark = Mark {
                        base,
                        sung,
                        done,
                        light,
                    };
                    let letters = word.text.chars().count();
                    let held = moves
                        && done > 0.0
                        && done < 1.0
                        && long >= HELD
                        && (2..=12).contains(&letters);
                    if !held {
                        mark.draw(
                            paper,
                            &word.text,
                            (centre, middle),
                            word.wide,
                            (scale * grown, lift),
                        );
                        continue;
                    }
                    // A long note goes through its letters.
                    let active = done * letters as f32;
                    let swell = (done.min(1.0 - done) * 6.0).min(1.0);
                    let mut x = 0.0;
                    for (n, letter) in word.text.chars().enumerate() {
                        let letter = letter.to_string();
                        let wide = paper
                            .canvas
                            .width(&paper.look.cased(&letter), cut(paper.look, font(paper.look)));
                        let near = swell / (1.0 + (n as f32 + 0.5 - active).abs().powf(2.8));
                        let by = scale * grown;
                        let cx = centre + (x + wide / 2.0 - word.wide / 2.0) * by;
                        let mark = Mark {
                            done: (active - n as f32).clamp(0.0, 1.0),
                            light: if light > 0.0 { light.max(near) } else { 0.0 },
                            ..mark
                        };
                        mark.draw(
                            paper,
                            &letter,
                            (cx, middle),
                            wide,
                            (
                                if dots { by } else { by * (1.0 + 0.08 * near) },
                                lift + 0.6 * near,
                            ),
                        );
                        x += wide;
                    }
                }
            }
        }
    }
}

/// How a word or a letter is lit.
#[derive(Clone, Copy)]
struct Mark {
    base: u32,
    sung: u32,
    /// How much of it was sung.
    done: f32,
    light: f32,
}

impl Mark {
    /// Draws `text` with its middle at `(x, y)`, `by` times as big and `lift` higher.
    fn draw(
        self,
        paper: &mut Paper,
        text: &str,
        (x, y): (f32, f32),
        wide: f32,
        (by, lift): (f32, f32),
    ) {
        let start = paper.canvas.mark();
        let (left, size) = (x - wide / 2.0, font(paper.look) / 8.0 / paper.look.text_scale);
        let top = y - paper.look.middle() * size;
        if self.light > 0.0 {
            // Its own light round it, without its shadow.
            let halo = fade(self.sung, 0.3 * self.light);
            // A dot of the letters, or less than one where they have none.
            let away = if paper.look.pixel() { 1.0 } else { 0.7 };
            let text = paper.look.cased(text);
            let kind = cut(paper.look, font(paper.look));
            for (dx, dy) in [(-away, 0.0), (away, 0.0), (0.0, -away), (0.0, away)] {
                paper
                    .canvas
                    .text(&text, (left + dx, y + dy), kind, Align::Left, halo);
            }
        }
        if self.done <= 0.0 || self.done >= 1.0 {
            let ink = if self.done > 0.0 {
                self.sung
            } else {
                self.base
            };
            paper.text_by(text, (left, top), Align::Left, size, ink);
        } else {
            let edge = -2.0 + (wide + 4.0) * self.done;
            paper.text_wiped(text, (left, top), size, (self.base, self.sung), edge);
        }
        // Dots stay on whole pixels of the window too.
        let lift = if paper.look.pixel() {
            let pixel = paper.canvas.place.scale * paper.canvas.place.gui;
            (lift * pixel).round() / pixel
        } else {
            lift
        };
        paper.canvas.grow(start, (x, y), by, (0.0, -lift));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_break_between_words() {
        let line = &example().lines[1];
        let width = |text: &str| text.len() as f32;
        let rows = lay(line, Some(12.0), &width);
        let text = |row: &Vec<Placed>| {
            row.iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(
            rows.rows.iter().map(text).collect::<Vec<_>>(),
            ["word by word", "as you", "listen"]
        );
        assert_eq!(lay(line, None, &width).rows.len(), 1);
        assert_eq!(wide(&rows.rows[0]), 12.0);
    }

    #[test]
    fn things_get_where_they_go() {
        assert_eq!((spring(0.0), spring(2000.0)), (0.0, 1.0));
        assert!((spring(700.0) - 1.0).abs() < 0.05);
        assert_eq!(curve(0.0, &[(0.0, 1.0), (1.0, 3.0)]), 1.0);
        assert_eq!(curve(0.5, &[(0.0, 1.0), (1.0, 3.0)]), 2.0);
        assert_eq!(curve(9.0, &[(0.0, 1.0), (1.0, 3.0)]), 3.0);
        let (line, next) = (&example().lines[0], &example().lines[2]);
        assert_eq!(pause(line, Some(next), line.end), 1.0);
        assert_eq!(pause(line, None, line.end + 2000.0), 0.0);
    }
}
