//! Where Freelook, Freecam and Inventory Move (`vision_mods::looking`, `vision_mods::inventory_move`)
//! reach the camera and the player's keys.
use super::{Game, Screen};
use horizon_client::{actions::Action, camera::Camera, hud::HudBatch, sprint::Keys};
use std::cell::RefCell;
use std::time::Instant;
use vision_client::mods::{inventory_move, looking};
use vision_client::vision_replay::{
    camera::Pose,
    fly::{Fly, Held, Speed},
};

#[derive(Default)]
struct Free {
    fly: Option<Fly>,
    last: Option<Instant>,
    /// Where it took off: another world ends it.
    level: Option<horizon_core::LevelKey>,
    hypixel: bool,
}

thread_local! {
    static FREE: RefCell<Free> = RefCell::default();
}

/// How far behind the player the free camera starts, where there is room.
const START: f64 = 2.5;

/// `blocks` a second as the replay's camera counts it.
fn speed(blocks: f32) -> Speed {
    let plain = Speed::default();
    let mut speed = plain;
    // One step changes it by a tenth of the default.
    speed.change((blocks / plain.blocks_per_second() as f32 - 1.0) * 10.0);
    speed
}

impl Game<'_> {
    /// A frame begins: the keys of both, and the free camera's way.
    pub(in crate::game) fn vision_free_frame(&mut self) {
        let hypixel = self.vision_hypixel() || self.hypixel.connected;
        // Before anything of this frame asks whether they are on.
        vision_client::vision_config::refuse(if hypixel { vision_client::mods::NOT_ON_HYPIXEL } else { &[] });
        vision_client::vision_config::warn(if hypixel { vision_client::mods::UNSURE_ON_HYPIXEL } else { &[] });
        if inventory_move::server(hypixel) {
            super::vision_hub::with(|v| v.tell("Inventory Move", inventory_move::REFUSED));
        }
        let joined = FREE.with_borrow_mut(|free| !std::mem::replace(&mut free.hypixel, hypixel) && hypixel);
        if joined && vision_client::mods::tnt_counter::TNT_COUNTER.get().enabled {
            super::vision_hub::with(|v| v.tell("TNT Counter", vision_client::mods::WARNING));
        }
        let here = self.player.is_some()
            && self.title.is_none()
            && self.sleeping.is_none()
            && self.death_time().is_none()
            && self.screen != Screen::Dead
            && self.spectated_camera_snapshot().is_none()
            && !self.replay.playing();
        let level = here.then(|| self.level_key());
        let (seconds, moved) = FREE.with_borrow_mut(|free| {
            let now = Instant::now();
            let seconds = free.last.replace(now).map_or(0.0, |last| (now - last).as_secs_f64());
            let moved = free.fly.is_some() && free.level != level;
            (seconds.min(0.25), moved)
        });
        if !here || moved {
            looking::land();
        }
        looking::frame(here && !hypixel, seconds as f32);
        if !looking::flies() {
            FREE.with_borrow_mut(|free| free.fly = None);
            return;
        }
        // Nothing of what the keys do here is the player's.
        (self.left, self.right) = (false, false);
        let held = |action| self.screen == Screen::Playing && self.keys.held(action);
        let held = Held {
            forward: held(Action::Forward),
            back: held(Action::Back),
            left: held(Action::Left),
            right: held(Action::Right),
            up: held(Action::Jump),
            down: held(Action::Sneak),
            boost: held(Action::Sprint),
            ..Held::default()
        };
        let (eye, yaw, pitch) = (self.view.position, self.view.y_rot, self.view.x_rot);
        // A little behind the player, or it would start inside their head.
        let back = self.view.forwards.map(|v| f64::from(v) * -START);
        let way = self.vision_free_way(eye, back, 0.2);
        let at = [eye[0] + way[0], eye[1] + way[1], eye[2] + way[2]];
        let speed = speed(looking::FREECAM.get().speed);
        FREE.with_borrow_mut(|free| {
            let fly = free.fly.get_or_insert_with(|| Fly::from(Pose::new(at, yaw, pitch)));
            free.level = level;
            fly.advance(held, speed, seconds, |_, way| way);
        });
    }

    /// The mouse turns the view by this. Whether one of them took it.
    pub(super) fn vision_free_turns(&self, x: f64, y: f64) -> bool {
        if looking::flies() {
            FREE.with_borrow_mut(|free| {
                if let Some(fly) = &mut free.fly {
                    fly.look(x as f32, y as f32, 0.15);
                }
            });
            return true;
        }
        looking::turned(x, y, self.pitch)
    }

    /// The camera of this frame, where the player's own stands.
    pub(super) fn vision_free_view(&self, view: &mut Camera) {
        FREE.with_borrow(|free| {
            if let Some(fly) = free.fly.as_ref().filter(|_| looking::flies()) {
                let pose = fly.pose;
                view.position = [pose.x, pose.y, pose.z];
                view.set_rotation(pose.yaw, pose.pitch);
                view.detached = true;
            }
        });
    }

    /// What moves the player this tick: nothing while the camera flies, and their own keys too
    /// while a menu is open and Inventory Move lets them.
    pub(in crate::game) fn vision_free_keys(&mut self, mut keys: Keys, playing: bool) -> Keys {
        if looking::flies() {
            return Keys::default();
        }
        if playing {
            return keys;
        }
        let menu = matches!(self.screen, Screen::Inventory | Screen::Creative);
        let typing = self.text_field_focused();
        let Some((jump, sneak)) = inventory_move::moves(menu, typing) else {
            return keys;
        };
        let held = |action: Action| action.key().is_some_and(|key| self.vision_key_is_down(key));
        keys.forward = held(Action::Forward);
        keys.backward = held(Action::Back);
        keys.left = held(Action::Left);
        keys.right = held(Action::Right);
        keys.sprint = held(Action::Sprint);
        keys.jump = jump && held(Action::Jump);
        keys.shift = sneak && held(Action::Sneak);
        keys
    }

    pub(super) fn draw_vision_free(&self, batch: &mut HudBatch) {
        if !looking::flies() || !looking::FREECAM.get().says {
            return;
        }
        let (atlas, text) = (&self.gui.atlas, "Freecam");
        let x = ((batch.width - HudBatch::text_width(atlas, text)) / 2.0).floor();
        // Over the hotbar, where neither a compass nor a boss's bar is.
        batch.text(atlas, text, x, batch.height - 62.0, 0xFFFF_FFFF, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_flies_as_fast_as_it_says() {
        for blocks in [1.0, 11.0, 40.0] {
            assert!((speed(blocks).blocks_per_second() - f64::from(blocks)).abs() < 0.2, "{blocks}");
        }
    }
}
