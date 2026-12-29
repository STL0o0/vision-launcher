//! The crosshair of Vision's own (`vision_mods::crosshair`) and its attack indicator, in the place
//! of the game's.
use super::{Game, commands::Target as Named};
use horizon_client::{hud::HudBatch, hud_layout::GuiDraw, items::ItemStack};
use horizon_core::use_animation::UseAnimation;
use mod_api::CrosshairTarget;
use vision_client::crosshair::{
    self, Bar, CROSSHAIR, Creature, Drawn, Frame, Held, Indicator, IndicatorNow, Target, Using,
    View, Which, paint,
};

impl Game<'_> {
    /// Whether the debug screen's axes are Vision's, and the game draws none.
    pub(super) fn vision_axes(&self) -> bool {
        CROSSHAIR.get().axes.enabled
    }

    fn vision_view(batch: &HudBatch) -> View {
        View {
            screen: [batch.width * batch.scale, batch.height * batch.scale],
            gui: batch.scale,
        }
    }

    /// What Vision draws at the middle of the screen, or `None` while the player changed nothing
    /// there. `shown`: the game would draw its own.
    pub(super) fn vision_crosshair(&self, batch: &HudBatch, shown: bool) -> Option<Drawn> {
        let all = CROSSHAIR.get();
        if !all.is_on() || self.overlay_holds_view() {
            return None;
        }
        // Only looked for when it makes a difference.
        let looks = [Which::Friendly, Which::Enemy]
            .into_iter()
            .any(|w| all.general.enabled && all.profile(w).enabled);
        let speed = self.main_hand_attack_speed();
        Some(crosshair::draw(&Frame {
            view: Self::vision_view(batch),
            shown,
            first_person: self.camera_type.is_first_person() || Self::vision_old_crosshair(),
            mirrored: self.camera_type.is_mirrored(),
            debug_screen: self.debug,
            debug_axes: self.debug_crosshair(),
            spectating: self.spectator(),
            elytra: self.armor[1]
                .as_ref()
                .is_some_and(|chest| &*chest.item == "minecraft:elytra"),
            yaw: self.yaw,
            pitch: self.pitch,
            target: if looks {
                self.vision_target()
            } else {
                Target::Other
            },
            bow: match self.vision_using() {
                Some(Using::Bow(ticks, _)) => Some(ticks),
                _ => None,
            },
            strength: self.hand_strength.scale(0.0, speed),
            health: self.player.as_ref()?.health.health(),
        }))
    }

    /// The entity the player looks at, as friend or enemy.
    fn vision_target(&self) -> Target {
        let named = match self.crosshair_target() {
            Some(CrosshairTarget::Entity { entity, .. }) => self.native_entity_read_target(entity),
            _ => None,
        };
        let id = match named {
            Some(Named::Mob(id)) => id,
            Some(Named::Dragon(_)) => return Target::of(Creature::Monster, None, None),
            _ => return Target::Other,
        };
        let Some(mob) = self.mobs.iter().find(|m| m.id == id) else {
            return Target::Other;
        };
        let (own, team) = (self.player_team(), self.mob_team(id));
        let unseen = horizon_client::scoreboard::invisible_to(
            team,
            own,
            self.spectator(),
            mob.is_invisible(),
        );
        if unseen {
            return Target::Other;
        }
        let creature = match (mob.kind.id.trim_start_matches("minecraft:"), mob.category()) {
            ("player", _) => Creature::Player,
            (_, "monster") => Creature::Monster,
            (_, "misc") => Creature::OtherMob,
            _ => Creature::Animal,
        };
        let teams = own
            .zip(team)
            .map(|(mine, theirs)| (&*mine.name, &*theirs.name));
        Target::of(creature, teams, self.server_joined())
    }

    /// What the player does with the item in use, and how far.
    fn vision_using(&self) -> Option<Using> {
        let (slot, ticks) = self.using?;
        let (stack, ticks) = (self.stack_in(slot)?, ticks as f32);
        Some(match self.item_use_animation(stack) {
            UseAnimation::Bow => Using::Bow(ticks, 20.0),
            UseAnimation::Crossbow => {
                let random = &self.player.as_ref()?.random;
                Using::Bow(
                    ticks,
                    self.crossbow_charge_preview(stack, random).max(1) as f32,
                )
            }
            UseAnimation::Eat | UseAnimation::Drink => Using::Food(ticks, self.use_duration as f32),
            _ => return None,
        })
    }

    /// Vision's attack indicator, or `None` when it is the game's.
    pub(super) fn vision_indicator(
        &self,
        batch: &HudBatch,
        drawn: Option<&Drawn>,
        setting: u8,
        full: bool,
    ) -> Option<Vec<Bar>> {
        if !CROSSHAIR.get().indicator.enabled {
            return None;
        }
        let main = self.held();
        let partial = self.clock.fraction() as f32;
        let hands = [main, self.offhand.as_ref()];
        let cooling = hands.map(|hand| {
            hand.map_or((false, 0.0), |stack| {
                let info = self.items().get(&stack.item);
                let group = horizon_client::cooldowns::group(
                    stack,
                    info.and_then(|i| i.use_cooldown.as_ref()),
                );
                let left = self.cooldowns.percent(&group, partial);
                (&*stack.item == "minecraft:shield", left)
            })
        });
        let now = IndicatorNow {
            on: setting != 0,
            at_crosshair: setting == 1,
            held: main.map_or(Held::Other, |stack| self.vision_held(stack)),
            strength: self.hand_strength.scale(0.0, self.main_hand_attack_speed()),
            full,
            asleep: self
                .sleeping
                .is_some()
                .then_some(self.sleep_timer as f32 / 100.0),
            breaking: self.mining.as_ref().and_then(|m| m.stage()).map(u32::from),
            using: self.vision_using(),
            cooling,
            storage: main.and_then(|stack| self.vision_storage(stack)),
            wings: drawn.and_then(|d| d.wings),
        };
        Indicator::draw(Self::vision_view(batch), &now)
    }

    fn vision_held(&self, stack: &ItemStack) -> Held {
        let is = |tag: &str| self.items().item_in_tag(tag, &stack.item);
        if is("minecraft:swords") {
            Held::Sword
        } else if is("minecraft:axes") {
            Held::Axe
        } else if is("minecraft:pickaxes") || is("minecraft:shovels") || is("minecraft:hoes") {
            Held::Tool
        } else if is("minecraft:spears")
            || ["minecraft:trident", "minecraft:mace"].contains(&&*stack.item)
        {
            Held::Heavy
        } else {
            Held::Other
        }
    }

    /// How full a bundle or shulker box is.
    fn vision_storage(&self, stack: &ItemStack) -> Option<f32> {
        if horizon_client::containers::is_vanilla_shulker_box_item(&stack.item) {
            let used = stack.data().map_or(0, |d| d.container.len());
            return Some(used as f32 / 27.0);
        }
        let info = self.items().get(&stack.item)?;
        info.bundle.then(|| {
            horizon_client::bundle::Contents::of(self.items(), stack)
                .map_or(0.0, |inside| inside.weight_fraction())
        })
    }

    /// Vision's part of the crosshair's layer.
    pub(super) fn draw_vision_crosshair(
        &self,
        batch: &mut HudBatch,
        drawn: Option<&Drawn>,
        bars: Option<&[Bar]>,
    ) {
        let (gui, atlas) = (batch.scale, &self.gui.atlas);
        if let Some(drawn) = drawn {
            paint::drawn(batch, atlas, gui, drawn);
        }
        if let Some(bars) = bars.filter(|_| !drawn.is_some_and(|d| d.alone)) {
            paint::bars(batch, atlas, gui, bars);
        }
    }
}

/// Takes from the game's own `draws`, the crosshair and then its indicator, what Vision has drawn
/// in their place (`own_bars`: the indicator). A `custom` crosshair still counts on the first.
pub(super) fn make_room(
    drawn: Option<&Drawn>,
    own_bars: bool,
    custom: bool,
    draws: &mut Vec<GuiDraw>,
) {
    if own_bars || drawn.is_some_and(|d| d.alone) {
        draws.truncate(1);
    }
    let Some(drawn) = drawn else { return };
    if let Some((wings, gap)) = drawn.wings {
        for draw in draws.iter_mut().skip(1) {
            if let GuiDraw::Sprite { x, y, .. } = draw {
                *y = crosshair::below(wings, gap, [*x, *y, 16]);
            }
        }
    }
    if drawn.replaced && !custom && !draws.is_empty() {
        draws.remove(0);
    }
}
