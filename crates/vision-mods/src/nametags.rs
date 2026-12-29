//! Name tags: their height, size, colours and background, your own, and the ping of players.
//! A port of PolyNametag (Polyfrost, GPL-3.0).
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    pub enum PingPlace {
        After "after" "After the name",
        Above "above" "Above the name",
    }
}
choice! {
    pub enum PingColour {
        Latency "latency" "By latency",
        Black "black" "Black",
        DarkBlue "dark_blue" "Dark blue",
        DarkGreen "dark_green" "Dark green",
        DarkAqua "dark_aqua" "Dark aqua",
        DarkRed "dark_red" "Dark red",
        DarkPurple "dark_purple" "Dark purple",
        Gold "gold" "Gold",
        Gray "gray" "Gray",
        DarkGray "dark_gray" "Dark gray",
        Blue "blue" "Blue",
        Green "green" "Green",
        Aqua "aqua" "Aqua",
        Red "red" "Red",
        LightPurple "light_purple" "Light purple",
        Yellow "yellow" "Yellow",
        White "white" "White",
    }
}

/// Minecraft's chat colours, in the order of [`PingColour`] after its first.
const CHAT: [u32; 16] = [
    0x00_0000, 0x00_00AA, 0x00_AA00, 0x00_AAAA, 0xAA_0000, 0xAA_00AA, 0xFF_AA00, 0xAA_AAAA,
    0x55_5555, 0x55_55FF, 0x55_FF55, 0x55_FFFF, 0xFF_5555, 0xFF_55FF, 0xFF_FF55, 0xFF_FFFF,
];

settings! {
    pub struct Nametags in NAMETAGS = ("nametags", "Name Tags",
        "Change how name tags look, see your own, and show everyone's ping.",
        Category::Render, "enabled", icon = "person") {
        enabled: bool = false => Opt::switch("Enabled"),
        remove: bool = false => Opt::switch("Hide all name tags").needs("enabled"),
        height: f32 = 0.0 => Opt::slider("Height", -10.0, 10.0).step(0.25)
            .about("Moves name tags up or down.").needs("enabled"),
        scale: f32 = 1.0 => Opt::slider("Size", 0.0, 1.0).step(0.05).needs("enabled"),
        shadow: bool = false => Opt::switch("Text shadow").needs("enabled"),
        text: Colour = Colour::WHITE => Opt::colour("Text colour")
            .about("For the parts of a name that have no colour of their own.")
            .needs("enabled"),
        recolour: bool = false => Opt::switch("Text colour for everyone")
            .about("Takes ranks' and teams' colours away, so that every name has yours.")
            .needs("enabled"),

        own: bool = true => Opt::switch("Show your own")
            .about("Your name tag in third person, unless the server draws one for you.")
            .at("General", "Your name tag").needs("enabled"),
        inventory: bool = false => Opt::switch("In the inventory too")
            .at("General", "Your name tag").needs("enabled").only_with("own"),

        ping: bool = false => Opt::switch("Show ping")
            .about("Adds each player's ping to their name tag.")
            .at("General", "Ping").needs("enabled"),
        ping_place: PingPlace = PingPlace::After => Opt::radio("Where", PingPlace::CHOICES)
            .at("General", "Ping").needs("enabled").only_with("ping"),
        ping_colour: PingColour = PingColour::Latency => Opt::dropdown("Ping colour", PingColour::CHOICES)
            .at("General", "Ping").needs("enabled").only_with("ping"),

        hide_entities: bool = true => Opt::switch("Hide entities' names")
            .at("General", "While the HUD is hidden (F1)").needs("enabled"),
        hide_players: bool = true => Opt::switch("Hide players' names")
            .at("General", "While the HUD is hidden (F1)").needs("enabled"),
        hide_stands: bool = true => Opt::switch("Hide armor stands' names")
            .about("These are often floating text a server made.")
            .at("General", "While the HUD is hidden (F1)").needs("enabled"),

        background: bool = true => Opt::switch("Background").at("Background", "").needs("enabled"),
        background_colour: Colour = Colour::new(0x3F00_0000) => Opt::colour("Colour")
            .at("Background", "").needs("enabled").only_with("background"),
        rounded: bool = false => Opt::switch("Round corners")
            .at("Background", "").needs("enabled").only_with("background"),
        radius: f32 = 3.0 => Opt::slider("Corner radius", 0.0, 10.0).step(0.5)
            .at("Background", "").needs("enabled").only_with("background").only_with("rounded"),
        padding_x: f32 = 0.0 => Opt::slider("Padding at the sides", 0.0, 10.0).step(0.5)
            .at("Background", "").needs("enabled").only_with("background"),
        padding_y: f32 = 0.0 => Opt::slider("Padding above and below", 0.0, 10.0).step(0.5)
            .at("Background", "").needs("enabled").only_with("background"),
    }
}

/// Whose name a tag has, for what F1 hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Entity,
    Player,
    Stand,
}

/// The settings a frame's name tags are drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub height: f32,
    pub scale: f32,
    pub shadow: bool,
    pub recolour: bool,
    pub own: bool,
    pub inventory: bool,
    pub padding: [f32; 2],
    pub radius: f32,
    text: u32,
    background: u32,
    ping: Option<(PingPlace, PingColour)>,
    remove: bool,
    /// Whether F1 leaves the names of entities, players and armor stands.
    keep: [bool; 3],
}

/// A line of ping and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ping {
    pub text: String,
    /// `0xrrggbb`.
    pub colour: u32,
    pub above: bool,
}

/// The mod's style now, or `None` while it is off.
pub fn style() -> Option<Style> {
    let s = NAMETAGS.get();
    s.enabled.then(|| Style::of(&s))
}

impl Style {
    pub fn of(s: &Nametags) -> Self {
        let background = if s.background {
            s.background_colour.now()
        } else {
            0
        };
        let behind = background >> 24 != 0;
        Self {
            height: s.height,
            scale: s.scale,
            shadow: s.shadow,
            recolour: s.recolour,
            own: s.own && !s.remove,
            inventory: s.own && s.inventory && !s.remove,
            padding: if behind {
                [s.padding_x, s.padding_y]
            } else {
                [0.0; 2]
            },
            radius: if behind && s.rounded { s.radius } else { 0.0 },
            text: s.text.now(),
            background,
            ping: (s.ping && !s.remove).then_some((s.ping_place, s.ping_colour)),
            remove: s.remove,
            keep: [!s.hide_entities, !s.hide_players, !s.hide_stands],
        }
    }

    /// Whether the name tags of `whose` may show.
    pub fn shows(&self, whose: Whose, hud_hidden: bool) -> bool {
        !self.remove && (!hud_hidden || self.keep[whose as usize])
    }

    /// The background's `0xaarrggbb`; 0 for none.
    pub fn background(&self) -> u32 {
        self.background
    }

    /// The text's `0xaarrggbb` where Minecraft draws it with an opacity of `alpha`: 255 over the
    /// world, less where it is seen through walls.
    pub fn text(&self, alpha: u32) -> u32 {
        const SEEN: u32 = 26;
        const THROUGH: u32 = 0x80;
        if alpha >= 0xFF {
            return self.text;
        }
        let alpha = if alpha < SEEN {
            return alpha << 24 | self.text & 0xFF_FFFF;
        } else if self.background >> 24 == 0 {
            alpha.max(THROUGH)
        } else {
            // Text under a darker background needs more of itself.
            let behind = (self.background >> 24) as f32 / 255.0;
            alpha.max(((behind + 0.75) * 0.5 * 255.0) as u32)
        };
        alpha.min(self.text >> 24) << 24 | self.text & 0xFF_FFFF
    }

    /// What to say of a player with `latency`, when pings show. A server that keeps it to itself
    /// sends less than nothing.
    pub fn ping(&self, latency: i32) -> Option<Ping> {
        let (place, colour) = self.ping?;
        (latency >= 0).then(|| Ping {
            text: format!("{latency} ms"),
            colour: match colour {
                PingColour::Latency => by_latency(latency),
                chosen => CHAT[chosen as usize - 1],
            },
            above: place == PingPlace::Above,
        })
    }

    pub fn pings(&self) -> bool {
        self.ping.is_some()
    }

    /// How far the line above a name is from it, in the text's pixels.
    pub fn line_gap(&self) -> f32 {
        9.0 * 1.15 + 2.0 * self.padding[1]
    }
}

fn by_latency(ms: i32) -> u32 {
    let named = match ms {
        ..50 => PingColour::Green,
        50..100 => PingColour::DarkGreen,
        100..150 => PingColour::Yellow,
        150..250 => PingColour::Gold,
        _ => PingColour::Red,
    };
    CHAT[named as usize - 1]
}

/// A name a server could have given the player: others are there to sort its player list.
pub fn is_username(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Whether the text a server hangs over a player is a name tag of theirs: it has their name as a
/// word of its own.
pub fn names(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let (text, name) = (text.to_lowercase(), name.to_lowercase());
    !name.is_empty()
        && text.match_indices(&name).any(|(at, found)| {
            !text[..at].chars().next_back().is_some_and(word)
                && !text[at + found.len()..].chars().next().is_some_and(word)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(change: impl FnOnce(&mut Nametags)) -> Style {
        let mut settings = Nametags::default();
        change(&mut settings);
        Style::of(&settings)
    }

    #[test]
    fn untouched_it_looks_like_minecrafts() {
        let s = style(|_| ());
        assert_eq!((s.text(255), s.text(127)), (0xFFFF_FFFF, 0x7FFF_FFFF));
        assert_eq!(s.background(), 0x3F00_0000);
        assert_eq!(
            (s.height, s.scale, s.padding, s.radius),
            (0.0, 1.0, [0.0; 2], 0.0)
        );
        assert!(s.shows(Whose::Player, false) && !s.shows(Whose::Stand, true));
    }

    #[test]
    fn see_through_text_stays_readable_without_its_background() {
        let bare = style(|s| {
            s.background = false;
            s.rounded = true;
            s.padding_x = 4.0;
        });
        assert_eq!((bare.text(127) >> 24, bare.background()), (128, 0));
        assert_eq!(
            (bare.padding, bare.radius),
            ([0.0; 2], 0.0),
            "nothing to pad"
        );
        let dark = style(|s| s.background_colour = Colour::new(0xFF00_0000));
        assert!(dark.text(127) >> 24 > 200);
        let faint = style(|s| s.text = Colour::new(0x20FF_0000));
        assert_eq!(faint.text(127), 0x20FF_0000);
    }

    #[test]
    fn a_ping_has_the_colour_of_its_latency_or_the_chosen_one() {
        let s = style(|s| s.ping = true);
        let colours = [12, 60, 100, 200, 900].map(|ms| s.ping(ms).unwrap().colour);
        assert_eq!(
            colours,
            [0x55_FF55, 0x00_AA00, 0xFF_FF55, 0xFF_AA00, 0xFF_5555]
        );
        assert_eq!(s.ping(12).unwrap().text, "12 ms");
        assert_eq!(s.ping(-1), None, "a server that hides it");
        let aqua = style(|s| {
            s.ping = true;
            s.ping_colour = PingColour::Aqua;
            s.ping_place = PingPlace::Above;
        });
        let ping = aqua.ping(900).unwrap();
        assert!(ping.above && ping.colour == 0x55_FFFF);
        assert_eq!(style(|s| s.padding_y = 2.0).line_gap(), 9.0 * 1.15 + 4.0);
    }

    #[test]
    fn hiding_them_all_hides_your_own() {
        let s = style(|s| {
            s.remove = true;
            s.ping = true;
        });
        assert!(!s.own && !s.pings() && !s.shows(Whose::Entity, false));
    }

    #[test]
    fn a_name_is_found_as_a_word() {
        assert!(names("[VIP] Steve", "steve") && names("Steve", "Steve"));
        assert!(!names("Steven", "Steve") && !names("x_Steve", "Steve") && !names("a", ""));
        assert!(is_username("a_B9") && !is_username("§a") && !is_username(""));
    }
}
