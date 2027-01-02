//! Album covers: the picture, the colours it lends and what it looks like behind something.
use crate::photo::{Photo, Ready};
use horizon_client_render::hud::decode_image_bytes;
use std::sync::{Arc, Mutex};
use vision_media::Art;

/// Something that takes a while, worked out on a thread of its own whenever `K` changes. What
/// was there before stays until the new one is ready.
pub struct Later<K, V> {
    of: Option<K>,
    slot: Arc<Mutex<Option<Option<V>>>>,
    last: Option<V>,
}

impl<K, V> Default for Later<K, V> {
    fn default() -> Self {
        Self {
            of: None,
            slot: Arc::default(),
            last: None,
        }
    }
}

impl<K: PartialEq, V: Clone + Send + 'static> Later<K, V> {
    pub fn get(&mut self, of: K, make: impl FnOnce() -> Option<V> + Send + 'static) -> Option<V> {
        if self.of.as_ref() != Some(&of) {
            self.of = Some(of);
            self.slot = Arc::default();
            let slot = self.slot.clone();
            let run = move || {
                let made = make();
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(made);
            };
            if std::thread::Builder::new()
                .name("vision-cover".into())
                .spawn(run)
                .is_err()
            {
                self.last = None;
            }
        }
        if let Some(made) = self.slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.last = made;
        }
        self.last.clone()
    }
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

/// A cover ready to be drawn: square, or as wide as a video's picture is.
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    pub photo: Photo,
    /// Its strongest colour and the mean of all of it.
    pub vivid: u32,
    pub mean: u32,
}

/// One cover, whichever plays.
#[derive(Default)]
pub struct Covers(Later<(Arc<Art>, u32), Cover>);

impl Covers {
    /// The cover with corners of `round` (0 to 0.5) of its side.
    pub fn get(&mut self, art: Option<&Arc<Art>>, round: f32) -> Option<Cover> {
        let Some(art) = art else {
            self.0.forget();
            return None;
        };
        let art = art.clone();
        self.0.get((art.clone(), (round * 1000.0) as u32), move || {
            let (w, h, rgba) = decode_image_bytes(&art.bytes).ok()?;
            let (w, h, rgba) = as_shown(w, h, rgba);
            let (vivid, mean) = (vivid(&rgba), mean(&rgba));
            let ready = Ready {
                most: 256,
                round,
                smooth: true,
            };
            let photo = Photo::new(w, h, rgba, ready)?;
            Some(Cover { photo, vivid, mean })
        })
    }
}

/// A cover blurred to go behind a box.
#[derive(Default)]
pub struct Backdrop(Later<(Arc<Art>, [u32; 7]), Photo>);

impl Backdrop {
    /// For a box `w` by `h` with corners of `radii`, blurred by `blur`, all in the same unit;
    /// `fine` pixels to a unit.
    pub fn get(
        &mut self,
        art: &Arc<Art>,
        (w, h): (f32, f32),
        radii: [f32; 4],
        blur: f32,
        fine: f32,
    ) -> Option<Photo> {
        let fine = fine.min(640.0 / w.max(h).max(1.0));
        // A box that grows by less than this gets the same picture, stretched.
        let step = |v: f32| ((v * fine / 8.0).ceil() * 8.0).max(8.0) as u32;
        let (pw, ph) = (step(w), step(h));
        let px = |v: f32| (v * fine).round() as u32;
        let [a, b, c, d] = radii.map(px);
        let art = art.clone();
        self.0
            .get((art.clone(), [pw, ph, a, b, c, d, px(blur)]), move || {
                let (iw, ih, rgba) = decode_image_bytes(&art.bytes).ok()?;
                let small = Photo::new(
                    iw,
                    ih,
                    rgba,
                    Ready {
                        most: 128,
                        ..Ready::default()
                    },
                )?;
                let pixels = behind(&small, (pw, ph), blur * fine, [a, b, c, d]);
                Photo::new(
                    pw,
                    ph,
                    pixels,
                    Ready {
                        most: 1024,
                        ..Ready::default()
                    },
                )
            })
    }
}

/// An album's picture that is nearly square is cut to be it; a video's stays whole.
fn as_shown(w: u32, h: u32, rgba: Vec<u8>) -> (u32, u32, Vec<u8>) {
    if w.max(h) * 100 > w.min(h) * 108 {
        return (w, h, rgba);
    }
    let (side, square) = squared(w, h, &rgba);
    (side, side, square)
}

/// A picture `w` by `h` as big as `area` allows, whole and in its middle.
pub fn fitted((w, h): (u32, u32), [x, y, aw, ah]: [f32; 4]) -> [f32; 4] {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let by = (aw / w).min(ah / h);
    let (w, h) = (w * by, h * by);
    [x + (aw - w) / 2.0, y + (ah - h) / 2.0, w, h]
}

/// The middle of a picture.
fn squared(w: u32, h: u32, rgba: &[u8]) -> (u32, Vec<u8>) {
    let side = w.min(h);
    let (x, y) = ((w - side) / 2, (h - side) / 2);
    let mut out = Vec::with_capacity(side as usize * side as usize * 4);
    for row in y..y + side {
        let from = (row * w + x) as usize * 4;
        out.extend_from_slice(&rgba[from..from + side as usize * 4]);
    }
    (side, out)
}

fn behind(art: &Photo, (w, h): (u32, u32), blur: f32, radii: [u32; 4]) -> Vec<u8> {
    let (aw, ah) = (art.width as f32, art.height as f32);
    // The blur reaches past the box, so the part that shows is smaller than what is covered.
    let bleed = blur * 3.0;
    let (tw, th) = (w as f32 + 2.0 * bleed, h as f32 + 2.0 * bleed);
    let by = (aw / tw).min(ah / th);
    let (left, top) = ((aw - tw * by) / 2.0, (ah - th * by) / 2.0);
    let mut soft: Vec<f32> = art.picture.pixels().iter().map(|v| f32::from(*v)).collect();
    blurred(
        &mut soft,
        (art.width as usize, art.height as usize),
        blur * by,
    );
    let at = |x: usize, y: usize, c: usize| soft[(y * art.width as usize + x) * 4 + c];
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let sy = (top + (y as f32 + 0.5 + bleed) * by - 0.5).clamp(0.0, ah - 1.0);
        for x in 0..w {
            let sx = (left + (x as f32 + 0.5 + bleed) * by - 0.5).clamp(0.0, aw - 1.0);
            let (x0, y0) = (sx as usize, sy as usize);
            let (x1, y1) = (
                (x0 + 1).min(art.width as usize - 1),
                (y0 + 1).min(art.height as usize - 1),
            );
            let (fx, fy) = (sx.fract(), sy.fract());
            for c in 0..3 {
                let up = at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx;
                let low = at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx;
                out.push((up * (1.0 - fy) + low * fy).round() as u8);
            }
            out.push((255.0 * inside((x, y), (w, h), radii)).round() as u8);
        }
    }
    out
}

/// How much of a pixel is in a box with these corners, from the top left clockwise.
fn inside((x, y): (u32, u32), (w, h): (u32, u32), radii: [u32; 4]) -> f32 {
    let (right, low) = (x * 2 >= w, y * 2 >= h);
    let radius = radii[match (right, low) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    }]
    .min(w.min(h) / 2) as f32;
    let from = |v: u32, size: u32| (v as f32 + 0.5).min(size as f32 - v as f32 - 0.5);
    let (dx, dy) = (radius - from(x, w), radius - from(y, h));
    if dx <= 0.0 || dy <= 0.0 {
        1.0
    } else {
        (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0)
    }
}

/// Three box blurs, which together are as good as a Gaussian one.
fn blurred(pixels: &mut [f32], (w, h): (usize, usize), sigma: f32) {
    if sigma <= 0.0 {
        return;
    }
    let radius = (((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0)
        .round()
        .max(1.0) as usize;
    let mut line = Vec::new();
    for _ in 0..3 {
        // Every row, then every column.
        for (lines, length, across, along) in [(h, w, w * 4, 4), (w, h, 4, w * 4)] {
            for (l, c) in (0..lines).flat_map(|l| (0..3).map(move |c| (l, c))) {
                let start = l * across + c;
                line.clear();
                line.extend((0..length).map(|i| pixels[start + i * along]));
                let near = |i: isize| line[i.clamp(0, length as isize - 1) as usize];
                let reach = radius as isize;
                let mut sum: f32 = (-reach..=reach).map(near).sum();
                for i in 0..length {
                    pixels[start + i * along] = sum / (2 * radius + 1) as f32;
                    let i = i as isize;
                    sum += near(i + reach + 1) - near(i - reach);
                }
            }
        }
    }
}

fn mean(rgba: &[u8]) -> u32 {
    let mut sum = [0u64; 4];
    for p in rgba.as_chunks::<4>().0 {
        for i in 0..3 {
            sum[i] += u64::from(p[i]);
        }
        sum[3] += 1;
    }
    let [r, g, b] = [0, 1, 2].map(|i| (sum[i] / sum[3].max(1)) as u32);
    0xFF00_0000 | r << 16 | g << 8 | b
}

/// The colour a picture is remembered by: the mean of the hue there is most of, counting strong
/// colours more, and light enough to be seen on a dark card.
fn vivid(rgba: &[u8]) -> u32 {
    const HUES: usize = 24;
    let mut sums = [[0.0f32; 4]; HUES];
    for p in rgba.as_chunks::<4>().0 {
        let [r, g, b] = [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0);
        let (hue, saturation, _) = to_hsl(r, g, b);
        let most = r.max(g).max(b);
        let weight = saturation * saturation * most * (most - r.min(g).min(b));
        let sum = &mut sums[(hue / 360.0 * HUES as f32) as usize % HUES];
        for (slot, v) in sum.iter_mut().zip([r, g, b, 1.0]) {
            *slot += v * weight;
        }
    }
    // Neighbours are the same colour to the eye.
    let near = |i: usize| -> [f32; 4] {
        let around = [sums[(i + HUES - 1) % HUES], sums[i], sums[(i + 1) % HUES]];
        [0, 1, 2, 3].map(|c| around.iter().map(|s| s[c]).sum())
    };
    let best = (0..HUES).map(near).max_by(|a, b| a[3].total_cmp(&b[3]));
    let [r, g, b, weight] = best.unwrap_or_default();
    let enough = rgba.len() as f32 / 4.0 * 0.002;
    if weight < enough {
        // Black and white.
        let grey = (mean(rgba) & 0xFF).max(0xC8);
        return 0xFF00_0000 | grey << 16 | grey << 8 | grey;
    }
    let (hue, saturation, light) = to_hsl(r / weight, g / weight, b / weight);
    from_hsl(hue, saturation.max(0.45), light.clamp(0.55, 0.8))
}

fn to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (span, light) = (most - least, (most + least) / 2.0);
    if span <= 0.0 {
        return (0.0, 0.0, light);
    }
    let hue = if most == r {
        ((g - b) / span).rem_euclid(6.0)
    } else if most == g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    (
        hue * 60.0,
        span / (1.0 - (2.0 * light - 1.0).abs()).max(1e-6),
        light,
    )
}

fn from_hsl(hue: f32, saturation: f32, light: f32) -> u32 {
    let reach = saturation * light.min(1.0 - light);
    let part = |n: f32| {
        let k = (n + hue / 30.0).rem_euclid(12.0);
        let v = light - reach * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v * 255.0).round().clamp(0.0, 255.0) as u32
    };
    0xFF00_0000 | part(0.0) << 16 | part(8.0) << 8 | part(4.0)
}

/// `argb` with its saturation multiplied and made lighter (up to 1) or darker (down to -1).
pub fn adjusted(argb: u32, saturation: f32, light: f32) -> u32 {
    let [r, g, b] = [16, 8, 0].map(|s| (argb >> s & 0xFF) as f32 / 255.0);
    let (hue, s, l) = to_hsl(r, g, b);
    let l = if light >= 0.0 {
        l + (1.0 - l) * light
    } else {
        l * (1.0 + light)
    };
    let rgb = from_hsl(hue, (s * saturation).clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    argb & 0xFF00_0000 | rgb & 0x00FF_FFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_picture_is_shown_whole() {
        assert_eq!(fitted((1280, 720), [0.0, 0.0, 160.0, 160.0]), [0.0, 35.0, 160.0, 90.0]);
        assert_eq!(fitted((1280, 720), [10.0, 0.0, 320.0, 180.0]), [10.0, 0.0, 320.0, 180.0]);
        assert_eq!(fitted((300, 300), [0.0, 0.0, 320.0, 180.0]), [70.0, 0.0, 180.0, 180.0]);
        assert_eq!(as_shown(160, 90, vec![0; 160 * 90 * 4]).0, 160);
        assert_eq!(as_shown(102, 100, vec![0; 102 * 100 * 4]).0, 100);
    }

    #[test]
    fn a_cover_lends_its_strongest_colour() {
        // Mostly grey, some dark red.
        let mut rgba = [90u8, 90, 90, 255].repeat(900);
        rgba.extend([120u8, 10, 10, 255].repeat(100));
        let red = vivid(&rgba);
        assert!(red >> 16 & 0xFF > 200 && red & 0xFF < 130, "{red:08x}");
        let grey = vivid(&[40u8, 40, 40, 255].repeat(100));
        assert_eq!(grey, 0xFFC8_C8C8);
        assert_eq!(adjusted(0x80FF_0000, 1.0, 0.0), 0x80FF_0000);
        assert_eq!(adjusted(0xFFFF_0000, 0.0, 0.0), 0xFF80_8080);
        assert_eq!(adjusted(0xFF12_3456, 1.0, 1.0), 0xFFFF_FFFF);
        for colour in [0xFF7C_E0A8, 0xFF10_2030, 0xFFFF_FF00] {
            let same = adjusted(colour, 1.0, 0.0);
            let off = |s: u32| (colour >> s & 0xFF).abs_diff(same >> s & 0xFF);
            assert!(
                off(0) <= 1 && off(8) <= 1 && off(16) <= 1,
                "{colour:08x} {same:08x}"
            );
        }
    }

    #[test]
    fn what_goes_behind_a_box_has_its_corners() {
        let half: Vec<u8> = (0..64 * 64)
            .flat_map(|i| {
                if i % 64 < 32 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                }
            })
            .collect();
        let photo = Photo::new(64, 64, half, Ready::default()).unwrap();
        let out = behind(&photo, (80, 40), 4.0, [10, 0, 10, 0]);
        let at = |x: usize, y: usize| &out[(y * 80 + x) * 4..][..4];
        assert_eq!((at(0, 0)[3], at(79, 0)[3]), (0, 255));
        assert_eq!((at(79, 39)[3], at(0, 39)[3]), (0, 255));
        assert_eq!(at(2, 20), [255, 0, 0, 255]);
        let middle = at(40, 20);
        assert!(middle[0] > 90 && middle[2] > 90, "{middle:?}");
    }
}
