//! Loading as an eye does it: two lids close over the screen, stay closed while the game loads,
//! and open again, not quite at the first try.
use super::{GLOW, hex, shaded};
use crate::hud::{HudAtlas, HudBatch};
use std::time::Instant;

/// How long the lids take to close, in seconds.
pub const CLOSE: f32 = 0.28;
/// How long they take to open.
pub const OPEN: f32 = 0.95;
/// How far closed they are on the way to open: heavy, a second blink, then awake.
const WAKING: [(f32, f32); 5] = [(0.0, 1.0), (0.34, 0.52), (0.5, 0.78), (0.58, 0.7), (1.0, 0.0)];
/// The lids in as many strips; their edge is a curve.
const STRIPS: usize = 40;
/// Closed for less than this, nobody has to be told how far it is.
const PATIENCE: f32 = 0.6;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How closed the lids are `t` of the way through closing.
pub fn closing(t: f32) -> f32 {
    smooth(t)
}

/// The same through opening.
pub fn opening(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let next = WAKING.iter().position(|p| p.0 >= t).unwrap_or(WAKING.len() - 1).max(1);
    let ((from, a), (to, b)) = (WAKING[next - 1], WAKING[next]);
    a + (b - a) * smooth((t - from) / (to - from))
}

/// The lids over the screens that load a world.
#[derive(Default)]
pub struct Blink {
    loading: bool,
    /// When that began, and how closed the lids were then.
    since: Option<(Instant, f32)>,
}

/// The lids in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lids {
    /// 0 is an open eye, 1 a closed one.
    pub closed: f32,
    /// How long they have been closed, in seconds.
    pub shut: f32,
}

impl Blink {
    fn lids(&self, now: Instant) -> Lids {
        let Some((since, from)) = self.since else {
            return Lids::default();
        };
        let gone = now.saturating_duration_since(since).as_secs_f32();
        if self.loading {
            let closed = from + (1.0 - from) * closing(gone / CLOSE);
            let shut = (gone - CLOSE).max(0.0);
            Lids { closed, shut }
        } else {
            let closed = from * opening(gone / OPEN);
            Lids { closed, shut: 0.0 }
        }
    }

    /// The lids now, while the game is `loading` or not.
    pub fn frame(&mut self, loading: bool, now: Instant) -> Lids {
        if loading != self.loading {
            let from = self.lids(now).closed;
            self.loading = loading;
            self.since = Some((now, from));
        }
        let lids = self.lids(now);
        if !loading && lids.closed <= 0.0 {
            self.since = None;
        }
        lids
    }
}

/// How far the edge of a lid is from where they meet, `x` from the middle (-1 to 1), as a share
/// of half the screen's height. Open, the corners of the screen are free as well.
fn edge(open: f32, x: f32) -> f32 {
    open * open * 2.6 * (1.0 - 0.55 * x * x)
}

/// Draws the lids over everything, and once they are closed how far the loading is.
pub fn draw(batch: &mut HudBatch, atlas: &HudAtlas, lids: Lids, progress: Option<f32>) {
    let (w, h) = (batch.width, batch.height);
    let closed = lids.closed.clamp(0.0, 1.0);
    if closed <= 0.0 {
        return;
    }
    let dark = hex(0, 255);
    if closed >= 1.0 {
        batch.fill(atlas, 0.0, 0.0, w, h, dark);
        seam(batch, atlas, lids.shut, progress);
        return;
    }
    // The lids meet a little under the middle: the upper one goes further, as an eye's does.
    let (middle, half) = (h * 0.54, h * 0.5);
    let soft = h * 0.12;
    let clear = hex(0, 0);
    // What is seen gets darker too, as through lashes.
    batch.fill(atlas, 0.0, 0.0, w, h, hex(0, (closed * closed * 150.0) as u32));
    let at = |i: usize| {
        let x = i as f32 / STRIPS as f32;
        let away = edge(1.0 - closed, x * 2.0 - 1.0) * half;
        (x * w, middle - away, middle + away)
    };
    for i in 0..STRIPS {
        let ((x0, up0, low0), (x1, up1, low1)) = (at(i), at(i + 1));
        let mut strip = |a: (f32, f32), b: (f32, f32), inks: [u32; 2]| {
            // From the left end to the right one, first `a` and then `b`, which is lower.
            let corners = [[x0, a.0], [x1, a.1], [x1, b.1], [x0, b.0]];
            shaded(batch, atlas, corners, [inks[0], inks[0], inks[1], inks[1]]);
        };
        // The edge is soft on the side of the lid, so that closed ones leave no gap.
        let (top0, top1) = ((up0 - soft).max(0.0), (up1 - soft).max(0.0));
        if up0 > 0.0 || up1 > 0.0 {
            strip((0.0, 0.0), (top0, top1), [dark, dark]);
            strip((top0, top1), (up0.max(0.0), up1.max(0.0)), [dark, clear]);
        }
        let (end0, end1) = ((low0 + soft).min(h), (low1 + soft).min(h));
        if low0 < h || low1 < h {
            strip((low0.min(h), low1.min(h)), (end0, end1), [clear, dark]);
            strip((end0, end1), (h, h), [dark, dark]);
        }
    }
}

/// The closed eye: a curve with lashes, that fills with light as far as the loading is.
fn seam(batch: &mut HudBatch, atlas: &HudAtlas, shut: f32, progress: Option<f32>) {
    let seen = smooth((shut - PATIENCE) / 0.4);
    if seen <= 0.0 {
        return;
    }
    let (w, h) = (batch.width, batch.height);
    let (wide, thick) = ((w * 0.09).clamp(26.0, 60.0), 1.5);
    let point = |t: f32| {
        let x = t * 2.0 - 1.0;
        [w / 2.0 + x * wide / 2.0, h * 0.54 + (1.0 - x * x) * wide * 0.17]
    };
    // Without a number the light breathes.
    let pulse = 0.55 + 0.45 * (shut * 2.6).sin();
    let ink = |t: f32| {
        let lit = match progress {
            Some(done) => 0.22 + 0.78 * smooth((done - t) * 12.0 + 0.5),
            None => 0.22 + 0.5 * pulse,
        };
        hex(GLOW, (255.0 * lit * seen) as u32)
    };
    let mut line = |a: [f32; 2], b: [f32; 2], thick: f32, inks: [u32; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dx.hypot(dy).max(1e-3);
        let (nx, ny) = (-dy / long * thick / 2.0, dx / long * thick / 2.0);
        let corners = [
            [a[0] - nx, a[1] - ny],
            [b[0] - nx, b[1] - ny],
            [b[0] + nx, b[1] + ny],
            [a[0] + nx, a[1] + ny],
        ];
        shaded(batch, atlas, corners, [inks[0], inks[1], inks[1], inks[0]]);
    };
    const PARTS: usize = 24;
    for i in 0..PARTS {
        let (a, b) = (i as f32 / PARTS as f32, (i + 1) as f32 / PARTS as f32);
        line(point(a), point(b), thick, [ink(a), ink(b)]);
    }
    for t in [0.12, 0.31, 0.5, 0.69, 0.88_f32] {
        let from = point(t);
        let lean = (t * 2.0 - 1.0) * 0.55;
        let long = wide * 0.13;
        let to = [from[0] + lean * long, from[1] + long];
        line(from, to, thick, [ink(t), ink(t) & 0x00FF_FFFF]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn an_eye_closes_waits_and_opens() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut blink = Blink::default();
        assert_eq!(blink.frame(false, at(0)).closed, 0.0);
        assert_eq!(blink.frame(true, at(10)).closed, 0.0);
        let half = blink.frame(true, at(150)).closed;
        assert!((0.4..0.6).contains(&half), "{half}");
        assert_eq!(blink.frame(true, at(400)).closed, 1.0);
        assert!(blink.frame(true, at(5000)).shut > 4.0);
        assert_eq!(blink.frame(false, at(5000)).closed, 1.0);
        let waking = blink.frame(false, at(5330)).closed;
        let again = blink.frame(false, at(5470)).closed;
        assert!(waking < again && again < 1.0, "a second blink");
        // Something loads again before the eye was open: it closes from there.
        let there = blink.frame(true, at(5470)).closed;
        assert_eq!(there, again);
        assert_eq!(blink.frame(true, at(5800)).closed, 1.0);
        blink.frame(false, at(5800));
        assert_eq!(blink.frame(false, at(7000)).closed, 0.0);
        assert_eq!(blink.frame(false, at(7001)), Lids::default());
    }

    #[test]
    fn an_open_eye_covers_nothing() {
        for x in [-1.0, -0.5, 0.0, 1.0] {
            // The upper lid has the most to go: from the lids' middle to the top.
            assert!(edge(1.0, x) * 0.5 >= 0.54, "{x}");
            assert_eq!(edge(0.0, x), 0.0);
        }
        assert_eq!((opening(0.0), opening(1.0)), (1.0, 0.0));
        assert_eq!((closing(0.0), closing(1.0)), (0.0, 1.0));
    }
}
