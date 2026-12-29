//! A cape read from a picture: Minecraft's own layout, LabyMod's, OptiFine's, frames under each
//! other or in a GIF, or any other picture, which is then put on the back.
use std::borrow::Cow;

/// How many texels a cape's sheet is wide and high: with an elytra's wings, and without.
const WINGED: (u32, u32) = (46, 22);
const PLAIN: (u32, u32) = (22, 17);
/// Minecraft's sheet, of which only `WINGED` is used.
const SHEET: (u32, u32) = (64, 32);
/// The outer side of the back: where it is and how big.
const BACK: [u32; 4] = [1, 1, 10, 16];

/// The most pixels of a cape in memory, in bytes.
const MOST: usize = 48 << 20;
const MOST_FRAMES: usize = 600;
/// Frames of a strip have no times of their own.
const STRIP_MS: u32 = 100;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub rgba: Vec<u8>,
    pub ms: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cape {
    pub width: u32,
    pub height: u32,
    /// Whether its elytra is in the picture too.
    pub wings: bool,
    pub frames: Vec<Frame>,
}

impl Cape {
    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.starts_with(b"GIF8") {
            return read_gif(bytes);
        }
        let (w, h, rgba) = horizon_client_render::hud::decode_image_bytes(bytes)
            .map_err(|_| "That is not a picture Vision can read.")?;
        let picture = Pixels {
            w,
            h,
            rgba: rgba.into(),
        };
        let mut making = Making::default();
        for (y, h) in strip(&picture) {
            making.add(&picture.cut([0, y, w, h]), STRIP_MS);
        }
        making.done()
    }

    /// What of a sheet of 64 by 32 texels `[u0, v0, u1, v1]` of this picture is.
    pub fn uv(&self) -> [f32; 4] {
        let (u, v) = if self.wings { WINGED } else { PLAIN };
        [
            0.0,
            0.0,
            SHEET.0 as f32 / u as f32,
            SHEET.1 as f32 / v as f32,
        ]
    }

    /// The frame that shows `ms` after it was put on.
    pub fn at(&self, ms: u64) -> usize {
        let all: u64 = self.frames.iter().map(|f| u64::from(f.ms)).sum();
        let mut left = ms % all.max(1);
        for (i, f) in self.frames.iter().enumerate() {
            match left.checked_sub(u64::from(f.ms)) {
                Some(rest) => left = rest,
                None => return i,
            }
        }
        0
    }

    pub fn moves(&self) -> bool {
        self.frames.len() > 1
    }

    /// The side everybody sees, of one frame.
    pub fn back(&self, frame: usize) -> (u32, u32, Vec<u8>) {
        let scale = self.width / if self.wings { WINGED.0 } else { PLAIN.0 };
        let sheet = Pixels {
            w: self.width,
            h: self.height,
            rgba: Cow::Borrowed(&self.frames[frame].rgba),
        };
        let back = sheet.cut(BACK.map(|v| v * scale));
        (back.w, back.h, back.rgba.into_owned())
    }
}

struct Pixels<'a> {
    w: u32,
    h: u32,
    rgba: Cow<'a, [u8]>,
}

impl Pixels<'_> {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.w as usize + x as usize) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    fn cut(&self, [x, y, w, h]: [u32; 4]) -> Pixels<'static> {
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        for row in y..y + h {
            let from = (row as usize * self.w as usize + x as usize) * 4;
            rgba.extend_from_slice(&self.rgba[from..from + w as usize * 4]);
        }
        Pixels {
            w,
            h,
            rgba: rgba.into(),
        }
    }

    /// `w` by `h` of them, each the mean of what it stands for.
    fn sized(&self, w: u32, h: u32) -> Pixels<'static> {
        let span = |i: u32, from: u32, to: u32| {
            let at = |i: u32| (u64::from(i) * u64::from(from) / u64::from(to)) as u32;
            at(i)..at(i + 1).max(at(i) + 1)
        };
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                rgba.extend(self.mean(span(x, self.w, w), span(y, self.h, h)));
            }
        }
        Pixels {
            w,
            h,
            rgba: rgba.into(),
        }
    }

    fn mean(&self, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> [u8; 4] {
        let (mut sum, mut count) = ([0u64; 4], 0);
        for y in ys {
            for x in xs.clone() {
                let [r, g, b, a] = self.at(x, y).map(u64::from);
                sum = [sum[0] + r * a, sum[1] + g * a, sum[2] + b * a, sum[3] + a];
                count += 1;
            }
        }
        let of = |i: usize| (sum[i] / sum[3].max(1)) as u8;
        [of(0), of(1), of(2), (sum[3] / count.max(1)) as u8]
    }

    /// Whether the right part, which no cape or elytra uses, is empty or of one colour.
    fn is_sheet(&self) -> bool {
        if self.w * SHEET.1 != self.h * SHEET.0 || !self.w.is_multiple_of(SHEET.0) {
            return false;
        }
        let scale = self.w / SHEET.0;
        if scale == 1 {
            return true;
        }
        let (left, top) = (47 * scale, scale);
        let first = self.at(left, top);
        // A JPEG's one colour is only nearly one.
        let near = |p: [u8; 4]| (0..4).all(|i| p[i].abs_diff(first[i]) < 20);
        let ends = (self.w, self.h - scale);
        (top..ends.1).all(|y| {
            (left..ends.0).all(|x| {
                let p = self.at(x, y);
                p[3] == 0 || near(p)
            })
        })
    }

    fn has_wings(&self, scale: u32) -> bool {
        (0..WINGED.1 * scale)
            .any(|y| (PLAIN.0 * scale..WINGED.0 * scale).any(|x| self.at(x, y)[3] > 0))
    }
}

/// Where each frame of `picture` starts and how high it is.
fn strip(picture: &Pixels) -> Vec<(u32, u32)> {
    let (w, h) = (picture.w, picture.h);
    let rows = |high: u32| (0..h / high).map(|i| (i * high, high)).collect::<Vec<_>>();
    if w.is_multiple_of(PLAIN.0) && h.is_multiple_of(w / PLAIN.0 * PLAIN.1) {
        return rows(w / PLAIN.0 * PLAIN.1);
    }
    let sheet = w / 2;
    if w.is_multiple_of(SHEET.0)
        && h > sheet
        && h.is_multiple_of(sheet)
        && picture.cut([0, 0, w, sheet]).is_sheet()
    {
        return rows(sheet);
    }
    vec![(0, h)]
}

/// The frames so far, all of one size.
#[derive(Default)]
struct Making {
    /// Pixels to a texel, the same for every frame.
    scale: u32,
    wings: bool,
    frames: Vec<Frame>,
    /// How often it was made half as big to fit.
    halved: u32,
}

impl Making {
    fn units(&self) -> (u32, u32) {
        if self.wings { WINGED } else { PLAIN }
    }

    fn add(&mut self, picture: &Pixels, ms: u32) {
        if self.frames.len() >= MOST_FRAMES {
            return;
        }
        let plain = picture.w.is_multiple_of(PLAIN.0) && picture.w / PLAIN.0 * PLAIN.1 == picture.h;
        let winged =
            picture.w.is_multiple_of(WINGED.0) && picture.w / WINGED.0 * WINGED.1 == picture.h;
        let sheet = picture.is_sheet();
        // How many texels wide the picture is, when it is a cape's sheet.
        let across = [(plain, PLAIN.0), (winged, WINGED.0), (sheet, SHEET.0)];
        let across = across.iter().find(|(is, _)| *is).map(|(_, w)| *w);
        if self.frames.is_empty() {
            match across {
                Some(across) => {
                    self.scale = picture.w / across;
                    self.wings = across > PLAIN.0 && picture.has_wings(self.scale);
                }
                None => self.scale = (picture.h.max(picture.w) / BACK[3]).clamp(1, 32),
            }
            while self.scale > 32 {
                self.halve();
            }
        }
        let (u, v) = self.units();
        let size = (u * self.scale, v * self.scale);
        let made = match across {
            Some(across) => {
                let whole = picture.w / across;
                picture
                    .cut([0, 0, u * whole, v * whole])
                    .sized(size.0, size.1)
            }
            None => on_the_back(picture, self.scale, size),
        };
        let rgba = made.rgba.into_owned();
        self.frames.push(Frame { rgba, ms });
        while self.scale > 1 && self.frames.len() * self.frames[0].rgba.len() > MOST {
            self.halve();
        }
    }

    fn halve(&mut self) {
        let (u, v) = self.units();
        let (from, to) = (self.scale, self.scale / 2);
        for frame in &mut self.frames {
            let old = Pixels {
                w: u * from,
                h: v * from,
                rgba: Cow::Borrowed(&frame.rgba),
            };
            frame.rgba = old.sized(u * to, v * to).rgba.into_owned();
        }
        self.scale = to;
        self.halved += 1;
    }

    fn done(self) -> Result<Cape, &'static str> {
        if self.frames.is_empty() {
            return Err("There is no picture in that file.");
        }
        if self.halved > 0 {
            log::info!("a cape was made smaller {} times to fit", self.halved);
        }
        let (u, v) = self.units();
        Ok(Cape {
            width: u * self.scale,
            height: v * self.scale,
            wings: self.wings,
            frames: self.frames,
        })
    }
}

/// The middle of any picture as the back of a cape, the rest in the colour of its edge.
fn on_the_back(picture: &Pixels, scale: u32, (w, h): (u32, u32)) -> Pixels<'static> {
    let [bx, by, bw, bh] = BACK;
    let (pw, ph) = (u64::from(picture.w), u64::from(picture.h));
    // As much of it as has the back's shape.
    let wide = (ph * u64::from(bw) / u64::from(bh)).clamp(1, pw) as u32;
    let high = (pw * u64::from(bh) / u64::from(bw)).clamp(1, ph) as u32;
    let part = picture.cut([(picture.w - wide) / 2, (picture.h - high) / 2, wide, high]);
    let back = part.sized(bw * scale, bh * scale);
    let mut edge = back.mean(0..back.w, 0..1.max(scale / 4));
    edge[3] = 255;
    let mut rgba = edge.repeat(w as usize * h as usize);
    for y in 0..back.h {
        for x in 0..back.w {
            let [r, g, b, a] = back.at(x, y);
            let mix = |c: u8, e: u8| {
                ((u32::from(c) * u32::from(a) + u32::from(e) * (255 - u32::from(a))) / 255) as u8
            };
            let to = ((y + by * scale) as usize * w as usize + (x + bx * scale) as usize) * 4;
            rgba[to..to + 3].copy_from_slice(&[mix(r, edge[0]), mix(g, edge[1]), mix(b, edge[2])]);
        }
    }
    Pixels {
        w,
        h,
        rgba: rgba.into(),
    }
}

fn read_gif(bytes: &[u8]) -> Result<Cape, &'static str> {
    let broken = |_| "That GIF can't be read.";
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(bytes).map_err(broken)?;
    let (w, h) = (usize::from(decoder.width()), usize::from(decoder.height()));
    if w == 0 || h == 0 || w > 2048 || h > 2048 {
        return Err("That GIF is too big: at most 2048 by 2048.");
    }
    let mut canvas = vec![0u8; w * h * 4];
    let mut making = Making::default();
    loop {
        let frame = match decoder.read_next_frame() {
            Ok(Some(frame)) => frame,
            Ok(None) => break,
            // A file cut short still has the frames before that.
            Err(_) if !making.frames.is_empty() => break,
            Err(e) => return Err(broken(e)),
        };
        let before = (frame.dispose == gif::DisposalMethod::Previous).then(|| canvas.clone());
        let (left, top) = (usize::from(frame.left), usize::from(frame.top));
        let (fw, fh) = (usize::from(frame.width), usize::from(frame.height));
        let across = fw.min(w.saturating_sub(left));
        let down = fh.min(h.saturating_sub(top));
        for y in 0..down {
            for x in 0..across {
                let from = (y * fw + x) * 4;
                let to = ((y + top) * w + x + left) * 4;
                if frame.buffer[from + 3] > 0 {
                    canvas[to..to + 4].copy_from_slice(&frame.buffer[from..from + 4]);
                }
            }
        }
        // Browsers show the ones that are in too much of a hurry for a tenth of a second.
        let ms = match u32::from(frame.delay) * 10 {
            0..=10 => 100,
            ms => ms,
        };
        let shown = Pixels {
            w: w as u32,
            h: h as u32,
            rgba: Cow::Borrowed(&canvas),
        };
        making.add(&shown, ms);
        match frame.dispose {
            gif::DisposalMethod::Background => {
                for y in 0..down {
                    let from = ((y + top) * w + left) * 4;
                    canvas[from..from + across * 4].fill(0);
                }
            }
            _ => {
                if let Some(before) = before {
                    canvas = before;
                }
            }
        }
        if making.frames.len() >= MOST_FRAMES {
            break;
        }
    }
    making.done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::png_of;

    const RED: [u8; 4] = [200, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 200, 255];

    #[test]
    fn a_cape_of_minecrafts_keeps_its_wings_when_it_has_some() {
        let mut sheet = [0u8; 4].repeat(64 * 32);
        for y in 1..17 {
            for x in 1..11 {
                sheet[(y * 64 + x) * 4..][..4].copy_from_slice(&RED);
            }
        }
        let cape = Cape::read(&png_of(64, 32, &sheet)).unwrap();
        assert_eq!((cape.width, cape.height, cape.wings), (22, 17, false));
        assert_eq!(cape.back(0), (10, 16, RED.repeat(160)));
        // u 22 of 64 texels is its right edge.
        assert!((cape.uv()[2] * 22.0 / 64.0 - 1.0).abs() < 1e-6);
        sheet[(5 * 64 + 30) * 4..][..4].copy_from_slice(&BLUE);
        let cape = Cape::read(&png_of(64, 32, &sheet)).unwrap();
        assert_eq!((cape.width, cape.height, cape.wings), (46, 22, true));
        assert_eq!(cape.back(0), (10, 16, RED.repeat(160)));
    }

    #[test]
    fn frames_under_each_other_are_shown_in_turn() {
        let mut strip = RED.repeat(44 * 34);
        strip.extend(BLUE.repeat(44 * 34));
        let cape = Cape::read(&png_of(44, 68, &strip)).unwrap();
        assert_eq!((cape.width, cape.height, cape.frames.len()), (44, 34, 2));
        assert_eq!([0, 99, 100, 200].map(|ms| cape.at(ms)), [0, 0, 1, 0]);
        assert_eq!(cape.back(1).2[..4], BLUE);
    }

    #[test]
    fn any_other_picture_is_put_on_the_back() {
        // Twice as wide as high, but full of colour: no cape of Minecraft's.
        let mut wide = Vec::new();
        for i in 0..128 * 64u32 {
            wide.extend(if (i % 128) / 8 % 2 == 0 { RED } else { BLUE });
        }
        let cape = Cape::read(&png_of(128, 64, &wide)).unwrap();
        assert!(!cape.wings && !cape.moves());
        let (w, h, _) = cape.back(0);
        assert_eq!((w * 16, w % 10), (h * 10, 0));
        assert!(Cape::read(b"no picture").is_err());
        assert!(Cape::read(b"GIF89a").is_err());
    }

    #[test]
    fn a_gif_keeps_its_times_and_what_was_under_a_small_frame() {
        let mut file = Vec::new();
        {
            let palette = [200, 0, 0, 0, 0, 200];
            let mut encoder = gif::Encoder::new(&mut file, 20, 32, &palette).unwrap();
            let mut frame = gif::Frame {
                width: 20,
                height: 32,
                delay: 30,
                buffer: vec![0; 640].into(),
                ..Default::default()
            };
            encoder.write_frame(&frame).unwrap();
            (frame.width, frame.height, frame.delay) = (20, 16, 0);
            frame.buffer = vec![1; 320].into();
            encoder.write_frame(&frame).unwrap();
        }
        let cape = Cape::read(&file).unwrap();
        let times: Vec<_> = cape.frames.iter().map(|f| f.ms).collect();
        assert_eq!(times, [300, 100]);
        let (_, h, back) = cape.back(1);
        assert_eq!(back[..4], BLUE);
        assert_eq!((h, &back[back.len() - 4..]), (32, &RED[..]));
    }

    #[test]
    fn a_long_and_big_one_is_made_smaller() {
        let mut making = Making::default();
        let picture = Pixels {
            w: 512,
            h: 820,
            rgba: RED.repeat(512 * 820).into(),
        };
        for _ in 0..40 {
            making.add(&picture, 50);
        }
        let cape = making.done().unwrap();
        assert_eq!(cape.frames.len(), 40);
        assert!(cape.frames.iter().map(|f| f.rgba.len()).sum::<usize>() <= MOST);
        let one = (cape.width * cape.height * 4) as usize;
        assert!(cape.frames.iter().all(|f| f.rgba.len() == one));
    }
}
