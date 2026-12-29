//! The colour of an entity's team on its name tag and hitbox. A port of TeamColors (ImToggle for
//! Polyfrost, GPL-3.0).
use std::sync::Arc;
use vision_config::{
    Category, Colour, Opt, choice,
    colour::{from_hsva, to_hsva},
    joined, settings,
};

choice! {
    pub enum Mode {
        Multiply "multiply" "Multiply",
        Absolute "absolute" "Absolute",
    }
}

settings! {
    pub struct General {
        enabled: bool = false => Opt::switch("Enabled"),
        blacklist: Vec<String> = Vec::new() => Opt::multi("Leave out", TEAMS)
            .about("Teams of these colours keep Minecraft's look.")
            .at("Advanced", "").needs("enabled"),
    }
}

settings! {
    /// What is done to the colours of the teams, for name tags or for hitboxes.
    pub struct All {
        enabled: bool = true => Opt::switch("Enabled"),
        saturation_mode: Mode = Mode::Multiply => Opt::radio("Saturation", Mode::CHOICES)
            .about("Multiply takes a part of the team colour's own, Absolute is the same for every team.")
            .only_with("enabled"),
        saturation: f32 = 100.0 => Opt::slider("Saturation amount", 0.0, 100.0).step(1.0).unit("%").only_with("enabled"),
        brightness_mode: Mode = Mode::Multiply => Opt::radio("Brightness", Mode::CHOICES).only_with("enabled"),
        brightness: f32 = 100.0 => Opt::slider("Brightness amount", 0.0, 100.0).step(1.0).unit("%").only_with("enabled"),
    }
}

settings! {
    /// The colour of one team, when it isn't the one Minecraft has.
    pub struct Own {
        own: bool = false => Opt::switch("Its own colour")
            .about("In place of the team's colour with the saturation and brightness above."),
        colour: Colour = Colour::WHITE => Opt::solid("Colour").only_with("own"),
    }
}

fn own(rgb: u32) -> Own {
    Own {
        own: false,
        colour: Colour::new(0xFF00_0000 | rgb),
    }
}

/// An option of name tags or hitboxes, which are a tab each.
fn on(option: Opt, tab: &'static str) -> Option<Opt> {
    Some(option.at(tab, "").needs("enabled"))
}

macro_rules! teams {
    ($($id:literal $name:literal $rgb:literal $tag:ident $tag_key:literal $boxed:ident $box_key:literal;)*) => {
        const TEAMS: vision_config::option::Choices = &[$(($id, $name)),*];

        joined! {
            pub struct TeamColors in TEAM_COLORS = ("team_colors", "Team Colors",
                "Name tags and hitboxes in the colour of the team.",
                Category::Render, "enabled", icon = "paintbrush") {
                general: General = General::default() => "", |o| Some(o);
                tags: All = All::default() => "tag_", |o| on(o, "Name tags");
                boxes: All = All::default() => "box_", |o| on(o, "Hitboxes");
                $($tag: Own = own($rgb) => $tag_key, |o| on(o.fold($name), "Name tags");)*
                $($boxed: Own = own($rgb) => $box_key, |o| on(o.fold($name), "Hitboxes");)*
            }
        }

        impl TeamColors {
            /// The settings of the team colour `id`, for name tags and for hitboxes, and what it is
            /// in Minecraft.
            fn team(&self, id: &str) -> Option<([&Own; 2], u32)> {
                match id {
                    $($id => Some(([&self.$tag, &self.$boxed], $rgb)),)*
                    _ => None,
                }
            }
        }
    };
}

teams! {
    "black" "Black" 0x00_0000 tag_black "tag_black_" box_black "box_black_";
    "dark_blue" "Dark blue" 0x00_00AA tag_dark_blue "tag_dark_blue_" box_dark_blue "box_dark_blue_";
    "dark_green" "Dark green" 0x00_AA00 tag_dark_green "tag_dark_green_" box_dark_green "box_dark_green_";
    "dark_aqua" "Dark aqua" 0x00_AAAA tag_dark_aqua "tag_dark_aqua_" box_dark_aqua "box_dark_aqua_";
    "dark_red" "Dark red" 0xAA_0000 tag_dark_red "tag_dark_red_" box_dark_red "box_dark_red_";
    "dark_purple" "Dark purple" 0xAA_00AA tag_dark_purple "tag_dark_purple_" box_dark_purple "box_dark_purple_";
    "gold" "Gold" 0xFF_AA00 tag_gold "tag_gold_" box_gold "box_gold_";
    "gray" "Gray" 0xAA_AAAA tag_gray "tag_gray_" box_gray "box_gray_";
    "dark_gray" "Dark gray" 0x55_5555 tag_dark_gray "tag_dark_gray_" box_dark_gray "box_dark_gray_";
    "blue" "Blue" 0x55_55FF tag_blue "tag_blue_" box_blue "box_blue_";
    "green" "Green" 0x55_FF55 tag_green "tag_green_" box_green "box_green_";
    "aqua" "Aqua" 0x55_FFFF tag_aqua "tag_aqua_" box_aqua "box_aqua_";
    "red" "Red" 0xFF_5555 tag_red "tag_red_" box_red "box_red_";
    "light_purple" "Light purple" 0xFF_55FF tag_light_purple "tag_light_purple_" box_light_purple "box_light_purple_";
    "yellow" "Yellow" 0xFF_FF55 tag_yellow "tag_yellow_" box_yellow "box_yellow_";
    "white" "White" 0xFF_FFFF tag_white "tag_white_" box_white "box_white_";
}

/// What takes on the colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Tags,
    Boxes,
}

/// A frame's team colours.
#[derive(Clone)]
pub struct Teams {
    settings: Arc<TeamColors>,
    on: On,
}

/// The team colours of name tags or hitboxes, or `None` while those have none.
pub fn teams(on: On) -> Option<Teams> {
    let settings = TEAM_COLORS.get();
    let teams = Teams { settings, on };
    (teams.settings.general.enabled && teams.all().enabled).then_some(teams)
}

impl Teams {
    fn all(&self) -> &All {
        match self.on {
            On::Tags => &self.settings.tags,
            On::Boxes => &self.settings.boxes,
        }
    }

    /// The `0xrrggbb` of a team whose colour is `id`.
    pub fn rgb(&self, id: &str) -> Option<u32> {
        let id = id.strip_prefix("minecraft:").unwrap_or(id);
        let (owns, vanilla) = self.settings.team(id)?;
        if self.settings.general.blacklist.iter().any(|out| out == id) {
            return None;
        }
        let own = owns[self.on as usize];
        let argb = if own.own {
            own.colour.now()
        } else {
            let all = self.all();
            let change = |usual: f32, mode: Mode, amount: f32| match mode {
                Mode::Multiply => usual * amount / 100.0,
                Mode::Absolute => amount / 100.0,
            };
            let [h, s, v, a] = to_hsva(vanilla);
            let s = change(s, all.saturation_mode, all.saturation);
            let v = change(v, all.brightness_mode, all.brightness);
            from_hsva([h, s, v, a])
        };
        Some(argb & 0xFF_FFFF)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colours(on: On, change: impl FnOnce(&mut TeamColors)) -> Teams {
        let mut settings = TeamColors::default();
        change(&mut settings);
        Teams {
            settings: Arc::new(settings),
            on,
        }
    }

    #[test]
    fn as_they_come_teams_have_minecrafts_colours() {
        let teams = colours(On::Tags, |_| ());
        for (id, _) in TEAMS {
            assert_eq!(
                teams.rgb(id),
                teams.settings.team(id).map(|(_, rgb)| rgb),
                "{id}"
            );
        }
        assert_eq!(teams.rgb("reset"), None);
    }

    #[test]
    fn saturation_and_brightness_change_every_team() {
        let pale = colours(On::Boxes, |s| s.boxes.saturation = 0.0);
        assert_eq!(pale.rgb("red"), Some(0xFF_FFFF));
        assert_eq!(pale.rgb("dark_red"), Some(0xAA_AAAA));
        let bright = colours(On::Boxes, |s| {
            (s.boxes.brightness_mode, s.boxes.brightness) = (Mode::Absolute, 100.0);
        });
        assert_eq!(bright.rgb("dark_blue"), Some(0x00_00FF));
        // The name tags' are their own.
        let tags = colours(On::Tags, |s| s.boxes.saturation = 0.0);
        assert_eq!(tags.rgb("red"), Some(0xFF_5555));
    }

    #[test]
    fn a_team_has_its_own_colour_or_none() {
        let teams = colours(On::Tags, |s| {
            s.tag_red = Own {
                own: true,
                colour: Colour::new(0xFF12_3456),
            };
            s.general.blacklist = vec!["blue".into()];
        });
        assert_eq!(teams.rgb("red"), Some(0x12_3456));
        assert_eq!(teams.rgb("blue"), None);
        assert_eq!(teams.rgb("green"), Some(0x55_FF55));
    }
}
