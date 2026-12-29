//! The player's skin: their face for the header, and their body, which can be turned
use iced::widget::image::Handle;

/// The body's picture, in pixels. It is shown at half this size, which smooths its edges
pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 520;

pub struct Skin {
    pixels: image::RgbaImage,
    slim: bool,
    pub face: Handle,
}

/// A box of the body in skin pixels: its lowest corner, its size, and the corner of its picture
/// in the skin, for the body and for the layer worn over it
struct Part {
    at: [f32; 3],
    size: [f32; 3],
    skin: [f32; 2],
    over: [f32; 2],
    puff: f32,
}

impl Skin {
    /// `None` unless it is a skin: a PNG of 64 by 64, or 64 by 32 as they once were
    pub fn read(png: &[u8], slim: bool) -> Option<Self> {
        let pixels = image::load_from_memory_with_format(png, image::ImageFormat::Png)
            .ok()?
            .into_rgba8();
        if pixels.width() != 64 || !matches!(pixels.height(), 32 | 64) {
            return None;
        }
        // Blown up here, so that it stays sharp at any size
        const SCALE: u32 = 12;
        let face = image::RgbaImage::from_fn(8 * SCALE, 8 * SCALE, |x, y| {
            let (x, y) = (x / SCALE, y / SCALE);
            let hat = *pixels.get_pixel(40 + x, 8 + y);
            if hat[3] > 127 { hat } else { *pixels.get_pixel(8 + x, 8 + y) }
        });
        Some(Self {
            pixels,
            slim,
            face: Handle::from_rgba(8 * SCALE, 8 * SCALE, face.into_raw()),
        })
    }

    fn parts(&self) -> [Part; 6] {
        let arm = if self.slim { 3.0 } else { 4.0 };
        let old = self.pixels.height() == 32;
        // The first skins had one arm and one leg, used for both sides
        let left = |new: [f32; 2], right: [f32; 2]| if old { right } else { new };
        let part = |at, size, skin, over, puff| Part { at, size, skin, over, puff };
        let limb = [4.0, 12.0, 4.0];
        [
            part([-4.0, 24.0, -4.0], [8.0; 3], [0.0, 0.0], [32.0, 0.0], 0.5),
            part([-4.0, 12.0, -2.0], [8.0, 12.0, 4.0], [16.0, 16.0], [16.0, 32.0], 0.25),
            part([-4.0 - arm, 12.0, -2.0], [arm, 12.0, 4.0], [40.0, 16.0], [40.0, 32.0], 0.25),
            part([4.0, 12.0, -2.0], [arm, 12.0, 4.0], left([32.0, 48.0], [40.0, 16.0]), [48.0, 48.0], 0.25),
            part([-4.0, 0.0, -2.0], limb, [0.0, 16.0], [0.0, 32.0], 0.25),
            part([0.0, 0.0, -2.0], limb, left([16.0, 48.0], [0.0, 16.0]), [0.0, 48.0], 0.25),
        ]
    }

    /// The body turned by `yaw` radians, seen from a little above
    pub fn body(&self, yaw: f32) -> Handle {
        let parts = self.parts();
        let old = self.pixels.height() == 32;
        let (sin, cos) = yaw.sin_cos();
        let (tilt_sin, tilt_cos) = 0.16f32.sin_cos();
        // From the screen's axes to the body's
        let turn = |[x, y, z]: [f32; 3]| {
            let (y, z) = (y * tilt_cos + z * tilt_sin, z * tilt_cos - y * tilt_sin);
            [x * cos - z * sin, y, x * sin + z * cos]
        };
        let ray = turn([0.0, 0.0, -1.0]);
        let scale = 36.0 / HEIGHT as f32;
        let picture = image::RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
            let right = (x as f32 + 0.5 - WIDTH as f32 / 2.0) * scale;
            let up = (HEIGHT as f32 / 2.0 - y as f32 - 0.5) * scale;
            let mut from = turn([right, up, 50.0]);
            from[1] += 16.0;
            let mut nearest = (f32::MAX, image::Rgba([0; 4]));
            for (i, part) in parts.iter().enumerate() {
                self.hit(part, part.skin, 0.0, from, ray, &mut nearest);
                if !old || i == 0 {
                    self.hit(part, part.over, part.puff, from, ray, &mut nearest);
                }
            }
            nearest.1
        });
        Handle::from_rgba(WIDTH, HEIGHT, picture.into_raw())
    }

    /// Where the ray meets the box, if that is nearer than `nearest` and its pixel there is solid
    fn hit(
        &self,
        part: &Part,
        [u, v]: [f32; 2],
        puff: f32,
        from: [f32; 3],
        ray: [f32; 3],
        nearest: &mut (f32, image::Rgba<u8>),
    ) {
        let (mut enter, mut leave, mut side) = (f32::MIN, f32::MAX, 0);
        for axis in 0..3 {
            let (low, high) = (part.at[axis] - puff, part.at[axis] + part.size[axis] + puff);
            // Never exactly 0, which would divide 0 by 0 on a face's plane
            let step = if ray[axis].abs() < 1e-6 { 1e-6 } else { ray[axis] };
            let (a, b) = ((low - from[axis]) / step, (high - from[axis]) / step);
            if a.min(b) > enter {
                (enter, side) = (a.min(b), axis);
            }
            leave = leave.min(a.max(b));
        }
        if enter > leave || enter >= nearest.0 {
            return;
        }
        // How far along the box the ray meets it, 0 to 1
        let along = |axis: usize| {
            let at = from[axis] + ray[axis] * enter - part.at[axis] + puff;
            (at / (part.size[axis] + 2.0 * puff)).clamp(0.0, 0.999)
        };
        let [w, h, d] = part.size;
        let from_low = ray[side] > 0.0;
        // The face's place in the skin, where on it, and how light it is
        let (corner, [fw, fh], [x, y], light) = match (side, from_low) {
            (0, true) => ([u, v + d], [d, h], [along(2), 1.0 - along(1)], 0.78),
            (0, false) => ([u + d + w, v + d], [d, h], [1.0 - along(2), 1.0 - along(1)], 0.78),
            (1, true) => ([u + d + w, v], [w, d], [along(0), along(2)], 0.6),
            (1, false) => ([u + d, v], [w, d], [along(0), along(2)], 1.0),
            (_, true) => ([u + 2.0 * d + w, v + d], [w, h], [1.0 - along(0), 1.0 - along(1)], 0.9),
            (_, false) => ([u + d, v + d], [w, h], [along(0), 1.0 - along(1)], 0.95),
        };
        let (x, y) = ((corner[0] + x * fw) as u32, (corner[1] + y * fh) as u32);
        let Some(&image::Rgba([r, g, b, a])) = self.pixels.get_pixel_checked(x, y) else {
            return;
        };
        if a > 127 {
            let lit = |value: u8| (f32::from(value) * light) as u8;
            *nearest = (enter, image::Rgba([lit(r), lit(g), lit(b), 255]));
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A skin with a color of its own on each part's front, and an empty outer layer
    pub fn png() -> Vec<u8> {
        let pixels = image::RgbaImage::from_fn(64, 64, |x, y| {
            let front = |u: u32, v: u32, w: u32, h: u32| {
                (u..u + w).contains(&x) && (v..v + h).contains(&y)
            };
            image::Rgba(if front(32, 0, 32, 16) || front(16, 32, 40, 16) || front(48, 48, 16, 16) {
                [0; 4]
            } else if front(8, 8, 8, 8) {
                [240, 200, 160, 255]
            } else if front(20, 20, 8, 12) {
                [40, 90, 200, 255]
            } else if front(44, 20, 4, 12) {
                [200, 40, 40, 255]
            } else if front(36, 52, 4, 12) {
                [40, 200, 40, 255]
            } else {
                [90, 90, 110, 255]
            })
        });
        let mut out = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_body_faces_the_player_with_its_right_arm_on_their_left() {
        let skin = Skin::read(&png(), false).unwrap();
        let Handle::Rgba { pixels, .. } = skin.body(0.0) else {
            panic!("not pixels")
        };
        let at = |x: u32, y: u32| {
            let i = ((y * WIDTH + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        let (middle, chest) = (WIDTH / 2, HEIGHT * 45 / 100);
        assert_eq!(at(2, 2), [0; 4], "nothing beside the body");
        assert!(at(middle, HEIGHT / 6)[0] > 200, "the face");
        assert!(at(middle, chest)[2] > 150, "the chest");
        assert!(at(middle - 85, chest)[0] > 150, "the right arm");
        assert!(at(middle + 85, chest)[1] > 150, "the left arm");
    }

    #[test]
    fn only_skins_are_read() {
        assert!(Skin::read(b"nonsense", false).is_none());
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(16, 16).write_to(&mut out, image::ImageFormat::Png).unwrap();
        assert!(Skin::read(&out.into_inner(), false).is_none());
    }
}
