//! Vision's hitboxes (`vision_mods::hitboxes`): which entities there are, and what is in the way.
use super::Game;
use horizon_client::{gfx::vision_shapes::Shapes, projectiles::ProjectileKind};
use mod_api::CrosshairTarget;
use vision_client::mods::{
    hitboxes::{self, Cam, Now, Pen, Sort, Subject, View},
    team_colors::{self, Teams},
};

/// The kind of hitbox a projectile has.
pub(super) fn sort_of(kind: &ProjectileKind) -> Sort {
    use ProjectileKind as K;
    match kind {
        K::Arrow { .. } | K::Trident { .. } => Sort::Arrow,
        K::Snowball | K::Egg => Sort::SnowballEgg,
        K::EnderPearl => Sort::EnderPearl,
        K::SmallFireball | K::LargeFireball { .. } => Sort::Fireball,
        K::WitherSkull { .. } => Sort::WitherSkull,
        K::WindCharge | K::BreezeWindCharge => Sort::WindCharge,
        _ => Sort::Projectile,
    }
}

/// How far a view ray reaches, in blocks.
const RAY: f64 = 2.0;

impl Game<'_> {
    /// The colour the Team Colors mod has for the team of the entity `id`.
    pub(super) fn vision_team_rgb(&self, teams: &Teams, id: u32) -> Option<u32> {
        let me = self.remote.as_ref().map(|r| r.entity_id as u32);
        let model = self.player_model.as_ref().map(|m| m.id);
        let team = if Some(id) == me || Some(id) == model {
            self.player_team()
        } else {
            self.mob_team(id)
        };
        teams.rgb(team?.color.as_deref()?)
    }

    /// The camera the shapes of Vision's mods are drawn for.
    pub(in crate::game) fn vision_cam(
        at: [f64; 3],
        view: glam::Mat4,
        fov: f32,
        size: [u32; 2],
    ) -> Cam {
        let axis = |row: usize, sign: f64| {
            let row = view.row(row);
            [row.x, row.y, row.z].map(|c| f64::from(c) * sign)
        };
        Cam::new(at, axis(2, -1.0), axis(0, 1.0), f64::from(fov), size)
    }

    /// Adds the frame's hitboxes to `shapes`.
    pub(in crate::game) fn vision_hitboxes(&self, shapes: &mut Shapes, alpha: f32, cam: Cam) {
        let id = |stack: Option<&horizon_client::items::ItemStack>| stack.map(|s| s.item.clone());
        let (main, off) = (id(self.held()), id(self.offhand.as_ref()));
        let now = Now {
            hud_hidden: self.ui.hide_gui,
            main_hand: main.as_deref(),
            off_hand: off.as_deref(),
        };
        if self.reduced_debug_info() || self.player.is_none() {
            return;
        }
        let Some(frame) = hitboxes::frame(now) else {
            return;
        };
        let aimed = match self.crosshair_target() {
            Some(CrosshairTarget::Entity { entity, .. }) => Some(entity.id()),
            _ => None,
        };
        let blocks = |p: [i32; 3], out: &mut Vec<[f64; 6]>| {
            for b in self.block_collision_shape(p).boxes() {
                let (min, max) = (b.min_position(), b.max_position());
                let [x, y, z] = p.map(f64::from);
                out.push([
                    x + min.x,
                    y + min.y,
                    z + min.z,
                    x + max.x,
                    y + max.y,
                    z + max.z,
                ]);
            }
        };
        let teams = team_colors::teams(team_colors::On::Boxes);
        let mut pen = Pen {
            cam,
            thin: frame.thin(),
            shapes,
            blocks: &blocks,
        };
        self.for_each_debug_hitbox(alpha, |id, _, part_of, shape| {
            if part_of.is_some() {
                return;
            }
            let subject = Subject {
                sort: shape.sort,
                aimed: aimed == Some(id),
                hurt: shape.hurt,
                grounded: shape.grounded,
                team: teams.as_ref().and_then(|t| self.vision_team_rgb(t, id)),
            };
            let Some(look) = frame.look(&subject) else {
                return;
            };
            let near = |p: [f64; 3]| std::array::from_fn::<f64, 3, _>(|i| p[i] - cam.at[i]);
            let [min, max] = shape.bounds.map(near);
            let eye = min[1] + f64::from(shape.eye);
            let feet = near(shape.position);
            let way = horizon_client::gizmos::view_vector(shape.view.0, shape.view.1);
            let view = View {
                min,
                max,
                eye,
                ray: [
                    [feet[0], eye, feet[2]],
                    [
                        feet[0] + way[0] * RAY,
                        eye + way[1] * RAY,
                        feet[2] + way[2] * RAY,
                    ],
                ],
            };
            pen.draw(&view, look, &subject);
        });
    }
}
