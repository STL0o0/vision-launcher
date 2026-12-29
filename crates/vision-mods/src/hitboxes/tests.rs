use super::{draw::swept, *};
use crate::hitboxes::flat::Flat;
use horizon_client_render::gfx::vision_shapes::Shapes;
use vision_config::{Module, Settings};

fn cam() -> Cam {
    // Looking along +x, up is +y.
    Cam::new(
        [0.0; 3],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        70.0,
        [1920, 1080],
    )
}

fn zombie(x: f64) -> View {
    View {
        min: [x - 0.3, -1.62, -0.3],
        max: [x + 0.3, 0.33, 0.3],
        eye: 0.12,
        ray: [[x, 0.12, 0.0], [x - 2.0, 0.12, 0.0]],
    }
}

fn drawn(look: &Look, x: f64, blocks: &dyn Fn([i32; 3], &mut Vec<[f64; 6]>)) -> Shapes {
    let mut shapes = Shapes::default();
    let mut pen = Pen {
        cam: cam(),
        thin: true,
        shapes: &mut shapes,
        blocks,
    };
    let subject = Subject {
        sort: Sort::Monster,
        aimed: false,
        hurt: false,
        grounded: false,
        team: None,
    };
    pen.draw(&zombie(x), look, &subject);
    shapes
}

fn faces(shapes: &Shapes) -> usize {
    shapes.runs().map(|(_, c)| c.len() / 6).sum()
}

fn depths(shapes: &Shapes) -> (f32, f32) {
    let all = shapes.runs().flat_map(|(_, c)| c.iter().map(|c| c.at[0]));
    all.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)))
}

const NOTHING: &dyn Fn([i32; 3], &mut Vec<[f64; 6]>) = &|_, _| {};

#[test]
fn the_down_axis_points_down() {
    assert_eq!(cam().down, [0.0, -1.0, 0.0]);
}

#[test]
fn a_box_has_its_edges_eyes_and_ray() {
    let look = Look::default();
    assert_eq!(faces(&drawn(&look, 5.0, NOTHING)), 12 + 12 + 1);
    let sides = Look {
        sides: true,
        outline: false,
        eyes: false,
        ray: false,
        ..Look::default()
    };
    assert_eq!(faces(&drawn(&sides, 5.0, NOTHING)), 6);
    let inverted = Look {
        mix: Mix::Invert,
        ..sides
    };
    // In front of us, a bit below and above: only its near face looks this way.
    assert_eq!(faces(&drawn(&inverted, 5.0, NOTHING)), 1);
    let corners = Look {
        line: Line::Corners,
        eyes: false,
        ray: false,
        ..Look::default()
    };
    assert_eq!(faces(&drawn(&corners, 5.0, NOTHING)), 24);
    assert!(
        faces(&drawn(&look, -5.0, NOTHING)) == 0,
        "behind the camera"
    );
}

#[test]
fn over_the_entity_is_nearer_unless_a_block_is_in_the_way() {
    let look = Look {
        over: true,
        ray: false,
        ..Look::default()
    };
    let (_, far) = depths(&drawn(&look, 5.0, NOTHING));
    assert!(far < 4.7, "in front of its model: {far}");
    let wall: &dyn Fn([i32; 3], &mut Vec<[f64; 6]>) = &|p, out| {
        if p[0] == 3 {
            let [x, y, z] = p.map(f64::from);
            out.push([x, y, z, x + 1.0, y + 1.0, z + 1.0]);
        }
    };
    let (near, _) = depths(&drawn(&look, 5.0, wall));
    assert!(near > 4.0, "behind the wall: {near}");
}

#[test]
fn a_flat_one_is_as_deep_as_its_middle() {
    let look = Look {
        flat: true,
        ray: false,
        ..Look::default()
    };
    let shapes = drawn(&look, 5.0, NOTHING);
    let (near, far) = depths(&shapes);
    // Its bottom edge rests on the floor, at the near side of the box.
    assert!(near > 4.6 && far > 4.9 && far <= 5.0, "{near} {far}");
    for shape in [Shape::Surrounding, Shape::Fitted] {
        let look = Look {
            shape,
            eyes: false,
            ..look.clone()
        };
        // Four lines, the two upright ones cut where they reach the floor.
        assert_eq!(faces(&drawn(&look, 5.0, NOTHING)), 6);
    }
}

#[test]
fn shapes_fit_and_clip() {
    let cube = std::array::from_fn(|i| {
        let s = |b: usize| if i >> b & 1 == 0 { -1.0 } else { 1.0 };
        [s(0), s(1), 4.0 + s(2)]
    });
    let (mut flat, closest) = Flat::of(&cube, 0.05).unwrap();
    assert_eq!((flat.points.len(), closest), (4, 3.0));
    assert!(flat.shape(Shape::Fitted, 0.0, [1.0, 1.0]));
    flat.clip(1.0, 0.0, 0.0);
    let left = flat.points.iter().map(|p| p[0]).fold(1.0, f64::min);
    assert!(left.abs() < 1e-9);
    let (from, to) = flat.chord(0.0).unwrap();
    assert!(from.abs() < 1e-9 && (to - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn a_swept_box_meets_what_is_between_it_and_the_camera() {
    let area = ([4.0, -1.0, -1.0], [5.0, 1.0, 1.0]);
    let block = |x: f64| ([x, -0.5, -0.5], [x + 1.0, 0.5, 0.5]);
    assert!(swept(&block(2.0), &area, 0.1));
    assert!(!swept(&block(2.0), &area, 0.9));
    assert!(!swept(&block(6.0), &area, 0.1));
}

#[test]
fn the_kinds_fall_back_to_the_general_ones() {
    let mut all = Hitboxes::default();
    all.all.dash = 3.0;
    all.projectile.dash = 5.0;
    all.arrow.dash = 7.0;
    assert_eq!(all.effective(Sort::EnderPearl).dash, 3.0);
    all.projectile.own = true;
    assert_eq!(all.effective(Sort::EnderPearl).dash, 5.0);
    assert_eq!(all.effective(Sort::Arrow).dash, 3.0);
    all.arrow.own = true;
    assert_eq!(all.effective(Sort::Arrow).dash, 7.0);
}

#[test]
fn every_option_is_kept_and_its_conditions_exist() {
    let options = HITBOXES.options();
    let default = Hitboxes::default();
    for option in options {
        assert!(default.value(option.key).is_some(), "{}", option.key);
        for when in &option.when {
            assert!(options.iter().any(|o| o.key == when.key), "{}", when.key);
        }
    }
    let grounded: Vec<_> = options
        .iter()
        .filter(|o| o.key.ends_with("grounded") && !o.internal)
        .map(|o| o.key)
        .collect();
    assert_eq!(grounded, ["arrow_grounded"]);
}

#[test]
fn a_team_colours_the_outline_and_sides_until_it_is_aimed_at() {
    let look = Look::default();
    let mut subject = Subject {
        sort: Sort::Player,
        aimed: false,
        hurt: false,
        grounded: false,
        team: Some(0x12_3456),
    };
    let inks = look.inks(&subject);
    assert_eq!((inks.outline, inks.sides), (0xFF12_3456, 0x3F12_3456));
    assert_eq!(inks.eyes, 0xFFFF_0000);
    subject.aimed = true;
    assert_eq!(look.inks(&subject).outline, 0xFFFF_FFFF);
}
