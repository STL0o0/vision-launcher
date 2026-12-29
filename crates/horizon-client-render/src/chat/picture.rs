//! A picture of drawn GUI triangles, made without the graphics card: for a copy of chat messages.
use crate::{
    font::Patch,
    hud::{HudAtlas, HudBatch, HudVertex},
};

/// Red, green, blue and alpha, from 0 to 1.
type Pixel = [f32; 4];

/// What is drawn from: the GUI's texture as the graphics card has it.
struct Sheet {
    size: [u32; 2],
    pixels: Vec<u8>,
}

impl Sheet {
    fn put(&mut self, [x, y, w, h]: [u32; 4], rgba: &[u8]) {
        let row = (w * 4) as usize;
        if x + w > self.size[0] || y + h > self.size[1] || rgba.len() < row * h as usize {
            return;
        }
        for (i, from) in rgba.chunks_exact(row).take(h as usize).enumerate() {
            let at = (((y + i as u32) * self.size[0] + x) * 4) as usize;
            self.pixels[at..at + row].copy_from_slice(from);
        }
    }
    fn at(&self, u: f32, v: f32) -> Pixel {
        let [w, h] = self.size;
        let x = ((u.max(0.0) * w as f32) as u32).min(w - 1);
        let y = ((v.max(0.0) * h as f32) as u32).min(h - 1);
        let i = ((y * w + x) * 4) as usize;
        std::array::from_fn(|c| f32::from(self.pixels[i + c]) / 255.0)
    }
}

/// `over` on `under`.
fn blend(under: &mut Pixel, over: Pixel) {
    let alpha = over[3] + under[3] * (1.0 - over[3]);
    if alpha <= 0.0 {
        return;
    }
    for i in 0..3 {
        under[i] = (over[i] * over[3] + under[i] * under[3] * (1.0 - over[3])) / alpha;
    }
    under[3] = alpha;
}

fn triangle(out: &mut [Pixel], size: [u32; 2], corners: &[HudVertex; 3], scale: f32, from: &Sheet) {
    let p = [0, 1, 2].map(|i: usize| corners[i].pos.map(|v| v * scale));
    let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
    };
    let area = cross(p[0], p[1], p[2]);
    if area.abs() < 1.0e-6 {
        return;
    }
    let ends = |axis: usize| {
        let all = p.iter().map(|p| p[axis]);
        let low = all.clone().fold(f32::MAX, f32::min).floor().max(0.0) as u32;
        let high = all.fold(f32::MIN, f32::max).ceil().max(0.0) as u32;
        low..high.min(size[axis])
    };
    let inks = [0, 1, 2].map(|i: usize| {
        let ink = corners[i].color.to_le_bytes();
        ink.map(|c| f32::from(c) / 255.0)
    });
    for y in ends(1) {
        for x in ends(0) {
            let at = [x as f32 + 0.5, y as f32 + 0.5];
            let part = [
                cross(p[1], p[2], at) / area,
                cross(p[2], p[0], at) / area,
                cross(p[0], p[1], at) / area,
            ];
            // A pixel on the line two of them share is only the first one's.
            if part.iter().any(|w| *w < 0.0) || part[2] == 0.0 {
                continue;
            }
            let mix = |of: &dyn Fn(usize) -> f32| (0..3).map(|i| part[i] * of(i)).sum::<f32>();
            let uv = [0, 1].map(|c: usize| mix(&|i| corners[i].uv[c]));
            let texel = from.at(uv[0], uv[1]);
            let over = [0, 1, 2, 3].map(|c: usize| mix(&|i| inks[i][c]) * texel[c]);
            blend(&mut out[(y * size[0] + x) as usize], over);
        }
    }
}

/// The picture of `batch`, `size` pixels big, as straight-alpha RGBA. `patches` are the letters
/// drawn for it; `skins`, pictures that are only on the graphics card, by their sprites' names.
pub fn picture(
    batch: &HudBatch,
    size: [u32; 2],
    atlas: &HudAtlas,
    patches: &[Patch],
    skins: &[(String, Vec<u8>)],
) -> Vec<u8> {
    let mut sheet = Sheet {
        size: [atlas.width, atlas.height],
        pixels: atlas.pixels().into_owned(),
    };
    for p in patches {
        sheet.put([p.x, p.y, p.width, p.height], &p.rgba);
    }
    for (name, rgba) in skins {
        if let Some(at) = atlas.sprites.get(name) {
            let x = (at.u0 * atlas.width as f32).round() as u32;
            let y = (at.v0 * atlas.height as f32).round() as u32;
            sheet.put([x, y, at.w, at.h], rgba);
        }
    }
    let mut out = vec![[0.0; 4]; (size[0] * size[1]) as usize];
    for corners in batch.vertices.as_chunks::<3>().0 {
        triangle(&mut out, size, corners, batch.scale, &sheet);
    }
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    out.iter().flat_map(|p| p.map(byte)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_lie_over_each_other() {
        let mut pixel = [0.0; 4];
        blend(&mut pixel, [1.0, 0.0, 0.0, 0.5]);
        assert_eq!(pixel, [1.0, 0.0, 0.0, 0.5], "nothing dark shines through");
        blend(&mut pixel, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(pixel, [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_box_of_two_triangles_covers_each_pixel_once() {
        let sheet = Sheet {
            size: [1, 1],
            pixels: vec![255; 4],
        };
        let corner = |x: f32, y: f32| HudVertex {
            pos: [x, y],
            uv: [0.5; 2],
            color: 0x80FF_FFFF,
            ..bytemuck::Zeroable::zeroed()
        };
        let [a, b, c, d] = [
            corner(1.0, 1.0),
            corner(5.0, 1.0),
            corner(5.0, 3.0),
            corner(1.0, 3.0),
        ];
        let mut out = vec![[0.0; 4]; 12 * 8];
        for corners in [[a, b, c], [a, c, d]] {
            triangle(&mut out, [12, 8], &corners, 2.0, &sheet);
        }
        let covered = |p: &&Pixel| p[3] > 0.0;
        assert_eq!(out.iter().filter(covered).count(), 32);
        assert!(
            out.iter()
                .filter(covered)
                .all(|p| (p[3] - 0.5).abs() < 0.01)
        );
    }
}
