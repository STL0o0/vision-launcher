//! Pictures that are in no resource pack: an album cover, a pack's icon, a file of the player's.
use horizon_client_render::hud::{HudBatch, decode_image_bytes, pictures::Picture};
use std::{fmt, sync::Arc};

/// A picture ready to be drawn. Two are the same when they were loaded together.
#[derive(Clone)]
pub struct Photo {
    pub(crate) picture: Arc<Picture>,
    pub width: u32,
    pub height: u32,
}

impl PartialEq for Photo {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.picture, &other.picture)
    }
}
impl fmt::Debug for Photo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Photo({}x{})", self.width, self.height)
    }
}

/// How a picture is made ready.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ready {
    /// Made smaller until neither side is longer.
    pub most: u32,
    /// The corners' radius as a part of the shorter side, 0 to 0.5.
    pub round: f32,
    /// Smooth when stretched rather than made of squares.
    pub smooth: bool,
}

impl Default for Ready {
    fn default() -> Self {
        Self {
            most: 512,
            round: 0.0,
            smooth: true,
        }
    }
}

impl Photo {
    /// A PNG, JPEG or WebP file's bytes. None when they are something else or far too big.
    pub fn load(bytes: &[u8], ready: Ready) -> Option<Self> {
        let (w, h, rgba) = decode_image_bytes(bytes).ok()?;
        Self::new(w, h, rgba, ready)
    }

    pub fn new(w: u32, h: u32, rgba: Vec<u8>, ready: Ready) -> Option<Self> {
        if w == 0 || h == 0 || rgba.len() != w as usize * h as usize * 4 {
            return None;
        }
        let (width, height, mut pixels) = shrunk(w, h, rgba, ready.most.max(1));
        rounded(width, height, &mut pixels, ready.round);
        Some(Self {
            picture: Picture::own(width, height, pixels, ready.smooth),
            width,
            height,
        })
    }

    /// Draws all of it in `[x, y, width, height]` of the interface, tinted and faded by `argb`.
    pub fn draw(&self, batch: &mut HudBatch, rect: [f32; 4], argb: u32) {
        batch.own_picture(&self.picture, rect, [0.0, 0.0, 1.0, 1.0], argb);
    }

    /// The mean colour of what is not see-through, RGB.
    pub fn mean(&self) -> u32 {
        let mut sum = [0u64; 4];
        for p in self.picture.pixels().as_chunks::<4>().0 {
            for i in 0..3 {
                sum[i] += u64::from(p[i]) * u64::from(p[3]);
            }
            sum[3] += u64::from(p[3]);
        }
        let of = |i: usize| (sum[i] / sum[3].max(1)) as u32;
        of(0) << 16 | of(1) << 8 | of(2)
    }
}

/// Each pixel the mean of those it stands for, so that a big picture doesn't flicker when small.
fn shrunk(w: u32, h: u32, rgba: Vec<u8>, most: u32) -> (u32, u32, Vec<u8>) {
    if w.max(h) <= most {
        return (w, h, rgba);
    }
    let by = f64::from(most) / f64::from(w.max(h));
    let size = |v: u32| ((f64::from(v) * by).round() as u32).max(1);
    let (nw, nh) = (size(w), size(h));
    let mut out = Vec::with_capacity(nw as usize * nh as usize * 4);
    let span = |i: u32, from: u32, to: u32| {
        let at = |i: u32| (u64::from(i) * u64::from(from) / u64::from(to)) as usize;
        at(i)..at(i + 1).max(at(i) + 1)
    };
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0u32; 4];
            let mut count = 0;
            for sy in span(y, h, nh) {
                for sx in span(x, w, nw) {
                    let at = (sy * w as usize + sx) * 4;
                    let alpha = u32::from(rgba[at + 3]);
                    for i in 0..3 {
                        sum[i] += u32::from(rgba[at + i]) * alpha;
                    }
                    sum[3] += alpha;
                    count += 1;
                }
            }
            for i in 0..3 {
                out.push((sum[i] / sum[3].max(1)) as u8);
            }
            out.push((sum[3] / count) as u8);
        }
    }
    (nw, nh, out)
}

fn rounded(w: u32, h: u32, pixels: &mut [u8], part: f32) {
    let radius = part.clamp(0.0, 0.5) * w.min(h) as f32;
    if radius <= 0.0 {
        return;
    }
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i as u32 % w) as f32 + 0.5 - hw;
        let y = (i as u32 / w) as f32 + 0.5 - hh;
        let (dx, dy) = (x.abs() - hw + radius, y.abs() - hh + radius);
        if dx > 0.0 && dy > 0.0 {
            let inside = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            p[3] = (f32::from(p[3]) * inside) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_is_made_smaller_and_round() {
        let red = [200u8, 0, 0, 255].repeat(400 * 200);
        let ready = Ready {
            most: 100,
            round: 0.5,
            smooth: true,
        };
        let photo = Photo::new(400, 200, red, ready).unwrap();
        assert_eq!((photo.width, photo.height), (100, 50));
        assert_eq!(photo.mean(), 0xC8_0000);
        assert_eq!(photo.picture.pixels()[3], 0);
        let middle = (25 * 100 + 50) * 4;
        assert_eq!(photo.picture.pixels()[middle + 3], 255);
        assert!(Photo::new(2, 2, vec![0; 3], ready).is_none());
        assert!(Photo::load(b"not a picture", ready).is_none());
    }
}
