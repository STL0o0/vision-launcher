//! Vision's own settings for the menu, kept in a file like a mod's.
use crate::theme::{Palette, Theme};
use horizon_client_render::vision::fonts;
use vision_config::{Category, Colour, Keybind, Opt, choice, settings};

choice! {
    /// How the mod list is ordered.
    pub enum Sort {
        Custom "custom" "Custom order",
        Name "alphabetical" "Name, A to Z",
        On "enabled_first" "Enabled first",
        Off "disabled_first" "Disabled first",
    }
}

choice! {
    /// The keys a keyboard has on it, for the keyboard map.
    pub enum Keys {
        Us "us" "US QWERTY",
        Uk "uk" "UK QWERTY",
        Azerty "azerty" "French AZERTY",
        Qwertz "qwertz" "German QWERTZ",
        Dvorak "dvorak" "Dvorak",
        Colemak "colemak" "Colemak",
    }
}

choice! {
    /// The main menu.
    pub enum Main {
        Lobby "lobby" "Lobby",
        Classic "classic" "Classic",
        Minecraft "minecraft" "Minecraft's own",
    }
}

choice! {
    pub enum PauseStyle {
        Full "full" "Full",
        Spotlight "spotlight" "Spotlight",
        Compact "compact" "Compact",
        Classic "classic" "Classic",
        Minecraft "minecraft" "Minecraft's own",
    }
}

choice! {
    /// How the lobby's scene comes in.
    pub enum Reveal {
        Random "random" "Random",
        Focus "focus" "Focus",
        Light "light" "Light",
        Off "off" "Off",
    }
}

choice! {
    /// How often the game keeps a scene by itself.
    pub enum Every {
        Off "off" "Never",
        Rarely "rarely" "Rarely",
        Normal "normal" "Normal",
        Often "often" "Often",
    }
}

impl Every {
    /// The minutes between two scenes.
    pub fn minutes(self) -> Option<u64> {
        match self {
            Every::Off => None,
            Every::Rarely => Some(120),
            Every::Normal => Some(40),
            Every::Often => Some(10),
        }
    }
}

choice! {
    /// What the lobby's play panel shows.
    pub enum Source {
        Worlds "worlds" "Singleplayer",
        Servers "servers" "Multiplayer",
    }
}

/// The cards of the lobby or the pause screen, as switches write them.
fn names(of: &[&str]) -> Vec<String> {
    of.iter().map(|n| (*n).to_owned()).collect()
}

fn percent(v: f64) -> String {
    format!("{:.0}%", v * 100.0)
}

settings! {
    pub struct Prefs in PREFS = ("vision", "Vision", "The menu itself.", Category::Utility) {
        open_key: Keybind = Keybind::key("key.keyboard.right.shift") =>
            Opt::keys("Open Vision").about("Opens and closes this menu.").at("General", "Menu"),
        key_closes: bool = true =>
            Opt::switch("Same key closes").about("Pressing the key again closes the menu.").at("General", "Menu"),
        hud_first: bool = false =>
            Opt::switch("Open the HUD editor first").about("The key opens the HUD editor, and the menu from there.").at("General", "Menu"),
        remember: bool = true =>
            Opt::switch("Remember the last page").about("Opens where you left it.").at("General", "Menu"),
        pause: bool = false =>
            Opt::switch("Pause the game").about("In singleplayer, while the menu is open.").at("General", "Menu"),
        hide_hud: bool = true =>
            Opt::switch("Hide the HUD behind the menu").at("General", "Menu"),
        profile_toast: bool = true =>
            Opt::switch("Say when the profile changes").at("General", "Menu"),
        size: f32 = 1.0 =>
            Opt::slider("Menu size", 0.7, 1.4).step(0.05).format(percent).at("General", "Look"),
        motion: bool = true =>
            Opt::switch("Animations").about("Off, everything jumps to its place.").at("General", "Look"),
        blink: bool = true =>
            Opt::switch("Loading blinks").about("While the game loads a world or a texture pack the screen closes like an eye, and opens when it is done. Off has the game's own loading screens.").at("General", "Look"),
        glows: bool = true =>
            Opt::switch("Background light").about("A soft light in the accent colour that follows your mouse.").keywords(&["glow", "cursor"]).at("General", "Look"),
        blur: f32 = 10.0 =>
            Opt::slider("Background blur", 0.0, 20.0).step(1.0).unit(" px").at("General", "Look"),
        sounds: bool = true =>
            Opt::switch("Menu sounds").at("General", "Sounds"),
        volume: f32 = 0.5 =>
            Opt::slider("Volume", 0.0, 1.0).step(0.05).format(percent).needs("sounds").at("General", "Sounds"),
        make_room: bool = true =>
            Opt::switch("Stop the music for other apps").about("Minecraft's music and jukeboxes wait while a video, a song or a call plays outside the game.").at("General", "Sounds"),
        first_tours: bool = true =>
            Opt::switch("Tours").about("Shows you round a menu the first time you open it.").at("General", "Tours"),
        again: () = () =>
            Opt::button("Every tour again", "Show again").about("Each menu shows its tour once more.").at("General", "Tours"),

        invites: bool = true =>
            Opt::switch("Offer invites I copied").about("Copy the address of a friend's world, from e4mc for example, and the main menu offers to join it. Only looked at on this computer.").at("General", "Game"),
        name_marks: bool = true =>
            Opt::switch("Vision logo by names").about("Puts the Vision logo before the names of players who use Vision too, over their heads and in the player list.").at("General", "Game"),
        share_mark: bool = true =>
            Opt::switch("Let others see that I use Vision").about("Tells the server you play on, which passes it on to players near you. Off, nobody sees the logo by your name.").at("General", "Game"),
        discord: bool = true =>
            Opt::switch("Discord activity").about("Your Discord profile says that you play Vision and in what kind of world. Off, it says nothing.").at("General", "Game"),
        load_time: bool = false =>
            Opt::switch("Say how long the game took to load").at("General", "Game"),
        old_sensitivity: f32 = 100.0 =>
            Opt::slider("My old sensitivity", 0.0, 200.0).step(1.0).unit("%").about("From a Minecraft with Raw Input off. There the speed of your Windows pointer counted too, here it doesn't.").at("General", "Mouse"),
        convert: () = () =>
            Opt::button("Make it feel the same here", "Convert").about("Sets your sensitivity to what turns you as fast as the old one did.").at("General", "Mouse"),

        main: Main = Main::Lobby =>
            Opt::radio("Main menu", Main::CHOICES).about("The lobby has you standing in a place from your worlds. Classic is a list of buttons over the panorama. Minecraft's own turns Vision's off.").at("Main menu", "Menu"),
        lobby_music: bool = true =>
            Opt::switch("Music").about("Minecraft's music on the main menu.").at("Main menu", "Menu"),
        planets: bool = true =>
            Opt::switch("Worlds as planets").about("Singleplayer and Multiplayer show your worlds and servers going round the Vision eye. Off opens the game's own lists.").at("Main menu", "Menu"),
        quit_asks: bool = true =>
            Opt::switch("Ask before quitting").at("Main menu", "Menu"),
        rejoin: bool = false =>
            Opt::switch("Rejoin button").about("A button beside Multiplayer for the last server you were on. The lobby always has one.").at("Main menu", "Menu").only_if("main", &["classic"]),
        reveal: Reveal = Reveal::Random =>
            Opt::radio("How the scene comes in", Reveal::CHOICES).at("Main menu", "Scene"),
        lobby_vignette: bool = true =>
            Opt::switch("Darken the edges").about("So that the words over a bright place can be read.").at("Main menu", "Scene"),
        scene_every: Every = Every::Normal =>
            Opt::radio("Save places by itself", Every::CHOICES).about("When you open the pause menu: every 2 hours, 40 minutes or 10 minutes.").at("Main menu", "Scene"),
        scene_most: f32 = 12.0 =>
            Opt::slider("Places to keep", 0.0, 50.0).step(1.0).about("Older ones the game saved by itself are deleted, but never your favourites or the ones you saved. 0 keeps them all.").at("Main menu", "Scene"),

        pause_style: PauseStyle = PauseStyle::Full =>
            Opt::radio("Style", PauseStyle::CHOICES).about("Spotlight turns the camera to you. Classic has Minecraft's buttons in the same places. Minecraft's own turns Vision's off.").at("Pause menu", "Menu"),
        card_scene: bool = true =>
            Opt::switch("Save this place").at("Pause menu", "Cards"),
        card_clock: bool = true =>
            Opt::switch("Clock").at("Pause menu", "Cards"),
        card_media: bool = true =>
            Opt::switch("Media player").about("What Spotify or any other app plays.").at("Pause menu", "Cards"),
        song_turns: bool = true =>
            Opt::switch("Songs change softly").about("In the lobby and the pause menu. The HUD's player has a switch of its own.").keywords(&["media player", "transition", "cover"]).at("General", "Look"),
        card_time: bool = false =>
            Opt::switch("Playtime").at("Pause menu", "Cards"),
        card_speed: bool = false =>
            Opt::switch("Performance").at("Pause menu", "Cards"),

        edit_key: Keybind = Keybind::none() =>
            Opt::keys("Open the HUD editor").at("HUD editor", "Keys"),
        hide_huds_key: Keybind = Keybind::none() =>
            Opt::keys("Show or hide every HUD").at("HUD editor", "Keys"),
        hints: bool = true =>
            Opt::switch("Key hints").about("The keys that work, along the bottom of the editor.").at("HUD editor", "Editor"),
        snap: f32 = 4.0 =>
            Opt::slider("Snap distance", 0.0, 12.0).step(1.0).unit(" px").about("How near an edge or a middle pulls a HUD onto it. Hold Alt to move freely.").at("HUD editor", "Editor"),

        palette: Palette = Palette::Dark => Opt::dropdown("Theme", Palette::CHOICES).internal(),
        own_accent: bool = false =>
            Opt::switch("My own accent colour").about("Off, each theme has its own.").at("Theme", "Colours"),
        accent: Colour = Colour::new(crate::theme::ACCENT) =>
            Opt::solid("Accent colour").only_with("own_accent").at("Theme", "Colours"),
        round: f32 = 1.0 =>
            Opt::slider("Rounded corners", 0.0, 1.0).step(0.1).format(percent).only_if("palette", crate::theme::ROUND).at("Theme", "Shape"),
        own_light: bool = false =>
            Opt::switch("Light").about("For what the colours below leave out.").only_if("palette", &["custom"]).at("Theme", "My theme"),
        own_page: Colour = Colour::new(0xC411_171C) =>
            Opt::colour("Page").only_if("palette", &["custom"]).at("Theme", "My theme"),
        own_sidebar: Colour = Colour::new(0xB315_1C22) =>
            Opt::colour("Sidebar").only_if("palette", &["custom"]).at("Theme", "My theme"),
        own_card: Colour = Colour::new(0x5923_2D32) =>
            Opt::colour("Cards").only_if("palette", &["custom"]).at("Theme", "My theme"),
        own_control: Colour = Colour::new(0xFF1A_2229) =>
            Opt::colour("Fields and buttons").only_if("palette", &["custom"]).at("Theme", "My theme"),
        own_popup: Colour = Colour::new(0xFF1A_2229) =>
            Opt::solid("Popups").only_if("palette", &["custom"]).at("Theme", "My theme"),
        own_border: Colour = Colour::new(0x1AFF_FFFF) =>
            Opt::colour("Lines").only_if("palette", &["custom"]).at("Theme", "My theme"),
        own_text: Colour = Colour::new(0xFFD5_DBFF) =>
            Opt::solid("Text").only_if("palette", &["custom"]).at("Theme", "My theme"),
        own_muted: Colour = Colour::new(0xFF8A_90A6) =>
            Opt::solid("Quiet text").only_if("palette", &["custom"]).at("Theme", "My theme"),
        /// `horizon_client_render::vision::fonts`: the one of the menus, the HUD and the world.
        font: String = fonts::VISION.into() => Opt::text("Font").internal(),
        /// The font to go back to when a Minecraft theme is left.
        font_before: String = String::new() => Opt::text("Font before").internal(),
        sort: Sort = Sort::Custom => Opt::dropdown("Sort", Sort::CHOICES).internal(),
        keys: Keys = Keys::Us => Opt::dropdown("Keyboard", Keys::CHOICES).internal(),
        order: Vec<String> = Vec::new() => Opt::texts("Order").internal(),
        favourites: Vec<String> = Vec::new() => Opt::texts("Favourites").internal(),
        hidden: Vec<String> = Vec::new() => Opt::texts("Hidden").internal(),
        tours: Vec<String> = Vec::new() => Opt::texts("Tours seen").internal(),
        folded: Vec<String> = Vec::new() => Opt::texts("Folded").internal(),
        lobby_cards: Vec<String> = names(&["clock", "media"]) => Opt::texts("Lobby cards").internal(),
        scene: String = String::new() => Opt::text("Scene").internal(),
        play_from: Source = Source::Worlds => Opt::radio("Play", Source::CHOICES).internal(),
        last_world: String = String::new() => Opt::text("Last world").internal(),
        last_server: String = String::new() => Opt::text("Last server").internal(),
    }
}

impl Prefs {
    /// The pause screen's cards, from the top.
    pub fn pause_cards(&self) -> Vec<String> {
        let cards = [
            ("scene", self.card_scene),
            ("clock", self.card_clock),
            ("media", self.card_media),
            ("time", self.card_time),
            ("speed", self.card_speed),
        ];
        let on = cards.into_iter().filter(|c| c.1).map(|c| c.0.to_owned());
        on.collect()
    }

    /// The theme as the player set it.
    pub fn theme(&self) -> Theme {
        let mut t = self.palette.theme();
        if self.palette == Palette::Custom {
            let base = if self.own_light {
                Palette::Light
            } else {
                Palette::Dark
            };
            t = Theme {
                page: self.own_page.now(),
                sidebar: self.own_sidebar.now(),
                card: self.own_card.now(),
                chip: self.own_control.now(),
                control: self.own_control.now(),
                popup: self.own_popup.now(),
                border: self.own_border.now(),
                text: self.own_text.now(),
                muted: self.own_muted.now(),
                ..base.theme()
            };
        }
        if self.own_accent {
            t.accent = self.accent.now();
            t.on_accent = crate::theme::ink_on(t.accent);
        }
        if !t.pixel {
            t.round = self.round;
        }
        t
    }
}

/// Adds `name` to a list or takes it out.
pub fn flip(list: &mut Vec<String>, name: &str) {
    if let Some(i) = list.iter().position(|n| n == name) {
        list.remove(i);
    } else {
        list.push(name.into());
    }
}
