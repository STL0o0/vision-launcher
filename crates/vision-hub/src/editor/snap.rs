//! What pulls a dragged HUD into line: the screen's edges and middle, the other HUDs, and gaps
//! as wide as ones already there. Rects are GUI pixels; axis 0 is across and 1 is down.
use crate::canvas::Rect;

/// Room kept to the screen's edge.
pub const PADDING: f32 = 4.0;
pub const GRID: f32 = 8.0;
/// Closer than this, two HUDs touch.
const TOUCH: f32 = 2.0;
const NEAR: f32 = 0.01;

pub fn lo(r: Rect, axis: usize) -> f32 {
    r[axis]
}
pub fn hi(r: Rect, axis: usize) -> f32 {
    r[axis] + r[axis + 2]
}
fn mid(r: Rect, axis: usize) -> f32 {
    r[axis] + r[axis + 2] / 2.0
}
pub fn moved(r: Rect, (dx, dy): (f32, f32)) -> Rect {
    [r[0] + dx, r[1] + dy, r[2], r[3]]
}

/// The box round all of them.
pub fn union(rects: impl IntoIterator<Item = Rect>) -> Option<Rect> {
    rects.into_iter().reduce(|a, b| {
        let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
        [x, y, hi(a, 0).max(hi(b, 0)) - x, hi(a, 1).max(hi(b, 1)) - y]
    })
}

/// A line that a start, middle or end can come to lie on.
#[derive(Clone, Copy)]
struct Line {
    at: f32,
    /// From where to where it is drawn.
    span: (f32, f32),
    parts: [bool; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub axis: usize,
    pub at: f32,
    pub span: (f32, f32),
}

/// A distance shown with its length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub from: (f32, f32),
    pub to: (f32, f32),
}

impl Gap {
    pub fn length(self) -> f32 {
        (self.to.0 - self.from.0).hypot(self.to.1 - self.from.1)
    }
}

#[derive(Default)]
pub struct Feedback {
    pub guides: Vec<Guide>,
    pub equal: Vec<Gap>,
    pub sides: Vec<Gap>,
}

pub struct Snapper {
    screen: Rect,
    others: Vec<Rect>,
    lines: [Vec<Line>; 2],
    gaps: [Vec<(f32, Rect, Rect)>; 2],
}

fn crosses(r: Rect, axis: usize, of: Rect) -> bool {
    let cross = 1 - axis;
    lo(r, cross) < hi(of, cross) && lo(of, cross) < hi(r, cross)
}

/// The nearest of `others` that ends before `edge`, in the way of `of`.
fn before(others: &[Rect], axis: usize, edge: f32, of: Rect) -> Option<Rect> {
    let near = others
        .iter()
        .filter(|o| hi(**o, axis) <= edge && crosses(**o, axis, of));
    near.copied()
        .max_by(|a, b| hi(*a, axis).total_cmp(&hi(*b, axis)))
}
fn after(others: &[Rect], axis: usize, edge: f32, of: Rect) -> Option<Rect> {
    let near = others
        .iter()
        .filter(|o| lo(**o, axis) >= edge && crosses(**o, axis, of));
    near.copied()
        .min_by(|a, b| lo(*a, axis).total_cmp(&lo(*b, axis)))
}

fn between(a: Rect, b: Rect, axis: usize) -> Gap {
    let cross = 1 - axis;
    let at = (lo(a, cross).max(lo(b, cross)) + hi(a, cross).min(hi(b, cross))) / 2.0;
    let (from, to) = (hi(a, axis), lo(b, axis));
    if axis == 0 {
        Gap {
            from: (from, at),
            to: (to, at),
        }
    } else {
        Gap {
            from: (at, from),
            to: (at, to),
        }
    }
}

impl Snapper {
    pub fn new((w, h): (f32, f32), others: Vec<Rect>) -> Self {
        let screen = [0.0, 0.0, w, h];
        let lines = [0, 1].map(|axis| {
            let (end, all) = (hi(screen, axis), (0.0, hi(screen, 1 - axis)));
            let on = |at: f32, parts: [bool; 3]| Line {
                at,
                span: all,
                parts,
            };
            let mut lines = vec![
                on(0.0, [true; 3]),
                on(end / 2.0, [true; 3]),
                on(end, [true; 3]),
                on(PADDING, [true, false, false]),
                on(end - PADDING, [false, false, true]),
            ];
            for o in &others {
                let span = (lo(*o, 1 - axis), hi(*o, 1 - axis));
                lines.extend([lo(*o, axis), mid(*o, axis), hi(*o, axis)].map(|at| Line {
                    at,
                    span,
                    parts: [true; 3],
                }));
            }
            lines
        });
        let gaps = [0, 1].map(|axis| {
            let gap = |a: &Rect| {
                let edge = hi(*a, axis);
                let next = others
                    .iter()
                    .filter(|o| hi(**o, axis) > edge && crosses(**o, axis, *a))
                    .min_by(|a, b| lo(**a, axis).max(edge).total_cmp(&lo(**b, axis).max(edge)))?;
                let size = lo(*next, axis).max(edge) - edge;
                (size > TOUCH).then_some((size, *a, *next))
            };
            others.iter().filter_map(gap).collect()
        });
        Self {
            screen,
            others,
            lines,
            gaps,
        }
    }

    /// Where the start of `r` goes to on `axis`, when something nearer than `reach` pulls it.
    fn pull(&self, r: Rect, axis: usize, reach: f32) -> Option<f32> {
        let (at, size) = (lo(r, axis), r[axis + 2]);
        let mut best: Option<f32> = None;
        let mut consider = |to: f32| {
            let near = best.map_or(reach, |b| (b - at).abs());
            if (to - at).abs() < near {
                best = Some(to);
            }
        };
        for line in &self.lines[axis] {
            for (part, share) in line.parts.iter().zip([0.0, 0.5, 1.0]) {
                if *part {
                    consider(line.at - size * share);
                }
            }
        }
        let before = before(&self.others, axis, at + reach, r);
        let after = after(&self.others, axis, at + size - reach, r);
        for (gap, ..) in &self.gaps[axis] {
            if let Some(b) = before {
                consider(hi(b, axis) + gap);
            }
            if let Some(a) = after {
                consider(lo(a, axis) - gap - size);
            }
        }
        if let (Some(b), Some(a)) = (before, after) {
            let free = lo(a, axis) - hi(b, axis) - size;
            if free >= 0.0 {
                consider(hi(b, axis) + free / 2.0);
            }
        }
        best
    }

    /// How far to move for a drag of `by`: the whole selection or the HUD in hand, whichever is
    /// nearer to something.
    pub fn drag(
        &self,
        all: Rect,
        grabbed: Rect,
        by: (f32, f32),
        reach: f32,
        grid: bool,
    ) -> (f32, f32) {
        let one = |axis: usize| {
            let raw = if axis == 0 { by.0 } else { by.1 };
            let pulls = [all, grabbed].map(|r| {
                let to = moved(r, by);
                self.pull(to, axis, reach).map(|at| at - lo(r, axis))
            });
            let near = |a: &f32, b: &f32| (a - raw).abs().total_cmp(&(b - raw).abs());
            match pulls.into_iter().flatten().min_by(near) {
                Some(by) => by,
                None if grid => ((lo(all, axis) + raw) / GRID).round() * GRID - lo(all, axis),
                None => raw,
            }
        };
        (one(0), one(1))
    }

    /// The part of `r` (0, a half or 1) that lies on a line, its middle first.
    pub fn held(&self, r: Rect, axis: usize) -> Option<f32> {
        let on = |part: usize, at: f32| {
            let mut lines = self.lines[axis].iter();
            lines.any(|l| l.parts[part] && (l.at - at).abs() < NEAR)
        };
        if on(1, mid(r, axis)) {
            Some(0.5)
        } else if on(0, lo(r, axis)) {
            Some(0.0)
        } else if on(2, hi(r, axis)) {
            Some(1.0)
        } else {
            None
        }
    }

    /// What to show while `r` is dragged.
    pub fn feedback(&self, r: Rect, snapping: bool) -> Feedback {
        let mut out = Feedback {
            sides: self.sides(r),
            ..Feedback::default()
        };
        if snapping {
            for axis in 0..2 {
                self.guides(r, axis, &mut out.guides);
                self.equal(r, axis, &mut out.equal);
            }
        }
        out
    }

    fn guides(&self, r: Rect, axis: usize, out: &mut Vec<Guide>) {
        let ends = [lo(r, axis), mid(r, axis), hi(r, axis)];
        for line in &self.lines[axis] {
            let mut parts = line.parts.iter().zip(ends);
            if !parts.any(|(on, at)| *on && (at - line.at).abs() < NEAR) {
                continue;
            }
            let same = |g: &&mut Guide| g.axis == axis && (g.at - line.at).abs() < NEAR;
            if let Some(guide) = out.iter_mut().find(same) {
                guide.span.0 = guide.span.0.min(line.span.0);
                guide.span.1 = guide.span.1.max(line.span.1);
            } else {
                let (from, to) = (lo(r, 1 - axis), hi(r, 1 - axis));
                out.push(Guide {
                    axis,
                    at: line.at,
                    span: (from.min(line.span.0), to.max(line.span.1)),
                });
            }
        }
    }

    fn equal(&self, r: Rect, axis: usize, out: &mut Vec<Gap>) {
        let same = |a: f32, b: f32| (a - b).abs() < 0.05;
        let wide = |gap: &f32| *gap > TOUCH;
        let before = before(&self.others, axis, lo(r, axis) + NEAR, r);
        let after = after(&self.others, axis, hi(r, axis) - NEAR, r);
        let left = before.map(|b| lo(r, axis) - hi(b, axis)).filter(wide);
        let right = after.map(|a| lo(a, axis) - hi(r, axis)).filter(wide);
        let both = matches!((left, right), (Some(l), Some(r)) if same(l, r));
        let (mut show_left, mut show_right) = (both, both);
        for (size, a, b) in &self.gaps[axis] {
            let is = |gap: Option<f32>| gap.is_some_and(|gap| same(gap, *size));
            if is(left) || is(right) {
                show_left |= is(left);
                show_right |= is(right);
                out.push(between(*a, *b, axis));
            }
        }
        if let (true, Some(b)) = (show_left, before) {
            out.push(between(b, r, axis));
        }
        if let (true, Some(a)) = (show_right, after) {
            out.push(between(r, a, axis));
        }
    }

    /// The way to whatever is next on each of the four sides.
    fn sides(&self, r: Rect) -> Vec<Gap> {
        let mut out = Vec::new();
        let ([x, y, w, h], [_, _, sw, sh]) = (r, self.screen);
        let walls = [[x, y, 0.0, h], [x, y, w, 0.0]];
        for (axis, end) in [(0, sw), (1, sh)] {
            let mut start_wall = walls[axis];
            start_wall[axis] = 0.0;
            let mut end_wall = walls[axis];
            end_wall[axis] = end;
            let b = before(&self.others, axis, lo(r, axis) + 0.05, r).unwrap_or(start_wall);
            let a = after(&self.others, axis, hi(r, axis) - 0.05, r).unwrap_or(end_wall);
            out.push(between(b, r, axis));
            out.push(between(r, a, axis));
        }
        out.retain(|g| g.length() > 0.05 && g.to.0 >= g.from.0 && g.to.1 >= g.from.1);
        out
    }
}

/// The distances from `a` to `b`, and the dashed lines that carry `b`'s edges over to them.
pub fn measure(a: Rect, b: Rect) -> (Vec<Gap>, Vec<Gap>) {
    let (mut gaps, mut carried) = (Vec::new(), Vec::new());
    let line = |axis: usize, from: f32, to: f32, cross: f32| {
        let (from, to) = (from.min(to), from.max(to));
        if axis == 0 {
            Gap {
                from: (from, cross),
                to: (to, cross),
            }
        } else {
            Gap {
                from: (cross, from),
                to: (cross, to),
            }
        }
    };
    let over = [crosses(a, 1, b), crosses(a, 0, b)];
    for axis in 0..2 {
        let cross = 1 - axis;
        if over == [true, true] {
            gaps.push(line(axis, lo(a, axis), lo(b, axis), mid(a, cross)));
            gaps.push(line(axis, hi(a, axis), hi(b, axis), mid(a, cross)));
        } else if !over[axis] {
            let at = if over[cross] {
                (lo(a, cross).max(lo(b, cross)) + hi(a, cross).min(hi(b, cross))) / 2.0
            } else {
                mid(a, cross)
            };
            let first = hi(a, axis) <= lo(b, axis);
            let (from, to) = if first {
                (hi(a, axis), lo(b, axis))
            } else {
                (lo(a, axis), hi(b, axis))
            };
            gaps.push(line(axis, from, to, at));
            if !over[cross] {
                let end = if at < lo(b, cross) {
                    lo(b, cross)
                } else {
                    hi(b, cross)
                };
                carried.push(line(cross, at, end, to));
            }
        }
    }
    gaps.retain(|g| g.length() > 0.05);
    (gaps, carried)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f32, f32) = (400.0, 200.0);
    const HUD: Rect = [50.0, 50.0, 40.0, 20.0];

    fn drag(others: Vec<Rect>, by: (f32, f32)) -> (f32, f32) {
        Snapper::new(SCREEN, others).drag(HUD, HUD, by, 4.0, false)
    }

    #[test]
    fn edges_and_middles_pull() {
        // Near the padding at the left, and the middle of the height.
        assert_eq!(drag(vec![], (-44.0, 38.0)), (-46.0, 40.0));
        // Nothing near.
        assert_eq!(drag(vec![], (10.0, 10.0)), (10.0, 10.0));
        // The right edge of another.
        assert_eq!(
            drag(vec![[120.0, 150.0, 60.0, 20.0]], (92.0, 10.0)),
            (90.0, 10.0)
        );
    }

    #[test]
    fn gaps_repeat() {
        let row = vec![[200.0, 50.0, 40.0, 20.0], [250.0, 50.0, 40.0, 20.0]];
        // 10 between the two, so 10 before the first.
        assert_eq!(drag(row.clone(), (102.0, 1.0)), (100.0, 0.0));
        let snapper = Snapper::new(SCREEN, row);
        let shown = snapper.feedback(moved(HUD, (100.0, 0.0)), true);
        assert_eq!(shown.equal.len(), 2);
        assert!(shown.equal.iter().all(|g| g.length() == 10.0));
        assert!(!shown.guides.is_empty());
    }

    #[test]
    fn the_grid_is_for_what_nothing_pulls() {
        let snapper = Snapper::new(SCREEN, vec![]);
        assert_eq!(snapper.drag(HUD, HUD, (9.0, 13.0), 4.0, true), (6.0, 14.0));
    }

    #[test]
    fn it_knows_which_part_is_held() {
        let snapper = Snapper::new(SCREEN, vec![]);
        assert_eq!(snapper.held([4.0, 90.0, 40.0, 20.0], 0), Some(0.0));
        assert_eq!(snapper.held([4.0, 90.0, 40.0, 20.0], 1), Some(0.5));
        assert_eq!(snapper.held([356.0, 9.0, 40.0, 20.0], 0), Some(1.0));
        assert_eq!(snapper.held([100.0, 9.0, 40.0, 20.0], 0), None);
    }

    #[test]
    fn distances_are_measured() {
        let below = [60.0, 100.0, 40.0, 20.0];
        let (gaps, carried) = measure(HUD, below);
        assert_eq!((gaps.len(), carried.len()), (1, 0));
        assert_eq!(gaps[0].length(), 30.0);
        let (gaps, carried) = measure(HUD, [200.0, 100.0, 40.0, 20.0]);
        assert_eq!((gaps.len(), carried.len()), (2, 2));
        let sides = Snapper::new(SCREEN, vec![below]).feedback(HUD, false).sides;
        let mut long: Vec<f32> = sides.iter().map(|g| g.length()).collect();
        long.sort_by(f32::total_cmp);
        assert_eq!(long, [30.0, 50.0, 50.0, 310.0]);
    }
}
