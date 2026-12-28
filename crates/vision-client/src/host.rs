//! What the menu asks of the game while it draws.
use horizon_client_render::{
    clipboard::{Clipboard, SystemClipboard},
    hud::{HudAtlas, HudBatch, Rect, rgba},
    keybinds::{self, KeyBinds},
    lang,
    settings::Settings,
    text::Text,
};
use std::path::{Path, PathBuf};
use vision_config::Keybind;
use vision_hub::{GameKey, Host, menus::Figure};

/// Draws the player on a menu. False when there is nobody yet.
pub type Player<'a> = &'a mut dyn FnMut(&mut HudBatch, Figure) -> bool;

/// The key of a control nothing is bound to.
const NONE: &str = "key.keyboard.unknown";

pub(crate) struct InGame<'a> {
    pub clipboard: &'a mut SystemClipboard,
    pub settings: &'a mut Settings,
    pub atlas: &'a HudAtlas,
    pub player: &'a str,
    pub version: &'a str,
    pub skin: Option<&'a str>,
    pub exports: &'a Path,
    pub figure: Option<Player<'a>>,
    /// A control was bound.
    pub changed: bool,
}

impl Host for InGame<'_> {
    fn clipboard(&mut self) -> &mut dyn Clipboard {
        self.clipboard
    }

    fn key_name(&self, key: &str) -> String {
        keybinds::display_name(key).plain()
    }

    fn game_keys(&self) -> Vec<GameKey> {
        let keys = &self.settings.keys;
        keybinds::all_mappings()
            // The debug keys only act with F3 held, so they clash with nothing.
            .filter(|(_, _, group)| *group != "debug")
            .map(|(id, _, group)| GameKey {
                id: (*id).into(),
                title: lang::get(id),
                group: Text::translate(&format!("key.category.minecraft.{group}"), &[]).plain(),
                bind: match keys.get(id) {
                    NONE => Keybind::none(),
                    key => Keybind::key(key),
                },
                is_default: keys.is_default(id),
            })
            .collect()
    }

    fn set_game_key(&mut self, id: &str, bind: Option<Keybind>) {
        // The game's controls are one key each: the last one pressed.
        let key = match &bind {
            Some(bind) => bind.keys.last().map_or(NONE, String::as_str),
            None => KeyBinds::default_of(id),
        };
        self.settings.keys.set(id, key);
        self.settings.keys.sync_action_bindings();
        self.changed = true;
    }

    fn player(&self) -> String {
        self.player.into()
    }

    fn version(&self) -> String {
        self.version.into()
    }

    fn export_folder(&self) -> PathBuf {
        self.exports.into()
    }

    fn draw_player(&mut self, batch: &mut HudBatch, figure: Figure) -> bool {
        self.figure.as_mut().is_some_and(|draw| draw(batch, figure))
    }

    fn draw_face(&self, batch: &mut HudBatch, [x, y, w, h]: [f32; 4], alpha: f32) -> bool {
        let Some(skin) = self.skin.and_then(|name| self.atlas.sprites.get(name)) else {
            return false;
        };
        let ink = rgba(255, 255, 255, (alpha * 255.0) as u8);
        // The head's front, then the hat over it, in a skin 64 texels wide.
        for u in [8.0, 40.0] {
            let at = |u: f32, v: f32| {
                (
                    skin.u0 + (skin.u1 - skin.u0) * u / 64.0,
                    skin.v0 + (skin.v1 - skin.v0) * v / 64.0,
                )
            };
            let ((u0, v0), (u1, v1)) = (at(u, 8.0), at(u + 8.0, 16.0));
            let face = Rect {
                u0,
                v0,
                u1,
                v1,
                ..*skin
            };
            batch.rect_uv(x, y, w, h, face, ink);
        }
        true
    }
}
