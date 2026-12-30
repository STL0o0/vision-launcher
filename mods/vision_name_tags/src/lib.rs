//! Which name tags show, how strong they are, and the ping of players on theirs. A port of
//! PolyNametag's options (Polyfrost, GPL-3.0) that a mod can reach.
use mod_api::{
    ClientHost, Hooks, Registrar, RegistrationContext, RenderFramePreEvent, RenderNameTagEvent,
    RenderNameTagStyleEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, choice, clock, settings};

choice! {
    pub enum PingColour {
        Latency "latency" "By latency",
        Plain "plain" "Like the name",
        Gray "gray" "Gray",
    }
}

settings! {
    pub struct NameTags in NAME_TAGS = ("vision_name_tags", "Name Tags", "", Category::Render) {
        players: bool = true => Opt::switch("Players"),
        stands: bool = true => Opt::switch("Armor stands").about("These are often floating text a server made."),
        others: bool = true => Opt::switch("Everything else"),
        faded: f32 = 50.0 => Opt::slider("Strength through walls", 10.0, 100.0).step(5.0)
            .about("In percent, for a name behind something or of somebody who sneaks."),
        bright: bool = false => Opt::switch("As dark as where it is")
            .about("Leaves out the light Minecraft adds to a name tag in the dark."),
        ping: bool = false => Opt::switch("Show ping").about("Adds each player's ping to their name tag.")
            .at("General", "Ping"),
        ping_colour: PingColour = PingColour::Latency => Opt::dropdown("Ping colour", PingColour::CHOICES)
            .at("General", "Ping").only_with("ping"),
    }
}
static PAGE: Page = Page::new(&NAME_TAGS);

/// Minecraft's colour code for a ping.
fn code(colour: PingColour, latency: i32) -> &'static str {
    match (colour, latency) {
        (PingColour::Plain, _) => "",
        (PingColour::Gray, _) => "\u{a7}7",
        (_, ..75) => "\u{a7}a",
        (_, ..150) => "\u{a7}e",
        (_, ..300) => "\u{a7}6",
        _ => "\u{a7}c",
    }
}

#[derive(Default)]
pub struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
    }

    fn render_name_tag(&self, host: &dyn ClientHost, event: &mut RenderNameTagEvent<'_>) {
        let set = NAME_TAGS.get();
        let player = event.kind == "minecraft:player";
        event.visible &= match event.kind {
            "minecraft:player" => set.players,
            "minecraft:armor_stand" => set.stands,
            _ => set.others,
        };
        if !(player && set.ping && event.visible) {
            return;
        }
        // The tag only says which entity it is over; the list of players has the ping.
        let uuid = host.entity(event.entity_id).and_then(|entity| entity.known_uuid(host));
        let entry = host.client_session().client_tab_list().and_then(|list| {
            list.entries.into_iter().find(|entry| Some(entry.uuid) == uuid && entry.latency >= 0)
        });
        if let Some(entry) = entry {
            let name = event.text.take().unwrap_or_else(|| entry.display.plain());
            let code = code(set.ping_colour, entry.latency);
            *event.text = Some(format!("{name} {code}{} ms", entry.latency));
        }
    }

    fn render_name_tag_style(&self, _: &dyn ClientHost, event: &mut RenderNameTagStyleEvent<'_>) {
        let set = NAME_TAGS.get();
        *event.faded_alpha = Some((set.faded.clamp(0.0, 100.0) * 2.55) as u8);
        event.exact_light |= set.bright;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_ping_is_red_and_a_fast_one_green() {
        let codes = [20, 100, 200, 900].map(|ms| code(PingColour::Latency, ms));
        assert_eq!(codes, ["\u{a7}a", "\u{a7}e", "\u{a7}6", "\u{a7}c"]);
        assert_eq!(code(PingColour::Plain, 900), "");
    }
}
