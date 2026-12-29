//! 3D skin layers (off by default): the player's outer skin layer drawn as
//! its own pixels, each opaque texel extruded out of the model as a small
//! slab (`threeDSkinLayers` in horizon-extras.txt, Options → Skin Customization).
//!
//! Vanilla draws the outer layer as one box inflated by 0.25 px, so a hat,
//! jacket, sleeves and trousers read as a flat skin over the body. Here each
//! texel of those boxes that the skin paints becomes a slab one texel deep:
//! the face pushed out along the box's normal, its sides filled in where the
//! neighbouring texel is transparent. Hair, hoods and hems then have a
//! silhouette of their own, and the gaps between painted texels stay open.
//!
//! The geometry is built once per (skin texture, slim/wide) from the decoded
//! 64×64 RGBA skin and cached by the game; the model tree, part names and the
//! texture's normalised UVs are the ones the renderer already uses, so both
//! the CPU and the GPU (`super::skin`) pose paths draw it unchanged.
use super::{Part, Polygon};

/// The parts of `PlayerModel` that make up the outer layer, as the prepared
/// `entity-models.json` names them.
pub const OUTER_PARTS: [&str; 6] = [
    "hat",
    "jacket",
    "left_sleeve",
    "right_sleeve",
    "left_pants",
    "right_pants",
];

/// The size of a prepared skin image: `resample_64` always hands out this
/// many texels a side, wide and legacy skins alike.
pub const SIZE: usize = 64;

/// How far a texel is pushed out, in model units (1 = 1/16 block = one skin
/// texel): the depth the 3D Skin Layers mod uses by default.
pub const DEPTH: f32 = 1.0;

/// A texel this transparent is not drawn at all (`alpha` of 0–255); the ones
/// just above it stay, so a tinted glass-like layer keeps its translucency.
const ALPHA_CUTOFF: u8 = 8;

/// `model` with every outer-layer part replaced by its extruded geometry,
/// or `None` when the model has no outer layer to extrude.
pub fn extrude(model: &Part, skin: &[u8], size: usize, depth: f32) -> Option<Part> {
    if skin.len() < size * size * 4 {
        return None;
    }
    let mut changed = false;
    let mut out = model.clone();
    explode(&mut out, skin, size, depth, &mut changed);
    changed.then_some(out)
}

/// How far a layer stands off what is under it: how much bigger than that it is along x, y and z.
/// `None` along an axis leaves it as long as it is.
pub type Stand = [Option<f32>; 3];

/// `model` with the outer-layer parts `stand` has a size for made of voxels, one for each painted
/// texel: each is a texel of the body's part, scaled about its middle. Voxels that touch have no
/// faces between them, at a corner too. `skin` is an image of [`SIZE`]. `None` when nothing changed.
pub fn stand_out(model: &Part, skin: &[u8], stand: &dyn Fn(&str) -> Option<Stand>) -> Option<Part> {
    fn walk(
        part: &mut Part,
        skin: &[u8],
        stand: &dyn Fn(&str) -> Option<Stand>,
        head: f32,
        changed: &mut bool,
    ) {
        let name = part.name.as_str();
        // The parts of a layer that is split to bend are named after its limb.
        let layer = super::LIMBS
            .iter()
            .find(|l| l.half_overlay == name || l.filler_overlay == name)
            .map_or(name, |l| l.overlay);
        if OUTER_PARTS.contains(&layer)
            && let Some(size) = stand(layer)
        {
            let inflated = if layer == "hat" { head } else { 0.25 };
            part.polygons = voxels(&part.polygons, skin, size, inflated);
            *changed = true;
        }
        for child in &mut part.children {
            walk(child, skin, stand, head, changed);
        }
    }
    if skin.len() < SIZE * SIZE * 4 {
        return None;
    }
    let (mut out, mut changed) = (model.clone(), false);
    walk(&mut out, skin, stand, 0.5, &mut changed);
    changed.then_some(out)
}

/// The hat of a player head by itself (`stand_out` for it): its faces as x, y, z, u and v, which
/// lie 0.25 texels off the head.
pub fn stand_out_head(faces: &[[[f32; 5]; 4]], skin: &[u8], size: f32) -> Vec<[[f32; 5]; 4]> {
    let mid = middle(faces.iter().flatten());
    let polygons: Vec<_> = faces
        .iter()
        .map(|&vertices| {
            let [a, b, c, _] = vertices.map(|v| glam::Vec3::new(v[0], v[1], v[2]));
            let normal = (b - a).cross(c - b).normalize_or_zero();
            let normal = normal * (a - mid).dot(normal).signum();
            Polygon {
                normal: normal.round().to_array(),
                vertices,
                cull_back: false,
            }
        })
        .collect();
    voxels(&polygons, skin, [Some(size); 3], 0.25)
        .into_iter()
        .map(|p| p.vertices)
        .collect()
}

fn bounds<'a>(vertices: impl Iterator<Item = &'a [f32; 5]>) -> [glam::Vec3; 2] {
    let none = [glam::Vec3::INFINITY, glam::Vec3::NEG_INFINITY];
    vertices.fold(none, |[lo, hi], v| {
        let v = glam::Vec3::new(v[0], v[1], v[2]);
        [lo.min(v), hi.max(v)]
    })
}

fn middle<'a>(vertices: impl Iterator<Item = &'a [f32; 5]>) -> glam::Vec3 {
    let [lo, hi] = bounds(vertices);
    (lo + hi) * 0.5
}

/// A face of a box as a grid of texels.
struct Face<'a> {
    of: &'a Polygon,
    /// Where the texels begin in the skin, and how many there are.
    from: [i32; 2],
    count: [i32; 2],
    /// The axis each of the two run along and the one the face looks along, with the direction.
    axes: [(usize, f32); 3],
    corner: glam::Vec3,
    steps: [glam::Vec3; 2],
}

impl<'a> Face<'a> {
    fn new(of: &'a Polygon) -> Option<Self> {
        let size = SIZE as f32;
        let uv = |k: usize| of.vertices.iter().map(move |v| v[k]);
        let [u0, v0] = [3, 4].map(|k| uv(k).fold(f32::MAX, f32::min));
        let [u1, v1] = [3, 4].map(|k| uv(k).fold(f32::MIN, f32::max));
        let count = [(u1 - u0), (v1 - v0)].map(|d| (d * size).round() as i32);
        if count.iter().any(|n| !(1..=32).contains(n)) {
            return None;
        }
        let corner_at = corner(of, u0, v0)?;
        let (du, dv) = (
            corner(of, u1, v0)? - corner_at,
            corner(of, u0, v1)? - corner_at,
        );
        let normal = glam::Vec3::from_array(of.normal);
        let axes = [du, dv, normal].map(|d| {
            let k = d.abs().max_position();
            (k, d[k].signum())
        });
        Some(Self {
            of,
            from: [u0, v0].map(|v| (v * size).round() as i32),
            count,
            axes,
            corner: corner_at,
            steps: [du / count[0] as f32, dv / count[1] as f32],
        })
    }

    /// The texel's place in a skin's bytes.
    fn alpha(&self, i: i32, j: i32, skin: &[u8]) -> u8 {
        let (x, y) = (self.from[0] + i, self.from[1] + j);
        let inside = |v: i32| (0..SIZE as i32).contains(&v);
        if inside(x) && inside(y) {
            skin[(y as usize * SIZE + x as usize) * 4 + 3]
        } else {
            0
        }
    }

    /// The voxel under a texel, in a box of so many along each axis.
    fn voxel(&self, i: i32, j: i32, counts: [i32; 3]) -> [i32; 3] {
        let mut out = [0; 3];
        for ((axis, way), at) in self.axes.into_iter().zip([i, j, i32::MAX]) {
            let last = counts[axis] - 1;
            out[axis] = if way > 0.0 {
                at.min(last)
            } else {
                (last - at).max(0)
            };
        }
        out
    }
}

fn voxels(polygons: &[Polygon], skin: &[u8], size: Stand, inflated: f32) -> Vec<Polygon> {
    use std::collections::HashMap;
    let faces: Vec<_> = polygons.iter().filter_map(Face::new).collect();
    let [lo, hi] = bounds(polygons.iter().flat_map(|p| &p.vertices));
    let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let scale = glam::Vec3::from_array(std::array::from_fn(|k| match size[k] {
        Some(size) if half[k] > inflated => (half[k] - inflated) * size / half[k],
        _ => 1.0,
    }));
    let thick = size.map(|size| size.unwrap_or(1.0));
    let mut counts = [1; 3];
    for face in &faces {
        for k in 0..2 {
            counts[face.axes[k].0] = face.count[k];
        }
    }
    let way = |(axis, way): (usize, f32)| (axis, way > 0.0);
    // Which voxels are painted, whether they can be seen through, and the sides they are painted on.
    let mut filled = HashMap::<[i32; 3], (bool, Vec<(usize, bool)>)>::new();
    let texels = |face: &Face| {
        let [w, h] = face.count;
        (0..h).flat_map(move |j| (0..w).map(move |i| (i, j)))
    };
    for face in &faces {
        for (i, j) in texels(face) {
            let alpha = face.alpha(i, j, skin);
            if alpha > ALPHA_CUTOFF {
                let voxel = filled
                    .entry(face.voxel(i, j, counts))
                    .or_insert((true, Vec::new()));
                voxel.0 &= alpha == u8::MAX;
                voxel.1.push(way(face.axes[2]));
            }
        }
    }
    let texel = 1.0 / SIZE as f32;
    let mut out = Vec::new();
    for face in &faces {
        let wound = winding(face.of);
        let normal = glam::Vec3::from_array(face.of.normal);
        let inwards = -normal * thick[face.axes[2].0];
        let at = |i: i32, j: i32| {
            let at = face.corner + face.steps[0] * i as f32 + face.steps[1] * j as f32;
            mid + (at - mid) * scale
        };
        for (i, j) in texels(face) {
            let alpha = face.alpha(i, j, skin);
            if alpha <= ALPHA_CUTOFF {
                continue;
            }
            let [u, v] = [(0, i), (1, j)].map(|(k, at)| (face.from[k] + at) as f32 * texel);
            let corners = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let uvs = [
                (u, v),
                (u + texel, v),
                (u + texel, v + texel),
                (u, v + texel),
            ];
            out.push(quad(corners, uvs, face.of.normal, wound));
            let voxel = face.voxel(i, j, counts);
            let centre = (u + texel * 0.5, v + texel * 0.5);
            for (k, back, [a, b]) in [
                (0, true, [0, 3]),
                (0, false, [1, 2]),
                (1, true, [0, 1]),
                (1, false, [3, 2]),
            ] {
                let (axis, positive) = way(face.axes[k]);
                let positive = positive != back;
                let mut next = voxel;
                next[axis] += if positive { 1 } else { -1 };
                let beside = filled
                    .get(&next)
                    .is_some_and(|&(solid, _)| solid || alpha < u8::MAX);
                // At a corner the voxel is the other face's too, and has that face's side.
                let shared = filled[&voxel].1.contains(&(axis, positive));
                if beside || shared {
                    continue;
                }
                let mut looks = [0.0; 3];
                looks[axis] = if positive { 1.0 } else { -1.0 };
                let (a, b) = (corners[a], corners[b]);
                out.push(quad(
                    [a, b, b + inwards, a + inwards],
                    [centre; 4],
                    looks,
                    wound,
                ));
            }
        }
    }
    out
}

fn explode(part: &mut Part, skin: &[u8], size: usize, depth: f32, changed: &mut bool) {
    // A limb or body split to bend (`Part::split_limbs`) keeps the half of its sleeve, trouser leg
    // or jacket that turns, and the band that fills the bend, in children of their own.
    let name = part.name.as_str();
    let split = |l: &super::Limb| l.half_overlay == name || l.filler_overlay == name;
    if OUTER_PARTS.contains(&name) || super::LIMBS.iter().any(split) {
        let mut polygons = Vec::with_capacity(part.polygons.len() * 8);
        for polygon in &part.polygons {
            polygons.extend(extrude_polygon(polygon, skin, size, depth, changed));
        }
        part.polygons = polygons;
    }
    for child in &mut part.children {
        explode(child, skin, size, depth, changed);
    }
}

/// The slabs a face's texels make, or the face itself when it cannot be read
/// as a texel grid (a model whose UVs are not an axis-aligned rectangle).
fn extrude_polygon(
    polygon: &Polygon,
    skin: &[u8],
    size: usize,
    depth: f32,
    changed: &mut bool,
) -> Vec<Polygon> {
    let (u0, u1, v0, v1) = polygon
        .vertices
        .iter()
        .fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |a, v| {
            (a.0.min(v[3]), a.1.max(v[3]), a.2.min(v[4]), a.3.max(v[4]))
        });
    let texels_u = ((u1 - u0) * size as f32).round() as i32;
    let texels_v = ((v1 - v0) * size as f32).round() as i32;
    if texels_u <= 0 || texels_v <= 0 || texels_u > 32 || texels_v > 32 {
        return vec![polygon.clone()];
    }
    let (Some(a), Some(b), Some(c)) = (
        corner(polygon, u0, v0),
        corner(polygon, u1, v0),
        corner(polygon, u0, v1),
    ) else {
        return vec![polygon.clone()];
    };
    let n = glam::Vec3::from_array(polygon.normal).normalize_or_zero();
    if n == glam::Vec3::ZERO {
        return vec![polygon.clone()];
    }
    // The face's own axes, from its UV grid, so the skirt normals point away
    // from the slab no matter how the quad is wound.
    let du = (b - a).normalize_or_zero();
    let dv = (c - a).normalize_or_zero();
    let span_u = (u1 - u0).max(f32::EPSILON);
    let span_v = (v1 - v0).max(f32::EPSILON);
    let at = |u: f32, v: f32| a + (b - a) * ((u - u0) / span_u) + (c - a) * ((v - v0) / span_v);
    let base_u = (u0 * size as f32).round() as i32;
    let base_v = (v0 * size as f32).round() as i32;
    let opaque = |i: i32, j: i32| {
        if i < 0 || j < 0 || i >= texels_u || j >= texels_v {
            return false;
        }
        let x = (base_u + i) as usize;
        let y = (base_v + j) as usize;
        x < size && y < size && skin[(y * size + x) * 4 + 3] > ALPHA_CUTOFF
    };
    let wound = winding(polygon);
    let mut out = Vec::with_capacity((texels_u * texels_v) as usize);
    let step = 1.0 / size as f32;
    for j in 0..texels_v {
        for i in 0..texels_u {
            if !opaque(i, j) {
                continue;
            }
            let (ua, va) = (u0 + i as f32 * step, v0 + j as f32 * step);
            let (ub, vb) = (ua + step, va + step);
            let (p00, p10) = (at(ua, va), at(ub, va));
            let (p11, p01) = (at(ub, vb), at(ua, vb));
            let lift = n * depth;
            out.push(quad(
                [p00 + lift, p10 + lift, p11 + lift, p01 + lift],
                [(ua, va), (ub, va), (ub, vb), (ua, vb)],
                polygon.normal,
                wound,
            ));
            // Sides only where the neighbour is not painted: the ones between
            // two texels would be hidden inside the layer and cost fill rate.
            let (uc, vc) = ((ua + ub) * 0.5, (va + vb) * 0.5);
            let sides = [
                ((i - 1, j), -du, [p00, p01]),
                ((i + 1, j), du, [p10, p11]),
                ((i, j - 1), -dv, [p01, p11]),
                ((i, j + 1), dv, [p00, p10]),
            ];
            for ((ni, nj), normal, [s0, s1]) in sides {
                if opaque(ni, nj) {
                    continue;
                }
                let normal = normal.normalize_or_zero().to_array();
                let uv = (uc, vc);
                out.push(quad(
                    [s0, s1, s1 + lift, s0 + lift],
                    [uv, uv, uv, uv],
                    normal,
                    wound,
                ));
            }
        }
    }
    if out.is_empty() {
        // A layer the skin leaves blank on this face: nothing to draw there.
        *changed = true;
        return out;
    }
    *changed = true;
    out
}

/// Which way a quad is wound against its stored normal: the sign of
/// `(v1 - v0) x (v2 - v1)` along it. `entity.wgsl` lights back-facing pixels
/// with the negated normal, so the slabs must wind like the face they came from.
fn winding(polygon: &Polygon) -> f32 {
    let p = |k: usize| {
        let v = polygon.vertices[k];
        glam::Vec3::new(v[0], v[1], v[2])
    };
    let geometric = (p(1) - p(0)).cross(p(2) - p(1));
    geometric
        .dot(glam::Vec3::from_array(polygon.normal))
        .signum()
}

/// A quad with `normal`, its corners reversed when needed to wind as `wound`.
fn quad(positions: [glam::Vec3; 4], uvs: [(f32, f32); 4], normal: [f32; 3], wound: f32) -> Polygon {
    let mut polygon = Polygon {
        normal,
        vertices: std::array::from_fn(|k| {
            [
                positions[k].x,
                positions[k].y,
                positions[k].z,
                uvs[k].0,
                uvs[k].1,
            ]
        }),
        cull_back: false,
    };
    if winding(&polygon) != wound {
        polygon.vertices.reverse();
    }
    polygon
}

fn corner(polygon: &Polygon, u: f32, v: f32) -> Option<glam::Vec3> {
    polygon
        .vertices
        .iter()
        .find(|a| (a[3] - u).abs() < 1e-4 && (a[4] - v).abs() < 1e-4)
        .map(|a| glam::Vec3::new(a[0], a[1], a[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of 2×2×2 texels, a quarter inflated, whose faces have the texels from (0, 0) on.
    fn box_of(name: &str) -> Part {
        let mut polygons = Vec::new();
        for (n, axis) in [0, 0, 1, 1, 2, 2].into_iter().enumerate() {
            let way = if n % 2 == 0 { -1.25f32 } else { 1.25 };
            let mut normal = [0.0; 3];
            normal[axis] = way.signum();
            let u = n as f32 * 2.0;
            let vertices = [[-1.25, -1.25], [1.25, -1.25], [1.25, 1.25], [-1.25, 1.25]].map(|p| {
                let mut at = [way; 3];
                at[(axis + 1) % 3] = p[0];
                at[(axis + 2) % 3] = p[1];
                let [i, j] = p.map(|p| if p > 0.0 { 2.0 } else { 0.0 });
                [at[0], at[1], at[2], (u + i) / 64.0, j / 64.0]
            });
            polygons.push(Polygon {
                normal,
                vertices,
                cull_back: false,
            });
        }
        Part {
            name: name.into(),
            pose: [0.0; 9],
            polygons,
            children: Vec::new(),
        }
    }

    #[test]
    fn a_painted_box_has_no_faces_between_its_voxels() {
        let model = box_of("left_sleeve");
        let size = |_: &str| Some([Some(1.5), None, Some(1.5)]);
        let out = stand_out(&model, &vec![255; 64 * 64 * 4], &size).unwrap();
        assert_eq!(out.polygons.len(), 6 * 4);
        let [lo, hi] = bounds(out.polygons.iter().flat_map(|p| &p.vertices));
        // Half of two texels, and that half as big again; its height stays.
        assert!(
            (hi - glam::vec3(1.5, 1.25, 1.5)).abs().max_element() < 1e-4,
            "{hi}"
        );
        assert!((lo + hi).abs().max_element() < 1e-4);
        assert!(stand_out(&model, &vec![255; 64 * 64 * 4], &|_| None).is_none());
    }

    #[test]
    fn one_voxel_reaches_into_the_body() {
        let out = stand_out(&box_of("hat"), &skin([255, 0, 0, 0]), &|_| {
            Some([Some(1.0); 3])
        })
        .unwrap();
        // Its face and four sides; the hat is half a texel off the head.
        assert_eq!(out.polygons.len(), 5);
        let [lo, hi] = bounds(out.polygons.iter().flat_map(|p| &p.vertices));
        assert!(
            (lo.x + 0.75).abs() < 1e-4 && (hi.x - 0.25).abs() < 1e-4,
            "{lo} {hi}"
        );
        for (face, normal) in out
            .polygons
            .iter()
            .map(|p| (p, glam::Vec3::from_array(p.normal)))
        {
            let away = middle(face.vertices.iter()) - (lo + hi) * 0.5;
            assert!(away.dot(normal) > 0.0, "{face:?}");
        }
    }

    #[test]
    fn a_heads_hat_is_the_same_as_a_players() {
        let hat = box_of("hat");
        let faces: Vec<_> = hat.polygons.iter().map(|p| p.vertices).collect();
        let whole = vec![255; 64 * 64 * 4];
        let quads = stand_out_head(&faces, &whole, 1.1);
        assert_eq!(quads.len(), 6 * 4);
        let [_, hi] = bounds(quads.iter().flatten());
        assert!(
            (hi - glam::Vec3::splat(1.1)).abs().max_element() < 1e-4,
            "{hi}"
        );
    }

    /// A 2×2-texel face facing +Z, its four corners at the given depth.
    fn face() -> Polygon {
        Polygon {
            normal: [0.0, 0.0, 1.0],
            vertices: [
                [-1.0, -1.0, 0.5, 0.0, 0.0],
                [1.0, -1.0, 0.5, 0.5, 0.0],
                [1.0, 1.0, 0.5, 0.5, 0.5],
                [-1.0, 1.0, 0.5, 0.0, 0.5],
            ],
            cull_back: false,
        }
    }

    fn skin(alpha: [u8; 4]) -> Vec<u8> {
        let mut skin = vec![0; 64 * 64 * 4];
        for (i, a) in alpha.iter().enumerate() {
            skin[i * 4 + 3] = *a;
        }
        skin
    }

    #[test]
    fn one_slab_and_four_sides_for_a_single_painted_texel() {
        let model = Part {
            name: "hat".into(),
            pose: [0.0; 9],
            polygons: vec![face()],
            children: Vec::new(),
        };
        let out = extrude(&model, &skin([255, 0, 0, 0]), 64, 1.0).expect("a hat");
        // One face plus four skirts.
        assert_eq!(out.polygons.len(), 5);
        let top = out.polygons[0].vertices;
        for v in top {
            assert!(v[2] > 1.4, "the slab is pushed out: {v:?}");
        }
    }

    #[test]
    fn the_band_filling_a_bent_outer_layer_is_extruded_with_it() {
        let mut band = Part {
            name: super::super::LIMBS[0].filler_overlay.to_owned(),
            pose: [0.0; 9],
            polygons: vec![face()],
            children: Vec::new(),
        };
        let mut changed = false;
        explode(&mut band, &skin([255; 4]), SIZE, DEPTH, &mut changed);
        assert!(changed && band.polygons.len() > 1);
    }

    #[test]
    fn a_transparent_face_draws_nothing() {
        let model = Part {
            name: "jacket".into(),
            pose: [0.0; 9],
            polygons: vec![face()],
            children: Vec::new(),
        };
        let out = extrude(&model, &skin([0, 0, 0, 0]), 64, 1.0).expect("a jacket");
        assert!(out.polygons.is_empty());
    }

    #[test]
    fn a_part_that_is_not_an_outer_layer_is_untouched() {
        let model = Part {
            name: "head".into(),
            pose: [0.0; 9],
            polygons: vec![face()],
            children: Vec::new(),
        };
        assert!(extrude(&model, &skin([255, 255, 255, 255]), 64, 1.0).is_none());
    }

    fn assert_wound_like_source(source: &Polygon, skin: &[u8]) {
        let model = Part {
            name: "hat".into(),
            pose: [0.0; 9],
            polygons: vec![source.clone()],
            children: Vec::new(),
        };
        let out = extrude(&model, skin, 64, 1.0).expect("a hat");
        assert!(!out.polygons.is_empty());
        for quad in &out.polygons {
            assert_eq!(
                winding(quad),
                winding(source),
                "quad wound against its normal: {quad:?}"
            );
        }
    }

    #[test]
    fn slabs_and_skirts_are_wound_like_the_source_face() {
        let mut flipped = face();
        flipped.vertices.reverse();
        for source in [face(), flipped] {
            assert_wound_like_source(&source, &skin([255, 0, 255, 0]));
        }
    }

    #[test]
    #[ignore = "daily"]
    fn the_players_outer_parts_are_wound_like_the_source_faces() {
        let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
        let opaque = vec![255; 64 * 64 * 4];
        for key in ["minecraft:player#main", "minecraft:player_slim#main"] {
            let model = crate::mobs::load_model(&root, key).expect(key);
            let mut stack = vec![&model];
            while let Some(part) = stack.pop() {
                stack.extend(&part.children);
                if !OUTER_PARTS.contains(&part.name.as_str()) {
                    continue;
                }
                for source in &part.polygons {
                    assert_wound_like_source(source, &opaque);
                }
            }
        }
    }
}
