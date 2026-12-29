//! Where a widget sits. The screen is three by three sections; a widget keeps its distance to
//! the edge or middle of the section its centre is in, so it stays where it belongs when the
//! window or the GUI scale changes, and it grows away from that edge.
use serde_json::{Value as Json, json};

/// A widget never leaves the screen further than this many GUI pixels short of all of it.
const KEEP: f32 = 12.0;

/// Which part of the screen on one axis: 0 the start, 1 the middle, 2 the end.
pub type Third = u8;

/// Holds onto a point of another widget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tie {
    /// The other widget.
    pub to: u32,
    /// The point on this widget and the one on the other, 0 to 1 on both axes.
    pub own: (f32, f32),
    pub theirs: (f32, f32),
    pub away: (f32, f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub third: (Third, Third),
    /// GUI pixels in from the section's edge, or right and down from its middle.
    pub away: (f32, f32),
    /// The edge it was snapped by (0 to 1), which it then grows away from.
    pub held: (Option<f32>, Option<f32>),
    pub tie: Option<Tie>,
    /// A part of the game's own HUD that is where the game has it.
    pub home: bool,
}

fn share(third: Third) -> f32 {
    f32::from(third) / 2.0
}

/// The start on one axis.
fn start(third: Third, away: f32, held: Option<f32>, size: f32, screen: f32) -> f32 {
    let line = match third {
        0 => away,
        1 => screen / 2.0 + away,
        _ => screen - away,
    };
    line - held.unwrap_or(share(third)) * size
}

/// `at` moved so that enough of the widget shows.
fn kept(at: f32, size: f32, screen: f32) -> f32 {
    let keep = size.min(KEEP);
    at.max((keep - size).min(0.0)).min((screen - keep).max(0.0))
}

impl Place {
    pub const HOME: Self = Self {
        third: (0, 0),
        away: (0.0, 0.0),
        held: (None, None),
        tie: None,
        home: true,
    };

    /// At `(x, y)` with this size on a screen this big.
    pub fn at((x, y): (f32, f32), size: (f32, f32), screen: (f32, f32)) -> Self {
        let mut place = Self::default();
        place.put((x, y), size, screen);
        place
    }

    /// The top left. `tied` is the box of the widget it holds onto.
    pub fn corner(
        &self,
        size: (f32, f32),
        screen: (f32, f32),
        tied: Option<[f32; 4]>,
    ) -> (f32, f32) {
        let (x, y) = match (self.tie, tied) {
            (Some(tie), Some([x, y, w, h])) => (
                x + tie.theirs.0 * w + tie.away.0 - tie.own.0 * size.0,
                y + tie.theirs.1 * h + tie.away.1 - tie.own.1 * size.1,
            ),
            _ => (
                start(self.third.0, self.away.0, self.held.0, size.0, screen.0),
                start(self.third.1, self.away.1, self.held.1, size.1, screen.1),
            ),
        };
        (kept(x, size.0, screen.0), kept(y, size.1, screen.1))
    }

    /// Moves it to `(x, y)`: the section its centre is in now, and the distance to that.
    pub fn put(&mut self, (x, y): (f32, f32), size: (f32, f32), screen: (f32, f32)) {
        let on = |at: f32, size: f32, screen: f32, held: Option<f32>| {
            let at = kept(at, size, screen);
            let third = (((at + size / 2.0) / screen * 3.0) as i32).clamp(0, 2) as Third;
            let point = at + held.unwrap_or(share(third)) * size;
            let away = match third {
                0 => point,
                1 => point - screen / 2.0,
                _ => screen - point,
            };
            (third, away.round())
        };
        let (h, ax) = on(x, size.0, screen.0, self.held.0);
        let (v, ay) = on(y, size.1, screen.1, self.held.1);
        self.home = false;
        self.third = (h, v);
        self.away = (ax, ay);
    }

    /// Where on itself it stays put when it grows.
    pub fn pivot(&self) -> (f32, f32) {
        (
            self.held.0.unwrap_or(share(self.third.0)),
            self.held.1.unwrap_or(share(self.third.1)),
        )
    }

    /// Ties it to the widget `to`, which is at `theirs`, by the nearest points, where it is.
    pub fn tie_to(&mut self, to: u32, own: [f32; 4], theirs: [f32; 4]) {
        // The point of each axis nearest the other's middle.
        let on = |a: f32, aw: f32, b: f32, bw: f32| {
            let pairs = [0.0, 0.5, 1.0].map(|p| [0.0, 0.5, 1.0].map(|q| (p, q)));
            let gap = |(p, q): (f32, f32)| ((a + p * aw) - (b + q * bw)).abs();
            let all = pairs.into_iter().flatten();
            let (p, q) = all
                .min_by(|m, n| gap(*m).total_cmp(&gap(*n)))
                .unwrap_or((0.0, 0.0));
            (p, q, ((a + p * aw) - (b + q * bw)).round())
        };
        let (ox, tx, ax) = on(own[0], own[2], theirs[0], theirs[2]);
        let (oy, ty, ay) = on(own[1], own[3], theirs[1], theirs[3]);
        self.home = false;
        self.tie = Some(Tie {
            to,
            own: (ox, oy),
            theirs: (tx, ty),
            away: (ax, ay),
        });
    }

    pub fn to_json(self) -> Json {
        if self.home {
            return json!({ "home": true });
        }
        let mut out = json!({
            "section": [self.third.0, self.third.1],
            "offset": [self.away.0, self.away.1],
        });
        if self.held != (None, None) {
            out["held"] = json!([self.held.0, self.held.1]);
        }
        if let Some(tie) = self.tie {
            out["tie"] = json!({
                "to": tie.to,
                "own": [tie.own.0, tie.own.1],
                "theirs": [tie.theirs.0, tie.theirs.1],
                "offset": [tie.away.0, tie.away.1],
            });
        }
        out
    }

    /// `None` when it isn't a place.
    pub fn from_json(json: &Json) -> Option<Self> {
        let pair = |v: &Json| -> Option<(f32, f32)> {
            let of = |i: usize| v.get(i)?.as_f64().filter(|n| n.is_finite());
            Some((of(0)? as f32, of(1)? as f32))
        };
        if json.get("home").and_then(Json::as_bool) == Some(true) {
            return Some(Self::HOME);
        }
        let third = pair(json.get("section")?)?;
        let whole = |v: f32| v.clamp(0.0, 2.0) as Third;
        let held = json.get("held");
        let edge = |i: usize| {
            let share = held?.get(i)?.as_f64()?;
            Some(share.clamp(0.0, 1.0) as f32)
        };
        let tie = json.get("tie").and_then(|tie| {
            Some(Tie {
                to: u32::try_from(tie.get("to")?.as_u64()?).ok()?,
                own: pair(tie.get("own")?)?,
                theirs: pair(tie.get("theirs")?)?,
                away: pair(tie.get("offset")?)?,
            })
        });
        Some(Self {
            third: (whole(third.0), whole(third.1)),
            away: pair(json.get("offset")?)?,
            held: (edge(0), edge(1)),
            tie,
            home: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f32, f32) = (960.0, 540.0);

    #[test]
    fn a_widget_stays_where_it_was_put() {
        let size = (80.0, 20.0);
        for at in [(4.0, 4.0), (440.0, 260.0), (876.0, 516.0), (300.0, 500.0)] {
            let place = Place::at(at, size, SCREEN);
            assert_eq!(place.corner(size, SCREEN, None), at);
        }
    }

    #[test]
    fn it_keeps_its_distance_to_the_edge_it_is_at() {
        let size = (80.0, 20.0);
        let right = Place::at((876.0, 4.0), size, SCREEN);
        assert_eq!(right.corner(size, (640.0, 360.0), None), (556.0, 4.0));
        // And grows away from that edge.
        assert_eq!(right.corner((100.0, 20.0), SCREEN, None), (856.0, 4.0));
        let middle = Place::at((440.0, 4.0), size, SCREEN);
        assert_eq!(middle.corner((100.0, 20.0), SCREEN, None), (430.0, 4.0));
    }

    #[test]
    fn it_never_leaves_the_screen() {
        let size = (80.0, 20.0);
        let place = Place::at((5000.0, -5000.0), size, SCREEN);
        assert_eq!(place.corner(size, SCREEN, None), (948.0, -8.0));
        let tiny = place.corner(size, (50.0, 10.0), None);
        assert!(tiny.0 > -80.0 && tiny.0 < 50.0 && tiny.1 > -20.0 && tiny.1 < 10.0);
    }

    #[test]
    fn a_tied_widget_follows_the_other() {
        let size = (40.0, 20.0);
        let mut place = Place::at((100.0, 130.0), size, SCREEN);
        place.tie_to(7, [100.0, 130.0, 40.0, 20.0], [100.0, 100.0, 80.0, 28.0]);
        let other = [300.0, 200.0, 80.0, 28.0];
        assert_eq!(place.corner(size, SCREEN, Some(other)), (300.0, 230.0));
        assert_eq!(place.corner(size, SCREEN, None), (100.0, 130.0));
    }

    #[test]
    fn a_place_reads_back() {
        let mut place = Place::at((876.0, 516.0), (80.0, 20.0), SCREEN);
        place.held.0 = Some(0.5);
        assert_eq!(Place::from_json(&place.to_json()), Some(place));
        place.tie_to(3, [1.0; 4], [2.0; 4]);
        assert_eq!(Place::from_json(&place.to_json()), Some(place));
        assert_eq!(Place::from_json(&json!({"section": [0]})), None);
        assert_eq!(Place::from_json(&Place::HOME.to_json()), Some(Place::HOME));
    }
}
