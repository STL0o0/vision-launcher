//! Turns on what the player picks on Vision's packs page (`crates/vision-packs`).
use super::{Game, Screen, vision_hub, vision_menus::front};
use horizon_client::{options_file::V, pack_screen::Compat, shader_pack_list};
use vision_client::vision_packs::{Ask, Kind, with};

impl Game<'_> {
    /// The packs page, from the game's own lists of packs. Closed again, a world shows its
    /// pause menu.
    pub(super) fn vision_more_packs(&mut self, shaders: bool) {
        self.open_vision(|v| v.open_packs(shaders));
        if self.screen == Screen::Vision {
            front(|f| f.from_pause = true);
        }
    }

    pub(super) fn vision_packs_frame(&mut self) {
        for ask in with(|p| p.take_asks()).unwrap_or_default() {
            match ask.kind {
                Kind::Textures => self.vision_use_textures(ask),
                Kind::Shaders => self.vision_use_shaders(&ask),
            }
        }
        if vision_hub::is_open() {
            let mut used = self.settings.resource_packs.clone();
            used.push(self.settings.horizon.shader_pack.clone());
            _ = with(|p| p.used = used);
        }
    }

    fn vision_use_textures(&mut self, ask: Ask) {
        let mut ids = self.settings.resource_packs.clone();
        ids.retain(|id| *id != ask.key);
        if ask.on {
            let infos = self.resource_pack_infos();
            let Some(info) = infos.iter().find(|i| i.id == ask.key) else {
                log::warn!("Vision: the pack {} is not there", ask.key);
                return;
            };
            // The game drops one of another version at the next start unless it is listed here.
            let mut odd = self.settings.file.list("incompatibleResourcePacks");
            if info.compat != Compat::Compatible && !odd.contains(&ask.key) {
                odd.push(ask.key.clone());
                let list = "incompatibleResourcePacks";
                self.settings.file.set(list, V::List(odd));
            }
            ids.push(ask.key);
        }
        self.settings.set_resource_packs(ids);
        self.settings.save(&Self::options_path());
        self.reload_packs();
    }

    fn vision_use_shaders(&mut self, ask: &Ask) {
        let dir = Self::shader_packs_dir();
        let pick = if ask.on {
            shader_pack_list::resolve(&dir, &ask.key).0
        } else {
            String::new()
        };
        self.settings.set_shader_pick(pick);
        self.settings.shader_packs = shader_pack_list::scan(&dir);
        self.settings.save(&Self::options_path());
    }
}
