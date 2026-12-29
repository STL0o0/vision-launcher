//! A skin being drawn: its pixels, the tools and undo.
use horizon_client_render::{hud::decode_image_bytes, skins::process_legacy_skin};
use vision_config::choice;

pub const SIDE: u32 = 64;
const PIXELS: usize = (SIDE * SIDE * 4) as usize;
const MOST_UNDO: usize = 100;

pub type Ink = [u8; 4];

/// 64 by 64 pixels, whatever the file had.
pub fn read(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    let (w, h, rgba) =
        decode_image_bytes(bytes).map_err(|_| "That is not a picture Vision can read.")?;
    process_legacy_skin(w, h, &rgba).ok_or("A skin is a picture of 64 by 64 or 64 by 32 pixels.")
}

/// Whether the arms are three pixels wide: the fourth one's column is empty then.
pub fn is_slim(px: &[u8]) -> bool {
    (20..32).all(|y| (54..56).all(|x| px[at(x, y) + 3] == 0 || px[at(x, y)..][..3] == [0; 3]))
}

fn at(x: u32, y: u32) -> usize {
    ((y * SIDE + x) * 4) as usize
}

choice! {
    pub enum Limb {
        Head "head" "Head",
        Body "body" "Body",
        RightArm "right_arm" "Right arm",
        LeftArm "left_arm" "Left arm",
        RightLeg "right_leg" "Right leg",
        LeftLeg "left_leg" "Left leg",
    }
}

pub const LIMBS: [Limb; 6] = [
    Limb::Head,
    Limb::Body,
    Limb::RightArm,
    Limb::LeftArm,
    Limb::RightLeg,
    Limb::LeftLeg,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Right,
    Front,
    Left,
    Back,
    Top,
    Bottom,
}

/// One side of a limb: where it is on the skin and how big.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub side: Side,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Face {
    pub fn holds(&self, x: u32, y: u32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}

impl Limb {
    /// Where its box starts and its width, height and depth.
    fn cube(self, outer: bool, slim: bool) -> ([u32; 2], [u32; 3]) {
        let arm = if slim { 3 } else { 4 };
        let (inner, over, size) = match self {
            Limb::Head => ([0, 0], [32, 0], [8, 8, 8]),
            Limb::Body => ([16, 16], [16, 32], [8, 12, 4]),
            Limb::RightArm => ([40, 16], [40, 32], [arm, 12, 4]),
            Limb::LeftArm => ([32, 48], [48, 48], [arm, 12, 4]),
            Limb::RightLeg => ([0, 16], [0, 32], [4, 12, 4]),
            Limb::LeftLeg => ([16, 48], [0, 48], [4, 12, 4]),
        };
        (if outer { over } else { inner }, size)
    }

    /// The part of the skin it is on: x, y, width and height.
    pub fn sheet(self, outer: bool, slim: bool) -> [u32; 4] {
        let ([x, y], [w, h, d]) = self.cube(outer, slim);
        [x, y, 2 * (w + d), h + d]
    }

    pub fn faces(self, outer: bool, slim: bool) -> [Face; 6] {
        let ([u, v], [w, h, d]) = self.cube(outer, slim);
        let face = |side, x, y, w, h| Face { side, x, y, w, h };
        [
            face(Side::Right, u, v + d, d, h),
            face(Side::Front, u + d, v + d, w, h),
            face(Side::Left, u + d + w, v + d, d, h),
            face(Side::Back, u + 2 * d + w, v + d, w, h),
            face(Side::Top, u + d, v, w, d),
            face(Side::Bottom, u + d + w, v, w, d),
        ]
    }

    /// The one on the other side of the body.
    fn other(self) -> Self {
        match self {
            Limb::RightArm => Limb::LeftArm,
            Limb::LeftArm => Limb::RightArm,
            Limb::RightLeg => Limb::LeftLeg,
            Limb::LeftLeg => Limb::RightLeg,
            same => same,
        }
    }
}

choice! {
    pub enum Tool {
        Pencil "pencil" "Pencil",
        Eraser "eraser" "Eraser",
        Fill "fill" "Fill",
        Picker "picker" "Pick a colour",
        Darker "darker" "Darker",
        Lighter "lighter" "Lighter",
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Step {
    px: Vec<u8>,
    slim: bool,
}

/// The skin in the editor.
#[derive(Clone, Debug)]
pub struct Drawing {
    px: Vec<u8>,
    slim: bool,
    pub name: String,
    pub mirrored: bool,
    /// Texels across.
    pub brush: u32,
    pub tool: Tool,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The pixels the stroke that is drawn has been over: it shades each only once.
    stroke: Option<Vec<bool>>,
    /// Goes up with every change.
    pub version: u64,
    pub saved: bool,
}

impl Drawing {
    pub fn new(name: &str, px: Vec<u8>, slim: bool) -> Option<Self> {
        (px.len() == PIXELS).then(|| Self {
            px,
            slim,
            name: name.into(),
            mirrored: false,
            brush: 1,
            tool: Tool::Pencil,
            undo: Vec::new(),
            redo: Vec::new(),
            stroke: None,
            version: 1,
            saved: true,
        })
    }

    /// Somebody plain to start from.
    pub fn plain(slim: bool) -> Self {
        let mut px = vec![0; PIXELS];
        for limb in LIMBS {
            for f in limb.faces(false, slim) {
                for (x, y) in (f.y..f.y + f.h).flat_map(|y| (f.x..f.x + f.w).map(move |x| (x, y))) {
                    let row = y - f.y;
                    let ink: Ink = match (limb, f.side) {
                        (Limb::Head, Side::Bottom) => [198, 147, 114, 255],
                        (Limb::Head, Side::Top) => [74, 49, 33, 255],
                        (Limb::Head, Side::Back) if row < 6 => [74, 49, 33, 255],
                        (Limb::Head, Side::Front) if row < 2 => [74, 49, 33, 255],
                        (Limb::Head, Side::Front) if row == 4 && [1, 6].contains(&(x - f.x)) => {
                            [255, 255, 255, 255]
                        }
                        (Limb::Head, Side::Front) if row == 4 && [2, 5].contains(&(x - f.x)) => {
                            [52, 74, 128, 255]
                        }
                        (Limb::Head, Side::Right | Side::Left) if row < 4 => [74, 49, 33, 255],
                        (Limb::Head, _) => [214, 163, 129, 255],
                        (Limb::Body, _) => [92, 108, 214, 255],
                        (Limb::RightArm | Limb::LeftArm, Side::Bottom) => [214, 163, 129, 255],
                        (Limb::RightArm | Limb::LeftArm, side) if row >= 4 && side != Side::Top => {
                            [214, 163, 129, 255]
                        }
                        (Limb::RightArm | Limb::LeftArm, _) => [92, 108, 214, 255],
                        (_, Side::Bottom) => [62, 64, 74, 255],
                        (_, side) if row >= 10 && side != Side::Top => [62, 64, 74, 255],
                        _ => [52, 58, 92, 255],
                    };
                    px[at(x, y)..][..4].copy_from_slice(&ink);
                }
            }
        }
        Self::new("My skin", px, slim).expect("made with the right size")
    }

    pub fn pixels(&self) -> &[u8] {
        &self.px
    }
    pub fn slim(&self) -> bool {
        self.slim
    }
    pub fn ink(&self, x: u32, y: u32) -> Ink {
        let i = at(x, y);
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }

    fn set(&mut self, x: u32, y: u32, ink: Ink) {
        if self.ink(x, y) != ink {
            self.px[at(x, y)..][..4].copy_from_slice(&ink);
            self.changed();
        }
    }

    fn changed(&mut self) {
        self.version += 1;
        self.saved = false;
    }

    /// Remembers how it is now.
    fn step(&mut self) {
        let step = self.now();
        if self.undo.last() != Some(&step) {
            self.undo.push(step);
        }
        if self.undo.len() > MOST_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn now(&self) -> Step {
        Step {
            px: self.px.clone(),
            slim: self.slim,
        }
    }

    fn put(&mut self, step: Step) -> Step {
        let old = self.now();
        (self.px, self.slim) = (step.px, step.slim);
        self.changed();
        old
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        self.stroke = None;
        while let Some(step) = self.undo.pop() {
            // A stroke that changed nothing is no step.
            if step != self.now() {
                let old = self.put(step);
                self.redo.push(old);
                return;
            }
        }
    }
    pub fn redo(&mut self) {
        self.stroke = None;
        if let Some(step) = self.redo.pop() {
            let old = self.put(step);
            self.undo.push(old);
        }
    }

    /// Arms of three pixels or four.
    pub fn set_slim(&mut self, slim: bool) {
        if slim == self.slim {
            return;
        }
        self.step();
        for outer in [false, true] {
            for limb in [Limb::RightArm, Limb::LeftArm] {
                let old = self.px.clone();
                let from = limb.faces(outer, self.slim);
                for (i, to) in limb.faces(outer, slim).into_iter().enumerate() {
                    for y in 0..to.h {
                        for x in 0..to.w {
                            // The last column twice, or left out.
                            let i = at(from[i].x + x.min(from[i].w - 1), from[i].y + y);
                            let ink = [old[i], old[i + 1], old[i + 2], old[i + 3]];
                            self.px[at(to.x + x, to.y + y)..][..4].copy_from_slice(&ink);
                        }
                    }
                }
                if slim {
                    let ([u, v], [w, h, d]) = limb.cube(outer, true);
                    let empty = [(u + 2 * d + 2 * w, v + d, 2, h), (u + d + 2 * w, v, 2, d)];
                    for (x0, y0, w, h) in empty {
                        for (x, y) in (y0..y0 + h).flat_map(|y| (x0..x0 + w).map(move |x| (x, y))) {
                            self.px[at(x, y)..][..4].copy_from_slice(&[0; 4]);
                        }
                    }
                }
            }
        }
        self.slim = slim;
        self.changed();
    }

    /// The limb and the side a pixel of the skin belongs to.
    fn face_at(&self, x: u32, y: u32) -> Option<(Limb, bool, Face)> {
        LIMBS.iter().find_map(|&limb| {
            [false, true].into_iter().find_map(|outer| {
                let faces = limb.faces(outer, self.slim);
                let face = faces.into_iter().find(|f| f.holds(x, y))?;
                Some((limb, outer, face))
            })
        })
    }

    /// Where a pixel is on the other half of the body.
    fn opposite(&self, x: u32, y: u32) -> Option<(u32, u32)> {
        let (limb, outer, face) = self.face_at(x, y)?;
        let side = match face.side {
            Side::Right => Side::Left,
            Side::Left => Side::Right,
            same => same,
        };
        let faces = limb.other().faces(outer, self.slim);
        let there = faces.into_iter().find(|f| f.side == side)?;
        Some((there.x + face.w - 1 - (x - face.x), there.y + (y - face.y)))
    }

    /// The tool at a pixel, its button held since `start`. The colour when it picked one.
    pub fn work(&mut self, x: u32, y: u32, ink: Ink, start: bool) -> Option<Ink> {
        if self.tool == Tool::Picker {
            return Some(self.ink(x, y)).filter(|ink| ink[3] > 0);
        }
        if start || self.stroke.is_none() {
            self.step();
            self.stroke = Some(vec![false; (SIDE * SIDE) as usize]);
        }
        let (_, _, face) = self.face_at(x, y)?;
        let mut spots = Vec::new();
        if self.tool == Tool::Fill {
            if start {
                self.spread(x, y, face, &mut spots);
            }
        } else {
            let half = (self.brush - 1) / 2;
            for (dx, dy) in (0..self.brush).flat_map(|y| (0..self.brush).map(move |x| (x, y))) {
                // It stops at the side's edge: what is beyond is somewhere else on the body.
                let (px, py) = (x + dx, y + dy);
                if px >= half && py >= half && face.holds(px - half, py - half) {
                    spots.push((px - half, py - half));
                }
            }
        }
        if self.mirrored {
            let there: Vec<_> = spots
                .iter()
                .filter_map(|&(x, y)| self.opposite(x, y))
                .collect();
            spots.extend(there);
        }
        for (x, y) in spots {
            let seen = (y * SIDE + x) as usize;
            let first = self
                .stroke
                .as_mut()
                .is_some_and(|s| !std::mem::replace(&mut s[seen], true));
            if first {
                self.touch(x, y, ink);
            }
        }
        None
    }

    fn touch(&mut self, x: u32, y: u32, ink: Ink) {
        let old = self.ink(x, y);
        let shade = |by: i16| {
            let of = |c: u8| (i16::from(c) + by).clamp(0, 255) as u8;
            [of(old[0]), of(old[1]), of(old[2]), old[3]]
        };
        let new = match self.tool {
            // The body itself can't have holes.
            Tool::Eraser if self.face_at(x, y).is_some_and(|f| f.1) => [0; 4],
            Tool::Eraser => [255; 4],
            Tool::Darker if old[3] > 0 => shade(-14),
            Tool::Lighter if old[3] > 0 => shade(14),
            Tool::Darker | Tool::Lighter | Tool::Picker => old,
            Tool::Pencil | Tool::Fill => ink,
        };
        self.set(x, y, new);
    }

    /// The pixels of one colour round `(x, y)` on its side.
    fn spread(&self, x: u32, y: u32, face: Face, found: &mut Vec<(u32, u32)>) {
        let like = self.ink(x, y);
        found.push((x, y));
        let mut next = 0;
        while let Some(&(x, y)) = found.get(next) {
            next += 1;
            let around = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ];
            for (x, y) in around {
                if face.holds(x, y) && self.ink(x, y) == like && !found.contains(&(x, y)) {
                    found.push((x, y));
                }
            }
        }
    }

    pub fn let_go(&mut self) {
        self.stroke = None;
    }

    /// Takes the clothes off: everything of the outer layer.
    pub fn clear_outer(&mut self) {
        self.step();
        for limb in LIMBS {
            for f in limb.faces(true, self.slim) {
                for (x, y) in (f.y..f.y + f.h).flat_map(|y| (f.x..f.x + f.w).map(move |x| (x, y))) {
                    self.set(x, y, [0; 4]);
                }
            }
        }
    }

    pub fn png(&self) -> Vec<u8> {
        crate::png_of(SIDE, SIDE, &self.px)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Ink = [250, 0, 0, 255];

    #[test]
    fn a_side_has_its_place_on_the_skin() {
        let faces = Limb::Head.faces(false, false);
        let of = |side| faces.iter().find(|f| f.side == side).unwrap();
        assert_eq!((of(Side::Front).x, of(Side::Front).y), (8, 8));
        assert_eq!((of(Side::Back).x, of(Side::Top).x), (24, 8));
        assert_eq!(of(Side::Bottom).x, 16);
        assert_eq!(Limb::Body.sheet(false, false), [16, 16, 24, 16]);
        assert_eq!(Limb::LeftArm.sheet(true, true), [48, 48, 14, 16]);
        // No two sides share a pixel, on either body.
        for slim in [false, true] {
            let mut seen = vec![false; 64 * 64];
            for limb in LIMBS {
                for f in [false, true].into_iter().flat_map(|o| limb.faces(o, slim)) {
                    for y in f.y..f.y + f.h {
                        for x in f.x..f.x + f.w {
                            assert!(!std::mem::replace(&mut seen[(y * 64 + x) as usize], true));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_stroke_is_undone_at_once_and_stops_at_the_edge() {
        let mut skin = Drawing::plain(false);
        let before = skin.pixels().to_vec();
        skin.brush = 3;
        skin.work(8, 8, RED, true);
        skin.work(9, 8, RED, false);
        assert_eq!(skin.ink(8, 9), RED);
        // The right side of the head and its top are not the face.
        assert_ne!(skin.ink(7, 8), RED);
        assert_ne!(skin.ink(8, 7), RED);
        skin.let_go();
        assert!(skin.can_undo() && !skin.saved);
        skin.undo();
        assert_eq!(skin.pixels(), before);
        skin.redo();
        assert_eq!(skin.ink(8, 9), RED);
    }

    #[test]
    fn mirrored_it_draws_on_both_arms() {
        let mut skin = Drawing::plain(true);
        skin.mirrored = true;
        // The front of the right arm, its outer column: x 44 of 44..47.
        skin.work(44, 24, RED, true);
        assert_eq!(skin.ink(44, 24), RED);
        // The left arm's front is 36..39; its outer column is the last.
        assert_eq!(skin.ink(38, 56), RED);
        skin.work(9, 12, RED, true);
        assert_eq!(skin.ink(14, 12), RED);
    }

    #[test]
    fn fill_shade_and_pick() {
        let mut skin = Drawing::plain(false);
        skin.tool = Tool::Fill;
        skin.work(20, 20, RED, true);
        assert_eq!(skin.ink(27, 31), RED);
        assert_ne!(skin.ink(28, 31), RED);
        skin.tool = Tool::Darker;
        skin.work(20, 20, RED, true);
        skin.work(20, 20, RED, false);
        assert_eq!(skin.ink(20, 20), [236, 0, 0, 255]);
        skin.tool = Tool::Picker;
        assert_eq!(skin.work(27, 31, RED, true), Some(RED));
        // Nothing is drawn on the hat yet.
        assert_eq!(skin.work(41, 10, RED, true), None);
        skin.tool = Tool::Eraser;
        skin.work(20, 20, RED, true);
        assert_eq!(skin.ink(20, 20), [255; 4]);
    }

    #[test]
    fn slim_arms_can_be_told_and_changed() {
        let mut skin = Drawing::plain(false);
        assert!(!is_slim(skin.pixels()));
        skin.set_slim(true);
        assert!(is_slim(skin.pixels()) && skin.slim());
        skin.set_slim(false);
        assert!(!is_slim(skin.pixels()));
        assert!(is_slim(Drawing::plain(true).pixels()));
        // Reading fills the empty places of the inner layer with black, as the game does.
        let back = read(&skin.png()).unwrap();
        let both = back.chunks(4).zip(skin.pixels().chunks(4));
        assert!(both.clone().any(|(_, was)| was[3] == 255));
        assert!(both.clone().all(|(is, was)| was[3] == 0 || is == was));
        assert!(!is_slim(&back));
        assert!(read(&crate::png_of(10, 10, &[0; 400])).is_err());
    }
}
