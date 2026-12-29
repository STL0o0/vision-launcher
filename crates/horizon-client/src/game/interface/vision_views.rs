//! Where Vision's Camera Views and FOV Changer (`vision_mods::views`, `vision_mods::fov`) reach the
//! camera.
use super::Game;
use horizon_client::camera::{Camera, CameraFluid, CameraType, FovPlayer, UseItem};
use vision_client::mods::{
    fov::{self, Doing},
    views::{self, Now, View},
};

fn view_of(camera: CameraType) -> View {
    match camera {
        CameraType::FirstPerson => View::First,
        CameraType::ThirdPersonBack => View::Back,
        CameraType::ThirdPersonFront => View::Front,
    }
}

fn camera_of(view: View) -> CameraType {
    match view {
        View::First => CameraType::FirstPerson,
        View::Back => CameraType::ThirdPersonBack,
        View::Front => CameraType::ThirdPersonFront,
    }
}

/// `distance`, for how far vanilla's or a mod's camera would be, by the Camera Views' own.
pub(super) fn far(distance: f32) -> f32 {
    /// `Attributes.CAMERA_DISTANCE`'s default.
    const PLAIN: f32 = 4.0;
    views::far().map_or(distance, |far| distance * far / PLAIN)
}

/// The camera where it stands: a view that goes back into the head has a little way left.
pub(super) fn settle(camera: &mut Camera) {
    if camera.detached {
        let from = glam::DVec3::from_array(camera.eye);
        views::stands(from.distance(glam::DVec3::from_array(camera.position)) as f32);
    } else {
        let left = views::far_in_first();
        if left > 0.0 {
            camera.move_by(-left, 0.0, 0.0);
        }
    }
}

impl Game<'_> {
    fn vision_view_now(&self) -> Now {
        Now {
            view: view_of(self.camera_type),
            fov: self.settings.fov,
        }
    }

    /// A frame begins: the Camera Views' keys and glides.
    pub(in crate::game) fn vision_views_frame(&mut self) {
        if self.replay.playing() {
            return;
        }
        if let Some(view) = views::frame(self.vision_view_now()) {
            self.apply_camera_type(camera_of(view));
        }
    }

    /// F5 asks for `next`. Whether the Camera Views took it.
    pub(super) fn vision_cycles(&mut self, next: CameraType) -> bool {
        let Some(change) = views::cycled(self.vision_view_now(), view_of(next)) else {
            return false;
        };
        if let Some(view) = change {
            self.apply_camera_type(camera_of(view));
        }
        true
    }

    /// The field-of-view modifier of what the player does, by the FOV Changer; `vanilla` without it.
    pub(super) fn vision_fov_modifier(&self, player: &FovPlayer, vanilla: f32) -> f32 {
        let scoping = matches!(player.using, Some((UseItem::Spyglass, _)));
        if scoping && self.camera_type.is_first_person() {
            return vanilla;
        }
        let level = |id| (self.potions.effects.get(id)).map_or(0, |e| e.amplifier + 1);
        let doing = Doing {
            flying: player.flying,
            sprinting: self.player.as_ref().is_some_and(|p| p.sprinting),
            speed: level("speed"),
            slowness: level("slowness"),
            bow: match player.using {
                Some((UseItem::Bow, ticks)) => Some(ticks),
                _ => None,
            },
        };
        fov::modifier(&doing).map_or(vanilla, |modifier| {
            1.0 + (modifier - 1.0) * self.fov_effect_scale()
        })
    }

    /// The fluid at `camera` as the field of view sees it.
    pub(super) fn vision_fov_fluid(&self, camera: [f64; 3]) -> CameraFluid {
        match self.camera_fluid(camera) {
            CameraFluid::Water if fov::dry() => CameraFluid::None,
            fluid => fluid,
        }
    }
}
