//! The song that plays, with its buttons, after EvergreenHUD's Media Player.
use crate::{
    Facts, Paper,
    canvas::{Place, Ruler, fade},
    card::{ACCENT, Bar, Card, Change, Inks, SIGN, Seek, Song, slid},
    cover::{Backdrop, Covers, adjusted},
    kind::{Content, Group, Kind, Pen, Set, Widget},
    look::Look,
    lyrics,
    photo::Photo,
    rows,
    turn::Turn,
};
use std::sync::Arc;
use vision_config::{Keybind, Opt, option::Choices};
use vision_media::{Art, Command, Filter, Now};

/// The space round the card inside the widget's padding.
pub(crate) const INSET: f32 = 6.0;

/// Where a colour comes from.
pub(crate) const FROM_COVER: [(&str, &str); 2] =
    [("cover", "Album cover"), ("mean", "Album cover's average")];
const ACCENTS: Choices = &[("own", "Accent colour"), FROM_COVER[0], FROM_COVER[1]];
pub(crate) const TEXTS: Choices = &[
    ("text", "Text colour"),
    ("own", "Colours of their own"),
    FROM_COVER[0],
    FROM_COVER[1],
];

pub static MEDIA: Kind = Kind::new(
    ("media", "Media Player", Group::Media, "music"),
    "The song that plays in Spotify, your browser or any other player, with its buttons. Click them while a menu or the chat is open.",
    || {
        let mut rows = rows![
            "sources": Opt::text("Players").about("Names of the players to show, with commas between them, like: spotify, chrome. Empty shows any.") => "",
            "music_first": Opt::switch("Music apps first").about("Shows Spotify and other music apps before a browser when both play.") => true,
            "clean": Opt::switch("Clean title").about("Leaves out extras like \"(Official Video)\".") => true,
            "cover": Opt::switch("Album cover") => true,
            "concentric": Opt::switch("Cover's corners follow the background's").needs("cover") => true,
            "round": Opt::slider("Cover's corner radius", 0.0, 19.0).step(1.0).unit(" px").needs("cover").only_without("concentric") => 6.0,
            "turns": Opt::switch("Songs change softly").about("The cover and the names fade from one song to the next.") => true,
            "slide": Opt::dropdown("Long titles", &[("loop", "Go round"), ("back", "Go back and forth")]) => "loop",
            "buttons": Opt::dropdown("Buttons", &[("classic", "Classic"), ("material", "With circles behind them")]) => "classic",
            "cutout": Opt::switch("See-through play sign").about("The background shows through the sign on the play button.") => false,
            "seek": Opt::dropdown("Seek bar", Seek::CHOICES).at("General", "Seek bar") => "below",
            "reach": Opt::slider("Its width", 10.0, 100.0).step(5.0).unit("%").at("General", "Seek bar") => 100.0,
            "bar": Opt::dropdown("Its style", Bar::CHOICES).at("General", "Seek bar") => "rounded",
            "times": Opt::switch("Times").at("General", "Seek bar") => true,
            "accent_from": Opt::dropdown("Accent", ACCENTS).about("The colour of the play button and the seek bar.").at("General", "Colours") => "cover",
            "accent": Opt::colour("Accent colour").at("General", "Colours").only_if("accent_from", &["own"]) => ACCENT,
            "text_from": Opt::dropdown("Text", TEXTS).at("General", "Colours") => "text",
            "title_ink": Opt::colour("Title").at("General", "Colours").only_if("text_from", &["own"]) => 0xFFFF_FFFF,
            "artist_ink": Opt::colour("Artist").at("General", "Colours").only_if("text_from", &["own"]) => 0x99FF_FFFF,
            "time_ink": Opt::colour("Times").at("General", "Colours").only_if("text_from", &["own"]) => 0x99FF_FFFF,
            "strong": Opt::slider("Strength of the cover's colour", 0.0, 200.0).step(5.0).unit("%").at("General", "Colours").only_if("text_from", &["cover", "mean"]) => 100.0,
            "light": Opt::slider("Lightness of the cover's colour", -100.0, 100.0).step(5.0).unit("%").at("General", "Colours").only_if("text_from", &["cover", "mean"]) => 0.0,
            "own_buttons": Opt::switch("Buttons have colours of their own").at("General", "Colours") => false,
            "side_ink": Opt::colour("Skip buttons").at("General", "Colours").needs("own_buttons") => 0xFFFF_FFFF,
            "sign_ink": Opt::colour("Play sign").at("General", "Colours").needs("own_buttons") => SIGN,
            "toggle_key": Opt::keys("Play and pause").at("General", "Keys") => Keybind::none(),
            "next_key": Opt::keys("Next song").at("General", "Keys") => Keybind::none(),
            "previous_key": Opt::keys("Previous song").at("General", "Keys") => Keybind::none(),
        ];
        rows.extend(shared_rows());
        rows
    },
    || Box::new(Player::default()),
)
.tags(&["spotify", "music", "song", "youtube", "now playing", "player"]);

/// What the player and the lyrics both can do.
pub(crate) fn shared_rows() -> Vec<crate::kind::Row> {
    rows![
        "behind": Opt::switch("Cover as the background").about("The album cover, blurred, behind the rest.").at("General", "Background") => false,
        "behind_blur": Opt::slider("Its blur", 0.0, 20.0).step(1.0).unit(" px").at("General", "Background").needs("behind") => 8.0,
        "behind_alpha": Opt::slider("Its opacity", 0.0, 100.0).step(5.0).unit("%").at("General", "Background").needs("behind") => 100.0,
        "only_open": Opt::switch("Only with a menu open").about("Shows it only while a menu, the chat or the player list is open.").at("General", "Shown") => false,
        "pop": Opt::switch("Pops in").at("General", "Shown").needs("only_open") => true,
    ]
}

/// Whether it is there at all, and how far it has popped in.
#[derive(Default)]
pub(crate) struct Popped(Option<f64>, f32);

impl Popped {
    /// Whether it is to be shown.
    pub fn look(&mut self, set: Set, facts: &Facts) -> bool {
        let there =
            !set.on("only_open") || facts.editing || facts.example || facts.screen || facts.tab;
        if !there {
            self.0 = None;
            return false;
        }
        let since = *self.0.get_or_insert(facts.now);
        let pops = set.on("only_open") && set.on("pop") && !facts.editing;
        self.1 = if pops {
            ((facts.now - since) / 0.22).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        true
    }
    pub fn share(&self) -> f32 {
        1.0 - (1.0 - self.1).powi(3)
    }
}

/// The cover blurred behind the whole widget.
pub(crate) fn behind(
    drop: &mut Backdrop,
    set: Set,
    art: Option<&Arc<Art>>,
    paper: &mut Paper,
    (w, h): (f32, f32),
    radii: [f32; 4],
) {
    let Some(art) = art.filter(|_| set.on("behind")) else {
        return;
    };
    let place = paper.canvas.place;
    let blur = set.num("behind_blur");
    if let Some(photo) = drop.get(art, (w, h), radii, blur, place.scale * place.gui) {
        let ink = fade(!0, set.num("behind_alpha") / 100.0);
        paper
            .canvas
            .photo(&photo, [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, w, h], ink);
    }
}

/// The card on the screen.
struct Drawn {
    card: Card,
    song: Song,
    /// How wide its text is.
    text: f32,
    /// How many times its size it is.
    size: f32,
    /// Where its seek bar starts and how long it is.
    bar: (f32, f32),
    change: Change,
}

#[derive(Default)]
struct Player {
    covers: Covers,
    drop: Backdrop,
    pop: Popped,
    /// The title and since when it is there.
    title: (String, f64),
    words: Turn<(String, String)>,
    picture: Turn<Option<Photo>>,
    drawn: Option<Drawn>,
}

fn now(facts: &Facts) -> Option<&Now> {
    facts.media.as_ref()
}

impl Player {
    fn song(&mut self, set: Set, facts: &Facts, round: f32) -> Option<(Song, Option<(u32, u32)>)> {
        let now = now(facts)?;
        let playing = &now.playing;
        let cover = self
            .covers
            .get(playing.art.as_ref(), round / crate::card::COVER);
        let inks = cover.as_ref().map(|c| (c.vivid, c.mean));
        let title = if set.on("clean") {
            lyrics::clean(&playing.title)
        } else {
            playing.title.clone()
        };
        let song = Song {
            title,
            artist: playing.artist.clone(),
            playing: playing.playing,
            position: now.position,
            length: playing.length,
            can: playing.can,
            cover: cover.map(|c| c.photo),
        };
        Some((song, inks))
    }

    fn card(set: Set, look: &Look, round: f32, cover: Option<(u32, u32)>) -> Card {
        let of = |key: &str| match set.text(key) {
            "cover" => cover.map(|c| c.0),
            "mean" => cover.map(|c| c.1),
            _ => None,
        };
        let own = set.is("text_from", "own");
        let text = of("text_from").map_or(look.ink, |ink| {
            adjusted(ink, set.num("strong") / 100.0, set.num("light") / 100.0)
        });
        let pick = |key: &str, by: f32| if own { set.ink(key) } else { fade(text, by) };
        let title = pick("title_ink", 1.0);
        let buttons = set.on("own_buttons");
        Card {
            cover: set.on("cover"),
            round,
            times: set.on("times"),
            seek: Seek::ALL[set.pick("seek", Seek::CHOICES)],
            reach: set.num("reach") / 100.0,
            style: Bar::ALL[set.pick("bar", Bar::CHOICES)],
            material: set.is("buttons", "material"),
            cutout: set.on("cutout"),
            inks: Inks {
                title,
                artist: pick("artist_ink", 0.6),
                time: pick("time_ink", 0.6),
                controls: if buttons { set.ink("side_ink") } else { title },
                sign: if buttons { set.ink("sign_ink") } else { SIGN },
                accent: of("accent_from").unwrap_or_else(|| set.ink("accent")),
            },
        }
    }

    /// The cover's corners: round the same point as the background's.
    fn round(set: Set, look: &Look, k: f32) -> f32 {
        if !set.on("concentric") {
            return set.num("round");
        }
        if look.back.is_none() {
            return 6.0;
        }
        ((look.radius - look.pad[0].min(look.pad[1])) / k - INSET).clamp(0.0, 19.0)
    }
}

/// A ruler for something drawn `k` times as big.
pub(crate) fn at_size<'a>(ruler: &Ruler<'a>, k: f32) -> Ruler<'a> {
    Ruler {
        place: Place {
            scale: ruler.place.scale * k,
            ..ruler.place
        },
        ..*ruler
    }
}

impl Widget for Player {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        if !facts.example {
            let sources = set.text("sources").split(',').map(|s| s.trim().to_owned());
            vision_media::set_filter(Filter {
                sources: sources.filter(|s| !s.is_empty()).collect(),
                music_first: set.on("music_first"),
            });
        }
        let look = pen.look;
        if !self.pop.look(set, facts) {
            return Content::Nothing;
        }
        let k = look.text_scale;
        let round = Self::round(set, look, k);
        let Some((song, cover)) = self.song(set, facts, round) else {
            self.drawn = None;
            return Content::Nothing;
        };
        if self.title.0 != song.title {
            self.title = (song.title.clone(), facts.now);
        }
        let card = Self::card(set, look, round, cover);
        let text = card.wants(&at_size(&pen.ruler, k), look, &song);
        let size = (
            (card.wide(text) + 2.0 * INSET) * k,
            (card.high() + 2.0 * INSET) * k,
        );
        let bar = (0.0, 0.0);
        let soft = set.on("turns") && !facts.example;
        let names = (song.title.clone(), song.artist.clone());
        let (words, words_in) = self.words.look(&names, facts.now, soft);
        let words = words.cloned();
        let (cover, cover_in) = self.picture.look(&song.cover, facts.now, soft);
        let change = Change {
            words,
            words_in,
            cover: cover.cloned(),
            cover_in,
        };
        self.drawn = Some(Drawn {
            card,
            song,
            text,
            size: k,
            bar,
            change,
        });
        Content::Own(size.0, size.1)
    }

    fn under(
        &mut self,
        set: Set,
        facts: &Facts,
        paper: &mut Paper,
        size: (f32, f32),
        radii: [f32; 4],
    ) {
        let art = now(facts).and_then(|now| now.playing.art.as_ref());
        behind(&mut self.drop, set, art, paper, size, radii);
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let Some(drawn) = &mut self.drawn else { return };
        let (card, song) = (&drawn.card, &drawn.song);
        // In a box of its own size the card is as high as that and its text as wide.
        let k = h / (card.high() + 2.0 * INSET);
        let text = card.text_in(w / k - 2.0 * INSET);
        (drawn.size, drawn.text) = (k, text);
        let place = &mut paper.canvas.place;
        place.origin = place.to_gui((INSET * k, INSET * k));
        place.scale *= k;
        let mouse = facts.pointer.map(|at| place.to_design(at));
        let back = set.is("slide", "back");
        let wide = paper.canvas.width(
            &paper.look.cased(&song.title),
            paper.look.cut_by(1.0 / paper.look.text_scale),
        );
        let slid = slid(wide, text, facts.now - self.title.1, back);
        drawn.bar = card.bar(&paper.canvas.ruler(), paper.look, song, text);
        card.draw(paper, song, text, (slid, back), mouse, &drawn.change);
    }

    fn entered(&self) -> f32 {
        self.pop.share()
    }

    fn press(&mut self, _: Set, (x, y): (f32, f32)) -> bool {
        let Some(drawn) = &self.drawn else {
            return false;
        };
        let at = (x / drawn.size - INSET, y / drawn.size - INSET);
        let command = drawn.card.press(&drawn.song, drawn.text, drawn.bar, at);
        if let Some(command) = command {
            vision_media::send(command);
        }
        command.is_some()
    }

    fn pressed(&mut self, set: Set, pressed: &dyn Fn(&Keybind) -> bool) {
        let keys = [
            ("toggle_key", Command::Toggle),
            ("next_key", Command::Next),
            ("previous_key", Command::Previous),
        ];
        for (key, command) in keys {
            if pressed(&set.keys(key)) {
                vision_media::send(command);
            }
        }
    }
}
