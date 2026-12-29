//! The player's HUD while the game runs: what happened between two frames, and the editor.
use crate::{Mode, Vision};
use horizon_client_render::{
    hud::{HudAtlas, HudBatch, rgba},
    keybinds,
};
use std::time::Instant;
use vision_hud::{
    Facts, Happened, Host, LAYER, Set, Stack, Stage, When, canvas::Rect, paper::Turn,
};

/// What happened while the HUD isn't drawn is forgotten past this many.
const MOST: usize = 4096;

/// The HUD as it plays.
#[derive(Default)]
pub(crate) struct Play {
    pub stage: Stage,
    frames: vision_hud::frames::Frames,
    last: Option<Instant>,
    lows: bool,
    happened: Vec<(f64, Happened)>,
    /// The world the player lives in: its server's address, empty for one of their own.
    world: Option<String>,
    /// Every HUD is hidden by its key.
    pub hidden: bool,
    /// Not drawn for now, to see what they cost.
    pub muted: bool,
    /// Where the pointer was over the HUD, and when.
    pointer: Option<(f64, (f32, f32))>,
}

impl Play {
    /// Notes the end of a frame.
    fn frame(&mut self) {
        let now = Instant::now();
        if let Some(last) = self.last.replace(now) {
            let nanos = now.duration_since(last).as_nanos() as u64;
            self.frames.frame(nanos, self.lows);
        }
    }

    pub fn happen(&mut self, now: f64, what: Happened) {
        if let (Happened::Moved(x, y), Some((at, Happened::Moved(px, py)))) =
            (&what, self.happened.last_mut())
        {
            // A mouse says so a thousand times a second.
            (*at, *px, *py) = (now, *px + x, *py + y);
        } else if self.happened.len() < MOST {
            self.happened.push((now, what));
        }
    }

    /// Says when the player comes to another world or loses this one.
    pub fn lives_in(&mut self, now: f64, world: Option<&str>) {
        if self.world.as_deref() == world {
            return;
        }
        if self.world.is_some() {
            self.happen(now, Happened::Left);
        }
        if world.is_some() {
            self.happen(now, Happened::Joined);
        }
        self.world = world.map(Into::into);
    }

    /// A button went down at the pointer. Whether a HUD took it.
    pub fn press(&mut self, now: f64) -> bool {
        // Not when the HUD wasn't drawn just now: then the pointer isn't there any more either.
        let at = self.pointer.filter(|(when, _)| now - when < 0.25);
        at.is_some_and(|(_, at)| self.stage.press(at))
    }

    /// Adds what only shows over time to what the game knows now.
    fn fill(&mut self, facts: &mut Facts, now: f64) {
        facts.now = now;
        self.pointer = facts.pointer.map(|at| (now, at));
        if Stage::wants("media") || Stage::wants("lyrics") {
            facts.media = vision_hud::media::now();
        }
        facts.frames = self.frames.now;
        facts.happened = std::mem::take(&mut self.happened);
    }
}

/// A host for where there is no world to take anything from.
pub(crate) struct Nowhere;

impl Host for Nowhere {
    fn item(&mut self, _: &mut HudBatch, _: &HudAtlas, _: &Stack, _: (f32, f32), _: f32, _: bool) {}
    fn player(&mut self, _: &mut HudBatch, _: &HudAtlas, _: Rect, _: Turn) -> bool {
        false
    }
    fn sound(&mut self, _: &str, _: f32, _: f32) {}
}

/// Whether the player has any HUD, so that what they show is worth collecting.
pub fn has_huds() -> bool {
    !LAYER.pieces().is_empty()
}

/// Something the HUD may count.
pub fn happen(what: Happened) {
    if has_huds() {
        crate::known(|v| {
            let now = v.now();
            v.play.happen(now, what);
        });
    }
}

/// A frame reached the screen.
pub fn frame() {
    let huds = has_huds();
    crate::known(|v| {
        if huds {
            v.play.frame();
        }
        v.slow_frame();
    });
}

impl Vision {
    /// Draws the player's HUD over the game's. While it is edited the editor does it.
    pub fn hud(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        mut facts: Facts,
        host: &mut dyn Host,
        when: When,
    ) {
        if self.mode == Mode::Editor || self.play.hidden || self.play.muted {
            return;
        }
        let now = self.now();
        self.keys(&mut facts);
        self.play.fill(&mut facts, now);
        self.play.lows = self.play.stage.wants_lows();
        self.play.stage.draw(batch, atlas, &facts, host, when);
    }

    /// The keys held, for the widgets with keys of their own.
    fn keys(&self, facts: &mut Facts) {
        let pieces = LAYER.pieces();
        let own = pieces.iter().filter(|p| p.kind.id == "keystrokes");
        let binds: Vec<_> = own.map(|p| Set(&p.state().values).keys("bind")).collect();
        if binds.is_empty() {
            return;
        }
        facts.down = self.held.iter().cloned().collect();
        facts.modifiers = self.modifiers;
        for key in binds.into_iter().flat_map(|bind| bind.keys) {
            let name = keybinds::display_name(&key).plain();
            facts.names.push((key, name));
        }
    }

    /// The HUD as the editor shows it: over a darker game, with made-up facts where it has to.
    pub(crate) fn staged(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        facts: &mut Facts,
        host: &mut dyn Host,
    ) {
        let now = self.now();
        let shown = ((now - self.since) / 0.2).clamp(0.0, 1.0) as f32;
        let ink = rgba(0, 0, 0, (shown * 64.0) as u8);
        batch.fill(atlas, 0.0, 0.0, batch.width, batch.height, ink);
        self.keys(facts);
        self.play.fill(facts, now);
        facts.editing = true;
        self.play
            .stage
            .draw(batch, atlas, facts, host, When::default());
    }
}
