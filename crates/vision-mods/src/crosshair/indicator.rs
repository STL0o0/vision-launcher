//! The bar under the crosshair, for more than the attack.
use super::{
    BLENDING, Bounds, CROSSHAIR, MIXES, Mix, SCALE,
    draw::{View, faded},
};
use vision_config::{Colour, Opt, settings};

settings! {
    pub struct Indicator {
        enabled: bool = false =>
            Opt::switch("Change the attack indicator").about("Your own in place of Minecraft's. For the attack cooldown the game's Attack Indicator setting still counts.").at("Attack Indicator", ""),
        preview: () = () => Opt::drawing("Preview", "indicator").at("Attack Indicator", ""),
        blending: bool = true => Opt::switch("Blending").about(BLENDING).at("Attack Indicator", "").needs("enabled"),
        blend_mode: Mix = Mix::Invert =>
            Opt::dropdown("Blend mode", Mix::CHOICES).about(MIXES).at("Attack Indicator", "").needs("enabled").needs("blending"),
        blending_color: Colour = Colour::WHITE => Opt::colour("Blending colour").at("Attack Indicator", "").needs("enabled").needs("blending"),
        color: Colour = Colour::WHITE =>
            Opt::colour("Colour").at("Attack Indicator", "").needs("enabled").only_without("blending").only_without("charge_colors"),
        charge_colors: bool = false =>
            Opt::switch("Charge colours").about("One colour while it fills up and another when it is full.").at("Attack Indicator", "Charge colours").needs("enabled"),
        charging_color: Colour = Colour::new(0xFFFF_5555) => Opt::colour("Charging").at("Attack Indicator", "Charge colours").needs("enabled").needs("charge_colors"),
        ready_color: Colour = Colour::new(0xFF55_FF55) => Opt::colour("Ready").at("Attack Indicator", "Charge colours").needs("enabled").needs("charge_colors"),
        charge_blending: bool = false =>
            Opt::switch("With blending").about("These in place of the blending colour.").at("Attack Indicator", "Charge colours").needs("enabled").needs("charge_colors"),
        offset_x: f32 = 0.0 => Opt::slider("Offset X", -64.0, 64.0).step(1.0).at("Attack Indicator", "Place").needs("enabled"),
        offset_y: f32 = 0.0 => Opt::slider("Offset Y", -64.0, 64.0).step(1.0).at("Attack Indicator", "Place").needs("enabled"),
        scale: bool = false => Opt::switch("Its own scale").about(SCALE).at("Attack Indicator", "Place").needs("enabled"),
        scale_value: f32 = 2.0 =>
            Opt::slider("Scale", 0.5, 6.0).step(0.5).about("The GUI scale it is drawn at.").at("Attack Indicator", "Place").needs("enabled").needs("scale"),
        attack: bool = true => Opt::switch("Attack cooldown").at("Attack Indicator", "Attack cooldown").needs("enabled"),
        swords: bool = true => Opt::switch("Swords").at("Attack Indicator", "Attack cooldown").needs("enabled").needs("attack"),
        axes: bool = true => Opt::switch("Axes").at("Attack Indicator", "Attack cooldown").needs("enabled").needs("attack"),
        tools: bool = true => Opt::switch("Tools").about("Pickaxes, shovels and hoes.").at("Attack Indicator", "Attack cooldown").needs("enabled").needs("attack"),
        heavy: bool = true => Opt::switch("Tridents, maces and spears").at("Attack Indicator", "Attack cooldown").needs("enabled").needs("attack"),
        other: bool = true => Opt::switch("Other items").about("All else, and an empty hand.").at("Attack Indicator", "Attack cooldown").needs("enabled").needs("attack"),
        always_ready: bool = false =>
            Opt::switch("Stay when ready").about("Keeps the full one once you can attack again, whether or not you aim at something.").at("Attack Indicator", "Attack cooldown").needs("enabled").needs("attack"),
        sleep: bool = false => Opt::switch("Falling asleep").at("Attack Indicator", "Fills with").needs("enabled"),
        block_breaking: bool = false => Opt::switch("Breaking a block").at("Attack Indicator", "Fills with").needs("enabled"),
        item_cooldown: bool = false => Opt::switch("Item cooldowns").about("Ender pearls, wind charges and the like in your hands.").at("Attack Indicator", "Fills with").needs("enabled"),
        bow_charge: bool = false => Opt::switch("Drawing a bow").about("Or loading a crossbow.").at("Attack Indicator", "Fills with").needs("enabled"),
        shield_cooldown: bool = false => Opt::switch("A disabled shield").about("How long it stays so after an axe hit it.").at("Attack Indicator", "Fills with").needs("enabled"),
        consumables: bool = false => Opt::switch("Eating and drinking").at("Attack Indicator", "Fills with").needs("enabled"),
        storage: bool = false => Opt::switch("Bundles and shulker boxes").about("How full the one in your hand is.").at("Attack Indicator", "Fills with").needs("enabled"),
    }
}

/// What is in the main hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Held {
    Sword,
    Axe,
    Tool,
    Heavy,
    #[default]
    Other,
}

/// What the player is doing with an item: the ticks so far, and those it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Using {
    Bow(f32, f32),
    Food(f32, f32),
}

/// The game as it is while the indicator is drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct IndicatorNow {
    /// The game's setting: it has one at all, and it is the one at the crosshair.
    pub on: bool,
    pub at_crosshair: bool,
    pub held: Held,
    pub strength: f32,
    /// Fully recovered, with a slow item and something alive in reach.
    pub full: bool,
    pub asleep: Option<f32>,
    /// The stage of the block being broken, 0 to 9.
    pub breaking: Option<u32>,
    pub using: Option<Using>,
    /// For each hand: whether it holds a shield, and the cooldown left (1 to 0).
    pub cooling: [(bool, f32); 2],
    pub storage: Option<f32>,
    /// Where the elytra's wings were drawn, and the gap under them.
    pub wings: Option<(Bounds, i32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Full,
    Background,
    /// The first pixels of the bar.
    Progress(u32),
}

/// One of the indicator's pictures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub piece: Piece,
    /// In the window's pixels.
    pub rect: [f32; 4],
    pub argb: u32,
    pub mix: Option<Mix>,
}

/// How far down an indicator goes to stay clear of the elytra's wings.
pub fn below([left, top, side]: Bounds, gap: i32, [x, y, size]: Bounds) -> i32 {
    let over = left < x + size && left + side > x && top < y + size && top + side > y;
    if over { y.max(top + side + gap) } else { y }
}

impl Indicator {
    fn applies(&self, held: Held) -> bool {
        match held {
            Held::Sword => self.swords,
            Held::Axe => self.axes,
            Held::Tool => self.tools,
            Held::Heavy => self.heavy,
            Held::Other => self.other,
        }
    }

    /// How full it is with something other than the attack.
    fn progress(&self, now: &IndicatorNow) -> Option<f32> {
        if let (true, Some(asleep)) = (self.sleep, now.asleep) {
            return Some(asleep.clamp(0.0, 1.0));
        }
        if let (true, Some(stage)) = (self.block_breaking, now.breaking) {
            return Some((stage + 1) as f32 / 10.0);
        }
        match now.using {
            Some(Using::Bow(ticks, all)) if self.bow_charge => return Some((ticks / all).min(1.0)),
            Some(Using::Food(ticks, all)) if self.consumables && all > 0.0 => {
                return Some((ticks / all).min(1.0));
            }
            _ => {}
        }
        for (shield, left) in now.cooling {
            if left > 0.0
                && if shield {
                    self.shield_cooldown
                } else {
                    self.item_cooldown
                }
            {
                return Some(1.0 - left);
            }
        }
        now.storage.filter(|_| self.storage)
    }

    /// What to draw in place of Minecraft's, or `None` to leave that one.
    pub fn draw(view: View, now: &IndicatorNow) -> Option<Vec<Bar>> {
        let all = CROSSHAIR.get();
        all.indicator.enabled.then(|| all.indicator.bars(view, now))
    }

    fn bars(&self, view: View, now: &IndicatorNow) -> Vec<Bar> {
        if !now.on {
            return Vec::new();
        }
        let progress = self.progress(now);
        if progress.is_none() && !(now.at_crosshair && self.attack && self.applies(now.held)) {
            return Vec::new();
        }
        let ready = now.strength >= 1.0;
        let full = progress.is_none() && (now.full || (self.always_ready && ready));
        if progress.is_none() && !full && ready {
            return Vec::new();
        }
        let factor = self.factor(view);
        let size = (16.0 * factor).round().max(1.0) as i32;
        let half = |i: usize| ((view.screen[i] / view.gui).ceil() / 2.0) as i32;
        let x = half(0) - size / 2 + self.offset_x.round() as i32;
        let y = half(1) - 7 + 16 + self.offset_y.round() as i32;
        let y = now
            .wings
            .map_or(y, |(wings, gap)| below(wings, gap, [x, y, size]));
        let at = [x as f32 * view.gui, y as f32 * view.gui];
        self.at(
            at,
            factor * view.gui,
            progress.unwrap_or(now.strength),
            full,
        )
    }

    fn factor(&self, view: View) -> f32 {
        if self.scale {
            self.scale_value / view.gui
        } else {
            1.0
        }
    }

    /// Round `centre`, `filled` 0 to 1, for the preview.
    pub fn preview(&self, centre: [f32; 2], view: View, filled: f32) -> Vec<Bar> {
        let texel = self.factor(view) * view.gui;
        let at = [
            centre[0] - 8.0 * texel + self.offset_x.round() * view.gui,
            centre[1] - 8.0 * texel + self.offset_y.round() * view.gui,
        ];
        self.at(at, texel, filled, filled >= 1.0)
    }

    fn at(&self, [x, y]: [f32; 2], texel: f32, progress: f32, full: bool) -> Vec<Bar> {
        let mix = self.blending.then_some(self.blend_mode);
        let charge = self.charge_colors && (mix.is_none() || self.charge_blending);
        let colour = match (charge, mix) {
            (true, _) if full || progress >= 1.0 => self.ready_color,
            (true, _) => self.charging_color,
            (false, Some(_)) => self.blending_color,
            (false, None) => self.color,
        };
        let bar = |piece, w: f32, h: f32| Bar {
            piece,
            rect: [x, y, w * texel, h * texel],
            argb: faded(colour.now(), mix),
            mix,
        };
        if full {
            return vec![bar(Piece::Full, 16.0, 16.0)];
        }
        let mut out = vec![bar(Piece::Background, 16.0, 4.0)];
        let filled = ((progress.clamp(0.0, 1.0) * 17.0) as u32).min(16);
        if filled > 0 {
            out.push(bar(Piece::Progress(filled), filled as f32, 4.0));
        }
        out
    }
}
