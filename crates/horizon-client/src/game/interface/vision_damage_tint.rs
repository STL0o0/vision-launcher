//! What Vision's damage tint (`vision_mods::damage_tint`) goes by: what hurt an entity.
use super::Game;
use horizon_protocol::packets::play::DamageEvent;
use vision_client::mods::damage_tint::{self, Hit, Kind};

/// How many ticks after a hit its critical hit's sparks may come.
const CRIT_WITHIN: i32 = 1;

impl Game<'_> {
    /// `ClientPacketListener.handleDamageEvent`: remembers what kind of damage it was.
    pub(in crate::game) fn vision_hurt_by(&mut self, hit: &DamageEvent) {
        if !damage_tint::by_kind() {
            return;
        }
        let Some(remote) = self.remote.as_ref() else {
            return;
        };
        let registries = &remote.registries;
        let name = registries
            .name("minecraft:damage_type", hit.source_type)
            .unwrap_or_default();
        let catalog = &self.health_resources.damage;
        let of = catalog.id(name);
        let direct = hit.direct.and_then(|id| u32::try_from(id).ok());
        let me = u32::try_from(remote.entity_id).ok();
        let kind = Kind::of(&Hit {
            damage: name,
            tagged: &|tag| of.is_some_and(|id| catalog.in_tag(id, tag)),
            projectile: direct.is_some_and(|id| self.vision_is_projectile(id)),
            living: direct.is_some()
                && hit.direct == hit.cause
                && (direct == me || self.mobs.iter().any(|m| Some(m.id) == direct)),
        });
        let tick = self.own_tick_count().unwrap_or(0);
        self.vision_set_hurt_by(hit.id, |by| *by = (kind as u8, tick));
    }

    /// Critical hit sparks from an entity that was just hurt.
    pub(in crate::game) fn vision_crit(&mut self, id: i32) {
        if !damage_tint::by_kind() {
            return;
        }
        let tick = self.own_tick_count().unwrap_or(0);
        self.vision_set_hurt_by(id, |by| {
            if by.0 != Kind::Mace as u8 && (0..=CRIT_WITHIN).contains(&tick.wrapping_sub(by.1)) {
                by.0 = Kind::Crit as u8;
            }
        });
    }

    fn vision_is_projectile(&self, id: u32) -> bool {
        self.creatures.projectiles.iter().any(|p| p.id == id)
            || self.tridents.iter().any(|t| t.id == id)
            || self.potions.thrown.iter().any(|t| t.id == id)
            || self.rockets.iter().any(|r| r.id == id)
    }

    fn vision_set_hurt_by(&mut self, id: i32, change: impl FnOnce(&mut (u8, i32))) {
        if self.remote.as_ref().is_some_and(|r| r.entity_id == id) {
            if let Some(m) = self.player_model.as_mut() {
                change(&mut m.extra.hurt_by);
            }
        } else if let Some(m) = self.mob_index.get_mut(&mut self.mobs, id as u32) {
            change(&mut m.extra.hurt_by);
        } else if let Some(d) = self.remote_dragon_mut(id) {
            change(&mut d.hurt_by);
        }
    }
}
