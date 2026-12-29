//! Where on Hypixel the player is, which the server says itself (Hypixel's Mod API: messages on
//! channels of its own next to the game's).
use std::collections::HashMap;
use std::sync::LazyLock;

/// The server says hello; the answer names what it should tell.
pub const HELLO: &str = "hypixel:hello";
pub const REGISTER: &str = "hypixel:register";
/// Where the player is, each time that changes.
pub const LOCATION: &str = "hyevent:location";
/// The player's rank, asked for once.
pub const PLAYER: &str = "hypixel:player_info";

fn write_number(out: &mut Vec<u8>, mut number: u32) {
    while number > 0x7F {
        out.push((number & 0x7F) as u8 | 0x80);
        number >>= 7;
    }
    out.push(number as u8);
}

/// The answer to the hello: where the player goes, please.
pub fn register() -> Vec<u8> {
    let mut out = Vec::new();
    // The version of this message, then how many events.
    write_number(&mut out, 1);
    write_number(&mut out, 1);
    write_number(&mut out, LOCATION.len() as u32);
    out.extend(LOCATION.bytes());
    write_number(&mut out, 1);
    out
}

/// Asks for the player's rank.
pub fn ask_player() -> Vec<u8> {
    vec![1]
}

struct Read<'a>(&'a [u8]);

impl Read<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn number(&mut self) -> Option<u32> {
        let mut out = 0;
        for shift in (0..35).step_by(7) {
            let byte = self.byte()?;
            out |= u32::from(byte & 0x7F).checked_shl(shift)?;
            if byte & 0x80 == 0 {
                return Some(out);
            }
        }
        None
    }

    fn text(&mut self) -> Option<String> {
        let length = self.number()? as usize;
        let (text, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        String::from_utf8(text.to_vec()).ok()
    }

    fn maybe(&mut self) -> Option<Option<String>> {
        match self.byte()? {
            0 => Some(None),
            _ => self.text().map(Some),
        }
    }

    /// An answer that is no error, of the version known here.
    fn answer(bytes: &[u8]) -> Option<Read<'_>> {
        let mut read = Read(bytes);
        (read.byte()? != 0 && read.number()? == 1).then_some(read)
    }
}

/// A place on Hypixel. Names are Hypixel's own: `BEDWARS`, `BEDWARS_EIGHT_ONE`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub server: String,
    game: Option<String>,
    lobby: Option<String>,
    mode: Option<String>,
    map: Option<String>,
}

impl Place {
    /// Out of a `LOCATION` message.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut read = Read::answer(bytes)?;
        Some(Self {
            server: read.text()?,
            game: read.maybe()?,
            lobby: read.maybe()?,
            mode: read.maybe()?,
            map: read.maybe()?,
        })
    }

    /// `GAME,MODE,Map`, or `GAME` for its lobby, or `limbo`: to try things without the server.
    pub fn pretend(said: &str) -> Self {
        let mut parts = said.split(',').map(str::trim).map(String::from);
        let game = parts.next().filter(|game| !game.is_empty());
        if game.as_deref() == Some("limbo") {
            return Self {
                server: "limbo".into(),
                ..Self::default()
            };
        }
        let mode = parts.next();
        Self {
            server: "test1A".into(),
            lobby: mode.is_none().then(|| "testlobby1".into()),
            game,
            mode,
            map: parts.next(),
        }
    }

    pub fn limbo(&self) -> bool {
        self.server == "limbo"
    }

    pub fn in_lobby(&self) -> bool {
        self.lobby.is_some()
    }

    pub fn in_game(&self) -> bool {
        self.lobby.is_none() && self.game.is_some() && !self.limbo()
    }

    /// `BEDWARS`; nothing where there is none.
    pub fn game(&self) -> &str {
        self.game.as_deref().unwrap_or_default()
    }

    pub fn mode(&self) -> &str {
        self.mode.as_deref().unwrap_or_default()
    }

    pub fn map(&self) -> &str {
        self.map.as_deref().unwrap_or_default()
    }

    /// What `/play` calls the game played here.
    pub fn play(&self) -> Option<String> {
        let mode = self.mode.as_ref()?;
        let game = match self.game() {
            "SURVIVAL_GAMES" => "HUNGERGAMES".to_owned(),
            other => other.replace('_', ""),
        };
        let ids = GAMES.ids.get(&game);
        Some(
            ids.and_then(|ids| ids.get(mode))
                .unwrap_or(mode)
                .to_lowercase(),
        )
    }

    /// The lowest and the highest blocks that can be placed here.
    pub fn heights(&self) -> Option<(i32, i32)> {
        match self.game() {
            _ if !self.in_game() => None,
            "BEDWARS" => MAPS.get(self.map()).map(|h| (h[0], h[1])),
            "DUELS" if self.mode().contains("BRIDGE") => Some((83, 100)),
            _ => None,
        }
    }
}

/// Whether the player has bought a rank, out of a `PLAYER` message.
pub fn has_rank(bytes: &[u8]) -> Option<bool> {
    let mut read = Read::answer(bytes)?;
    let _staff = read.number()?;
    // 1 is no rank.
    Some(read.number()? > 1)
}

struct Games {
    aliases: Vec<(String, String)>,
    ids: HashMap<String, HashMap<String, String>>,
}

static GAMES: LazyLock<Games> = LazyLock::new(|| {
    let all: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/hypixel/games.json")).unwrap_or_default();
    let strings = |of: &serde_json::Value| -> Vec<(String, String)> {
        let of = of.as_object().into_iter().flatten();
        of.filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
            .collect()
    };
    let ids = all["ids"].as_object().into_iter().flatten();
    Games {
        aliases: strings(&all["aliases"]),
        ids: ids
            .map(|(game, of)| (game.clone(), strings(of).into_iter().collect()))
            .collect(),
    }
});

/// What `/play` understands for `name`: what it stands for, or `name` if the server knows it.
pub fn alias(name: &str) -> String {
    let name = name.to_lowercase();
    let found = GAMES.aliases.iter().find(|(from, _)| *from == name);
    found.map_or(name, |(_, to)| to.clone())
}

/// Every name for `/play` that starts so, each once.
pub fn names(start: &str) -> Vec<&'static str> {
    let start = start.to_lowercase();
    let aliases = GAMES.aliases.iter();
    let mut all: Vec<&str> = aliases
        .flat_map(|(from, to)| [from.as_str(), to.as_str()])
        .filter(|name| name.starts_with(&start))
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The lowest and highest blocks of the Bed Wars maps.
static MAPS: LazyLock<HashMap<String, [i32; 2]>> = LazyLock::new(|| {
    let all: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/hypixel/maps.json")).unwrap_or_default();
    let all = all.as_object().into_iter().flatten();
    all.filter_map(|(map, h)| {
        let at = |i: usize| i32::try_from(h[i].as_i64()?).ok();
        Some((map.clone(), [at(0)?, at(1)?]))
    })
    .collect()
});
