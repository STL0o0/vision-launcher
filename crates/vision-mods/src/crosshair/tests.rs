use super::{draw::*, pixels::*, presets::PRESETS, shapes::*, *};
use base64::Engine;
use vision_config::{Module, Settings, Value};

const VIEW: View = View {
    screen: [1920.0, 1080.0],
    gui: 4.0,
};

#[test]
fn a_hollow_plus_keeps_square_corners() {
    let mut p = Pixels::new(7);
    for (x, y) in [(3, 2), (2, 3), (4, 3), (3, 4)] {
        p.set(x, y, u32::MAX);
    }
    let outline = p.outline(1.0, 1).unwrap();
    let on = |x, y| outline.get(x, y) != 0;
    assert!(on(2, 1) && on(1, 2) && on(3, 3));
    assert!(!on(1, 1) && !on(3, 2));
}

#[test]
fn every_preset_keeps_its_shape_on_every_grid_it_fits() {
    let drawn = |p: &Pixels| {
        p.argb
            .iter()
            .copied()
            .filter(|c| *c != 0)
            .collect::<Vec<_>>()
    };
    for preset in PRESETS {
        assert_eq!(preset.size() % 2, 1, "{}", preset.name);
        for grid in Grid::ALL
            .iter()
            .map(|g| g.cells())
            .filter(|c| preset.size() <= *c)
        {
            for stretch in [true, false] {
                let on = Pixels::load(&preset.pixels(grid).to_base64(), grid, stretch);
                assert!(!on.is_empty());
                if !stretch || grid <= 15 {
                    assert_eq!(
                        drawn(&on),
                        drawn(&preset.pixels(15)),
                        "{} on {grid}",
                        preset.name
                    );
                }
            }
        }
    }
}

#[test]
fn a_digit_is_tenths_and_is_kept_in_the_file() {
    let faded = PRESETS.iter().find(|p| p.name == "Faded Plus").unwrap();
    let p = Pixels::load(&faded.pixels(15).to_base64(), 15, false);
    assert_eq!(
        [p.get(7, 3) >> 24, p.get(7, 7) >> 24, p.get(7, 6)],
        [230, 77, 0]
    );
}

#[test]
fn the_first_drawings_are_a_plus_and_wings() {
    let plus = Profile::first().pixels();
    assert_eq!(plus.argb.iter().filter(|c| **c != 0).count(), 17);
    assert!(plus.get(7, 7) == u32::MAX && plus.get(3, 7) == u32::MAX && plus.get(2, 7) == 0);
    assert!(!Profile::wings().pixels().is_empty());
}

#[test]
fn shapes_are_written_and_read_the_same() {
    let text = "15;7.5:7.5:3.0:1.0:ffffffff;1.0:2.0:3.5:4.0:0.5:80ff0000";
    let shapes = Shapes::decode(text).unwrap();
    assert_eq!(shapes.encode(), text);
    assert_eq!(shapes.resized(31, false).resized(15, false), shapes);
    let line = shapes.list[1];
    let Form::Line { from, to } = line.form else {
        panic!()
    };
    assert!(line.same(&Shape {
        form: Form::Line { from: to, to: from },
        ..line
    }));
    assert!(!line.same(&line.flipped(true, false, 15)));
    for bad in ["", "x", "15;1:2", "15;1:2:3:NaN:ff", "99999;1:1:1:1:ff"] {
        assert_eq!(Shapes::decode(bad), None, "{bad}");
    }
}

#[test]
fn a_circle_is_a_ring() {
    let mut shapes = Shapes::new(15);
    shapes.list.push(Shape {
        form: Form::Circle {
            at: [7.5, 7.5],
            radius: 4.0,
        },
        thickness: 1.0,
        argb: u32::MAX,
    });
    let mut on = Pixels::new(15 * 8);
    shapes.paint(&mut on, 8, None);
    assert_eq!(on.get(60, 60), 0);
    assert_eq!(on.get(60 + 32, 60), u32::MAX);
    assert!(
        on.argb.iter().any(|c| (1..255).contains(&(c >> 24))),
        "its edge is smooth"
    );
}

#[test]
fn a_code_brings_everything_but_whether_it_is_on() {
    let mut mine = Profile {
        enabled: true,
        rotation: 45.0,
        blend_mode: Mix::Screen,
        grid: Grid::Two,
        ..Profile::default()
    };
    mine.outline_color = Colour::new(0x80FF_0000).with_chroma(2.0);
    let code = export(&mine);
    assert!(code.starts_with("PolyCrosshair2-"));
    let theirs = share::read(&format!(" {code}\n"), &Profile::default()).unwrap();
    assert_eq!(
        theirs,
        Profile {
            enabled: false,
            ..mine
        }
    );
    for bad in [
        "",
        "hello",
        "PolyCrosshair2-",
        "PolyCrosshair2-AAAA",
        "LCCH-",
        "LCCH-900-AAAA",
    ] {
        assert_eq!(share::read(bad, &Profile::default()), None, "{bad}");
    }
}

#[test]
fn a_lunar_code_is_a_bit_a_cell() {
    let bits = [0b1010_1010u8, 0b1];
    let code = format!("LCCH-3-{}", base64::prelude::BASE64_STANDARD.encode(bits));
    let read = share::read(&code, &Profile::default()).unwrap();
    assert_eq!(read.grid, Grid::Half);
    let p = read.pixels();
    assert_eq!(
        [p.get(2, 2), p.get(3, 2), p.get(4, 4)],
        [0, u32::MAX, u32::MAX]
    );
}

#[test]
fn the_plus_is_in_the_middle_in_two_rectangles_or_three() {
    let quads = {
        let mut out = Vec::new();
        let frame = Frame {
            view: VIEW,
            ..Frame::default()
        };
        let all = Crosshair::default();
        profile(&all, Which::Normal, &frame, None, &mut out);
        out
    };
    assert_eq!(quads.len(), 3);
    let xs: Vec<f32> = quads.iter().flat_map(|q| q.corners.map(|c| c[0])).collect();
    let (l, r) = (
        xs.iter().copied().fold(f32::MAX, f32::min),
        xs.iter().copied().fold(0.0, f32::max),
    );
    // Nine cells of four pixels round the middle.
    assert_eq!((l, r), (942.0, 978.0));
    assert!(
        quads
            .iter()
            .all(|q| q.mix == Some(Mix::Invert) && q.argb == u32::MAX)
    );
}

#[test]
fn drawing_a_bow_takes_it_apart() {
    let mut all = Crosshair::default();
    all.normal.bow = true;
    let width = |ticks| {
        let mut out = Vec::new();
        profile(
            &all,
            Which::Normal,
            &Frame {
                view: VIEW,
                bow: ticks,
                ..Frame::default()
            },
            None,
            &mut out,
        );
        let xs: Vec<f32> = out.iter().flat_map(|q| q.corners.map(|c| c[0])).collect();
        xs.iter().copied().fold(0.0, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min)
    };
    assert_eq!(width(None), 36.0);
    assert_eq!(width(Some(0.0)), 36.0 + 2.0 * 3.0 * 4.0);
    assert_eq!(width(Some(20.0)), 36.0);
}

#[test]
fn a_see_through_colour_changes_less() {
    assert_eq!(faded(0x80FF_FFFF, Some(Mix::Invert)), 0x8080_8080);
    assert_eq!(faded(0x0000_0000, Some(Mix::Multiply)), 0x00FF_FFFF);
    assert_eq!(faded(0x80FF_FFFF, None), 0x80FF_FFFF);
}

#[test]
fn teams_come_before_kinds() {
    let of = Target::of;
    assert_eq!(of(Creature::Player, None, None), Target::Enemy);
    assert_eq!(
        of(
            Creature::Player,
            Some(("red", "red")),
            Some("play.example.net")
        ),
        Target::Friend
    );
    assert_eq!(
        of(Creature::Player, Some(("red", "blue")), None),
        Target::Enemy
    );
    assert_eq!(
        of(
            Creature::Player,
            Some(("a", "a")),
            Some("eu.Minemen.club.:25565")
        ),
        Target::Enemy
    );
    assert_eq!(
        of(Creature::Player, Some(("a", "a")), Some("notminemen.club")),
        Target::Friend
    );
    assert_eq!(of(Creature::Thing, None, None), Target::Other);
}

#[test]
fn the_page_has_each_crosshair_on_its_tab() {
    let tabs: Vec<_> =
        CROSSHAIR
            .options()
            .iter()
            .map(|o| o.category)
            .fold(Vec::new(), |mut t, c| {
                if t.last() != Some(&c) {
                    t.push(c);
                }
                t
            });
    assert_eq!(
        tabs,
        [
            "General",
            "Normal",
            "Friendly",
            "Enemy",
            "Elytra",
            "General",
            "Attack Indicator",
            "Debug"
        ]
    );
    for option in CROSSHAIR.options() {
        assert!(CROSSHAIR.value(option.key).is_some(), "{}", option.key);
        for when in &option.when {
            assert!(
                CROSSHAIR.option(when.key).is_some(),
                "{} of {}",
                when.key,
                option.key
            );
        }
    }
    assert!(
        CROSSHAIR.option("friendly_offset_x").is_none()
            && CROSSHAIR.option("elytra_offset_x").is_some()
    );
    let mut all = Crosshair::default();
    assert!(all.assign("enemy_rotation", &Value::Number(90.0)));
    assert_eq!((all.enemy.rotation, all.normal.rotation), (90.0, 0.0));
}

#[test]
fn the_indicator_moves_out_of_the_wings_way() {
    assert_eq!(indicator::below([470, 280, 15], -2, [472, 279, 16]), 293);
    assert_eq!(indicator::below([470, 100, 15], -2, [472, 279, 16]), 279);
}
