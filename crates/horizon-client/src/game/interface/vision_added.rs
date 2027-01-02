//! The installed mods of Horizon's list on Vision's Mods page: what the page is told of them, and
//! the way to a mod's own settings and back.
use super::{Game, Screen, vision_hub::{is_open, with}, vision_menus::front};
use horizon_client::{lang, options_ui::{Event, Page}};
use vision_client::{Added, Vision, vision_hud::photo::{Photo, Ready}};

/// Logos are shown this big at most.
const LOGO: u32 = 128;

impl Game<'_> {
    /// Before Vision's menu is drawn.
    pub(super) fn vision_added_frame(&mut self) {
        if front(|f| f.in_mod) && self.screen != Screen::Options {
            front(|f| f.in_mod = false);
            // Back from the mod's page, and nothing else came in between.
            if self.screen == Screen::Vision || self.title.is_some() && self.screen == Screen::Playing {
                with(Vision::resume);
            }
        }
        if !is_open() {
            front(|f| f.added_known = false);
        } else if !front(|f| std::mem::replace(&mut f.added_known, true)) {
            let added = self.vision_added();
            with(|v| v.set_added(added));
        }
    }

    fn vision_added(&mut self) -> Vec<Added> {
        self.list_native_mods();
        let mods = &self.settings.mods;
        let one = |(i, m): (usize, &horizon_client::mod_list::Installed)| {
            let info = mods.info.get(&m.id);
            let page = m.native.as_ref();
            let ready = Ready { most: LOGO, round: 0.12, ..Ready::default() };
            let key = |k: &horizon_client::mod_list::KeyMapping| {
                (lang::get(&k.label), mods.binding(&m.id, &k.id, (&k.key, k.modifiers)).0)
            };
            Added {
                id: m.id.clone(),
                name: info.map_or_else(|| m.title.clone(), |i| i.name.clone()),
                version: info.map_or_else(String::new, |i| i.version.clone()),
                about: m.description.clone(),
                picture: info.and_then(|i| Photo::load(i.icon.as_ref()?, ready)),
                on: mods.is_on(i),
                switch: !m.dev,
                problem: m.problem.clone(),
                settings: page.is_some_and(|p| !p.settings.is_empty()),
                keys: page.map(|p| p.mappings.iter().map(key).collect()).unwrap_or_default(),
            }
        };
        let mut all: Vec<Added> = mods.installed.iter().enumerate().map(one).collect();
        all.sort_by_key(|m| m.name.to_lowercase());
        all.dedup_by(|a, b| a.id == b.id);
        all
    }

    /// Opens the page of settings the mod `id` brings. Going back from it leads here again.
    pub(super) fn vision_open_mod(&mut self, id: &str) {
        self.list_native_mods();
        let Some(index) = self.settings.mods.installed.iter().position(|m| m.id == id) else {
            return;
        };
        let on_title = self.title.is_some();
        with(Vision::step_aside);
        if !on_title {
            self.panel.recipes_settings_return = Some(Screen::Vision);
        }
        self.open_options_at(on_title, Page::NativeMod(index));
        if self.screen == Screen::Options {
            front(|f| f.in_mod = true);
            return;
        }
        // Something kept the screen.
        if !on_title {
            self.panel.recipes_settings_return = None;
        }
        with(Vision::resume);
    }

    /// Turns the mod `id` on or off, as Minecraft's own list of mods does.
    pub(super) fn vision_switch_mod(&mut self, id: &str) {
        self.list_native_mods();
        let Some(index) = self.settings.mods.installed.iter().position(|m| m.id == id) else {
            return;
        };
        self.settings.mods.toggle(index);
        if let Err(error) = self.handle_option_events(vec![Event::Changed]) {
            log::warn!("Vision: a mod was not switched: {error}");
        }
        front(|f| f.added_known = false);
    }
}
