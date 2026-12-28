//! The debug crosshair: the three axes, as the debug screen shows them or all the time.
use super::draw::{Frame, Quad};
use vision_config::{Colour, Opt, choice, settings};

/// The share of the window's height an axis of length 1 takes, in Minecraft's own small scene.
const LENGTH: f32 = 0.01 / 10.0;
/// The view that scene is drawn with.
const FOV: f32 = 70.0;

choice! {
    pub enum When {
        Never "never" "Never",
        Debug "overlay" "Debug screen",
        Always "always" "Always",
    }
}

fn pixels(v: f64) -> String {
    format!("{v:.0} px")
}

settings! {
    pub struct Axes {
        enabled: bool = false =>
            Opt::switch("Change the debug crosshair").about("The three axes the debug screen shows in place of the crosshair.").at("Debug", ""),
        preview: () = () => Opt::drawing("Preview", "axes").at("Debug", ""),
        display_mode: When = When::Debug => Opt::radio("Shown", When::CHOICES).at("Debug", "").needs("enabled"),
        hide_crosshair: bool = true =>
            Opt::switch("Hide the crosshair").about("While the axes are shown.").at("Debug", "").needs("enabled"),
        third_person: bool = false => Opt::switch("In third person").at("Debug", "").needs("enabled"),
        perspective: bool = true =>
            Opt::switch("In perspective").about("Like Minecraft: they grow with the GUI scale and the window, and longer towards you. Off, their length is in pixels.").at("Debug", "").needs("enabled"),
        width: f32 = 2.0 => Opt::slider("Width", 1.0, 10.0).step(1.0).format(pixels).at("Debug", "").needs("enabled"),
        outline_width: f32 = 4.0 => Opt::slider("Outline width", 1.0, 20.0).step(1.0).format(pixels).at("Debug", "").needs("enabled"),
        x: bool = true => Opt::switch("X axis").at("Debug", "X axis").needs("enabled"),
        x_length: f32 = 10.0 => Opt::slider("Length", 1.0, 50.0).step(1.0).about("10 is Minecraft's.").at("Debug", "X axis").needs("enabled").needs("x"),
        x_color: Colour = Colour::new(0xFFFF_0000) => Opt::colour("Colour").at("Debug", "X axis").needs("enabled").needs("x"),
        x_outline: bool = true => Opt::switch("Outline").at("Debug", "X axis").needs("enabled").needs("x"),
        x_outline_color: Colour = Colour::BLACK => Opt::colour("Outline colour").at("Debug", "X axis").needs("enabled").needs("x").needs("x_outline"),
        y: bool = true => Opt::switch("Y axis").at("Debug", "Y axis").needs("enabled"),
        y_length: f32 = 10.0 => Opt::slider("Length", 1.0, 50.0).step(1.0).about("10 is Minecraft's.").at("Debug", "Y axis").needs("enabled").needs("y"),
        y_color: Colour = Colour::new(0xFF00_FF00) => Opt::colour("Colour").at("Debug", "Y axis").needs("enabled").needs("y"),
        y_outline: bool = true => Opt::switch("Outline").at("Debug", "Y axis").needs("enabled").needs("y"),
        y_outline_color: Colour = Colour::BLACK => Opt::colour("Outline colour").at("Debug", "Y axis").needs("enabled").needs("y").needs("y_outline"),
        z: bool = true => Opt::switch("Z axis").at("Debug", "Z axis").needs("enabled"),
        z_length: f32 = 10.0 => Opt::slider("Length", 1.0, 50.0).step(1.0).about("10 is Minecraft's.").at("Debug", "Z axis").needs("enabled").needs("z"),
        z_color: Colour = Colour::new(0xFF7F_7FFF) => Opt::colour("Colour").at("Debug", "Z axis").needs("enabled").needs("z"),
        z_outline: bool = true => Opt::switch("Outline").at("Debug", "Z axis").needs("enabled").needs("z"),
        z_outline_color: Colour = Colour::BLACK => Opt::colour("Outline colour").at("Debug", "Z axis").needs("enabled").needs("z").needs("z_outline"),
    }
}

impl Axes {
    /// Whether these are shown, and not Minecraft's.
    pub fn shown(&self, frame: &Frame) -> bool {
        self.enabled
            && (frame.first_person || self.third_person)
            && match self.display_mode {
                When::Never => false,
                When::Debug => frame.debug_axes,
                When::Always => true,
            }
    }
}

pub(super) fn draw(axes: &Axes, frame: &Frame, out: &mut Vec<Quad>) {
    if axes.shown(frame) {
        let [w, h] = frame.view.screen;
        let (mut yaw, mut pitch) = (frame.yaw.to_radians(), frame.pitch.to_radians());
        if frame.mirrored {
            (yaw, pitch) = (yaw + std::f32::consts::PI, -pitch);
        }
        at(
            axes,
            [w / 2.0, h / 2.0],
            h,
            frame.view.gui,
            (yaw, pitch),
            out,
        );
    }
}

impl Axes {
    /// Round `centre` as if one looked a little down at them, for the preview.
    pub fn preview(&self, centre: [f32; 2], height: f32, gui: f32) -> Vec<Quad> {
        let mut out = Vec::new();
        at(
            self,
            centre,
            height,
            gui,
            ((-35f32).to_radians(), 25f32.to_radians()),
            &mut out,
        );
        out
    }
}

fn at(
    axes: &Axes,
    centre: [f32; 2],
    height: f32,
    gui: f32,
    (yaw, pitch): (f32, f32),
    out: &mut Vec<Quad>,
) {
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    // Where each one points on the screen, and how far towards the player.
    let mut all = [
        (
            axes.x,
            [-cy, sy * sp, sy * cp],
            axes.x_length,
            axes.x_color,
            axes.x_outline.then_some(axes.x_outline_color),
        ),
        (
            axes.y,
            [0.0, -cp, sp],
            axes.y_length,
            axes.y_color,
            axes.y_outline.then_some(axes.y_outline_color),
        ),
        (
            axes.z,
            [-sy, -cy * sp, -cy * cp],
            axes.z_length,
            axes.z_color,
            axes.z_outline.then_some(axes.z_outline_color),
        ),
    ];
    all.sort_by(|a, b| a.1[2].total_cmp(&b.1[2]));
    for (on, [x, y, near], length, colour, outline) in all {
        if !on {
            continue;
        }
        let reach = if axes.perspective {
            let size = length * LENGTH * gui;
            let unit = height / (2.0 * (FOV / 2.0).to_radians().tan());
            size * unit / (1.0 - size * near)
        } else {
            length
        };
        let flat = x.hypot(y);
        let long = (reach * flat).round();
        if long <= 0.0 {
            continue;
        }
        let (dx, dy) = (x / flat, y / flat);
        let mut line = |width: f32, colour: Colour| {
            let width = width.round();
            let (a, b) = (-(width / 2.0).floor(), width - (width / 2.0).floor());
            let corner = |along: f32, across: f32| {
                [
                    centre[0] + along * dx - across * dy,
                    centre[1] + along * dy + across * dx,
                ]
            };
            out.push(Quad {
                corners: [
                    corner(0.0, a),
                    corner(long, a),
                    corner(long, b),
                    corner(0.0, b),
                ],
                argb: colour.now(),
                mix: None,
            });
        };
        if let Some(outline) = outline {
            line(axes.outline_width, outline);
        }
        line(axes.width, colour);
    }
}
