//! A box as a flat shape on the screen, in units of the view at a depth of one block.
use super::Shape;

/// A convex outline, its corners in turn.
#[derive(Clone, Debug, Default)]
pub struct Flat {
    pub points: Vec<[f64; 2]>,
}

/// The corners of a box as the camera sees them: right, down and forward.
pub type Seen = [[f64; 3]; 8];

impl Flat {
    /// What `corners` cover in front of `near`, and the depth of the closest part of it.
    pub fn of(corners: &Seen, near: f64) -> Option<(Self, f64)> {
        let mut closest = f64::INFINITY;
        let mut points = Vec::with_capacity(16);
        for a in corners.iter().filter(|c| c[2] >= near) {
            points.push([a[0] / a[2], a[1] / a[2]]);
            closest = closest.min(a[2]);
            for b in corners.iter().filter(|c| c[2] < near) {
                let t = (near - a[2]) / (b[2] - a[2]);
                points.push([0, 1].map(|i| (a[i] + (b[i] - a[i]) * t) / near));
                closest = near;
            }
        }
        closest.is_finite().then(|| {
            (
                Self {
                    points: hull(points),
                },
                closest,
            )
        })
    }

    /// Makes it the shape asked for, without corners closer than `least`. `edge` is where the
    /// screen ends on each axis. Whether anything is left.
    pub fn shape(&mut self, shape: Shape, least: f64, edge: [f64; 2]) -> bool {
        self.dedupe(least);
        if self.points.len() < 3 {
            return false;
        }
        if shape == Shape::Exact {
            return true;
        }
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for p in &self.points {
            for i in 0..2 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
        if shape == Shape::Surrounding {
            for i in 0..2 {
                min[i] = min[i].max(-edge[i]);
                max[i] = max[i].min(edge[i]);
                if min[i] >= max[i] {
                    return false;
                }
            }
            let longer = (max[0] - min[0]).max(max[1] - min[1]);
            for i in 0..2 {
                let half = ((max[i] - min[i] + longer) / 4.0).min(edge[i]);
                let middle = (min[i] + max[i]) / 2.0;
                let middle = middle.max(half - edge[i]).min(edge[i] - half);
                (min[i], max[i]) = (middle - half, middle + half);
            }
        }
        self.points = vec![min, [max[0], min[1]], max, [min[0], max[1]]];
        true
    }

    fn dedupe(&mut self, least: f64) {
        let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) <= least;
        let mut kept: Vec<[f64; 2]> = Vec::with_capacity(self.points.len());
        for &p in &self.points {
            if kept.last().is_none_or(|last| !near(p, *last)) {
                kept.push(p);
            }
        }
        while kept.len() > 1 && near(kept[kept.len() - 1], kept[0]) {
            kept.pop();
        }
        self.points = kept;
    }

    /// Keeps the part where `a * x + b * y + c` is not below zero.
    pub fn clip(&mut self, a: f64, b: f64, c: f64) {
        let side = |p: [f64; 2]| a * p[0] + b * p[1] + c;
        let mut kept = Vec::with_capacity(self.points.len() + 1);
        for (i, &p) in self.points.iter().enumerate() {
            let q = self.points[(i + 1) % self.points.len()];
            let (from, to) = (side(p), side(q));
            if from >= 0.0 {
                kept.push(p);
            }
            if (from >= 0.0) != (to >= 0.0) {
                let t = from / (from - to);
                kept.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
        self.points = kept;
        self.dedupe(0.0);
    }

    /// Where the horizontal line at `y` enters and leaves the shape.
    pub fn chord(&self, y: f64) -> Option<(f64, f64)> {
        let (mut start, mut end) = (f64::INFINITY, f64::NEG_INFINITY);
        for (i, p) in self.points.iter().enumerate() {
            let q = self.points[(i + 1) % self.points.len()];
            if (p[1] <= y) == (q[1] <= y) {
                continue;
            }
            let at = p[0] + (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]);
            (start, end) = (start.min(at), end.max(at));
        }
        (end > start).then_some((start, end))
    }
}

/// The convex outline of `points`.
fn hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(points.len() + 1);
    for pass in 0..2 {
        let start = out.len();
        for k in 0..points.len() {
            let p = points[if pass == 0 { k } else { points.len() - 1 - k }];
            while let [.., a, b] = out[start..] {
                if (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0 {
                    break;
                }
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}
