//! What Vision's 3D Skins (`vision_mods::skin_layers`) builds of the skins the game has: a model
//! for each player's body, for the arm in first person and for player heads.
use super::Game;
use horizon_client::{
    block_entity_render::ModelPart,
    mobs::{
        Mob, Part, Polygon,
        skin_layers::{stand_out, stand_out_head},
    },
    vision::heads::{self, Place},
};
use std::sync::Arc;
use vision_client::mods::{
    capes::{self, Cape},
    skin_layers::{SKIN_LAYERS, SkinLayers, Wearer, size},
};

impl Game<'_> {
    /// Follows the settings, and makes what heads drawn since the last frame need.
    pub(in crate::game) fn vision_skins_frame(&mut self) {
        let version = SKIN_LAYERS.version();
        let set = SKIN_LAYERS.get();
        if self.skin_layers_seen.replace(version) != Some(version) {
            let on = set.enabled && set.skulls;
            let places = [(on, Place::World), (on && set.skull_items, Place::Item)];
            let places: Vec<_> = places
                .into_iter()
                .filter_map(|(on, p)| on.then_some(p))
                .collect();
            heads::reset(&places);
            *self.skin_3d.borrow_mut() = Default::default();
            self.res.block_entity_render().redraw_heads();
        }
        let Some(plain) = self.pack.item_renderer.player_head() else {
            return;
        };
        if heads::make(|skin| skull(plain, &self.vision_skin(skin)?, &set)) {
            self.res.block_entity_render().redraw_heads();
        }
    }

    /// A skin's pixels, once they are there.
    fn vision_skin(&self, skin: &str) -> Option<Vec<u8>> {
        self.skin_downloads.borrow().any_image(skin)
    }

    /// `base`, the model of a player or of its arm, with the layers of `skin` standing off it.
    fn vision_layers(
        &self,
        key: String,
        slim: bool,
        base: &Part,
        skin: &str,
        wearer: Wearer,
    ) -> Option<Arc<Part>> {
        let key = (key, slim);
        if let Some(model) = self.skin_3d.borrow_mut().get(&key) {
            return Some(model);
        }
        let image = self.vision_skin(skin)?;
        let set = SKIN_LAYERS.get();
        let model = stand_out(base, &image, &|part| size(&set, part, wearer));
        // One without any is as it was.
        let model = Arc::new(model.unwrap_or_else(|| base.clone()));
        self.skin_3d.borrow_mut().insert(key, model.clone());
        Some(model)
    }

    /// A player's body with 3D layers. `None` while the mod is off or the skin is not there yet.
    pub(in crate::game) fn vision_body(
        &self,
        base: &Part,
        skin: &str,
        slim: bool,
    ) -> Option<Arc<Part>> {
        self.vision_layers(skin.to_owned(), slim, base, skin, Wearer::Player)
    }

    /// The player's own arm in first person, likewise.
    pub(in crate::game) fn vision_arm(
        &self,
        arm: &Part,
        skin: &str,
        slim: bool,
    ) -> Option<Arc<Part>> {
        if !SKIN_LAYERS.get().enabled {
            return None;
        }
        self.vision_layers(
            format!("{skin}#{}", arm.name),
            slim,
            arm,
            skin,
            Wearer::Hand,
        )
    }

    /// Whether a player here is near enough for 3D layers.
    pub(in crate::game) fn vision_sees_layers(&self, at: [f64; 3]) -> bool {
        let set = SKIN_LAYERS.get();
        if !set.enabled {
            return true;
        }
        let most = f64::from(set.distance);
        self.eye_position().is_none_or(|eye| {
            let square = |k: usize| (at[k] - eye[k]).powi(2);
            square(0) + square(1) + square(2) <= most * most
        })
    }
}

/// The model of a player head with its hat in 3D.
fn skull(plain: &ModelPart, skin: &[u8], set: &SkinLayers) -> Option<ModelPart> {
    fn walk(part: &mut ModelPart, skin: &[u8], size: f32) {
        for (name, child) in &mut part.children {
            if name == "hat" {
                child.polygons = stand_out_head(&child.polygons, skin, size);
            }
            walk(child, skin, size);
        }
    }
    let mut out = plain.clone();
    let [Some(size), ..] = size(set, "hat", Wearer::Skull)? else {
        return None;
    };
    walk(&mut out, skin, size);
    Some(out)
}

/// Wavy Capes (`vision_mods::capes`).
impl Game<'_> {
    /// Swings every cape for a tick, after its wearer moved.
    pub(in crate::game) fn vision_capes_tick(&mut self) {
        if !capes::active() {
            self.waving_capes.clear();
            return;
        }
        let own = self.player_model.as_ref().map(|m| (None, m));
        let players = self.mobs.iter().map(|m| (Some(m.id), m));
        let mut waving = std::collections::HashMap::new();
        for (id, m) in own.into_iter().chain(players).filter(|(_, m)| m.cape.is_some()) {
            let (at, before) = (m.position, m.previous);
            let cloak = m.extra.avatar.cloak;
            let wearer = capes::Wearer {
                drift: [cloak[0] - at.x, cloak[1] - at.y, cloak[2] - at.z],
                moved: [at.x - before.x, at.y - before.y, at.z - before.z],
                body_yaw: m.body_yaw,
                yaw: m.head_yaw,
                sneaking: m.extra.crouching,
                underwater: m.fluids.in_water,
            };
            let mut cape = self.waving_capes.remove(&id);
            Cape::tick(&mut cape, &wearer);
            waving.extend(cape.map(|cape| (id, cape)));
        }
        self.waving_capes = waving;
    }

    /// The cape of `m` between two ticks; `swing` is how Minecraft's would hang.
    pub(super) fn waved_cape(&self, m: &Mob, partial: f32, swing: [f32; 3]) -> Vec<Polygon> {
        let own = self.player_model.as_ref().is_some_and(|own| own.id == m.id);
        let cape = self.waving_capes.get(&(!own).then_some(m.id));
        let hang = capes::Hang {
            swing,
            underwater: m.fluids.in_water,
        };
        let polygon = |quad: capes::Quad| Polygon {
            normal: quad.normal,
            vertices: quad.corners,
            cull_back: false,
        };
        let quads = capes::shape(cape.map(|cape| &**cape), partial, &hang);
        quads.into_iter().map(polygon).collect()
    }
}
