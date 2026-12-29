//! Old Animations (`vision_mods::old`) in the game: the poses of the held items, and how the hand
//! swings and is raised.
use super::{Game, Screen};
use glam::{Mat4, Vec3};
use horizon_client::{
    hud::HudBatch,
    inventory_effects::OldEffects,
    first_person::{Hand, ItemPose, SwingAnimation, SwingDescription, is_modern_flat_display, item_pose},
    item_render::{ItemRenderState, LayerGeometry},
    items::ItemStack,
    particles::{ParticleOptions, ParticleType},
};
use horizon_assets::{
    item_bake::BakedItemModel,
    item_model::{DisplayContext, FoilType, OwnerState},
    model::Direction,
};
use horizon_core::geometry::trig::Mth;
use mod_api::CrosshairTarget;
use std::{
    cell::{Cell, RefCell},
    f32::consts::PI,
    sync::Arc,
};
use horizon_client::{command::args::GameMode, fog::OldFog};
use horizon_hooks::look::old::Blocks;
use vision_client::mods::old::{
    self, BlockHittingParticles, BlockMiningProgress, DropSwing, EquipAnimationVersion,
    FishingRodVersion, InventoryEffects, OldAnimations, SwapSwingAnimation, ThirdPersonCrosshair,
    UseEquipAnimation, items, on,
};

/// Built as Minecraft builds its poses: each step within the ones before.
#[derive(Clone, Copy)]
struct Pose(Mat4);

impl Pose {
    fn new() -> Self {
        Self(Mat4::IDENTITY)
    }
    fn t(self, x: f32, y: f32, z: f32) -> Self {
        Self(self.0 * Mat4::from_translation(Vec3::new(x, y, z)))
    }
    fn at(self, [x, y, z]: [f32; 3]) -> Self {
        self.t(x, y, z)
    }
    fn x(self, degrees: f32) -> Self {
        Self(self.0 * Mat4::from_rotation_x(degrees.to_radians()))
    }
    fn y(self, degrees: f32) -> Self {
        Self(self.0 * Mat4::from_rotation_y(degrees.to_radians()))
    }
    fn z(self, degrees: f32) -> Self {
        Self(self.0 * Mat4::from_rotation_z(degrees.to_radians()))
    }
    fn s(self, by: f32) -> Self {
        self.s3([by; 3])
    }
    fn s3(self, by: [f32; 3]) -> Self {
        Self(self.0 * Mat4::from_scale(Vec3::from_array(by)))
    }
    fn then(self, m: Mat4) -> Self {
        Self(self.0 * m)
    }
    /// `turns` for the right hand, mirrored for the left one.
    fn turned(self, d: f32, [x, y, z]: [f32; 3]) -> Self {
        self.x(x).y(d * y).z(d * z)
    }
    fn when(self, does: bool, then: impl FnOnce(Self) -> Self) -> Self {
        if does { then(self) } else { self }
    }
}

/// What a hand holds, as the poses ask.
pub(super) struct Holds<'a> {
    set: &'a OldAnimations,
    /// Without its `minecraft:`.
    item: &'a str,
    /// 1 in the right hand, -1 in the left.
    d: f32,
    /// A block's own model.
    block: bool,
    /// The options say 1.7 for its place.
    old: bool,
}

impl<'a> Holds<'a> {
    pub(super) fn first(
        set: &'a OldAnimations,
        item: &'a str,
        left: bool,
        block_item: bool,
        state: &ItemRenderState,
    ) -> Self {
        let block = block_item && state.uses_block_light();
        // A display of the resource pack's own; these have one in vanilla too.
        let vanillas = matches!(
            item,
            "mace" | "trident" | "spyglass" | "brush" | "goat_horn"
        ) || items::rod(item)
            || items::kept(item);
        let own = !vanillas
            && !state.uses_block_light()
            && !state.layers.iter().all(|l| is_modern_flat_display(&l.matrix, left));
        Self {
            set,
            item,
            d: if left { -1.0 } else { 1.0 },
            block,
            old: set.first_person_1_7(own),
        }
    }

    /// `applyItemArmTransform`, with Lunar's place of a few items before it.
    fn arm(&self, inverse_height: f32) -> Pose {
        let (d, pose) = (self.d, Pose::new());
        let pose = match self.item {
            _ if !self.set.lunar_item_positions => pose,
            i if items::sword(i) => pose.t(0.0, 0.0, -0.02).z(-d),
            i if i.ends_with("potion") => pose.t(d * -0.0225, -0.02, 0.0).z(d),
            i if items::rod(i) => pose.t(d * 0.08, -0.0275, -0.33).s3([0.95, 1.0, 1.0]),
            "bow" => pose.y(d * 0.9),
            i if items::carpet(i) => pose.t(0.0, -0.25, 0.0),
            _ => pose,
        };
        pose.t(d * 0.56, -0.52 - inverse_height * 0.6, -0.72)
    }

    /// `applyItemArmAttackTransform`.
    fn attack(&self, pose: Pose, attack: f32) -> Pose {
        let (set, d) = (self.set, self.d);
        if set.disable_swing_rotation {
            return pose;
        }
        let about = set.disable_swing_pivot && !set.scale_animations_with_item;
        let offset = set.item_offset();
        let root = (attack.sqrt() * PI).msin();
        pose.when(about, |p| p.at(offset))
            .y(d * (45.0 - (attack * attack * PI).msin() * 20.0))
            .z(d * root * -20.0)
            .x(root * -80.0)
            .y(d * -45.0)
            .when(about, |p| p.at(offset.map(|o| -o)))
    }

    fn eat(&self, inverse: f32, attack: f32, [remaining, duration, partial]: [f32; 3]) -> Pose {
        let (set, d) = (self.set, self.d);
        let scale = if set.scale_consume_with_item && !set.scale_animations_with_item {
            set.item_scale()
        } else {
            [1.0; 3]
        };
        let time = remaining - partial + 1.0;
        let fraction = time / duration;
        let bob = if fraction < 0.8 {
            ((time / 4.0 * PI).mcos() * 0.1).abs()
        } else {
            0.0
        };
        let exponent = 27.0 * f64::from(1.0 + set.consume_speed);
        let raised = 1.0 - horizon_core::jmath::pow(f64::from(fraction), exponent) as f32;
        let lunar = set.lunar_item_positions;
        let centre = if lunar { 0.66 } else { 0.6 }
            + if set.disable_consume_centering { 0.68 } else { 0.0 };
        let held = Pose::new()
            .t(
                d * set.consume_position_x,
                set.consume_position_y,
                set.consume_position_z,
            )
            .t(0.0, bob * (1.0 + set.consume_intensity) * scale[1], 0.0)
            .t(raised * centre * d * scale[0], raised * -0.5 * scale[1], 0.0)
            .turned(
                d,
                [
                    set.consume_rotation_x,
                    set.consume_rotation_y,
                    set.consume_rotation_z,
                ],
            )
            .y(d * raised * 90.0)
            .x(raised * if lunar { 5.0 } else { 10.0 })
            .z(d * raised * if lunar { 28.0 } else { 30.0 })
            .then(self.arm(inverse).0);
        let held = held.when(set.block_hits(), |p| self.attack(p, attack));
        held.s(1.0 + set.consume_scale)
    }

    /// A sword held up, by the arm.
    fn block(&self, inverse: f32, arm: Pose) -> Pose {
        let (set, d) = (self.set, self.d);
        let lunar = set.lunar_block_hit_position;
        arm.when(lunar, |p| p.t(0.0, (0.2 - inverse) * -0.6, 0.0))
            .y(d * 45.0)
            .s(0.4)
            .t(
                d * (-0.5 + set.blocking_position_x),
                0.2 + set.blocking_position_y,
                set.blocking_position_z,
            )
            .turned(
                d,
                [
                    set.blocking_rotation_x,
                    set.blocking_rotation_y,
                    set.blocking_rotation_z,
                ],
            )
            .y(d * 30.0)
            .x(-80.0)
            .y(d * 60.0)
            .when(lunar, |p| {
                p.t(d * -0.55, 0.2, 0.1).s(0.85).z(-d).x(1.0).y(d * 2.0)
            })
            .s(1.0 + set.blocking_scale)
            .s(1.0 / 0.4)
            .y(d * -45.0)
    }

    fn bow(&self, arm: Pose, ticks: f32) -> Pose {
        let (set, d) = (self.set, self.d);
        let power = ticks / 20.0;
        let power = ((power * power + power * 2.0) / 3.0).min(1.0);
        let shake = if power > 0.1 {
            ((ticks - 0.1) * 1.3).msin() * (power - 0.1) * 0.004
        } else {
            0.0
        };
        let lunar = set.lunar_item_positions;
        let old = self.old && !lunar;
        arm.when(lunar, |p| {
            p.y(d * 45.0).t(d * -0.08, 0.0, -0.07).z(-d).y(d * -45.0)
        })
        .t(d * -0.278_568_2, 0.183_443_87, 0.157_315_31)
        .x(-13.935)
        .y(d * 35.3)
        .z(d * -9.785)
        .t(0.0, shake, 0.0)
        .t(0.0, 0.0, power * 0.04)
        .when(old, |p| p.z(d * -335.0).y(d * -50.0))
        .s3([1.0, 1.0, 1.0 + power * 0.2])
        .when(old, |p| p.y(d * 50.0).z(d * 335.0))
        .y(d * -45.0)
    }

    fn swing(&self, inverse: f32, attack: f32) -> Pose {
        let (set, d) = (self.set, self.d);
        let root = attack.sqrt();
        let mut by = [
            1.0 + set.swing_position_x,
            1.0 - set.swing_position_y,
            1.0 + set.swing_position_z,
        ];
        if set.smart_swing_scaling && !set.scale_animations_with_item {
            let scale = set.item_scale();
            by = std::array::from_fn(|i| by[i] * scale[i]);
        }
        let pose = Pose::new().when(!set.disable_swing_translate, |p| {
            p.t(
                d * -0.4 * (root * PI).msin() * by[0],
                0.2 * (root * PI * 2.0).msin() * by[1],
                -0.2 * (attack * PI).msin() * by[2],
            )
        });
        self.attack(pose.then(self.arm(inverse).0), attack)
    }

    /// `applyItemPositions`: where the item lies in the hand. `sized`: the options' offset and
    /// size are part of it.
    fn place(&self, pose: Pose, sized: bool) -> Pose {
        let (set, d) = (self.set, self.d);
        let old_rod = set.fishing_rod_version == FishingRodVersion::V1_7 && items::rod(self.item);
        let skull = set.skull_position && items::skull(self.item);
        let offset = set.item_offset();
        let mut pose = pose.when(old_rod, |p| p.y(d * 180.0));
        let lunar = set.lunar_item_positions
            || set.lunar_block_hit_position && items::sword(self.item);
        if self.old && !lunar && !self.block && !items::kept(self.item) {
            const TILT: f32 = 0.436_332_3;
            pose = pose
                .s(0.6)
                .y(d * 275.0)
                .z(d * 25.0)
                .t(
                    d * (-0.2 * TILT.sin() + 0.4375),
                    -0.2 * TILT.cos() + 0.4375,
                    0.03125,
                )
                .s(1.0 / 0.68)
                .z(d * -25.0)
                .y(d * 90.0)
                .t(d * -1.13 / 16.0, -3.2 / 16.0, -1.13 / 16.0);
        }
        let customized = set.apply_customization_to_block_items;
        if skull {
            pose = pose
                .when(customized && sized, |p| p.at(offset))
                .y(45.0)
                .s(0.4)
                .y(-180.0)
                .when(!customized, |p| p.t(0.0, 0.25, 0.0))
                .s(1.125);
        }
        if self.block && !customized {
            return pose;
        }
        if sized {
            pose = match () {
                () if old_rod => pose.t(-offset[0], offset[1], offset[2]),
                () if skull => pose,
                () => pose.at(offset),
            }
            .s3(set.item_scale());
        }
        let [x, y, z] = set.item_rotation();
        pose.x(d * x).y(d * y).z(d * z)
    }

    /// Between the hand and the display the model asks for.
    fn shown(&self, pose: Pose, first_person: bool) -> Pose {
        let set = self.set;
        let pose = match set.fishing_rod_version {
            version @ (FishingRodVersion::V1_7 | FishingRodVersion::V1_8)
                if first_person && items::rod(self.item) =>
            {
                pose.t(0.070_625, 0.1, 0.020_625)
                    .when(version == FishingRodVersion::V1_7, |p| {
                        p.t(0.0, 0.1, 0.05).y(180.0).t(0.0, -0.1, -0.05)
                    })
            }
            _ => pose,
        };
        pose.when(set.thin_block_positions && items::thin(self.item), |p| {
            if first_person {
                p.t(0.0, -4.2 / 16.0, 0.0)
            } else {
                p.t(0.0, 0.0, -2.0 / 16.0)
            }
        })
    }

    /// `submitArmWithItem` up to the item.
    pub(super) fn hand(&self, inverse: f32, attack: f32, pose: ItemPose) -> Mat4 {
        let (set, left) = (self.set, self.d < 0.0);
        let swung = |arm: Pose| arm.when(set.block_hits(), |p| self.attack(p, attack));
        // What the game does once the arm is in its place.
        let games = |attack| {
            let arm = Mat4::from_translation(Vec3::new(-self.d * 0.56, 0.52 + inverse * 0.6, 0.72));
            arm * item_pose(left, inverse, attack, pose)
        };
        let held = match pose {
            ItemPose::Eat {
                remaining,
                duration,
                partial,
            } => self.eat(inverse, attack, [remaining, duration, partial]),
            ItemPose::Block if self.old || set.lunar_block_hit_position => {
                self.block(inverse, swung(self.arm(inverse)))
            }
            ItemPose::Block => swung(self.arm(inverse)).then(games(0.0)),
            ItemPose::Bow { ticks_used } => self.bow(swung(self.arm(inverse)), ticks_used),
            ItemPose::Swing => self.swing(inverse, attack),
            ItemPose::Crossbow {
                ticks_used: None,
                charged,
                ..
            } => self
                .swing(inverse, attack)
                .when(charged && attack < 0.001, |p| {
                    p.t(self.d * -0.641_864, 0.0, 0.0).y(self.d * 10.0)
                }),
            _ => self.arm(inverse).then(games(attack)),
        };
        let around = if set.scale_animations_with_item && set.moves_items() {
            let rest = |sized| self.place(self.arm(0.0), sized).0;
            rest(true) * rest(false).inverse()
        } else {
            Mat4::IDENTITY
        };
        let held = self.place(held, !set.scale_animations_with_item);
        around * self.shown(held, true).0
    }
}

/// What a mob or a player holds, seen from outside.
pub(super) struct Shown<'a> {
    pub item: &'a str,
    pub left: bool,
    /// A block's own model.
    pub block: bool,
    /// Held by a player (or a mannequin), who has cast this rod.
    pub avatar: bool,
    pub fishing: bool,
    /// The arm blocks with it.
    pub blocking: bool,
    /// The main arm's: whether it blocks, and holds a rod.
    pub main_blocks: bool,
    pub main_rod: bool,
}

/// 1.7's place of an item in the hand of a model, for the hand's own matrix to be multiplied by;
/// `None` for today's.
pub(super) fn third_person(set: &OldAnimations, held: &Shown) -> Option<Mat4> {
    let item = held.item;
    let d = if held.left { -1.0 } else { 1.0 };
    let old_rod = set.fishing_rod_version == FishingRodVersion::V1_7;
    let applies = if set.third_person_1_7(false) && (set.entity_item_positions || held.avatar) {
        !set.strict_item_positions_in_third_person
            || held.block
            || item == "bow"
            || items::tool(item)
    } else if old_rod {
        held.main_rod
    } else {
        set.third_person_block_animation == old::ThirdPersonBlockAnimation::V1_7
            && held.main_blocks
    };
    let thin = set.thin_block_positions && items::thin(item);
    if !applies || items::kept(item) || item == "spyglass" {
        return thin.then(|| Pose::new().t(0.0, 0.0, -2.0 / 16.0).0);
    }
    // `ItemInHandLayer`'s own two turns and its place undone.
    let games = Pose::new().x(-90.0).y(180.0).t(d / 16.0, 0.125, -0.625).0;
    let pose = Pose::new().t(-d / 16.0, 0.4375, 0.0625);
    let rod = items::rod(item) && !(old_rod && item == "fishing_rod" && held.avatar && held.fishing);
    let upright = |p: Pose| {
        p.s(0.625)
            .x(180.0)
            .x(100.0)
            .y(d * -145.0)
            .t(-0.011_765_625, 0.0, 0.002_125)
    };
    let pose = if held.block {
        pose.t(0.0, 0.1875, -0.3125)
            .x(20.0)
            .y(d * 45.0)
            .s3([-0.375, -0.375, 0.375])
    } else if item == "bow" {
        upright(pose.t(0.0, 0.125, 0.3125).y(d * -20.0).t(d * -0.0625, 0.0, 0.0))
    } else if items::tool(item) {
        let pose = pose
            .when(rod, |p| p.z(d * 180.0).t(0.0, -0.125, 0.0))
            .when(held.blocking, |p| {
                p.t(d * 0.05, 0.0, -0.1).y(d * -50.0).x(-10.0).z(d * -60.0)
            });
        upright(pose.t(d * -0.0625, 0.1875, 0.0))
    } else {
        pose.t(d * 0.25, 0.1875, -0.1875)
            .s(0.375)
            .z(d * 60.0)
            .x(-90.0)
            .z(d * 20.0)
    };
    let pose = pose.when(!held.block, |p| {
        p.t(0.0, -0.3, 0.0)
            .s(1.5)
            .y(d * 50.0)
            .z(d * 335.0)
            .t(d * -0.9375, -0.0625, 0.0)
            .y(d * 180.0)
            .t(d * -0.5, 0.5, 0.03125)
    });
    // Today's display of the item undone.
    let pose = if held.block {
        pose.s(1.0 / 0.375)
            .y(d * -45.0)
            .x(-75.0)
            .t(0.0, -2.5 / 16.0, 0.0)
    } else if item == "bow" {
        pose.s(1.0 / 0.9)
            .z(d * 40.0)
            .y(d * -260.0)
            .x(80.0)
            .t(d / 16.0, 2.0 / 16.0, -2.5 / 16.0)
    } else if items::tool(item) {
        pose.s(1.0 / 0.85)
            .z(d * -55.0)
            .y(d * 90.0)
            .when(rod, |p| p.y(d * -180.0))
            .t(0.0, -4.0 / 16.0, -0.5 / 16.0)
            .when(rod, |p| p.t(0.0, 0.0, -2.0 / 16.0))
    } else {
        pose.s(1.0 / 0.55).t(0.0, -3.0 / 16.0, -1.0 / 16.0)
    };
    let pose = pose.when(thin, |p| p.t(0.0, 0.0, -2.0 / 16.0));
    Some(games.inverse() * pose.0)
}

/// The empty hand's share of the held item's options.
pub(super) fn arm_moved(set: &OldAnimations, left: bool) -> Mat4 {
    if !set.scale_hand_with_item {
        return Mat4::IDENTITY;
    }
    let d = if left { -1.0 } else { 1.0 };
    Pose::new()
        .t(d * 0.56, -0.52, -0.72)
        .at(set.item_offset())
        .y(d * 45.0)
        .s3(set.item_scale())
        .y(d * -45.0)
        .t(d * -0.56, 0.52, 0.72)
        .0
}

/// Which of its two ways of swinging an item swings by.
#[derive(Clone, Copy, PartialEq)]
enum Swings {
    Attack,
    Interact,
    Neither,
}

/// Everything of `vertices` with no overlay of its own takes `overlay`.
pub(in crate::game) fn tint(
    vertices: &mut [horizon_client_render::render_geometry::Vertex],
    overlay: u32,
) {
    for vertex in vertices.iter_mut().filter(|v| v.layer & 0xffff == 0) {
        vertex.layer |= overlay;
    }
}

/// Whether the options change how `stack` looks as `display`, so that what is kept of its model
/// does not do.
pub(in crate::game) fn restyles(stack: &ItemStack, display: DisplayContext) -> bool {
    let Some(set) = old::on() else {
        return false;
    };
    let item = items::name(&stack.item);
    (match display {
        DisplayContext::Ground => set.dropped_items_2d == old::DroppedItems::Flat,
        DisplayContext::Fixed => set.item_framed_2d,
        DisplayContext::Gui => {
            set.skull_position && items::skull(item)
                || set.using_texture_in_gui == old::UsingTextureInGUI::V1_8
                    && (items::ranged(item) || item == "fishing_rod")
        }
        _ => false,
    }) || items::potion(item)
        && (set.colored_potion_bottles || old_potion_glint(&set))
}

fn old_potion_glint(set: &OldAnimations) -> bool {
    matches!(
        set.potion_glint,
        old::PotionGlint::V1_7 | old::PotionGlint::V1_8
    )
}

/// `model` without its edges and its back. Kept, for the renderer knows models by where they are.
fn flat(model: &Arc<BakedItemModel>) -> Arc<BakedItemModel> {
    type Flat = std::collections::HashMap<usize, (Arc<BakedItemModel>, Arc<BakedItemModel>)>;
    thread_local! {
        static FLAT: RefCell<Flat> = RefCell::default();
    }
    FLAT.with_borrow_mut(|known| {
        if known.len() > 1024 {
            known.clear();
        }
        let (_, flat) = known.entry(Arc::as_ptr(model) as usize).or_insert_with(|| {
            let mut flat = (**model).clone();
            flat.quads.retain(|quad| quad.facing == Direction::South);
            (Arc::clone(model), Arc::new(flat))
        });
        Arc::clone(flat)
    })
}

/// The options' looks for `stack`, drawn as `display`.
pub(in crate::game) fn restyle(
    state: &mut ItemRenderState,
    stack: &ItemStack,
    display: DisplayContext,
) {
    let Some(set) = old::on().filter(|_| restyles(stack, display)) else {
        return;
    };
    let item = items::name(&stack.item);
    if items::potion(item) {
        let shines = old_potion_glint(&set)
            && !horizon_client::brewing::contents_effects(stack).is_empty();
        for layer in &mut state.layers {
            if shines && layer.foil == FoilType::None {
                layer.foil = FoilType::Standard;
            }
            if set.colored_potion_bottles && layer.tints.len() == 1 {
                layer.tints.push(layer.tints[0]);
            }
        }
    }
    let glints = match display {
        DisplayContext::Ground if set.dropped_items_2d == old::DroppedItems::Flat => {
            set.glint_on_item_drops_2d
        }
        DisplayContext::Fixed if set.item_framed_2d => set.glint_on_item_framed_2d,
        DisplayContext::Gui if set.skull_position && items::skull(item) => {
            let at = if item == "dragon_head" {
                Vec3::new(-0.125, 0.125, 0.0)
            } else {
                Vec3::new(0.0, 0.1875, 0.0)
            };
            let smaller = Mat4::from_translation(at)
                * Mat4::from_scale(Vec3::splat(0.9))
                * Mat4::from_translation(-at);
            for layer in &mut state.layers {
                layer.matrix = smaller * layer.matrix;
            }
            return;
        }
        _ => return,
    };
    for layer in &mut state.layers {
        if !glints {
            layer.foil = FoilType::None;
        }
        if !layer.uses_block_light
            && let LayerGeometry::Quads(model) = &mut layer.geometry
        {
            *model = flat(model);
        }
    }
}

/// The glint is as fast and as strong as can be.
pub(in crate::game) fn full_glint() -> bool {
    old::on().is_some_and(|set| set.max_glint_properties)
}

fn placed([x, y, z, rx, ry, rz, scale]: [f32; 7]) -> Mat4 {
    if [x, y, z, rx, ry, rz, scale] == [0.0; 7] {
        return Mat4::IDENTITY;
    }
    Pose::new().t(x, y, z).x(rx).y(ry).z(rz).0 * Mat4::from_scale(Vec3::splat(scale.exp()))
}

/// Where the options put a thrown item, from where it is.
pub(in crate::game) fn thrown(fireball: bool) -> Mat4 {
    old::on().map_or(Mat4::IDENTITY, |set| placed(set.thrown(fireball)))
}

/// How big the flames of a burning player are for its box.
pub(in crate::game) fn flame_size(width: f32, height: f32) -> (f32, f32) {
    if old::on().is_some_and(|set| set.flame_dimensions) {
        (0.6, 1.8)
    } else {
        (width, height)
    }
}

/// The rarity of `stack`, today's being `rarity`.
pub(in crate::game) fn rarity<'a>(stack: &ItemStack, rarity: &'a str) -> &'a str {
    old::on()
        .filter(|set| set.legacy_item_rarities)
        .and_then(|_| items::rarity(items::name(&stack.item)))
        .map_or(rarity, |old| {
            ["common", "uncommon", "rare", "epic"][usize::from(old)]
        })
}

/// The one colour of all the effects whose particles are `list`.
pub(in crate::game) fn blended(
    list: &[ParticleOptions],
    ambient: bool,
) -> Option<ParticleOptions> {
    old::on().filter(|set| set.restore_particle_blending)?;
    let of = || list.iter().filter(|p| p.ty == ParticleType::EntityEffect);
    let mut blend = of().next()?.clone();
    let count = of().count() as f32;
    for i in 0..3 {
        blend.color[i] = of().map(|p| p.color[i]).sum::<f32>() / count;
    }
    blend.color[3] = if ambient { 0.15 } else { 1.0 };
    Some(blend)
}

/// How the options change where a fishing line meets the rod.
pub(in crate::game) struct RodLine {
    /// The rod counts as in the main hand, wherever today's test finds it.
    pub(in crate::game) in_main_hand: bool,
    pub(in crate::game) swing: f32,
    /// Moved on the near plane.
    pub(in crate::game) plane: [f32; 2],
    pub(in crate::game) eye: Option<f32>,
    offset: Option<[f32; 3]>,
}

impl RodLine {
    /// Moved in front of the eyes that look along `yaw` and `pitch`.
    pub(in crate::game) fn moved(&self, invert: f32, yaw: f32, pitch: f32) -> glam::DVec3 {
        let Some([x, y, z]) = self.offset else {
            return glam::DVec3::ZERO;
        };
        let offset = glam::Vec3::new(x * invert, y, z);
        let (sin, cos) = (-pitch.to_radians()).sin_cos();
        let offset = glam::Vec3::new(
            offset.x,
            offset.y * cos + offset.z * sin,
            offset.z * cos - offset.y * sin,
        );
        let (sin, cos) = (-yaw.to_radians()).sin_cos();
        glam::Vec3::new(
            offset.x * cos + offset.z * sin,
            offset.y,
            offset.z * cos - offset.x * sin,
        )
        .as_dvec3()
    }
}

thread_local! {
    /// 1.8's tilt of the view while falling: the last tick's degrees and this one's.
    static TILT: Cell<[f32; 2]> = const { Cell::new([0.0; 2]) };
    /// A drop is under way, which swings the hand.
    static DROPPING: Cell<bool> = const { Cell::new(false) };
    /// What the hands held when the use under way began.
    static USED: RefCell<[Option<Arc<str>>; 2]> = const { RefCell::new([None, None]) };
    /// The swing last seen, and whose it is.
    static SWUNG: Cell<Option<(SwingDescription, Swings)>> = const { Cell::new(None) };
    /// The light 1.13's fog has, the last tick's and this one's.
    static FOG: Cell<[f32; 2]> = const { Cell::new([1.0; 2]) };
    /// How the sections drawn were meshed.
    static MESHED: Cell<Option<Blocks>> = const { Cell::new(None) };
}

/// Where 1.7's fog of the void ends, `sky` being the light of the sky (0 to 15) and `y` the
/// height of the player's feet.
fn void_end(sky: u8, y: f64) -> Option<f32> {
    let light = f64::from(sky) / 16.0;
    (light + (y + 4.0) / 32.0 < 1.0).then(|| (100.0 * light * light).max(5.0) as f32)
}

/// The world around the player.
impl Game<'_> {
    /// A tick: the fog's light follows the player's, and sections are meshed again when blocks
    /// are to look otherwise.
    pub(in crate::game) fn vision_old_world(&mut self) {
        let blocks = horizon_hooks::look::old::blocks();
        match MESHED.replace(Some(blocks)) {
            Some(before) if before != blocks => self.all_sections_changed(),
            None if blocks != Blocks::default() => self.all_sections_changed(),
            _ => {}
        }
        let set = old::on();
        let specks = set.as_ref().is_some_and(|set| set.void().1) && self.has_void();
        horizon_hooks::look::old::set_void_particles(specks);
        let Some(p) = self.player.as_ref().filter(|_| set.is_some()) else {
            return;
        };
        let at = p.position;
        // Its light of day does not follow the hour (MC-259651).
        let packed = self.world.light(
            at.x.floor() as i32,
            at.y.floor() as i32,
            at.z.floor() as i32,
        );
        let raw = (packed >> 4).max(packed & 15);
        let ambient = self.dimension_type().ambient_light;
        let bright = horizon_client::screen_effects::lightmap_brightness(ambient, raw);
        let far = self.effective_render_distance() as f32 / 32.0;
        let [_, now] = FOG.get();
        FOG.set([now, now + (bright + (1.0 - bright) * far - now) * 0.1]);
    }

    fn has_void(&self) -> bool {
        !self.level_flat() && !self.world.shape.has_ceiling
    }

    /// What of the fog is as it was.
    pub(super) fn vision_old_fog(&self) -> OldFog {
        let Some(set) = old::on().filter(|_| self.title.is_none()) else {
            return OldFog::default();
        };
        let partial = self.clock.fraction() as f32;
        let [before, now] = FOG.get();
        let survives = !matches!(self.mode, GameMode::Creative | GameMode::Spectator);
        let own = self.player.as_ref().filter(|_| self.camera_is_local_player());
        let void = set.void().0;
        OldFog {
            dim: if set.legacy_fog_darkness {
                (1.0 - (before + (now - before) * partial)).clamp(0.0, 1.0)
            } else {
                0.0
            },
            void,
            void_end: own
                .filter(|_| void && survives && self.has_void())
                .and_then(|p| {
                    let [x, y, z] = [p.position.x, p.position.y, p.position.z];
                    let block = [x, y, z].map(|v| v.floor() as i32);
                    void_end(self.world.light(block[0], block[1], block[2]) >> 4, y)
                }),
            water: set.old_water_color_fog.then(|| {
                let helmet = self.armor[0].as_ref().filter(|_| own.is_some());
                let level = helmet.map_or(0, |s| s.enchantment_level("minecraft:respiration"));
                let mut more = level as f32 * 0.2;
                if self.potions.effects.get("water_breathing").is_some() {
                    more *= 0.9;
                }
                [0.02 + more, 0.02 + more, 0.2 + more].map(|c| c.min(1.0))
            }),
            clouds: set.old_cloud_rendering,
        }
    }

    /// The world's bottom is at 0, as it was, for the sky and its fog.
    pub(super) fn vision_old_bottom() -> Option<i32> {
        old::on().filter(|set| set.old_y0_height).map(|_| 0)
    }

    pub(in crate::game) fn vision_old_outline() -> bool {
        old::on().is_some_and(|set| set.persistent_block_outline)
    }

    pub(in crate::game) fn vision_old_clouds() -> bool {
        old::on().is_some_and(|set| set.cloud_height)
    }

    /// The sky is not drawn, so near the world ends.
    pub(in crate::game) fn vision_old_no_sky(&self) -> bool {
        self.effective_render_distance() < 4 && old::on().is_some_and(|set| set.old_sky_rendering_check)
    }

    /// Which old skies are seen from `camera`, and its height over the horizon (`Frame::old_sky`).
    pub(in crate::game) fn vision_old_sky(&self, camera: glam::DVec3) -> (u32, f32) {
        use horizon_client::gfx::old_sky::{BLUE, BOX, PLANAR};
        let world = horizon_hooks::look::old::get().world;
        let above = (camera.y - self.horizon_height()) as f32;
        let mut bits = if world.planar_sky { PLANAR } else { 0 };
        if self.dark_disc(camera) {
            bits |= if world.void_box { BOX } else { 0 };
        } else if world.blue_void && above > 0.0 && self.overworld_skybox() {
            bits |= BLUE;
        }
        (bits, above)
    }
}

impl Game<'_> {
    /// The options, for what only this window's player sees of itself.
    fn vision_old_own(&self) -> Option<Arc<OldAnimations>> {
        old::on().filter(|_| self.lan_acting.is_none())
    }

    /// How a dropped item turns, `spin` being today's way.
    pub(in crate::game) fn vision_dropped(&self, spin: f32, block: bool) -> Mat4 {
        let Some(set) = old::on() else {
            return Mat4::from_rotation_y(spin);
        };
        let turn = if set.dropped_items_2d != old::DroppedItems::Model && !block {
            let turn = Mat4::from_rotation_y((180.0 - self.view.y_rot).to_radians());
            if set.item_drops_face_camera_rotation_fix {
                turn * Mat4::from_rotation_x(-self.view.x_rot.to_radians())
            } else {
                turn
            }
        } else {
            Mat4::from_rotation_y(spin)
        };
        turn * placed(set.dropped())
    }

    /// What the model of `stack` is told of who has it, where the options change that: a rod
    /// that is cast or a bow that is drawn.
    pub(in crate::game) fn vision_old_owner(
        &self,
        stack: &ItemStack,
        display: DisplayContext,
        owner: Option<&OwnerState>,
    ) -> Option<OwnerState> {
        let set = old::on()?;
        let owner = owner?;
        let item = items::name(&stack.item);
        let as_1_8 = display == DisplayContext::Gui
            && set.using_texture_in_gui == old::UsingTextureInGUI::V1_8;
        if item == "fishing_rod" {
            let all = matches!(
                set.fishing_rod_version,
                FishingRodVersion::V1_7 | FishingRodVersion::V1_8
            ) && owner.is_local_player
                && self.hook.is_some();
            let cast = !as_1_8 && (all || owner.fishing_cast_with_this_item);
            return (cast != owner.fishing_cast_with_this_item).then(|| OwnerState {
                fishing_cast_with_this_item: cast,
                ..owner.clone()
            });
        }
        (as_1_8 && items::ranged(item) && owner.using_this_item).then(|| OwnerState {
            using_this_item: false,
            ..owner.clone()
        })
    }

    /// How the options change where the player's fishing line begins.
    pub(in crate::game) fn vision_line(&self, partial: f32) -> RodLine {
        let mut line = RodLine {
            in_main_hand: false,
            swing: 1.0,
            plane: [0.0; 2],
            eye: None,
            offset: None,
        };
        let Some(set) = self.vision_old_own() else {
            return line;
        };
        let version = set.fishing_rod_version;
        let as_1_8 = matches!(version, FishingRodVersion::V1_7 | FishingRodVersion::V1_8);
        line.in_main_hand = set.fix_cast_line_check
            && !self
                .offhand
                .as_ref()
                .is_some_and(|stack| items::name(&stack.item) == "fishing_rod");
        if set.fix_cast_line_swing {
            let left = self
                .swing
                .current
                .is_some_and(|swing| swing.hand == Hand::Off)
                != self.settings.main_hand_left;
            if left == self.camera_type.is_first_person() {
                line.swing = -1.0;
            }
        }
        if version == FishingRodVersion::V1_8 {
            line.plane[0] = 0.15;
        }
        if as_1_8 {
            line.plane[1] = 0.15;
        }
        let view = &self.view;
        if as_1_8 || version == FishingRodVersion::V1_13 {
            line.eye = Some(view.eye_height_old + (view.eye_height - view.eye_height_old) * partial);
        } else if set.sneak_eye_height == old::SneakEyeHeight::V1_8 {
            line.eye = Some(view.eye_height);
        }
        line.offset = set.custom_rod_line.then_some([
            set.rod_line_position_x,
            set.rod_line_position_y,
            set.rod_line_position_z,
        ]);
        line
    }

    /// How far up the flames of the player's own model are.
    pub(in crate::game) fn vision_flame_rise(&self, partial: f32) -> f32 {
        let (Some(set), Some(p)) = (self.vision_old_own(), self.player.as_ref()) else {
            return 0.0;
        };
        let follows = self.vision_crouches_as_1_7();
        let mut rise = 0.0;
        if follows {
            let (from, to) = (self.view.eye_height_old, self.view.eye_height);
            rise = p.dimensions.eye_height - (from + (to - from) * partial);
        }
        if set.flame_offset {
            let crouches = p.pose == horizon_client::pose::Pose::Crouching;
            rise += if follows && crouches {
                0.140_625
            } else {
                0.296_875
            } * p.scale;
        }
        rise
    }

    /// Whether the player fits here standing.
    pub(in crate::game) fn vision_can_stand(&self) -> bool {
        let Some(p) = self.player.as_ref() else {
            return true;
        };
        let scale = f64::from(p.scale);
        let from = [p.position.x, p.position.y + scale, p.position.z];
        self.vision_free_way(from, [0.0, 0.5 * scale, 0.0], 0.2999 * scale)[1] >= 0.4999 * scale
    }

    /// The eyes of the player as Old Animations has them: now, and standing.
    fn vision_eyes(&self, set: &OldAnimations) -> Option<[f32; 2]> {
        let p = self.player.as_ref()?;
        let eye = p.dimensions.eye_height;
        let crouches = p.pose == horizon_client::pose::Pose::Crouching;
        let raised = set.sneak_eye_height == old::SneakEyeHeight::V1_8
            && crouches
            && self.sleeping.is_none()
            && self.vision_can_stand();
        Some([if raised { 1.54 * p.scale } else { eye }, 1.62 * p.scale])
    }

    /// The camera's eyes rise and sink as the options say. Whether they did.
    pub(super) fn vision_sneak_tick(&mut self, eye: Option<f32>, fov: f32) -> bool {
        let (Some(set), Some(eye)) = (self.vision_old_own(), eye) else {
            return false;
        };
        let Some([sneaking, standing]) =
            self.vision_eyes(&set).filter(|_| self.sleeping.is_none())
        else {
            return false;
        };
        let crouches = self
            .player
            .as_ref()
            .is_some_and(|p| p.pose == horizon_client::pose::Pose::Crouching);
        let before = self.view.eye_height;
        let next = set.sneak_step(before, eye, sneaking, standing, crouches);
        self.view.tick_with_eye_height(None, fov, false);
        self.view.eye_height_old = before;
        self.view.eye_height = next;
        true
    }

    /// 1.8's camera does not glide into a sneak.
    pub(super) fn vision_snap_sneak(&self, view: &mut horizon_client::camera::Camera) {
        let Some(set) = self
            .vision_old_own()
            .filter(|set| set.sneak_animation == old::SneakAnimation::V1_8)
        else {
            return;
        };
        if self.sleeping.is_none()
            && self.spectated_camera_snapshot().is_none()
            && let Some([eye, _]) = self.vision_eyes(&set)
        {
            view.eye_height_old = eye;
            view.eye_height = eye;
        }
    }

    pub(super) fn vision_crouches_as_1_7(&self) -> bool {
        old::on().is_some_and(|set| set.sneak_animation == old::SneakAnimation::V1_7)
    }

    /// How far 1.7 moved the player's own model, for it to stay with the camera.
    pub(super) fn vision_model_drop(&self, partial: f32) -> f32 {
        let Some(p) = self.player.as_ref().filter(|p| {
            p.pose != horizon_client::pose::Pose::Swimming
                && self.sleeping.is_none()
                && self.screen == Screen::Playing
                && self.vision_crouches_as_1_7()
        }) else {
            return 0.0;
        };
        let (from, to) = (self.view.eye_height_old, self.view.eye_height);
        1.62 * p.scale - (from + (to - from) * partial)
    }

    /// The tilt of a hit: 1.8 knew no direction, and 1.7 began it a tick late.
    pub(super) fn vision_hurt_tilt(&self, hurt: &mut horizon_client::camera::HurtBob) {
        let Some(set) = self.vision_old_own() else {
            return;
        };
        if set.damage_tilt == old::DamageTilt::V1_8 {
            hurt.hurt_dir = 0.0;
        }
        if set.offset_hurt_tilt_time && hurt.hurt_time > (hurt.hurt_duration - 1) as f32 {
            hurt.hurt_time = 0.0;
        }
    }

    pub(super) fn vision_tilt_tick(&self) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let still = p.ground.on_ground || p.health.dead_or_dying();
        let to = if still {
            0.0
        } else {
            (-p.velocity.y * 0.2).atan() as f32 * 15.0
        };
        TILT.with(|tilt| {
            let [_, now] = tilt.get();
            tilt.set([now, now + (to - now) * 0.8]);
        });
    }

    pub(super) fn vision_view_tilt(&self, partial: f32) -> Mat4 {
        if !self
            .vision_old_own()
            .is_some_and(|set| set.view_bobbing_tilt == old::ViewBobbingTilt::V1_8)
        {
            return Mat4::IDENTITY;
        }
        let [from, to] = TILT.get();
        Mat4::from_rotation_x((from + (to - from) * partial).to_radians())
    }

    /// The red of the player's own hands, when they were hurt.
    pub(super) fn vision_hand_tint(&self, set: Option<&OldAnimations>, partial: f32) -> u32 {
        match (set, self.player_model.as_ref()) {
            (Some(set), Some(own)) if set.tints_held(true) => {
                horizon_client::mobs::render::hurt_overlay(own, partial)
            }
            _ => 0,
        }
    }

    /// 1.7's place of `item` in the hand of `mob`, on top of today's.
    #[expect(clippy::too_many_arguments, reason = "what the hand holds, and how")]
    pub(in crate::game) fn vision_held_outside(
        &self,
        set: &OldAnimations,
        mob: &horizon_client::mobs::Mob,
        owner: &horizon_assets::item_model::OwnerState,
        item: &str,
        left: bool,
        block: bool,
        partial: f32,
    ) -> Mat4 {
        use horizon_client::mobs::anim;
        if !anim::extracts_humanoid(mob) {
            return Mat4::IDENTITY;
        }
        let swing = anim::state(mob, partial).swing;
        let [main, off] = anim::humanoid_arm_poses(mob, mob.extra.held_arm_pose, swing)
            .map(|pose| pose == anim::ArmPose::Block);
        let in_main = left == mob.main_arm_left();
        let main_item = mob.extra.main_hand_id().unwrap_or_default();
        third_person(
            set,
            &Shown {
                item: items::name(item),
                left,
                block,
                avatar: horizon_client::mobs::render::avatar(mob),
                fishing: owner.fishing_cast_with_this_item,
                blocking: if in_main { main } else { off },
                main_blocks: main,
                main_rod: items::rod(items::name(main_item)),
            },
        )
        .unwrap_or(Mat4::IDENTITY)
    }

    /// Whether the held item shows as used.
    pub(in crate::game) fn vision_shows_use(&self) -> bool {
        let Some(set) = old::on() else {
            return true;
        };
        !(set.fix_item_usage_visual_in_gui && self.screen != Screen::Playing
            || set.fix_double_usage_visual && !self.right && !self.replay.playing())
    }

    /// Whether the item is a block's.
    pub(in crate::game) fn vision_block_item(&self, item: &str) -> bool {
        self.res.items().get(item).is_some_and(|i| i.block.is_some())
    }

    /// A drop runs `drop`, which swings the hand.
    pub(in crate::game) fn vision_dropping(&mut self, hand: Hand, animation: SwingAnimation) {
        DROPPING.set(true);
        self.swing_hand(hand, animation);
        DROPPING.set(false);
    }

    /// A right click begins.
    pub(in crate::game) fn vision_use_begins(&self) {
        if old::on().is_some() {
            let held = [self.stack_in(self.selected), self.offhand.as_ref()];
            USED.set(held.map(|stack| stack.map(|s| Arc::from(items::name(&s.item)))));
        }
    }

    /// Whether the swing asked for of `hand` isn't drawn. The others still see it.
    pub(in crate::game) fn vision_swings_unseen(&self, hand: Hand, clicked: bool) -> bool {
        let Some(set) = self.vision_old_own() else {
            return false;
        };
        if DROPPING.get() {
            return set.drop_swing == DropSwing::V1_8;
        }
        if !clicked || !(set.disable_swing_on_use || set.disable_swing_on_entity_interact) {
            return false;
        }
        let target = self.crosshair_target();
        if set.disable_swing_on_entity_interact
            && matches!(target, Some(CrosshairTarget::Entity { .. }))
        {
            return true;
        }
        let at_block = matches!(target, Some(CrosshairTarget::Block { .. }));
        USED.with_borrow(|used| {
            used[usize::from(hand == Hand::Off)]
                .as_ref()
                .is_some_and(|item| set.uses_without_swing(item, at_block))
        })
    }

    /// The ticks of the swing `animation`, which the game gives `has`.
    pub(in crate::game) fn vision_swing_ticks(
        &self,
        animation: SwingAnimation,
        has: i32,
        haste: Option<i32>,
        fatigue: Option<i32>,
    ) -> i32 {
        self.vision_old_own()
            .map_or(has, |set| set.swing_ticks(animation.duration, has, haste, fatigue))
    }

    /// `fakeHandSwing`: a swing only this player sees.
    fn vision_fake_swing(&mut self, hand: Hand) {
        let animation = SwingAnimation::DEFAULT;
        let effects = &self.potions.effects;
        let haste = effects
            .amplifier("haste")
            .max(effects.amplifier("conduit_power"));
        let fatigue = effects.amplifier("mining_fatigue");
        let ticks = horizon_client::first_person::swing_duration(animation, haste, fatigue);
        let ticks = self.vision_swing_ticks(animation, ticks, haste, fatigue);
        self.swing.start_if_able(hand, animation, ticks);
    }

    /// 1.7 hit while an item was used, and until 26.2 a swing went on as the item newly held
    /// swings. Before the tick's swing.
    pub(in crate::game) fn vision_old_swing_tick(&mut self) {
        let Some(set) = self.vision_old_own() else {
            return;
        };
        if set.swap_swing_animation != SwapSwingAnimation::V26_2 {
            return;
        }
        let Some(swing) = self.swing.current else {
            return;
        };
        let stack = match swing.hand {
            Hand::Main => self.stack_in(self.selected),
            Hand::Off => self.offhand.as_ref(),
        };
        let ways = ["attack_animation", "interact_animation"]
            .map(|way| self.swing_animation(stack, &format!("minecraft:{way}")));
        let whose = match SWUNG.get() {
            Some((seen, whose)) if seen == swing => whose,
            _ if swing.animation == ways[0] => Swings::Attack,
            _ if swing.animation == ways[1] => Swings::Interact,
            _ => Swings::Neither,
        };
        let mut now = swing;
        let way = match whose {
            Swings::Attack => ways[0],
            Swings::Interact => ways[1],
            Swings::Neither => swing.animation,
        };
        if way != swing.animation {
            let effects = &self.potions.effects;
            let haste = effects
                .amplifier("haste")
                .max(effects.amplifier("conduit_power"));
            let fatigue = effects.amplifier("mining_fatigue");
            let ticks = horizon_client::first_person::swing_duration(way, haste, fatigue);
            now.animation = way;
            now.duration_ticks = self.vision_swing_ticks(way, ticks, haste, fatigue);
            self.swing.current = Some(now);
        }
        SWUNG.set(Some((now, whose)));
    }

    /// Punching while an item is used, at a tick's end.
    pub(in crate::game) fn vision_block_hit_tick(&mut self) {
        let Some(set) = self.vision_old_own().filter(|set| set.block_hits()) else {
            return;
        };
        if !self.left || self.screen != Screen::Playing {
            return;
        }
        let Some(used) = self.used_hand() else {
            return;
        };
        if used == Hand::Off && !set.offhand_usage_swinging {
            return;
        }
        if let Some(CrosshairTarget::Block { .. }) = self.crosshair_target() {
            if set.punching_during_usage_particles == BlockHittingParticles::Shown
                && let Some(hit) = self.pick()
            {
                self.breaking_block_effects(hit.pos, hit.face, false);
            }
        } else if !set.always_usage_swing {
            return;
        }
        self.vision_fake_swing(used);
    }

    /// A click on attack that the wait after a miss swallowed.
    pub(in crate::game) fn vision_missed(&mut self, wait: i32) {
        let Some(set) = self.vision_old_own() else {
            return;
        };
        if wait <= 0 || wait > 10 {
            return;
        }
        if set.fake_miss_penalty_swing {
            self.vision_fake_swing(Hand::Main);
        }
        if set.fake_miss_penalty_particles && !self.spectator() {
            self.vision_missed_particles();
        }
    }

    /// The crit and the enchanted hit's particles the swallowed click would have shown.
    fn vision_missed_particles(&mut self) {
        let Some(target) = self.crosshair_entity(true) else {
            return;
        };
        let Some(mob) = self.mobs.iter().find(|m| m.id == target.id as u32) else {
            return;
        };
        let (kind, feet) = (mob.kind.id.clone(), mob.position);
        let feet = [feet.x, feet.y, feet.z];
        let falls = self.player.as_ref().is_some_and(|p| {
            !p.ground.on_ground
                && p.fall_distance > 0.0
                && !p.fluids.was_touching_water
                && !p.on_climbable
        });
        let blind = self.potions.effects.get("blindness").is_some();
        if falls && !blind && self.riding.is_none() {
            self.critical_hit(None, target.id, feet, 0.6, 1.8, false);
        }
        if self.enchant_damage_bonus(&kind, Some(target.id as u32)) > 0.0 {
            self.critical_hit(None, target.id, feet, 0.6, 1.8, true);
        }
    }

    /// `Minecraft.startUseItem`'s `itemUsed`: whether the hand drops. `games`: today's answer,
    /// `spent`: the use took of the stack, or takes nothing of any.
    pub(in crate::game) fn vision_use_lowers(&self, games: bool, spent: bool, held: bool) -> bool {
        let Some(set) = self
            .vision_old_own()
            .filter(|set| set.use_equip_animation == UseEquipAnimation::V1_8)
        else {
            return games;
        };
        let at_block = || matches!(self.crosshair_target(), Some(CrosshairTarget::Block { .. }));
        games && self.creative && at_block()
            || set.equip_animation_version != EquipAnimationVersion::Vanilla
                && held
                && (spent || self.creative)
    }

    /// `hand` used its item alone, `before` of which it held.
    pub(in crate::game) fn vision_item_used(&mut self, hand: Hand, before: Option<u32>) {
        let after = match hand {
            Hand::Main => self.held(),
            Hand::Off => self.offhand.as_ref(),
        }
        .map(|s| s.count);
        let taken = after.is_some() && after != before;
        if self.vision_use_lowers(true, taken, after.is_some()) {
            self.heights.item_used(hand);
        }
    }

    /// Whether the main hand (`h` 0) or the off hand shows `held` at once: today's answer is
    /// `same`.
    pub(in crate::game) fn vision_swaps_at_once(
        &self,
        h: usize,
        visible: &(usize, Option<ItemStack>),
        held: &(usize, Option<ItemStack>),
        same: bool,
    ) -> bool {
        let Some(set) = self.vision_old_own() else {
            return same;
        };
        if set.equip_animation_version == EquipAnimationVersion::Disabled {
            return true;
        }
        if h != 0 || !set.old_equip() {
            return same;
        }
        let stays = visible.0 == held.0;
        if set.equip_animation_version == EquipAnimationVersion::V1_7 && !stays {
            return false;
        }
        match (&visible.1, &held.1) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.item == b.item
                    && (a.damage == b.damage || stays && self.used_hand() == Some(Hand::Main))
            }
            _ => false,
        }
    }

    /// The stage of the crack of the block this player mines, from `progress` (0 to 1).
    pub(super) fn vision_crack(&self, stage: u8) -> Option<u8> {
        match old::on() {
            Some(set) if set.block_mining_progress == BlockMiningProgress::V1_8 => {
                stage.checked_sub(1)
            }
            _ => Some(stage),
        }
    }

    /// Whether a use of `stack` on a block is left for the server to show.
    pub(in crate::game) fn vision_waits_for_server(&self, item: &str) -> bool {
        item == "minecraft:fire_charge"
            && !self.creative
            && self
                .vision_old_own()
                .is_some_and(|set| set.fix_fireball_clientside_visual)
    }

}

impl Game<'_> {
    /// The crosshair shows in the third person too.
    pub(super) fn vision_old_crosshair() -> bool {
        on().is_some_and(|set| set.third_person_crosshair == ThirdPersonCrosshair::V1_8)
    }

    /// The survival inventory's crafting grid is where it was before there was an off hand.
    pub(super) fn vision_old_grid() -> bool {
        on().is_some_and(|set| set.old_crafting_slots_position)
    }

    /// Moves what the inventory's picture shows of the grid and of the off hand's slot, with the
    /// picture's own pixels, so that a resource pack's look stays.
    pub(super) fn vision_draw_old_grid(&self, batch: &mut HudBatch, ox: f32, oy: f32) {
        let mut copy = |[x, y]: [f32; 2], [u, v]: [f32; 2], [w, h]: [f32; 2]| {
            batch.texture_blit_baked(
                &self.gui.atlas,
                "gui/container/inventory",
                [ox + x, oy + y, w, h],
                [u, v],
                [256.0; 2],
            );
        };
        // A part of the picture with nothing on it, over both places.
        let blank = [135.0, 48.0];
        for y in [5.0, 36.0, 48.0] {
            for x in [95.0, 131.0, 136.0] {
                copy([x, y], blank, [36.0, 31.0]);
            }
        }
        copy([76.0, 61.0], blank, [18.0, 18.0]);
        copy([87.0, 25.0], [97.0, 17.0], [76.0, 37.0]);
        copy([151.0, 61.0], [76.0, 61.0], [18.0, 18.0]);
    }

    /// Where the effects beside an inventory go; an open recipe book has the room itself.
    pub(super) fn vision_old_effects(&self) -> OldEffects {
        let open = self.mod_book_open() || self.active_book().is_some_and(|b| self.book_open(b));
        match on().map(|set| set.inventory_effects) {
            Some(InventoryEffects::V1_8) if !open => OldEffects::Left,
            Some(InventoryEffects::V1_21_10) if !open => OldEffects::Wide,
            _ => OldEffects::No,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holds<'a>(set: &'a OldAnimations, item: &'a str, left: bool) -> Holds<'a> {
        Holds {
            set,
            item,
            d: if left { -1.0 } else { 1.0 },
            block: false,
            old: false,
        }
    }

    fn poses() -> [ItemPose; 8] {
        [
            ItemPose::Swing,
            ItemPose::Using,
            ItemPose::Block,
            ItemPose::Eat {
                remaining: 9.0,
                duration: 32.0,
                partial: 0.25,
            },
            ItemPose::Bow { ticks_used: 13.5 },
            ItemPose::Trident { ticks_used: 4.0 },
            ItemPose::SpinAttack,
            ItemPose::Crossbow {
                ticks_used: None,
                charge_duration: 25.0,
                charged: true,
            },
        ]
    }

    /// With nothing chosen each pose is the game's own.
    #[test]
    fn plain_options_pose_as_the_game_does() {
        let set = OldAnimations {
            fishing_rod_version: FishingRodVersion::Vanilla,
            punching_during_usage: old::BlockHitting::V1_8,
            ..Default::default()
        };
        for left in [false, true] {
            for pose in poses() {
                for attack in [0.0, 0.4] {
                    let own = holds(&set, "bow", left).hand(0.3, attack, pose);
                    let games = item_pose(left, 0.3, attack, pose);
                    assert!(own.abs_diff_eq(games, 1e-4), "{pose:?} {left}\n{own}\n{games}");
                }
            }
        }
    }

    /// The left hand mirrors the right one in 1.7's places.
    #[test]
    fn old_places_are_mirrored() {
        let set = OldAnimations::default();
        let mirror = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        for item in ["iron_sword", "bow", "apple"] {
            for pose in poses() {
                let [right, left] = [false, true].map(|left| {
                    let mut held = holds(&set, item, left);
                    held.old = true;
                    held.hand(0.0, 0.2, pose)
                });
                assert!(
                    left.abs_diff_eq(mirror * right * mirror, 1e-4),
                    "{item} {pose:?}\n{left}\n{}",
                    mirror * right * mirror
                );
            }
        }
    }

    /// The options that grow what is held do so about where it rests.
    #[test]
    fn a_bigger_item_swings_bigger() {
        let mut set = OldAnimations {
            item_scale_x: 2.0,
            item_scale_y: 2.0,
            item_scale_z: 2.0,
            ..Default::default()
        };
        let at = |set: &OldAnimations| holds(set, "apple", false).hand(0.0, 0.0, ItemPose::Swing);
        let whole = at(&set);
        set.scale_animations_with_item = false;
        assert!(whole.abs_diff_eq(at(&set), 1e-4));
    }

    #[test]
    fn only_some_items_are_held_as_in_1_7() {
        let set = OldAnimations::default();
        let held = |item| Shown {
            item,
            left: false,
            block: false,
            avatar: true,
            fishing: false,
            blocking: false,
            main_blocks: false,
            main_rod: false,
        };
        assert!(third_person(&set, &held("iron_sword")).is_some());
        assert!(third_person(&set, &held("bow")).is_some());
        assert!(third_person(&set, &held("apple")).is_none());
        assert!(third_person(&set, &held("shield")).is_none());
    }
}
