//! Quick Setup: three screens the first time Vision opens. What is picked here are the same
//! settings as everywhere else, and one press on Skip ends it.
use iced::widget::canvas::{self, Canvas, Path, Stroke};
use iced::widget::{column, container, image, row, scrollable, space, stack};
use iced::{Center, Color, ContentFit, Element, Fill, Padding, Point, Rectangle, Renderer, Size, Theme, mouse};
use vision_engine::look::PALETTES;
use vision_engine::tweaks::{MINECRAFT, Tweaks};

use crate::settings_view::{accents, fonts, lowered, tweak, whose};
use crate::ui::{Colors, Kind, action, border, card, dropdown, fade, grand, medium, mix, semibold, slide, text, toggle};
use crate::{App, Message, art, motion};

pub const STEPS: usize = 3;

pub fn view(app: &App, step: usize) -> Element<'_, Message> {
    let c = app.part();
    let (_, seen) = app.coming(app.coming.part, 0);
    let (title, about, body) = match step {
        0 => ("How the game looks", "You can change all of this later, here or in the game.", visuals(app, c)),
        1 => ("Your theme", "The Launcher and the game wear it together.", look(app, c)),
        _ => ("Whose menus", "Minecraft's own, Vision's, or some of each.", menus(app, c)),
    };
    let last = step + 1 == STEPS;
    let mut dots = row![].spacing(8).align_y(Center);
    for at in 0..STEPS {
        let on = at == step;
        dots = dots.push(container(space().width(if on { 22 } else { 8 }).height(8)).style(move |_| container::Style {
            background: Some(if on { c.accent } else { fade(c.muted, 0.5) }.into()),
            border: iced::Border::default().rounded(c.dot(4.0)),
            ..container::Style::default()
        }));
    }
    let mut foot = row![action(c, "Skip setup", Kind::Ghost, Some(Message::SetupDone(false))), space().width(Fill), dots, space().width(Fill)]
        .spacing(10)
        .align_y(Center);
    if step > 0 {
        foot = foot.push(action(c, "Back", Kind::Secondary, Some(Message::Setup(Some(step - 1)))));
    }
    foot = foot.push(if last {
        action(c, "Save and play", Kind::Primary, Some(Message::SetupDone(true)))
    } else {
        action(c, "Next", Kind::Primary, Some(Message::Setup(Some(step + 1))))
    });
    let head = column![
        text(title).size(36).font(grand()).color(c.text),
        text(about).size(14).color(c.muted),
    ]
    .spacing(4);
    let page = column![head, container(body).height(Fill), foot].spacing(22);
    container(container(motion::rise(c, seen, page)).max_width(1120))
        .center_x(Fill)
        .padding(Padding::from([8.0, 48.0]).bottom(36))
        .into()
}

fn two<'a>(controls: Element<'a, Message>, preview: Element<'a, Message>) -> Element<'a, Message> {
    let controls = scrollable(container(controls).padding(Padding::ZERO.right(14))).height(Fill);
    row![container(controls).width(Fill), container(preview).width(Fill).height(Fill)].spacing(36).into()
}

fn framed<'a>(c: Colors, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .width(Fill)
        .height(Fill)
        .clip(true)
        .style(move |_| container::Style { border: border(c.border, c.corner(14.0)), ..card(c)(&Theme::Dark) })
        .into()
}

fn visuals(app: &App, c: Colors) -> Element<'_, Message> {
    let t = &app.tweaks;
    let height = |label: &'static str, value: f32, set: fn(&mut Tweaks, f32)| {
        column![
            row![
                text(label).size(15).font(medium()).color(c.text).width(Fill),
                text(lowered(value)).size(12).color(c.muted),
            ]
            .align_y(Center),
            slide(c, 0.0..=0.5, value, 0.01, Fill, tweak(t, set)),
        ]
        .spacing(8)
    };
    let switch = |label: &'static str, on: bool, set: fn(&mut Tweaks, bool)| {
        row![text(label).size(14).color(c.text).width(Fill), toggle(c, on, tweak(t, set))].align_y(Center)
    };
    let controls = column![
        height("Shield height", t.shield, |t, v| t.shield = v),
        height("Fire overlay height", t.fire, |t, v| t.fire = v),
        switch("Fullbright", t.full_bright, |t, on| t.full_bright = on),
        switch("Wavy capes", t.wavy_capes, |t, on| t.wavy_capes = on),
        switch("3D skin layers", t.skin_layers, |t, on| t.skin_layers = on),
        switch("Ambient lighting", t.ambient, |t, on| t.ambient = on),
        switch("Motion blur", t.motion_blur, |t, on| t.motion_blur = on),
        switch("Block borders", t.block_borders, |t, on| t.block_borders = on),
    ]
    .spacing(14);
    let scene = stack![
        image(art::world("setup")).content_fit(ContentFit::Cover).width(Fill).height(Fill),
        Canvas::new(Hands { tweaks: t.clone(), accent: c.accent }).width(Fill).height(Fill),
    ];
    two(controls.into(), framed(c, scene))
}

/// What the player sees: a raised shield, flames and a block that is aimed at, and a small figure
/// with a cape beside it
struct Hands {
    tweaks: Tweaks,
    accent: Color,
}

fn lit(color: u32) -> Color {
    Color::from_rgb8((color >> 16) as u8, (color >> 8) as u8, color as u8)
}

impl canvas::Program<Message> for Hands {
    type State = ();

    fn draw(&self, (): &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let t = &self.tweaks;
        let all = Size::new(w, h);
        // Night, unless it is lit
        frame.fill_rectangle(Point::ORIGIN, all, fade(lit(0x0A_0E_1A), if t.full_bright { 0.0 } else { 0.55 }));
        if t.motion_blur {
            for line in 0..9 {
                let y = h * (0.08 + line as f32 * 0.07);
                let from = if line % 2 == 0 { 0.05 } else { 0.3 };
                frame.fill_rectangle(Point::new(w * from, y), Size::new(w * 0.55, 3.0), fade(Color::WHITE, 0.08));
            }
        }
        // The block that is aimed at
        let side = h * 0.13;
        let (bx, by) = (w * 0.42, h * 0.42);
        let dim = if t.full_bright { 1.0 } else { 0.55 };
        let shade = |color: u32, by: f32| mix(Color::BLACK, lit(color), by * dim);
        frame.fill_rectangle(Point::new(bx, by), Size::new(side, side), shade(0x8A_8F_98, 0.9));
        let top = Path::new(|p| {
            p.move_to(Point::new(bx, by));
            p.line_to(Point::new(bx + side * 0.3, by - side * 0.28));
            p.line_to(Point::new(bx + side * 1.3, by - side * 0.28));
            p.line_to(Point::new(bx + side, by));
            p.close();
        });
        frame.fill(&top, shade(0xA9_AE_B8, 1.0));
        if t.ambient {
            for step in 0..6 {
                let high = side * 0.05;
                frame.fill_rectangle(Point::new(bx, by + side - high * (step + 1) as f32), Size::new(side, high), fade(Color::BLACK, 0.3 - step as f32 * 0.05));
            }
        }
        if t.block_borders {
            let line = Path::rectangle(Point::new(bx, by), Size::new(side, side));
            frame.stroke(&line, Stroke::default().with_color(self.accent).with_width(3.0));
            frame.stroke(&top, Stroke::default().with_color(self.accent).with_width(3.0));
        }
        self.figure(&mut frame, w * 0.16, h * 0.2, h * 0.34, dim);

        // The flames, then the shield in front of them
        let down = t.fire * h * 0.5;
        let cell = w / 22.0;
        for at in 0..22u32 {
            // The same flames every time
            let wild = ((at * 37 + 11) % 17) as f32 / 17.0;
            let high = h * (0.2 + 0.14 * wild);
            for (part, color) in [(1.0, 0xD9_4A_12), (0.68, 0xF0_8A_1D), (0.36, 0xFF_D2_5A)] {
                let top = h - high * part + down;
                if top < h {
                    frame.fill_rectangle(Point::new(at as f32 * cell, top), Size::new(cell + 0.5, h - top), fade(lit(color), 0.62));
                }
            }
        }
        let (sw, sh) = (w * 0.3, h * 0.62);
        let (sx, sy) = (w * 0.64, h * 0.5 + t.shield * h * 0.6);
        let wood = |by| shade(0x8A_5A_32, by);
        frame.fill_rectangle(Point::new(sx - 6.0, sy - 6.0), Size::new(sw + 12.0, sh), shade(0xB9_BE_C6, 1.0));
        for plank in 0..4 {
            let pw = sw / 4.0;
            frame.fill_rectangle(Point::new(sx + plank as f32 * pw, sy), Size::new(pw - 2.0, sh), wood(0.85 + 0.1 * (plank % 2) as f32));
        }
        vec![frame.into_geometry()]
    }
}

impl Hands {
    fn figure(&self, frame: &mut canvas::Frame, x: f32, y: f32, high: f32, dim: f32) {
        let u = high / 32.0;
        let t = &self.tweaks;
        let mut part = |dx: f32, dy: f32, pw: f32, ph: f32, color: u32| {
            frame.fill_rectangle(Point::new(x + dx * u, y + dy * u), Size::new(pw * u, ph * u), mix(Color::BLACK, lit(color), dim));
        };
        // The cape is seen past the body, in one piece or swinging
        for row in 0..14 {
            let out = if t.wavy_capes { (row as f32 * 0.5).sin() * 1.1 + row as f32 * 0.28 } else { 0.0 };
            part(-1.6 - out, 9.0 + row as f32, 3.0 + out, 1.05, 0x2B_4B_FF);
        }
        part(0.0, 8.0, 8.0, 12.0, 0x1F_8A_70);
        part(-4.0, 8.0, 4.0, 12.0, 0xC5_8C_6A);
        part(8.0, 8.0, 4.0, 12.0, 0xC5_8C_6A);
        part(0.0, 20.0, 3.9, 12.0, 0x33_3F_7A);
        part(4.1, 20.0, 3.9, 12.0, 0x33_3F_7A);
        part(0.0, 0.0, 8.0, 8.0, 0xC5_8C_6A);
        part(1.5, 4.0, 1.6, 1.0, 0xF0_F0_F0);
        part(4.9, 4.0, 1.6, 1.0, 0xF0_F0_F0);
        // The hat lies flat or stands off the head
        let off = if t.skin_layers { 0.9 } else { 0.0 };
        part(-off, -off, 8.0 + 2.0 * off, 2.6 + off, 0x4A_2F_1C);
        if t.skin_layers {
            part(-off, 2.6, off, 3.0, 0x38_22_14);
            part(8.0, 2.6, off, 3.0, 0x38_22_14);
            part(-off, 8.0, 8.0 + 2.0 * off, 1.2, 0x2C_A8_8B);
        }
    }
}

fn group<'a>(c: Colors, label: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    column![text(label).size(15).font(medium()).color(c.text), control].spacing(10).into()
}

fn look(app: &App, c: Colors) -> Element<'_, Message> {
    let controls = column![
        group(c, "Theme", dropdown(c, &PALETTES, app.look.palette, |palette| Message::Theme(palette.id))),
        group(c, "Accent color", accents(app, c)),
        group(c, "Font", fonts(app, c)),
    ]
    .spacing(26);
    let sheet = column![
        text("Sky Islands").size(34).font(grand()).color(c.text),
        text("Survival, last played today").size(14).color(c.muted),
        text("This is how words look in your theme. Pick a world, press Play, and you are in it.")
            .size(15)
            .color(c.text),
        row![action(c, "Play", Kind::Primary, Some(Message::Nothing)), action(c, "Settings", Kind::Secondary, Some(Message::Nothing))].spacing(10),
    ]
    .spacing(16);
    let preview = container(container(sheet).padding(28).width(Fill).style(card(c)))
        .padding(28)
        .center_y(Fill)
        .width(Fill)
        .style(move |_| container::Style { background: Some(c.page.into()), ..container::Style::default() });
    two(controls.into(), framed(c, preview))
}

fn menus(app: &App, c: Colors) -> Element<'_, Message> {
    let t = &app.tweaks;
    let all = row![
        action(c, "All Minecraft", Kind::Secondary, Some(tweak(t, |t: &mut Tweaks, ()| t.all_menus(false))(()))),
        action(c, "All Vision", Kind::Secondary, Some(tweak(t, |t: &mut Tweaks, ()| t.all_menus(true))(()))),
    ]
    .spacing(8);
    let pair = |name: &'static str, vision: bool, which: Menu, set: fn(&mut Tweaks, bool)| {
        let picture = Canvas::new(Small { which, vision, c }).width(Fill).height(Fill);
        column![
            row![text(name).size(15).font(semibold()).color(c.text).width(Fill), whose(c, vision, tweak(t, set))].align_y(Center),
            framed(c, picture),
        ]
        .spacing(10)
        .width(Fill)
    };
    column![
        all,
        row![
            pair("Main menu", t.main_menu != MINECRAFT, Menu::Main, |t, on| t.set_main(on)),
            pair("Pause menu", t.pause_menu != MINECRAFT, Menu::Pause, |t, on| t.set_pause(on)),
            pair("World list", t.planets, Menu::Worlds, |t, on| t.planets = on),
        ]
        .spacing(22)
        .height(Fill),
    ]
    .spacing(18)
    .into()
}

#[derive(Clone, Copy)]
enum Menu {
    Main,
    Pause,
    Worlds,
}

/// A menu drawn small
struct Small {
    which: Menu,
    vision: bool,
    c: Colors,
}

impl canvas::Program<Message> for Small {
    type State = ();

    fn draw(&self, (): &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let c = self.c;
        let back = match (self.which, self.vision) {
            (Menu::Main, true) => lit(0xC8_6A_2E),
            (Menu::Worlds, true) => lit(0x08_0A_14),
            (Menu::Worlds, false) => lit(0x2E_22_18),
            _ => lit(0x46_66_9A),
        };
        frame.fill_rectangle(Point::ORIGIN, Size::new(w, h), back);
        let mut block = |x: f32, y: f32, bw: f32, bh: f32, color: Color| {
            let at = (Point::new(x * w, y * h), Size::new(bw * w, bh * h));
            if self.vision {
                frame.fill(&Path::rounded_rectangle(at.0, at.1, c.corner(4.0).into()), color);
            } else {
                frame.fill_rectangle(at.0, at.1, lit(0x10_10_10));
                frame.fill_rectangle(at.0 + iced::Vector::new(1.5, 1.5), at.1 - Size::new(3.0, 3.0).into(), color);
            }
        };
        let (glass, stone) = (Color { a: 0.88, ..lit(0x17_1F_26) }, lit(0x7A_7A_7A));
        match (self.which, self.vision) {
            (Menu::Main, true) => {
                block(0.0, 0.62, 1.0, 0.38, lit(0x3C_5A_2A));
                for at in 0..4 {
                    block(0.06, 0.12 + at as f32 * 0.11, 0.3, 0.085, glass);
                }
                block(0.66, 0.44, 0.12, 0.3, lit(0x1F_8A_70));
                block(0.675, 0.34, 0.09, 0.1, lit(0xC5_8C_6A));
                block(0.58, 0.82, 0.36, 0.1, c.accent);
            }
            (Menu::Main, false) => {
                block(0.22, 0.12, 0.56, 0.15, lit(0xB8_B4_B0));
                for at in 0..3 {
                    block(0.24, 0.42 + at as f32 * 0.13, 0.52, 0.095, stone);
                }
                block(0.24, 0.84, 0.25, 0.09, stone);
                block(0.51, 0.84, 0.25, 0.09, stone);
            }
            (Menu::Pause, vision) => {
                let (x, face) = if vision { (0.08, glass) } else { (0.24, stone) };
                let wide = if vision { 0.34 } else { 0.52 };
                for at in 0..5 {
                    let color = if vision && at == 0 { c.accent } else { face };
                    block(x, 0.2 + at as f32 * 0.125, wide, 0.09, color);
                }
                if vision {
                    block(0.64, 0.4, 0.16, 0.34, lit(0x1F_8A_70));
                    block(0.66, 0.27, 0.12, 0.13, lit(0xC5_8C_6A));
                }
            }
            (Menu::Worlds, true) => {}
            (Menu::Worlds, false) => {
                for at in 0..4 {
                    block(0.12, 0.14 + at as f32 * 0.16, 0.76, 0.13, lit(0x3A_3A_3A));
                    block(0.13, 0.15 + at as f32 * 0.16, 0.1, 0.11, lit(0x6F_9A_4A));
                }
                block(0.24, 0.84, 0.52, 0.09, stone);
            }
        }
        if let (Menu::Worlds, true) = (self.which, self.vision) {
            let mid = Point::new(w / 2.0, h / 2.0);
            let small = w.min(h);
            let ring = Path::circle(mid, small * 0.36);
            frame.stroke(&ring, Stroke::default().with_color(fade(Color::WHITE, 0.25)).with_width(1.0));
            frame.fill(&Path::circle(mid, small * 0.12), Color::WHITE);
            frame.fill(&Path::circle(mid, small * 0.06), lit(0x10_14_22));
            for (turn, color, size) in [(0.6f32, 0x6F_9A_4A, 0.07), (2.7, 0xD9_7A_3A, 0.055), (4.6, 0x8F_B4_E8, 0.065)] {
                let at = mid + iced::Vector::new(turn.cos(), turn.sin()) * (small * 0.36);
                frame.fill(&Path::circle(at, small * size), lit(color));
            }
        }
        vec![frame.into_geometry()]
    }
}
