//! The drawn cells of a crosshair, kept as a small picture in base64.
use base64::{Engine, prelude::BASE64_STANDARD};
use flate2::read::ZlibDecoder;
use std::io::{Cursor, Read};

/// The plus a new crosshair starts as.
pub const PLUS: &str = "iVBORw0KGgoAAAANSUhEUgAAAA8AAAAPCAYAAAA71pVKAAAAGUlEQVR42mNgGH7gPxAMd83/iQCjATYkAQAXJEO9Ljp2dQAAAABJRU5ErkJggg==";
/// The wings under the crosshair.
pub const WINGS: &str = "iVBORw0KGgoAAAANSUhEUgAAAA8AAAAPCAYAAAA71pVKAAAAS0lEQVR4Xs2LQQ4AIAjD+P+nNVyIFpjxYtxt7Wb2TYYItxEOqhN7wA0sTLlcwJTLBUy5XMCUywVMuRZ0Z/YSXp09pwP5FpfdQLn3mcK+xzn5e4m4AAAAAElFTkSuQmCC";
/// The cells along the side of the largest canvas.
pub const MOST: usize = 63;

/// A square of ARGB cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub size: usize,
    pub argb: Vec<u32>,
}

impl Pixels {
    pub fn new(size: usize) -> Self {
        Self {
            size,
            argb: vec![0; size * size],
        }
    }

    fn place(&self, x: i32, y: i32) -> Option<usize> {
        let size = self.size as i32;
        ((0..size).contains(&x) && (0..size).contains(&y)).then(|| (y * size + x) as usize)
    }
    /// 0 outside.
    pub fn get(&self, x: i32, y: i32) -> u32 {
        self.place(x, y).map_or(0, |i| self.argb[i])
    }
    pub fn set(&mut self, x: i32, y: i32, argb: u32) {
        if let Some(i) = self.place(x, y) {
            self.argb[i] = argb;
        }
    }
    pub fn is_empty(&self) -> bool {
        self.argb.iter().all(|c| c >> 24 == 0)
    }

    /// On a canvas of `size`: stretched over it, or kept as large and centred.
    pub fn resized(&self, size: usize, stretch: bool) -> Self {
        if size == self.size {
            return self.clone();
        }
        let mut out = Self::new(size);
        if stretch {
            let from = |at: usize| {
                let at = (at as f32 + 0.5) * self.size as f32 / size as f32;
                (at as usize).min(self.size - 1)
            };
            for y in 0..size {
                for x in 0..size {
                    out.argb[y * size + x] = self.argb[from(y) * self.size + from(x)];
                }
            }
        } else {
            let by = centring(self.size, size);
            for (i, &argb) in self.argb.iter().enumerate() {
                let (x, y) = ((i % self.size) as i32, (i / self.size) as i32);
                out.set(x + by, y + by, argb);
            }
        }
        out
    }

    /// Every cell as `by` by `by` texels.
    pub fn scaled(&self, by: usize) -> Self {
        let size = self.size * by;
        let mut out = Self::new(size);
        for (y, row) in out.argb.chunks_exact_mut(size).enumerate() {
            for (x, texel) in row.iter_mut().enumerate() {
                *texel = self.argb[y / by * self.size + x / by];
            }
        }
        out
    }

    /// Opaque white where there is anything.
    pub fn silhouette(&self) -> Self {
        let white = |c: &u32| if c >> 24 == 0 { 0 } else { u32::MAX };
        Self {
            size: self.size,
            argb: self.argb.iter().map(white).collect(),
        }
    }

    /// The texels within `thickness` cells of the drawing, at `scale` texels a cell.
    pub fn outline(&self, thickness: f32, scale: usize) -> Option<Self> {
        let reach = thickness * scale as f32;
        if reach < 0.5 || self.is_empty() {
            return None;
        }
        let (reach, size) = (reach as usize, self.size * scale);
        let mut out = Self::new(size);
        let cells = |i: usize| (i % self.size * scale, i / self.size * scale);
        let drawn = || (0..self.argb.len()).filter(|&i| self.argb[i] >> 24 != 0);
        for i in drawn() {
            let (x, y) = cells(i);
            for row in y.saturating_sub(reach)..(y + scale + reach).min(size) {
                let across = x.saturating_sub(reach)..(x + scale + reach).min(size);
                out.argb[row * size..][across].fill(u32::MAX);
            }
        }
        for i in drawn() {
            let (x, y) = cells(i);
            for row in y..y + scale {
                out.argb[row * size..][x..x + scale].fill(0);
            }
        }
        (!out.is_empty()).then_some(out)
    }

    pub fn to_base64(&self) -> String {
        let bytes: Vec<u8> = self
            .argb
            .iter()
            .flat_map(|c| [c >> 16, c >> 8, *c, c >> 24].map(|b| b as u8))
            .collect();
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, self.size as u32, self.size as u32);
        encoder.set_color(png::ColorType::Rgba);
        let written = encoder
            .write_header()
            .and_then(|mut w| w.write_image_data(&bytes));
        // Only a picture without a size can't be written, and nothing makes one.
        debug_assert!(written.is_ok());
        BASE64_STANDARD.encode(file)
    }

    pub fn from_base64(text: &str) -> Option<Self> {
        let file = BASE64_STANDARD.decode(text.trim()).ok()?;
        let mut decoder = png::Decoder::new(Cursor::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let (w, h) = (reader.info().width as usize, reader.info().height as usize);
        // A code comes from anyone: no canvas is larger than this.
        if w != h || w == 0 || w > 4 * MOST {
            return None;
        }
        let mut bytes = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut bytes).ok()?;
        let at = |i: usize| u32::from(bytes[i]);
        let colour = |[r, g, b, a]: [u32; 4]| a << 24 | r << 16 | g << 8 | b;
        let argb = (0..w * h)
            .map(|i| match frame.color_type {
                png::ColorType::Rgba => {
                    colour([at(i * 4), at(i * 4 + 1), at(i * 4 + 2), at(i * 4 + 3)])
                }
                png::ColorType::Rgb => colour([at(i * 3), at(i * 3 + 1), at(i * 3 + 2), 255]),
                png::ColorType::GrayscaleAlpha => {
                    colour([at(i * 2), at(i * 2), at(i * 2), at(i * 2 + 1)])
                }
                _ => colour([at(i), at(i), at(i), 255]),
            })
            .collect();
        Some(Self { size: w, argb })
    }

    /// The picture `text` holds on a canvas of `size`, empty when it can't be read.
    pub fn load(text: &str, size: usize, stretch: bool) -> Self {
        Self::from_base64(text).map_or_else(|| Self::new(size), |p| p.resized(size, stretch))
    }

    /// A code of Lunar's: `LCCH-`, the size, and a bit for each cell.
    pub fn from_lunar(code: &str) -> Option<Self> {
        let mut parts = code.trim().splitn(3, '-').skip(1);
        let size: usize = parts.next()?.parse().ok()?;
        if !(1..=MOST).contains(&size) {
            return None;
        }
        let known = |c: &char| c.is_ascii_alphanumeric() || *c == '+' || *c == '/';
        let mut data: String = parts.next()?.chars().take_while(known).collect();
        while !data.len().is_multiple_of(4) {
            data.push('=');
        }
        let raw = BASE64_STANDARD.decode(data).ok()?;
        let mut bits = Vec::new();
        let packed = ZlibDecoder::new(&raw[..])
            .take(1 << 16)
            .read_to_end(&mut bits);
        let bits = if packed.is_ok() { bits } else { raw };
        if bits.len() * 8 < size * size {
            return None;
        }
        let on = |i: usize| bits[i / 8] >> (i % 8) & 1 != 0;
        Some(Self {
            size,
            argb: (0..size * size)
                .map(|i| if on(i) { u32::MAX } else { 0 })
                .collect(),
        })
    }
}

/// How far a drawing of `from` cells moves to be in the middle of `to`.
pub fn centring(from: usize, to: usize) -> i32 {
    // Halves go up, also below zero.
    ((to as f32 - from as f32) / 2.0 + 0.5).floor() as i32
}
