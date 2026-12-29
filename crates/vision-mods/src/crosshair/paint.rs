//! The crosshair into the game's batch.
use super::{Bar, Drawn, Mix, Piece, Quad, Sprite};
use horizon_client_render::hud::{Blend, HudAtlas, HudBatch, Rect};

impl Mix {
    fn blend(mix: Option<Self>) -> Blend {
        match mix {
            None => Blend::Alpha,
            Some(Mix::Invert) => Blend::Invert,
            Some(Mix::Additive) => Blend::AlphaAdd,
            Some(Mix::Subtract) => Blend::AlphaSubtract,
            Some(Mix::Multiply) => Blend::Multiply,
            Some(Mix::Screen) => Blend::Screen,
            Some(Mix::Darken) => Blend::Darken,
            Some(Mix::Lighten) => Blend::Lighten,
        }
    }
}

/// The batch's own packing.
fn ink(argb: u32) -> u32 {
    horizon_client_render::hud_layout::abgr(argb)
}

/// `quads` are in the window's pixels, `gui` of which are one of the batch's.
pub fn quads(batch: &mut HudBatch, atlas: &HudAtlas, gui: f32, quads: &[Quad]) {
    for quad in quads {
        let start = batch.vertices.len();
        let corners = quad.corners.map(|[x, y]| [x / gui, y / gui]);
        batch.fill_quad(atlas, corners, ink(quad.argb));
        batch.blend_since(start, Mix::blend(quad.mix));
    }
}

fn picture(batch: &mut HudBatch, rect: [f32; 4], uv: Rect, gui: f32, argb: u32, mix: Option<Mix>) {
    let start = batch.vertices.len();
    let [x, y, w, h] = rect.map(|v| v / gui);
    batch.rect_uv(x, y, w, h, uv, ink(argb));
    batch.blend_since(start, Mix::blend(mix));
}

pub fn sprite(batch: &mut HudBatch, atlas: &HudAtlas, gui: f32, sprite: &Sprite) {
    if let Some(uv) = atlas.sprite_or_missing("gui/sprites/hud/crosshair") {
        picture(batch, sprite.rect, uv, gui, sprite.argb, sprite.mix);
    }
}

pub fn drawn(batch: &mut HudBatch, atlas: &HudAtlas, gui: f32, drawn: &Drawn) {
    quads(batch, atlas, gui, &drawn.quads);
    if let Some(own) = &drawn.sprite {
        sprite(batch, atlas, gui, own);
    }
}

pub fn bars(batch: &mut HudBatch, atlas: &HudAtlas, gui: f32, bars: &[Bar]) {
    for bar in bars {
        let name = match bar.piece {
            Piece::Full => "gui/sprites/hud/crosshair_attack_indicator_full",
            Piece::Background => "gui/sprites/hud/crosshair_attack_indicator_background",
            Piece::Progress(_) => "gui/sprites/hud/crosshair_attack_indicator_progress",
        };
        let Some(mut uv) = atlas.sprite_or_missing(name) else {
            continue;
        };
        if let Piece::Progress(w) = bar.piece {
            uv.u1 = uv.u0 + (uv.u1 - uv.u0) * w as f32 / 16.0;
        }
        picture(batch, bar.rect, uv, gui, bar.argb, bar.mix);
    }
}
