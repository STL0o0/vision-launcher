//! Hides the parts of Minecraft's own HUD you don't need. Written for Vision, after the options
//! of PolyPatcher and VanillaHUD (Polyfrost).
use mod_api::{
    ClientHost, Flow, GuiLayerPreEvent, Hooks, Registrar, RegistrationContext, RenderFramePreEvent,
    SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct Parts in PARTS = ("vision_minecraft_hud", "Minecraft's HUD", "", Category::Render) {
        crosshair: bool = true => Opt::switch("Crosshair"),
        hotbar: bool = true => Opt::switch("Hotbar"),
        health: bool = true => Opt::switch("Health, food and armour"),
        mount: bool = true => Opt::switch("Your mount's health"),
        bar: bool = true => Opt::switch("Experience and locator bar"),
        item_name: bool = true => Opt::switch("Name of the held item"),
        effects: bool = true => Opt::switch("Effects").about("The icons in the top right corner."),
        boss: bool = true => Opt::switch("Boss bars"),
        sidebar: bool = true => Opt::switch("Scoreboard"),
        titles: bool = true => Opt::switch("Titles").about("The big words a server shows in the middle."),
        action: bool = true => Opt::switch("Text over the hotbar"),
        chat: bool = true => Opt::switch("Chat").about("It still opens as ever."),
        tab: bool = true => Opt::switch("Player list"),
    }
}
static PAGE: Page = Page::new(&PARTS);

impl Parts {
    fn shows(&self, layer: &str) -> bool {
        match layer.strip_prefix("minecraft:").unwrap_or_default() {
            "crosshair" => self.crosshair,
            "hotbar" => self.hotbar,
            "player_health" => self.health,
            "vehicle_health" => self.mount,
            "contextual_info_bar" => self.bar,
            "selected_item_name" => self.item_name,
            "effects" => self.effects,
            "boss_overlay" => self.boss,
            "scoreboard_sidebar" => self.sidebar,
            "title" => self.titles,
            "overlay_message" => self.action,
            "chat" => self.chat,
            "tab_list" => self.tab,
            _ => true,
        }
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

    fn gui_layer_pre(&self, _: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        if PARTS.get().shows(event.layer) { Flow::Continue } else { Flow::Cancel }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_off_is_hidden() {
        let set = Parts { sidebar: false, ..Parts::default() };
        assert!(!set.shows("minecraft:scoreboard_sidebar"));
        assert!(set.shows("minecraft:hotbar") && set.shows("some_mod:scoreboard_sidebar"));
    }
}
