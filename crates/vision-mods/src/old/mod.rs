//! Old Animations: how 1.7, 1.8 and the versions since looked. A port of OverflowAnimationsV2
//! (Polyfrost, GPL-3.0). The game asks [`on`] where it poses and draws; the engine's crates read
//! the part they need from `horizon_hooks::look::old`.
pub mod items;
mod settings;

pub use settings::*;
use horizon_hooks::look::old::{Blocks, Tab, World};
use settings::{to_1_7, to_1_8, to_now};
use std::sync::Arc;

/// The settings while the mod is on.
pub fn on() -> Option<Arc<OldAnimations>> {
    let set = OLD_ANIMATIONS.get();
    set.enabled.then_some(set)
}

/// What the engine's crates read of the options.
pub(crate) fn frame() {
    horizon_hooks::look::old::set(on().map(|set| set.engine()).unwrap_or_default());
}

impl OldAnimations {
    fn engine(&self) -> horizon_hooks::look::old::Old {
        horizon_hooks::look::old::Old {
            wavy_arms: self.wavy_arms,
            mirror_swing: self.fix_mirror_arm_swing,
            lock_block_arm: self.lock_blocking_arm_rotation,
            sword_block_arm: self.third_person_block_animation == ThirdPersonBlockAnimation::V1_7,
            bow_arms: self.bow_arm_movement,
            death_limbs: self.death_limbs,
            upside_players: self.dinnerbone_mode,
            upside_all: self.dinnerbone_mode_entities,
            slim_arms: self.slim_arm_position == SlimArmPosition::V1_8,
            cape_tint: self.damage_tint_cape,
            cape_still: self.disable_cape_swing_rotation,
            cape_leans: self.disable_cape_lean,
            cape_1_12: self.cape_movement == CapeMovement::V1_12,
            armour_red: self.hit_color_armor == HitColorArmor::Red,
            glint_red: self.glint_affects_armor_tint,
            hurt_texel: match self.damage_tint_style {
                DamageTint::V1_7 => u32::from_le_bytes([0xFF, 0, 0, 0x99]),
                DamageTint::V1_8OrangeMarshall => u32::from_le_bytes([0xFF, 0, 0, 0x7F]),
                DamageTint::Vanilla => 0,
            },
            armour_glint: if self.armor_glint == ArmorGlint::V1_8 {
                u32::from_le_bytes([0x80, 0x40, 0xCC, 0xFF])
            } else {
                0
            },
            smooth_particles: self.smooth_particles,
            faint_pixels: self.up_min_pixel_transparency_limit,
            right_crosshair: self.old_crosshair_position,
            calm_attack: self.fix_high_attack_speed_indicator,
            steady_hearts: self.health_bar_flashing == HeartFlashing::V1_7,
            tab: match self.tab_list_style {
                TabList::V1_7 => Tab::Rows,
                TabList::V1_8 => Tab::Now,
                TabList::NoHeads => Tab::NoHeads,
            },
            low_chat: self.old_chat_position,
            centred_lists: self.center_scrollable_list_widgets,
            list_ends: self.list_background_gradient,
            grey_choice: self.list_widget_selected_border_color,
            widget_text: self.legacy_widget_hover_text_color,
            tooltips: self.tooltip_style_rendering,
            bar_back: self.durability_bar_colors,
            high_strike: self.fix_text_strikethrough_style,
            panorama: self.panorama_rendering,
            thin_axes: self.debug_crosshair_style == DebugCrosshair::V1_8,
            bare_debug: self.disable_debug_hud_background,
            debug_shadow: self.debug_hud_text_shadow,
            world: World {
                lightmap: self.legacy_lightmap,
                shading: self.legacy_diffuse_lighting,
                outline: self.block_outline_rendering,
                water_overlay: self.old_water_overlay_opacity,
                planar_sky: self.planar_sky_fog,
                blue_void: self.blue_void_sky,
                void_box: self.player_void_box,
                clouds: self.old_cloud_rendering,
                blocks: Blocks {
                    first_variant: self.disable_random_block_rotations,
                    fast_grass: self.fast_grass,
                    water: self.old_water_color_effects,
                },
            },
        }
    }

    /// The fog of the void, and its particles.
    pub fn void(&self) -> (bool, bool) {
        (
            matches!(self.void_fog, VoidFog::Fog | VoidFog::Both),
            matches!(self.void_fog, VoidFog::Particles | VoidFog::Both),
        )
    }

    /// The local player crouches the moment the key goes down, as before 1.14.
    pub fn sneaks_at_once(&self) -> bool {
        matches!(
            self.sneak_animation,
            SneakAnimation::V1_7 | SneakAnimation::V1_8 | SneakAnimation::V1_13
        )
    }

    /// The camera takes 1.7's long way up from a sneak.
    pub fn long_unsneak(&self) -> bool {
        self.longer_unsneak == Unsneak::Long
    }

    /// How far the eyes are in front of where they are today, in blocks.
    pub fn camera_forward(&self) -> f32 {
        match self.camera_version {
            CameraVersion::V1_8 => -0.10,
            CameraVersion::V1_9ToV1_13_2 => 0.05,
            CameraVersion::V1_14ToV1_14_3 => -0.05,
            _ => 0.0,
        }
    }

    /// Where the camera's eyes go in a tick, from `now`: the player's are at `eye`, `standing`
    /// when it stands and `sneaking` when it sneaks.
    pub fn sneak_step(&self, now: f32, eye: f32, sneaking: f32, standing: f32, crouches: bool) -> f32 {
        if crouches && self.sneaks_at_once() {
            if self.sneak_animation == SneakAnimation::V1_7 && eye < now {
                return sneaking;
            }
            if !self.long_unsneak() && eye > now {
                return standing;
            }
        }
        let next = now + (sneaking - now) * 0.5;
        let smooth = self.sneak_animation != SneakAnimation::V1_8;
        if smooth && self.long_unsneak() && next > now {
            return now + (next - now) * 1.2;
        }
        next
    }

    /// Sneaking bobs the view by how fast one walks, as until 1.21.1.
    pub fn still_sneaks(&self) -> bool {
        self.sneak_bobbing == SneakBobbing::V1_21_1
    }

    /// The body turns to where one walks, backwards too, as in 1.8.
    pub fn faces_walk(&self) -> bool {
        self.backwards_walking == BackwardsWalking::V1_8
    }

    /// Heads turn to where they look at once.
    pub fn heads_snap(&self) -> bool {
        self.head_rotation_interpolation == HeadRotationInterpolation::V1_8
    }

    /// A player whose rod is cast holds 1.7's stick.
    pub fn casts_a_stick(&self) -> bool {
        self.fishing_rod_version == FishingRodVersion::V1_7
    }

    /// How wide a fishing line is, where it isn't as wide as today's.
    pub fn line_width(&self) -> Option<f32> {
        if self.thin_fishing_rod_line_thickness {
            Some(1.0)
        } else {
            (!matches!(
                self.fishing_rod_version,
                FishingRodVersion::Vanilla | FishingRodVersion::V1_17
            ))
            .then_some(2.0)
        }
    }

    /// Where the options put items that lie or fly: how far they are moved, turned (degrees) and
    /// grown.
    pub fn dropped(&self) -> [f32; 7] {
        [
            self.dropped_position_x,
            self.dropped_position_y,
            self.dropped_position_z,
            self.dropped_rotation_x,
            self.dropped_rotation_y,
            self.dropped_rotation_z,
            self.dropped_scale,
        ]
    }

    pub fn thrown(&self, fireball: bool) -> [f32; 7] {
        if fireball {
            [
                self.fireball_position_x,
                self.fireball_position_y,
                self.fireball_position_z,
                self.fireball_rotation_x,
                self.fireball_rotation_y,
                self.fireball_rotation_z,
                self.fireball_scale,
            ]
        } else {
            [
                self.projectile_position_x,
                self.projectile_position_y,
                self.projectile_position_z,
                self.projectile_rotation_x,
                self.projectile_rotation_y,
                self.projectile_rotation_z,
                self.projectile_scale,
            ]
        }
    }

    /// Whether what is held turns red with its holder, in the first person or the third.
    pub fn tints_held(&self, first_person: bool) -> bool {
        match self.damage_tint_held_items {
            DamageTintHeldItems::Both => true,
            DamageTintHeldItems::FirstPerson => first_person,
            DamageTintHeldItems::ThirdPerson => !first_person,
            DamageTintHeldItems::Off => false,
        }
    }

    /// Whether an item's place in the hand is 1.7's. `own`: a resource pack gave the item a place
    /// of its own, which Auto respects.
    pub fn first_person_1_7(&self, own: bool) -> bool {
        match self.first_person_item_positions {
            FirstPersonItemPositions::V1_7 => true,
            FirstPersonItemPositions::V1_8 => false,
            FirstPersonItemPositions::Auto => !own,
        }
    }

    pub fn third_person_1_7(&self, own: bool) -> bool {
        match self.third_person_item_positions {
            ThirdPersonItemPositions::V1_7 => true,
            ThirdPersonItemPositions::V1_8 => false,
            ThirdPersonItemPositions::Auto => !own,
        }
    }

    /// The options that move or size what the hand holds do something.
    pub fn moves_items(&self) -> bool {
        self.item_offset() != [0.0; 3] || self.item_scale() != [1.0; 3]
    }

    /// In blocks: a unit of the option is a twentieth.
    pub fn item_offset(&self) -> [f32; 3] {
        [self.item_offset_x, self.item_offset_y, self.item_offset_z].map(|o| o * 0.05)
    }

    pub fn item_scale(&self) -> [f32; 3] {
        [self.item_scale_x, self.item_scale_y, self.item_scale_z]
    }

    pub fn item_rotation(&self) -> [f32; 3] {
        [
            self.item_rotation_x,
            self.item_rotation_y,
            self.item_rotation_z,
        ]
    }

    /// Hitting shows while an item is used, as in 1.7.
    pub fn block_hits(&self) -> bool {
        self.punching_during_usage == BlockHitting::V1_7
    }

    /// The hand lowers and rises by 1.7's or 1.8's rules, not by today's.
    pub fn old_equip(&self) -> bool {
        matches!(
            self.equip_animation_version,
            EquipAnimationVersion::V1_7 | EquipAnimationVersion::V1_8
        )
    }

    /// The ticks a swing takes, for the `ticks` its item asks for and what Minecraft makes of
    /// them (`has`). `haste` and `fatigue` are the effects' amplifiers.
    pub fn swing_ticks(
        &self,
        ticks: i32,
        has: i32,
        haste: Option<i32>,
        fatigue: Option<i32>,
    ) -> i32 {
        let speeds = [
            self.item_swing_speed,
            self.haste_swing_speed,
            self.mining_fatigue_swing_speed,
        ];
        if !self.custom_swing_speed || speeds == [0.0; 3] {
            return has;
        }
        let haste = haste.filter(|_| !self.ignore_haste_speed);
        let fatigue = fatigue.filter(|_| !self.ignore_mining_fatigue_speed);
        let (ticks, speed) = match (haste, fatigue) {
            (Some(level), _) => (ticks - (1 + level), self.haste_swing_speed),
            (_, Some(level)) => (ticks + (1 + level) * 2, self.mining_fatigue_swing_speed),
            _ => (ticks, self.item_swing_speed),
        };
        ((ticks as f32 * (-speed).exp()) as i32).max(1)
    }

    /// Using `item` on the way to nothing (or to a block, `at_block`) draws no swing.
    pub fn uses_without_swing(&self, item: &str, at_block: bool) -> bool {
        self.disable_swing_on_use
            && items::swings_not(item)
            && !(at_block && items::works_on_blocks(item))
    }
}

/// Where 1.8 turned the body of one that looks along `yaw`, `head` away from the body.
pub fn body_1_8(yaw: f32, head: f32) -> f32 {
    let head = head.clamp(-75.0, 75.0);
    let past = if head.abs() > 50.0 { head * 0.2 } else { 0.0 };
    yaw - head + past
}

/// What `/oldanimations word` does, and what it says of it.
pub fn command(word: &str) -> Option<&'static str> {
    let key = match word {
        "on" | "off" => {
            OLD_ANIMATIONS.change(|set| set.enabled = word == "on");
            return Some(if word == "on" { "Turned on." } else { "Turned off." });
        }
        "1.7" => "old_1_7",
        "1.8" => "old_1_8",
        "today" => "old_now",
        _ => return None,
    };
    press(key);
    Some("Every option is set.")
}

/// What the button `key` does. Whether it is this mod's.
pub(crate) fn press(key: &str) -> bool {
    let set: fn(&mut OldAnimations) = match key {
        "old_1_7" => to_1_7,
        "old_1_8" => to_1_8,
        "old_now" => to_now,
        _ => return false,
    };
    OLD_ANIMATIONS.change(set);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swing_is_as_long_as_the_options_say() {
        let mut set = OldAnimations::default();
        assert_eq!(set.swing_ticks(6, 4, Some(1), None), 4);
        set.custom_swing_speed = true;
        assert_eq!(set.swing_ticks(6, 4, Some(1), None), 4);
        set.item_swing_speed = -1.0;
        assert_eq!(set.swing_ticks(6, 6, None, None), 16);
        assert_eq!(set.swing_ticks(6, 4, Some(1), None), 4);
        set.ignore_haste_speed = true;
        assert_eq!(set.swing_ticks(6, 4, Some(1), None), 16);
        set.item_swing_speed = 1.0;
        assert_eq!(set.swing_ticks(1, 1, None, None), 1);
    }

    #[test]
    fn auto_respects_a_packs_own_places() {
        let set = OldAnimations::default();
        assert!(set.first_person_1_7(false) && !set.first_person_1_7(true));
    }

    #[test]
    fn the_ready_made_sets_differ() {
        let sets = [to_1_7, to_1_8, to_now].map(|make: fn(&mut OldAnimations)| {
            let mut set = OldAnimations::default();
            make(&mut set);
            (
                set.sneak_animation,
                set.tooltip_style_rendering,
                set.item_glint,
            )
        });
        assert_eq!(sets[0].0, SneakAnimation::V1_7);
        assert!(sets[0].1 && sets[1].1 && !sets[2].1);
        assert_ne!(sets[1].2, sets[2].2);
    }
}
