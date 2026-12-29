//! Vision's look for the block aimed at (`vision_mods::block_overlay`): where the block is, and
//! what of it to cover.
use super::{Game, Hit};
use horizon_client::{blocks::RenderShape, gfx::vision_shapes::Shapes};
use horizon_core::position::BlockPos;
use vision_client::mods::{
    block_overlay::{Marked, Own},
    hitboxes::Cam,
};

impl Game<'_> {
    /// Whether the block of `hit` is marked at all.
    pub(in crate::game) fn vision_marks_block(&self, own: &Own, hit: &Hit) -> bool {
        let [x, _, z] = hit.pos;
        let facts = self.res.facts().get(self.crosshair_state(hit.pos));
        (own.persistent() || self.block_outline_allowed(hit))
            && self.border.contains(f64::from(x), f64::from(z))
            && (own.plants() || !facts.has_class("VegetationBlock"))
            && (own.barriers() || !facts.has_class("BarrierBlock"))
    }

    /// Marks the block of `hit`, whose outline has these `edges` in the world.
    pub(in crate::game) fn vision_mark_block(
        &self,
        own: &Own,
        hit: &Hit,
        edges: &[[f64; 6]],
        cam: &Cam,
        shapes: &mut Shapes,
    ) {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for edge in edges {
            for (i, at) in edge.iter().enumerate() {
                let i = i % 3;
                min[i] = min[i].min(at - cam.at[i]);
                max[i] = max[i].max(at - cam.at[i]);
            }
        }
        if edges.is_empty() {
            return;
        }
        let faces = if own.shaped() {
            self.block_faces(hit.pos, cam.at)
        } else {
            Vec::new()
        };
        let marked = Marked {
            min,
            max,
            side: hit.face,
            faces: &faces,
        };
        own.draw(cam, &marked, shapes);
    }

    /// The faces of the model of the block at `pos`, from `at`.
    fn block_faces(&self, pos: [i32; 3], at: [f64; 3]) -> Vec<[[f64; 3]; 4]> {
        let state = self.crosshair_state(pos);
        if self.res.facts().get(state).render_shape != RenderShape::Model {
            return Vec::new();
        }
        let catalog = &self.pack.render.model_catalog;
        let Ok(models) = catalog.collect(state, BlockPos::new(pos[0], pos[1], pos[2])) else {
            return Vec::new();
        };
        let offsets = &self.pack.context.tables;
        let offset = offsets.offset(state, pos[0], pos[2]).unwrap_or([0.0; 3]);
        let origin: [f64; 3] = std::array::from_fn(|i| f64::from(pos[i]) + offset[i] - at[i]);
        let faces = models.iter().flat_map(|(_, model)| &model.faces);
        faces
            .map(|face| {
                face.quad
                    .positions
                    .map(|p| std::array::from_fn(|i| origin[i] + f64::from(p[i])))
            })
            .collect()
    }
}
