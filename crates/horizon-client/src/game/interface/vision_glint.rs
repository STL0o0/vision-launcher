//! Vision's enchantment glint (`vision_mods::glint`): which strokes an item has, and shiny
//! potions.
use super::Game;
use horizon_assets::item_model::{DisplayContext, FoilType};
use horizon_client::{brewing, cit::Hand as CitHand, hud::HudBatch, item_render, items::ItemStack};
use horizon_hooks::look;

/// The colour of a potion's effects as a glint's (RGBA bytes).
fn potion_ink(effects: &[(&'static str, i32, i32)]) -> u32 {
    let rgb = horizon_client_core::potions::effects_color(
        effects.iter().map(|&(id, _, amplifier)| (id, amplifier)),
    );
    let [_, r, g, b] = rgb.to_be_bytes();
    u32::from_le_bytes([r, g, b, 0xFF])
}

impl Game<'_> {
    /// Which of `look::Glints::world`'s strokes an item drawn as `display` has.
    pub(super) fn vision_strokes(&self, display: DisplayContext) -> Option<u8> {
        use DisplayContext as D;
        let kind = match display {
            D::ThirdPersonLeftHand
            | D::ThirdPersonRightHand
            | D::FirstPersonLeftHand
            | D::FirstPersonRightHand => 0,
            D::Ground => 1,
            D::Fixed => 2,
            _ => return None,
        };
        // A shader pack's programs know vanilla's glint only.
        (look::engine::get().glints.is_some() && !self.shader_pack_active()).then_some(kind)
    }
    /// The glint `batch`'s items are drawn with.
    pub(super) fn vision_glint_batch(&self, batch: &mut HudBatch) {
        let glints = look::engine::get().glints;
        batch.strokes = glints.map(|g| g.inventory);
        if let Some(glints) = glints {
            batch.glint_colour = glints.armour;
        }
    }
    /// Draws a potion with an effect as the shiny potions' settings have it. `false` for any
    /// other item, which is drawn as always.
    pub(super) fn vision_shiny_potion(
        &self,
        batch: &mut HudBatch,
        stack: &ItemStack,
        x: f32,
        y: f32,
    ) -> bool {
        if !matches!(
            &*stack.item,
            "minecraft:potion" | "minecraft:splash_potion" | "minecraft:lingering_potion"
        ) {
            return false;
        }
        let (Some(shiny), Some(glints)) = (
            vision_client::mods::glint::shiny(),
            look::engine::get().glints,
        ) else {
            return false;
        };
        let effects = brewing::contents_effects(stack);
        if effects.is_empty() {
            return false;
        }
        let mut strokes = glints.potion;
        if shiny.by_potion {
            strokes.colours = [potion_ink(&effects); 2];
        }
        let before = batch.strokes.replace(strokes);
        if shiny.behind {
            let rect = if shiny.full_slot {
                [x - 1.0, y - 1.0, 18.0, 18.0]
            } else {
                [x, y, 16.0, 16.0]
            };
            batch.glint_slot(&self.gui.atlas, rect, shiny.opaque);
        }
        let owner = self.player_owner(Some(stack));
        let mut state = self.resolve_item_uncached_into(
            stack,
            DisplayContext::Gui,
            Some(&owner),
            0,
            CitHand::Main,
            Vec::new(),
        );
        if shiny.over {
            for layer in &mut state.layers {
                layer.foil = FoilType::Standard;
            }
        }
        item_render::gui::draw(
            &state,
            &self.pack.item_renderer,
            &self.gui.atlas.sprites,
            &self.item_host(),
            batch,
            x,
            y,
            self.glint_frame.millis / 1000.0,
            self.glint_frame.speed,
            self.glint_frame.alpha,
        );
        batch.strokes = before;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::potion_ink;

    #[test]
    fn a_potions_glint_has_the_colour_of_its_effects() {
        let ink = potion_ink(&[("minecraft:speed", 200, 0)]);
        let rgb = horizon_client_core::potions::effects_color([("minecraft:speed", 0)].into_iter());
        let [r, g, b, a] = ink.to_le_bytes();
        assert_eq!([0, r, g, b], rgb.to_be_bytes());
        assert_eq!(a, 0xFF);
    }
}
