//! What stands over things in the world: the time of burning TNT and how good a horse is
//! (`vision_mods::tnt_counter`, `vision_mods::horse_info`).
use super::{Game, names::NAME_TAG_UNIT};
use horizon_client::{hud::HudBatch, mesher::Vertex, text::Text};
use vision_client::mods::{
    horse_info::{self, HORSE_INFO},
    tnt_counter::{self, TNT_COUNTER},
    waypoints,
};

/// Farther than this a text is drawn as big as here.
const NEAR: f64 = 12.0;

impl Game<'_> {
    /// A frame begins: which world's waypoints there are, and the key for a new one.
    pub(in crate::game) fn vision_waypoints_frame(&mut self) {
        let here = match (&self.player, self.vision_world().is_some()) {
            (Some(player), true) => {
                let world = match self.server_joined() {
                    Some(address) => format!("server-{}", address.to_ascii_lowercase()),
                    None => format!("world-{}", vision_client::PREFERENCES.get().last_world),
                };
                let at = player.position;
                waypoints::Here {
                    world,
                    dimension: self.dim.id().into(),
                    at: [at.x, at.y, at.z],
                }
            }
            _ => waypoints::Here::default(),
        };
        let folder = Self::options_path().parent().map(|f| f.join("vision").join("waypoints"));
        let pressed = waypoints::frame(&folder.unwrap_or_default(), here);
        if pressed && self.screen == super::Screen::Playing {
            self.open_vision(vision_client::Vision::new_waypoint);
        }
    }

    /// A line over `at`, seen through walls. It stays readable far away.
    pub(super) fn vision_mark(&mut self, at: glam::DVec3, lines: Vec<Text>, out: &mut Vec<Vertex>) {
        let unit = NAME_TAG_UNIT * (at.length() / NEAR).max(1.0) as f32;
        let last = lines.len().saturating_sub(1);
        let lines: Vec<(Text, f64)> = lines
            .into_iter()
            .enumerate()
            .map(|(i, line)| (line, f64::from(unit) * 10.0 * (last - i) as f64))
            .collect();
        let patches = self.name_tag_quads(at, &lines, 0xFF, true, 2, 0, unit, out);
        self.map_patches.extend(patches);
    }

    pub(super) fn vision_marks_draw(&mut self, camera: glam::DVec3, alpha: f64, out: &mut Vec<Vertex>) {
        if self.ui.hide_gui || self.player.is_none() {
            return;
        }
        for mark in waypoints::marks() {
            let to = glam::DVec3::from_array(mark.at) - camera;
            let far = to.length().max(0.01);
            // Never drawn past this, where the world ends.
            let at = to * (far.min(60.0) / far);
            let mut lines = vec![Text::colored(mark.name, mark.colour & 0xFF_FFFF)];
            lines.extend(mark.far.map(Text::literal));
            self.vision_mark(at, lines, out);
        }
        let set = TNT_COUNTER.get();
        if set.enabled && set.fuse {
            let marks: Vec<(glam::DVec3, String, u32)> = self
                .tnts
                .iter()
                .filter_map(|tnt| {
                    let (from, to) = (tnt.previous, tnt.position);
                    let way = |a: f64, b: f64| a + (b - a) * alpha;
                    let at = glam::DVec3::new(way(from.x, to.x), way(from.y, to.y) + 1.25, way(from.z, to.z));
                    let at = at - camera;
                    let (text, ink) = tnt_counter::says(tnt.fuse as f32 - alpha as f32 + 1.0);
                    (at.length() <= f64::from(set.range)).then_some((at, text, ink))
                })
                .collect();
            for (at, text, ink) in marks {
                self.vision_mark(at, vec![Text::colored(text, ink & 0xFF_FFFF)], out);
            }
        }
        let set = HORSE_INFO.get();
        if set.enabled && set.overhead {
            let mine = self.mount_index();
            let near: Vec<(glam::DVec3, horse_info::Steed, bool)> = (0..self.mobs.len())
                .filter_map(|index| {
                    let steed = self.vision_steed(index)?;
                    let m = &self.mobs[index];
                    let at = super::names::name_tag_at(m, alpha) - camera;
                    (at.length() <= f64::from(set.range)).then_some((at, steed, mine == Some(index)))
                })
                .collect();
            let speeds: Vec<f64> = near.iter().map(|(_, steed, _)| steed.speed).collect();
            let best = horse_info::fastest(&speeds);
            for ((at, steed, mine), best) in near.into_iter().zip(best) {
                // The one that is ridden counts, but a text in the rider's face helps nobody.
                if mine {
                    continue;
                }
                let best = best && set.fastest && speeds.len() > 1;
                let ink = if best { set.fastest_ink.now() & 0xFF_FFFF } else { 0xFF_FFFF };
                let mut lines = Vec::new();
                if best {
                    lines.push(Text::colored("Fastest", ink));
                }
                lines.push(Text::colored(horse_info::short(steed), ink));
                self.vision_mark(at + glam::DVec3::Y * 0.35, lines, out);
            }
        }
    }

    /// How much TNT burns near the player.
    pub(super) fn draw_vision_tnt(&self, batch: &mut HudBatch) {
        let set = TNT_COUNTER.get();
        let Some(player) = self.player.as_ref().filter(|_| set.enabled && set.count) else {
            return;
        };
        let me = player.position;
        let near = |tnt: &&super::tnt::PrimedTnt| {
            let (x, y, z) = (tnt.position.x - me.x, tnt.position.y - me.y, tnt.position.z - me.z);
            x * x + y * y + z * z <= f64::from(set.range * set.range)
        };
        let many = self.tnts.iter().filter(near).count();
        if many == 0 {
            return;
        }
        let text = tnt_counter::counted(many);
        let atlas = &self.gui.atlas;
        let wide = HudBatch::text_width(atlas, &text);
        let (x, y) = tnt_counter::place(set.corner, (batch.width, batch.height), wide);
        batch.text(atlas, &text, x, y, super::vision_pvp::turned(set.ink.now()), true);
    }
}
