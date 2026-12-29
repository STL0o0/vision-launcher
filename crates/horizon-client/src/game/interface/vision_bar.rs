//! The hotbar as Black Bar has it, the labels on its slots, and the snow behind the menus over it
//! (`vision_mods::{black_bar, snow}`).
use super::{Game, Screen, vision_hub::with, vision_parts};
use horizon_client::{
    hud::HudBatch,
    hud_layout::{self, GuiDraw},
    keybinds,
};
use vision_client::mods::{
    black_bar::{self, Moment, Side},
    snow::{self, Cursor},
};

/// The menus with slots in them, by the names of their backgrounds.
pub(super) const CONTAINERS: [&str; 5] = ["inventory", "creative", "station", "merchant", "beacon"];

impl Game<'_> {
    pub(super) fn vision_bar(batch: &HudBatch, selected: i32) -> Moment {
        Moment {
            screen: [batch.width as i32, batch.height as i32],
            pixel: 1.0 / batch.scale.max(1.0),
            selected,
            offhand: None,
            chat: false,
            moved: vision_parts::Hotbar::moved(batch),
        }
    }

    /// Changes the hotbar's `draws`: how far down its items are.
    pub(super) fn vision_hotbar(&self, batch: &HudBatch, draws: &mut Vec<GuiDraw>) -> f32 {
        let side = match self.settings.main_hand_left {
            true => Side::Right,
            false => Side::Left,
        };
        let moment = Moment {
            offhand: self.offhand.is_some().then_some(side),
            chat: self.screen == Screen::Chat,
            ..Self::vision_bar(batch, self.selected as i32)
        };
        black_bar::hotbar(&moment, draws)
    }

    /// The labels of the slots, when they go `behind` the items or when they don't.
    pub(super) fn vision_slot_labels(&self, batch: &mut HudBatch, down: f32, behind: bool) {
        if black_bar::labels() != Some(behind) {
            return;
        }
        let key = |slot: usize| {
            let bound = self.settings.keys.get(&format!("key.hotbar.{}", slot + 1));
            match bound {
                "key.keyboard.unknown" => String::new(),
                bound => keybinds::display_name(bound).plain(),
            }
        };
        let atlas = &self.gui.atlas;
        let screen = [batch.width as i32, batch.height as i32];
        let draws = black_bar::label(screen, down, key, |t| hud_layout::width(&atlas.font, t));
        hud_layout::paint(batch, atlas, &draws);
    }

    /// Moves the snow behind the menu `screen` on: whether it goes over the dimming.
    pub(super) fn vision_snow(&self, screen: &str, batch: &HudBatch) -> Option<bool> {
        if !CONTAINERS.contains(&screen) {
            return None;
        }
        let (x, y) = self.cursor.pixel();
        let [left, right] = ["key.mouse.left", "key.mouse.right"].map(|b| with(|v| v.holds(b)));
        let cursor = Cursor {
            at: [x, y],
            left,
            right,
        };
        snow::behind(screen, [batch.width, batch.height], cursor)
    }
}
