//! What the lobby (`crates/vision-hub`) asks of the title it stands in for.
use super::*;

/// The main menu's buttons, as [`Title::press_main`] knows them.
pub const WORLDS: u8 = 1;
pub const QUIT: u8 = 2;
pub const OPTIONS: u8 = 3;
pub const SERVERS: u8 = 4;
pub const FRIENDS: u8 = 5;
pub const LANGUAGE: u8 = 6;
pub const ACCESSIBILITY: u8 = 7;
pub const REALMS: u8 = 8;

impl Title {
    /// Does what the main menu's button `id` does.
    pub fn press_main(&mut self, id: u8) -> Action {
        if !matches!(self.mode, Mode::Main) {
            return Action::None;
        }
        self.click_action(0.0, 0.0, (0.0, 0.0), Some(id))
    }

    /// Plays the world in `folder` as Play in the list of worlds does: with its warnings, which
    /// lead back to the main menu.
    pub fn play_folder(&mut self, folder: &str) -> Action {
        let Some(world) = world_request_entry(&self.saves, folder) else {
            return Action::None;
        };
        self.request_folder = Some(world.folder.clone());
        self.recover_return = Some(Mode::Main);
        let action = self.play_from(world, Mode::Main);
        if matches!(action, Action::Play { .. }) {
            self.request_folder = None;
        }
        action
    }

    /// Joins a saved server, once the player knows what playing online means.
    pub fn join_saved(&mut self, address: &str, name: &str) -> Action {
        if !self.allows_multiplayer {
            return Action::None;
        }
        if !self.skip_multiplayer_warning {
            self.open_server_list();
            return Action::None;
        }
        Action::Connect {
            address: address.to_owned(),
            lan: false,
            realm: false,
            server_name: Some(name.to_owned()),
        }
    }
}
