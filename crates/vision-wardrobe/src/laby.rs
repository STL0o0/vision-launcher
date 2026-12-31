//! laby.net's cloaks, capes and skins: its search, its pictures and one of them in full. Nothing
//! is asked before the player turned it on, and only what is on the page is loaded.
use serde_json::Value;
use std::{
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::{Duration, Instant},
};
use vision_config::choice;

use crate::WARDROBE;

const SITE: &str = "https://laby.net";
/// How many are asked for at a time.
pub const PAGE: usize = 24;
/// Words that stand on pictures for adults: people write them, and so does the program that says
/// what is on a picture. One with any of them is never shown.
const ADULT: &str = " ahegao arsch ass bdsm bikini bondage boob boobs booty bra brassiere brazzers \
    breast breasts butt buttocks cleavage cock cum dick dilf ecchi erotic erotik fetish futanari \
    hentai hooker horny latex lewd lingerie milf muschi nackt naked navel nsfw nude nudes nudity \
    onlyfans orgasm panties penis playboy porn pornhub porno pussy rule34 sex sexual sexy stripper \
    succubus swimsuit swimwear tentacles thigh thighs thong tit tits titten undergarment \
    undergarments underpants underwear vagina xnxx xvideos xxx ";

/// Whether one of the words of `text` is in [`ADULT`].
fn is_adult(text: &str) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| !word.is_empty() && ADULT.contains(&format!(" {word} ")))
}

/// Typing settles for this long before it is searched for.
const SETTLE: Duration = Duration::from_millis(450);

choice! {
    pub enum Kind {
        Cloak "cloak" "LabyMod cloaks",
        Cape "cape" "Minecraft capes",
        Skin "skin" "Skins",
    }
}

choice! {
    pub enum Order {
        Trending "trending" "Trending",
        MostUsed "most_used" "Most used",
        Latest "latest" "Newest",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub kind: Kind,
    pub hash: String,
    pub name: String,
    pub uses: u64,
    pub slim: bool,
}

impl Found {
    fn picture(&self, name: &str) -> String {
        format!("{SITE}/api/v3/texture/{}/{name}.png", self.hash)
    }

    /// The small picture of it on a card.
    pub fn preview(&self) -> String {
        match self.kind {
            Kind::Cloak => self.picture("cloakFront"),
            // Small enough to be shown itself.
            Kind::Cape => self.picture("cape"),
            Kind::Skin => self.picture("skin"),
        }
    }

    /// The whole of it.
    pub fn file(&self) -> String {
        self.picture(self.kind.id())
    }

    pub fn page(&self) -> String {
        format!("{SITE}/{}s/{}", self.kind.id(), self.hash)
    }
}

fn is_hash(text: &str) -> bool {
    (6..=128).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// How many laby.net sent, and those of them that are shown.
type Answer = Option<(usize, Vec<Found>)>;

fn read(kind: Kind, answer: &Value) -> Answer {
    let all = answer["results"].as_array()?;
    let found = all.iter().filter_map(|one| {
        // It goes into an address and a file's name.
        let hash = one["image_hash"].as_str().filter(|h| is_hash(h))?;
        let tags = one["top_tags"].as_array().map_or(&[][..], Vec::as_slice);
        let mut said = tags.iter().chain([&one["tags"], &one["name"]]);
        if said.any(|text| text.as_str().is_some_and(is_adult)) {
            return None;
        }
        let tags: Vec<&str> = tags.iter().filter_map(Value::as_str).take(2).collect();
        let name = match one["name"].as_str().filter(|n| !n.is_empty()) {
            Some(name) => name.to_owned(),
            None if tags.is_empty() => match kind {
                Kind::Skin => "Skin".into(),
                _ => "Cape".into(),
            },
            None => {
                let mut name = tags.join(", ");
                if let Some(first) = name.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                name
            }
        };
        Some(Found {
            kind,
            hash: hash.into(),
            name,
            uses: one["use_count"].as_u64().unwrap_or(0),
            slim: one["slim"].as_bool().unwrap_or(false),
        })
    });
    Some((all.len(), found.collect()))
}

fn escaped(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn address(kind: Kind, order: Order, words: &str, from: usize) -> String {
    format!(
        "{SITE}/api/v3/search/textures/{}?order={}&input={}&size={PAGE}&offset={from}",
        kind.id(),
        order.id(),
        escaped(words)
    )
}

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    kind: Kind,
    order: Order,
    words: String,
}

/// The search as the page shows it.
#[derive(Default)]
pub struct Search {
    asked: Option<Asked>,
    since: Option<Instant>,
    pub found: Vec<Found>,
    /// How many laby.net sent for this, with those that aren't shown.
    sent: usize,
    /// There may be more after these.
    pub more: bool,
    pub failed: bool,
    answer: Option<Receiver<Answer>>,
}

impl Search {
    /// Looks for `words`, once they stand still. True when what was found is of another search
    /// than before.
    pub fn look(&mut self, kind: Kind, order: Order, words: &str) -> bool {
        let words = words.trim();
        let new = self
            .asked
            .as_ref()
            .is_none_or(|a| (a.kind, a.order, a.words.as_str()) != (kind, order, words));
        if new {
            let typed = (self.asked.as_ref()).is_some_and(|a| (a.kind, a.order) == (kind, order));
            self.asked = Some(Asked {
                kind,
                order,
                words: words.into(),
            });
            self.found.clear();
            self.sent = 0;
            (self.more, self.failed, self.answer) = (false, false, None);
            let wait = if typed { SETTLE } else { Duration::ZERO };
            self.since = Some(Instant::now() + wait);
        }
        if self.since.is_some_and(|at| Instant::now() >= at) {
            self.since = None;
            self.next();
        }
        self.hear();
        new
    }

    /// Asks for the ones after those that are here.
    pub fn next(&mut self) {
        let Some(asked) = self.asked.clone().filter(|_| self.answer.is_none()) else {
            return;
        };
        if is_adult(&asked.words) {
            return;
        }
        let (give, take) = channel();
        let from = self.sent;
        let run = move || {
            let address = address(asked.kind, asked.order, &asked.words, from);
            let answer = vision_net::json(&address).and_then(|a| read(asked.kind, &a));
            _ = give.send(answer);
        };
        let started = std::thread::Builder::new()
            .name("vision-wardrobe".into())
            .spawn(run);
        self.failed = started.is_err();
        self.answer = started.is_ok().then_some(take);
    }

    fn hear(&mut self) {
        let Some(answer) = &self.answer else { return };
        match answer.try_recv() {
            Ok(Some((sent, found))) => {
                self.sent += sent;
                self.more = sent >= PAGE;
                let hidden = &WARDROBE.get().hidden;
                for one in found.into_iter().filter(|f| !hidden.contains(&f.hash)) {
                    if self.found.iter().all(|f| f.hash != one.hash) {
                        self.found.push(one);
                    }
                }
            }
            Err(TryRecvError::Empty) => return,
            Ok(None) | Err(TryRecvError::Disconnected) => {
                (self.failed, self.more) = (true, false);
            }
        }
        self.answer = None;
        // None of a whole page is shown: the next one may have some.
        if self.found.is_empty() && self.more {
            self.next();
        }
    }

    /// Never shows this one again.
    pub fn hide(&mut self, hash: &str) {
        WARDROBE.change(|s| s.hidden.push(hash.to_owned()));
        self.found.retain(|f| f.hash != hash);
    }

    pub fn is_busy(&self) -> bool {
        self.answer.is_some() || self.since.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_read_and_a_strange_one_is_not() {
        let answer = serde_json::json!({ "results": [
            { "image_hash": "abcdef0123456789", "use_count": 12, "top_tags": ["blue", "wolf", "ice"] },
            { "image_hash": "00112233445566", "name": "Migrator", "use_count": 3 },
            { "image_hash": "../../etc", "use_count": 3 },
            { "use_count": 3 },
        ]});
        let (sent, found) = read(Kind::Cloak, &answer).unwrap();
        assert_eq!(sent, 4);
        let names: Vec<_> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Blue, wolf", "Migrator"]);
        assert_eq!(
            found[0].file(),
            "https://laby.net/api/v3/texture/abcdef0123456789/cloak.png"
        );
        assert_eq!(found[0].page(), "https://laby.net/cloaks/abcdef0123456789");
        assert!(read(Kind::Cloak, &serde_json::json!({ "error": 1 })).is_none());
    }

    #[test]
    fn pictures_for_adults_are_never_shown() {
        let answer = serde_json::json!({ "results": [
            { "image_hash": "aaaaaaaa", "tags": "Screenshot Undergarment Anime", "top_tags": ["Anime"] },
            { "image_hash": "bbbbbbbb", "top_tags": ["Cute", "NSFW"] },
            { "image_hash": "cccccccc", "name": "Sexy!" },
            { "image_hash": "dddddddd", "tags": "Grass Class Sussex Button", "top_tags": ["Grass"] },
        ]});
        let (sent, found) = read(Kind::Cloak, &answer).unwrap();
        assert_eq!(sent, 4, "the next page starts after all of them");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].hash, "dddddddd");
        assert!(is_adult("a hentai girl") && !is_adult(""));
    }

    #[test]
    fn what_is_typed_is_no_part_of_the_address() {
        let address = address(Kind::Skin, Order::Latest, "a&b=ü/", 24);
        assert!(address.ends_with("skin?order=latest&input=a%26b%3D%C3%BC%2F&size=24&offset=24"));
    }
}
