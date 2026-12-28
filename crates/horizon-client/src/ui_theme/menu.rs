//! The main menu as the opening animation leaves it: the wordmark it decoded, its sparks, and
//! buttons that come out of the same glowing blocks.
use super::*;
use crate::title::fade_vertices_since;
use std::time::Instant;

/// How long the opening takes to become the menu, in seconds.
const OPENS: f32 = 1.1;
/// How long the wordmark takes from the middle of the window to its place over the buttons.
const GLIDE: f32 = 0.75;
/// When the buttons take the pointer: most of them show by then.
const TAKES_CLICKS: f32 = 0.35;

/// How far the opening animation has turned into the menu.
#[derive(Clone, Copy, Debug)]
pub struct Morph {
    /// Seconds since the menu took over from the boot screen.
    t: f32,
    /// Where the boot animation's own clock is: its letters cool on during the change.
    boot: f32,
}

/// What one button shows while it opens.
pub(crate) struct Opening {
    /// How bright the glowing blocks are, and which of their arrangements it is.
    blocks: Option<(f32, u32)>,
    /// How much of the button itself shows.
    pub shown: f32,
    /// Its light, which goes out as the letters' does.
    pub glow: f32,
}

impl Morph {
    /// The menu as it stays.
    pub const SETTLED: Self = Self {
        t: f32::INFINITY,
        boot: f32::INFINITY,
    };
    /// `since`: when the menu took over from the boot screen; none, when it opened without one.
    pub fn new(since: Option<Instant>) -> Self {
        let Some(since) = since else {
            return Self::SETTLED;
        };
        Self {
            t: since.elapsed().as_secs_f32(),
            boot: BOOT_START
                .get()
                .map_or(f32::INFINITY, |at| at.elapsed().as_secs_f32() * BOOT_SPEED),
        }
    }
    pub fn settled(&self) -> bool {
        self.t >= OPENS
    }
    pub fn takes_clicks(&self) -> bool {
        self.t >= TAKES_CLICKS
    }
    /// What is left of the boot screen's console, 1 to 0.
    pub fn console(&self) -> f32 {
        1.0 - smooth(0.0, 0.35, self.t)
    }
    /// How much of the small print in the corners shows.
    pub(crate) fn corners(&self) -> f32 {
        smooth(0.6, 1.0, self.t)
    }
    /// How much of the lobby shows, which stands in the buttons' place.
    pub(crate) fn lobby(&self) -> f32 {
        smooth(0.45, OPENS, self.t)
    }
    /// The button in `row`, counted from the first.
    pub(crate) fn button(&self, row: f32) -> Opening {
        let start = 0.12 + 0.07 * row;
        let fade = 1.0 - smooth(start + 0.14, start + 0.32, self.t);
        Opening {
            blocks: (self.t >= start && fade > 0.0).then(|| (fade, (self.t / 0.07) as u32)),
            shown: smooth(start + 0.1, start + 0.32, self.t),
            glow: 1.0 - smooth(start + 0.3, start + 0.6, self.t),
        }
    }
}

/// Where the wordmark ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ends {
    /// At the foot of `[top, height]`, no taller than that, in the middle of the window.
    Over([f32; 2]),
    /// As the lobby's logo: its left edge, the middle of its capitals and its size.
    Logo([f32; 3]),
}

/// Slow, fast, slow.
fn glide(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (2.0 - 2.0 * x).powi(3) / 2.0
    }
}

/// Behind the menu: the boot screen's black, which lets a little of the panorama through, and the
/// sparks, `clock` seconds into their drift.
///
/// In the lobby both go away: it has a scene to show.
pub(crate) fn backdrop(
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    morph: Morph,
    clock: f32,
    lobby: bool,
) {
    let open = smooth(0.1, OPENS, morph.t);
    if lobby && open >= 1.0 {
        return;
    }
    let stays = if lobby { [0.0; 3] } else { [0.88, 0.66, 0.92] };
    let shade = stays.map(|shade: f32| 1.0 - (1.0 - shade) * open);
    crate::vision::title_shade(batch, atlas, shade);
    let ui = Ui::new(atlas, batch, (0.0, 0.0));
    let left = if lobby {
        1.0 - smooth(0.6, OPENS, morph.t)
    } else {
        1.0
    };
    sparks(ui, clock, open * left);
}

/// The boot animation's sparks, all over the window now: they drift up and twinkle.
fn sparks(mut ui: Ui<'_>, clock: f32, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let turn = std::f32::consts::TAU;
    let (w, h, d) = (ui.w, ui.h, ui.density);
    for k in 0..44u32 {
        let along = (noise(k, 12) + clock * (0.012 + 0.022 * noise(k, 11))).fract();
        let sway = (clock * 0.35 + noise(k, 14) * turn).sin();
        let x = w * noise(k, 13) + 8.0 * sway;
        let y = h * (1.04 - 1.08 * along);
        let twinkle = 0.6 + 0.4 * (clock * (0.7 + 1.6 * noise(k, 15)) + noise(k, 16) * turn).sin();
        let ends = smooth(0.0, 0.12, along) * (1.0 - smooth(0.7, 1.0, along));
        let a = strength * ends * twinkle * (0.25 + 0.5 * noise(k, 17));
        let s = 1.4 + 1.8 * noise(k, 18);
        for (size, a) in [(s * 3.0, a * 0.14), (s, a)] {
            let (x, y) = ((x - size / 2.0) * d, (y - size / 2.0) * d);
            ui.raw_fill(x, y, x + size * d, y + size * d, alpha(BOOT_GLOW, a));
        }
    }
}

/// The wordmark and its tagline: from where the boot screen has them to where it `ends`, in GUI
/// pixels.
pub(crate) fn wordmark(atlas: &HudAtlas, batch: &mut HudBatch, morph: Morph, ends: Ends) {
    let mut ui = Ui::new(atlas, batch, (0.0, 0.0));
    let dp = ui.scale / ui.density;
    let (size, small, block) = boot_wordmark_sizes(&ui);
    // The boot screen's own sparks, where a fast start leaves some.
    let boot_top = (ui.h - block) / 2.0;
    boot_sparks(&mut ui, size, boot_top, morph.boot);
    let way = glide(morph.t / GLIDE);
    let go = |from: f32, to: f32| from + (to - from) * way;
    let (size, small, y, line) = match ends {
        Ends::Over([top, height]) => {
            let fit = (height * dp / block).clamp(0.0, 1.0);
            let (size, small, block) = (size * fit, small * fit, block * fit);
            let y = go((ui.h - block) / 2.0, (top + height) * dp - block);
            (size, small, y, 1.0)
        }
        Ends::Logo([_, middle, logo]) => {
            let end = logo * dp;
            // Half way down the letters' line is the middle of their capitals.
            let y = go((ui.h - block) / 2.0, middle * dp - end * 0.725);
            (go(size, end), small, y, 1.0 - smooth(0.0, 0.3, morph.t))
        }
    };
    if size < 8.0 {
        return;
    }
    let (pieces, width) = boot_pieces(&ui, size);
    let left = match ends {
        Ends::Over(_) => (ui.w - width) / 2.0,
        Ends::Logo([left, ..]) => go((ui.w - width) / 2.0, left * dp),
    };
    for (i, piece) in pieces.iter().enumerate() {
        let glow = 1.0 - boot_letter_cools(i, morph.boot);
        boot_letter(&mut ui, size, (left, y), glow, piece);
    }
    let tagline = ui.batch.vertices.len();
    if small >= 6.0 && line > 0.0 {
        boot_tagline(&mut ui, size, small, y, morph.boot);
        fade_vertices_since(ui.batch, tagline, line);
    }
    ui.finish();
}

/// The glowing blocks a button's place shows before the button does, as a letter's does on the
/// boot screen. `seed` tells the buttons apart.
pub(crate) fn blocks(
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    [x, y, w, h]: [f32; 4],
    opening: &Opening,
    seed: u32,
) {
    let Some((light, step)) = opening.blocks else {
        return;
    };
    let count = if w > 40.0 { 6 } else { 2 };
    for b in 0..count {
        let seed = seed * 97 + step * 13 + b;
        let bw = (w * (0.06 + 0.2 * noise(seed, 5))).max(3.0);
        let bh = h * (0.2 + 0.45 * noise(seed, 6));
        let bx = x + (w - bw) * noise(seed, 7);
        let by = y + (h - bh) * noise(seed, 8);
        let around = [bx - 1.0, by - 1.0, bw + 2.0, bh + 2.0];
        for ([x, y, w, h], color) in [
            (around, alpha(BOOT_GLOW, 0.25 * light)),
            (
                [bx, by, bw, bh],
                alpha(mix(BOOT_GLOW, 0xFFFFFF, 0.3), 0.9 * light),
            ),
        ] {
            batch.fill(atlas, x, y, w, h, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The wordmark's box: left, top, right and bottom in GUI pixels.
    fn drawn(morph: Morph, room: [f32; 2]) -> [f32; 4] {
        reset_atlas();
        let atlas = HudAtlas::boot();
        let mut batch = HudBatch::scratch([1920, 1080]);
        wordmark(&atlas, &mut batch, morph, Ends::Over(room));
        let bounds = batch.vertices.iter().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[a, b, c, d], v| {
                let [x, y] = v.pos;
                [a.min(x), b.min(y), c.max(x), d.max(y)]
            },
        );
        reset_atlas();
        bounds
    }

    #[test]
    fn the_menu_takes_the_wordmark_where_the_boot_screen_has_it() {
        reset_atlas();
        let atlas = HudAtlas::boot();
        let mut batch = HudBatch::scratch([1920, 1080]);
        // Everything has settled: the backdrop, then the letters.
        draw_boot_at(&atlas, &mut batch, 3.0);
        let boot: Vec<_> = batch.vertices[6..]
            .iter()
            .map(|v| (v.pos, v.color))
            .collect();
        reset_atlas();
        let mut menu = HudBatch::scratch([1920, 1080]);
        let start = Morph {
            t: 0.0,
            boot: f32::INFINITY,
        };
        let height = menu.height;
        wordmark(&atlas, &mut menu, start, Ends::Over([0.0, height]));
        let menu: Vec<_> = menu.vertices.iter().map(|v| (v.pos, v.color)).collect();
        assert_eq!(boot, menu, "nothing jumps when the menu takes over");
        reset_atlas();
    }

    #[test]
    fn the_wordmark_ends_in_its_room_and_shrinks_to_it() {
        let [l, t, r, b] = drawn(Morph::SETTLED, [20.0, 200.0]);
        assert!(t >= 20.0 && b <= 220.0 && b > 200.0, "{t}..{b}");
        let small = drawn(Morph::SETTLED, [20.0, 40.0]);
        assert!(small[1] >= 20.0 && small[3] <= 60.0, "{small:?}");
        assert!(small[2] - small[0] < r - l, "it shrinks");
        assert!(((l + r) - (small[0] + small[2])).abs() < 2.0, "centred");
    }

    #[test]
    fn the_wordmark_ends_as_the_lobbys_logo() {
        reset_atlas();
        let atlas = HudAtlas::boot();
        let mut batch = HudBatch::scratch([1920, 1080]);
        let place = [20.0, 16.0, 11.0];
        // Just before the logo itself takes over.
        let morph = Morph {
            t: OPENS,
            boot: f32::INFINITY,
        };
        wordmark(&atlas, &mut batch, morph, Ends::Logo(place));
        let xs = batch.vertices.iter().map(|v| v.pos[0]);
        let left = xs.fold(f32::MAX, f32::min);
        let ys = || batch.vertices.iter().map(|v| v.pos[1]);
        let middle = (ys().fold(f32::MAX, f32::min) + ys().fold(f32::MIN, f32::max)) / 2.0;
        assert!((left - 20.0).abs() < 2.0, "{left}");
        assert!((middle - 16.0).abs() < 1.5, "{middle}");
        reset_atlas();
    }

    #[test]
    fn a_button_opens_from_blocks_and_ends_plain() {
        let at = |t| Morph {
            t,
            boot: f32::INFINITY,
        };
        let first = at(0.0).button(0.0);
        assert!(first.blocks.is_none() && first.shown == 0.0);
        let opening = at(0.2).button(0.0);
        assert!(opening.blocks.is_some() && opening.shown < 1.0);
        assert!(at(0.2).button(5.0).shown == 0.0, "the last one comes later");
        for morph in [at(OPENS), Morph::SETTLED] {
            for row in 0..6 {
                let open = morph.button(row as f32);
                assert!(open.blocks.is_none());
                assert_eq!((open.shown, open.glow), (1.0, 0.0), "row {row}");
            }
            assert!(morph.settled() && morph.takes_clicks());
            assert_eq!((morph.console(), morph.corners()), (0.0, 1.0));
        }
    }
}
