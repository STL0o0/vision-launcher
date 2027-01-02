//! Where Apple Skin, Horse Info, Shield Fixes, the Crystal Optimizer and the Exploit Preventer
//! (`crates/vision-mods`) reach the game.
use super::Game;
use crate::game::dragon::Crystal;
use horizon_client::{
    creative::Names,
    hud::HudBatch,
    hud_layout::{Blend, GuiDraw},
    items::ItemStack,
    mobs::{Species, equine},
    scoreboard,
    text::{AQUA, Text},
};
use horizon_core::nbt::Tag;
use serde_json::Value;
use std::{cell::RefCell, sync::Arc, time::Instant};
use vision_client::mods::{
    apple_skin::{self, APPLE_SKIN},
    crystal_optimizer, exploit_preventer,
    horse_info::{self, HORSE_INFO, Steed},
    shield_fixes,
};

thread_local! {
    /// Crystals the player hit, until the server says that they are gone or it takes too long.
    static HIT: RefCell<Vec<(Crystal, Instant)>> = const { RefCell::new(Vec::new()) };
}

/// `0xAARRGGBB` with its bytes as the batch has them.
pub(super) fn turned(argb: u32) -> u32 {
    let [a, r, g, b] = argb.to_be_bytes();
    u32::from_le_bytes([r, g, b, a])
}

/// The texts of `value` that a game without mods knows, resolved as it does; every other key
/// stays a key, and so does a key that only a mod has.
fn plainly(names: &Names, component: &Tag) -> String {
    fn without_mods(value: &mut Value, known: &dyn Fn(&str) -> bool) {
        match value {
            Value::Object(map) => {
                let strange = map
                    .get("keybind")
                    .and_then(Value::as_str)
                    .filter(|key| !known(key))
                    .map(str::to_owned);
                if let Some(key) = strange {
                    map.remove("keybind");
                    map.insert("text".into(), key.into());
                }
                map.values_mut().for_each(|value| without_mods(value, known));
            }
            Value::Array(all) => all.iter_mut().for_each(|value| without_mods(value, known)),
            _ => {}
        }
    }
    let language = names
        .fallback_language()
        .unwrap_or_else(|| Arc::new(horizon_client::lang::Language::of("en_us", [])));
    let mut value = scoreboard::tag_to_json(component);
    without_mods(&mut value, &|key| language.get(key).is_some());
    horizon_client::lang::scoped_arc(language, || scoreboard::comp_text(&value).plain())
}

impl Game<'_> {
    // ------------------------------------------------------------------ Apple Skin

    fn vision_food(&self, stack: &ItemStack) -> Option<(u32, f32)> {
        let known = self.items().get(&stack.item).and_then(|info| info.food);
        horizon_client::item_sync::food(stack, known)
    }

    /// The saturation under the hunger bar, and the bar as it would be after a bite.
    pub(super) fn vision_apple_draws(&self, food: i32, saturation: f32, w: i32, h: i32, out: &mut Vec<GuiDraw>) {
        let set = APPLE_SKIN.get();
        if !set.enabled {
            return;
        }
        let (right, top) = (w / 2 + 91, h - 39);
        let line = |points: f32, alpha: f32, out: &mut Vec<GuiDraw>| {
            let wide = (points * 81.0 / 20.0).round() as i32;
            if set.saturation && wide > 0 {
                out.push(GuiDraw::Fill {
                    x0: right - wide,
                    y0: top + 9,
                    x1: right,
                    y1: top + 10,
                    color: ((alpha * 255.0) as u32) << 24 | apple_skin::GOLD,
                });
            }
        };
        let held = [self.held(), self.offhand.as_ref()].into_iter().flatten();
        let bite = held.filter_map(|stack| self.vision_food(stack)).find(|bite| bite.0 > 0);
        if let Some(bite) = bite.filter(|_| set.preview && food < 20) {
            let (then, saturated) = apple_skin::after(food, saturation, bite);
            let alpha = apple_skin::blink(self.started.elapsed().as_secs_f64());
            line(saturated, alpha * 0.8, out);
            for n in food / 2..(then + 1) / 2 {
                let sprite = if n * 2 + 1 == then { "hud/food_half" } else { "hud/food_full" };
                out.push(GuiDraw::Sprite {
                    sprite: sprite.into(),
                    x: right - n * 8 - 9,
                    y: top,
                    w: 9,
                    h: 9,
                    region: None,
                    color: ((alpha * 255.0) as u32) << 24 | 0xFF_FFFF,
                    blend: Blend::Textured,
                });
            }
        }
        line(saturation, 1.0, out);
    }

    /// What a food's description ends with.
    pub(in crate::game) fn vision_food_line(&self, stack: &ItemStack) -> Option<(Text, u32)> {
        let says = apple_skin::says(self.vision_food(stack)?)?;
        Some((Text::colored(says, AQUA), u32::MAX))
    }

    // ------------------------------------------------------------------ Horse Info

    pub(super) fn vision_steed(&self, index: usize) -> Option<Steed> {
        let m = self.mobs.get(index).filter(|m| equine::is_equine(m.species()))?;
        let jumps = !matches!(m.species(), Species::Llama | Species::TraderLlama);
        Some(Steed {
            speed: m.movement_speed(),
            jump: jumps.then_some(m.attrs.jump_strength),
            health: m.health,
            most: m.attrs.max_health as f32,
        })
    }

    pub(super) fn draw_vision_steed(&self, batch: &mut HudBatch) {
        let set = HORSE_INFO.get();
        if !set.enabled || self.player.is_none() {
            return;
        }
        let atlas = &self.gui.atlas;
        if let Some(index) = self.mount_index() {
            if let Some(steed) = self.vision_steed(index).filter(|_| set.riding) {
                let lines = horse_info::lines(steed);
                // Past the hotbar and the off hand's slot.
                let x = (batch.width / 2.0).floor() + 126.0;
                let mut y = batch.height - 4.0 - 10.0 * lines.len() as f32;
                for (text, colour) in lines {
                    batch.text(atlas, &text, x, y, turned(colour), true);
                    y += 10.0;
                }
            }
            return;
        }
        let seen = if set.looking { self.mob_hit() } else { None };
        if let Some(steed) = seen.and_then(|(index, ..)| self.vision_steed(index)) {
            let mut y = (batch.height / 2.0).floor() + 14.0;
            for (text, colour) in horse_info::lines(steed) {
                let x = ((batch.width - HudBatch::text_width(atlas, &text)) / 2.0).floor();
                batch.text(atlas, &text, x, y, turned(colour), true);
                y += 10.0;
            }
        }
    }

    // ------------------------------------------------------------------ Shield Fixes

    /// The sound a server sent, as it should have been. `at` is where, or `emitter` whose it is.
    pub(in crate::game) fn vision_shield_sound(&self, name: String, at: [f64; 3], emitter: Option<u32>) -> String {
        if !name.contains("player.hurt") {
            return name;
        }
        let whose = self.mobs.iter().find(|m| match emitter {
            Some(id) => m.id == id,
            None => {
                let away = [m.position.x - at[0], m.position.y - at[1], m.position.z - at[2]];
                m.kind.id.trim_start_matches("minecraft:") == "player"
                    && away.iter().all(|d| d.abs() < 1.0)
            }
        });
        let Some(m) = whose.filter(|m| m.extra.use_animation == horizon_core::use_animation::UseAnimation::Block)
        else {
            return name;
        };
        // It starts at ten when the server says that they were hurt.
        let hurt = m.hurt_time >= 9;
        shield_fixes::sound(&name, m.extra.using_item, hurt).map_or(name, str::to_owned)
    }

    // ------------------------------------------------------------------ Crystal Optimizer

    /// The player hit entity `id` on a server.
    pub(in crate::game) fn vision_crystal_hit(&mut self, id: i32) {
        let Some(at) = self.crystals.iter().position(|c| c.id as i32 == id) else {
            return;
        };
        let damage = self.own_attribute("minecraft:attack_damage").unwrap_or(1.0);
        if crystal_optimizer::breaks(damage as f32) {
            let crystal = self.crystals.remove(at);
            HIT.with_borrow_mut(|all| all.push((crystal, Instant::now())));
        }
    }

    /// Shows the crystals that are still there after all.
    pub(super) fn vision_crystals_frame(&mut self) {
        if HIT.with_borrow(Vec::is_empty) {
            return;
        }
        let patience = crystal_optimizer::patience(self.own_latency().map(i64::from));
        let late = HIT.with_borrow_mut(|all| {
            let (late, soon) = std::mem::take(all).into_iter().partition(|(_, since)| since.elapsed() >= patience);
            *all = soon;
            late
        });
        let late: Vec<(Crystal, Instant)> = late;
        for (crystal, _) in late {
            let id = crystal.id;
            // The server says so when an entity is gone.
            let known = self.remote.as_ref().is_some_and(|r| r.entities.contains_key(&(id as i32)));
            if known && self.crystals.iter().all(|c| c.id != id) {
                self.crystals.push(crystal);
            }
        }
    }

    // ------------------------------------------------------------------ Exploit Preventer

    /// The lines of a sign's side as a game without mods reads them, when a server opens it.
    pub(super) fn vision_sign_lines(&self, side: &crate::signs::SignText) -> [String; 4] {
        if self.remote.is_none() || !exploit_preventer::texts() {
            return side.lines.clone();
        }
        std::array::from_fn(|i| {
            let saved = side.saved[i].as_ref().filter(|saved| saved.text == side.lines[i]);
            saved.map_or_else(|| side.lines[i].clone(), |saved| plainly(&self.pack.names, &saved.component))
        })
    }

    /// The name of an item a server put into the anvil, as a game without mods reads it.
    pub(in crate::game) fn vision_anvil_name(&self, stack: &ItemStack) -> Option<String> {
        if self.remote.is_none() || !exploit_preventer::texts() {
            return None;
        }
        let name = stack.data()?.custom_name.as_ref()?;
        Some(plainly(&self.pack.names, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_only_hears_what_a_game_without_mods_knows() {
        let language = |entries: &[(&str, &str)]| {
            let entries = entries.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned()));
            horizon_client::lang::Language::of("en_us", entries)
        };
        let text = |key: &str, value: &str| Tag::compound([(key, Tag::String(value.into()))]);
        let mine = language(&[("spy.name", "Spy is installed")]);
        horizon_client::lang::scoped(mine, || {
            let spied = text("translate", "spy.name");
            let shown = scoreboard::comp_text(&scoreboard::tag_to_json(&spied)).plain();
            assert_eq!(shown, "Spy is installed", "what the player sees");
            let names = Names::default();
            assert_eq!(plainly(&names, &spied), "spy.name");
            assert_eq!(plainly(&names, &text("keybind", "key.spy.menu")), "key.spy.menu");
            let inside = Tag::compound([
                ("text", Tag::String("a ".into())),
                ("extra", Tag::List([spied].into_iter().collect())),
            ]);
            assert_eq!(plainly(&names, &inside), "a spy.name");
        });
    }
}
