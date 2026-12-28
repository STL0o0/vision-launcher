//! `vision-icons OUT.ttf OUT.rs FOLDER...`: one glyph for every `*.svg` in the folders, filled
//! and stroked shapes alike, from U+E000 up in the order of their names, and a Rust list of
//! which is which. A font keeps them sharp at every size the menu draws.
use std::{collections::BTreeMap, fmt::Write, fs, path::PathBuf};
use tiny_skia_path::{Path, PathSegment, PathStroker, Point, Stroke, Transform};

const EM: f32 = 1024.0;
const FIRST: u32 = 0xE000;

type Contour = Vec<(i16, i16, bool)>;

fn main() {
    let mut args = std::env::args().skip(1);
    let (ttf, list) = (args.next().expect("OUT.ttf"), args.next().expect("OUT.rs"));
    let mut icons = BTreeMap::new();
    for folder in args {
        for entry in fs::read_dir(folder).expect("the folder of icons") {
            let path: PathBuf = entry.expect("a readable folder").path();
            if path.extension().is_some_and(|e| e == "svg") {
                let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
                let svg = fs::read_to_string(&path).expect("a readable icon");
                icons.insert(name, glyph(&svg));
            }
        }
    }
    fs::write(ttf, font(icons.values())).expect("writing the font");
    let mut out = String::from(
        "//! Which glyph of `icons.ttf` is which. Written by `tools/vision-icons`.\n\n\
         /// Each icon's name and character, by name.\n#[rustfmt::skip]\n\
         pub const ICONS: &[(&str, char)] = &[\n",
    );
    for (i, name) in icons.keys().enumerate() {
        writeln!(out, "    ({name:?}, '\\u{{{:04X}}}'),", FIRST + i as u32).unwrap();
    }
    out.push_str("];\n");
    fs::write(list, out).expect("writing the list");
    println!("{} icons", icons.len());
}

/// The outlines of an icon, its drawing area fitted to the em.
fn glyph(svg: &str) -> Vec<Contour> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("an icon");
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = EM / w.max(h);
    let fit = Transform::from_row(
        scale,
        0.0,
        0.0,
        -scale,
        (EM - w * scale) / 2.0,
        EM - (EM - h * scale) / 2.0,
    );
    let mut out = Vec::new();
    group(tree.root(), fit, &mut out);
    out
}

fn group(group: &usvg::Group, fit: Transform, out: &mut Vec<Contour>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => self::group(g, fit, out),
            usvg::Node::Path(path) => {
                let to = fit.pre_concat(path.abs_transform());
                if path.fill().is_some() {
                    add(path.data(), to, out);
                }
                if let Some(stroke) = path.stroke() {
                    let stroke = Stroke {
                        width: stroke.width().get(),
                        line_cap: match stroke.linecap() {
                            usvg::LineCap::Butt => tiny_skia_path::LineCap::Butt,
                            usvg::LineCap::Round => tiny_skia_path::LineCap::Round,
                            usvg::LineCap::Square => tiny_skia_path::LineCap::Square,
                        },
                        line_join: match stroke.linejoin() {
                            usvg::LineJoin::Round => tiny_skia_path::LineJoin::Round,
                            usvg::LineJoin::Bevel => tiny_skia_path::LineJoin::Bevel,
                            _ => tiny_skia_path::LineJoin::Miter,
                        },
                        ..Stroke::default()
                    };
                    if let Some(p) = PathStroker::new().stroke(path.data(), &stroke, 16.0) {
                        add(&p, to, out);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Curves are cut to short lines: exact enough at 1/1024 of an icon.
fn add(path: &Path, to: Transform, out: &mut Vec<Contour>) {
    let path = path.clone().transform(to).expect("a finite icon");
    let mut points: Vec<Point> = Vec::new();
    let mut last = Point::zero();
    let mut flush = |points: &mut Vec<Point>| {
        let mut contour: Contour = Vec::new();
        for p in points.drain(..) {
            let p = (p.x.round() as i16, p.y.round() as i16, true);
            if contour.last() != Some(&p) {
                contour.push(p);
            }
        }
        while contour.len() > 1 && contour.first() == contour.last() {
            contour.pop();
        }
        if contour.len() > 2 {
            out.push(contour);
        }
    };
    const CUTS: u8 = 6;
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                flush(&mut points);
                points.push(p);
                last = p;
            }
            PathSegment::LineTo(p) => {
                points.push(p);
                last = p;
            }
            PathSegment::QuadTo(c, p) => {
                for i in 1..=CUTS {
                    let t = f32::from(i) / f32::from(CUTS);
                    let u = 1.0 - t;
                    points.push(Point::from_xy(
                        u * u * last.x + 2.0 * u * t * c.x + t * t * p.x,
                        u * u * last.y + 2.0 * u * t * c.y + t * t * p.y,
                    ));
                }
                last = p;
            }
            PathSegment::CubicTo(a, b, p) => {
                for i in 1..=CUTS * 2 {
                    let t = f32::from(i) / f32::from(CUTS * 2);
                    let u = 1.0 - t;
                    let mix = |s: f32, a: f32, b: f32, e: f32| {
                        u * u * u * s + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * e
                    };
                    points.push(Point::from_xy(
                        mix(last.x, a.x, b.x, p.x),
                        mix(last.y, a.y, b.y, p.y),
                    ));
                }
                last = p;
            }
            PathSegment::Close => flush(&mut points),
        }
    }
    flush(&mut points);
}

/// A TrueType font of the glyphs: only the tables a renderer needs.
fn font<'a>(glyphs: impl Iterator<Item = &'a Vec<Contour>>) -> Vec<u8> {
    let be = |out: &mut Vec<u8>, v: i32| out.extend((v as i16).to_be_bytes());
    let mut glyf: Vec<u8> = Vec::new();
    // Glyph 0 is what a missing character draws: nothing.
    let mut loca = vec![0u32, 0];
    let mut hmtx = Vec::new();
    be(&mut hmtx, EM as i32);
    be(&mut hmtx, 0);
    let (mut points, mut contours) = (0, 0);
    for glyph in glyphs {
        let all = || glyph.iter().flatten();
        let edge = |f: fn(&(i16, i16, bool)) -> i16, max: bool| {
            let mut v: Vec<i16> = all().map(f).collect();
            v.sort_unstable();
            *if max { v.last() } else { v.first() }.unwrap_or(&0)
        };
        let left = edge(|p| p.0, false);
        be(&mut glyf, glyph.len() as i32);
        for v in [left, edge(|p| p.1, false), edge(|p| p.0, true), edge(|p| p.1, true)] {
            be(&mut glyf, i32::from(v));
        }
        let mut end = -1;
        for contour in glyph {
            end += contour.len() as i32;
            be(&mut glyf, end);
        }
        be(&mut glyf, 0);
        glyf.extend(all().map(|_| 1u8));
        for axis in [0, 1] {
            let mut before = 0;
            for p in all() {
                let v = if axis == 0 { p.0 } else { p.1 };
                be(&mut glyf, i32::from(v) - before);
                before = i32::from(v);
            }
        }
        glyf.resize(glyf.len().next_multiple_of(4), 0);
        loca.push(glyf.len() as u32);
        be(&mut hmtx, EM as i32);
        be(&mut hmtx, i32::from(left));
        points = points.max(end + 1);
        contours = contours.max(glyph.len() as i32);
    }
    let count = loca.len() as i32 - 1;

    let mut head = Vec::new();
    head.extend([0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0x5F, 0x0F, 0x3C, 0xF5]);
    be(&mut head, 0);
    be(&mut head, EM as i32);
    head.extend([0; 16]);
    for v in [0, 0, EM as i32, EM as i32, 0, 8, 2, 1, 0] {
        be(&mut head, v);
    }
    let mut hhea = vec![0, 1, 0, 0];
    for v in [EM as i32, 0, 0, EM as i32, 0, 0, EM as i32, 1, 0, 0, 0, 0, 0, 0, 0, count] {
        be(&mut hhea, v);
    }
    let mut maxp = vec![0, 1, 0, 0];
    for v in [count, points, contours, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0] {
        be(&mut maxp, v);
    }
    // One run of characters (format 4), then the end mark it must have.
    let mut cmap = Vec::new();
    let last = FIRST as i32 + count - 2;
    for v in [0, 1, 3, 1, 0, 12, 4, 32, 0, 4, 4, 1, 0, last, 0xFFFF, 0, FIRST as i32, 0xFFFF] {
        be(&mut cmap, v);
    }
    for v in [1 - FIRST as i32, 1, 0, 0] {
        be(&mut cmap, v);
    }
    let loca = loca.iter().flat_map(|v| v.to_be_bytes()).collect();

    let tables: [(&[u8; 4], Vec<u8>); 7] = [
        (b"cmap", cmap),
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca),
        (b"maxp", maxp),
    ];
    let mut out = vec![0, 1, 0, 0];
    for v in [7, 64, 2, 48] {
        be(&mut out, v);
    }
    let mut at = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend(*tag);
        let sum = data.chunks(4).fold(0u32, |sum, c| {
            let mut word = [0; 4];
            word[..c.len()].copy_from_slice(c);
            sum.wrapping_add(u32::from_be_bytes(word))
        });
        for v in [sum, at as u32, data.len() as u32] {
            out.extend(v.to_be_bytes());
        }
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}
